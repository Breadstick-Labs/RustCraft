import { test, expect } from '@playwright/test'
import { registerServingTests } from './servings.mjs'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { X509Certificate, createHash } from 'node:crypto'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { cpSync, existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { savedWorldRow } from '../../scripts/gameqa/menu.mjs'

// At 1280×720 the station sheet is centered at 3×, with contiguous
// 54px wells. Keep the journeys expressed in design pixels and belt indices.
function stationSheet(top, belt) {
  return {
    at: (x, y) => [376 + x * 3, top + y * 3],
    belt: index => [424 + index * 54, belt],
    recipes: [866, top - 20],
  }
}
const packMenu = stationSheet(130, 562)
const workMenu = stationSheet(153, 558)
const hopperMenu = stationSheet(207, 504)
const brewMenu = stationSheet(126, 585)
const phoneWorldRow = [130, 380] // 390×700 in portrait
// The browser shortcut warning wraps above the first matching binding.
// Stay inside the row even when the binding label wraps as well.
const filteredBinding = [681, 402]

// Linux CI renders WebGPU in software. Keep the frame counts, viewport
// density and gameplay assertions intact when a redraw takes longer.
const softwareGPU = process.platform === 'linux'
const live = process.env.RUSTCRAFT_TEST_URL
const cert = process.env.RUSTCRAFT_TEST_WSS_CERT
const key = process.env.RUSTCRAFT_TEST_WSS_KEY
if (!!cert !== !!key) throw new Error('Supply both test WSS certificate and key')
// Normal certificate validation is the default. A disposable, self-signed
// test server can opt in to trusting its exact key in this browser process.
const pin = cert && process.env.RUSTCRAFT_TEST_WSS_PIN === '1' &&
  createHash('sha256').update(new X509Certificate(readFileSync(cert))
    .publicKey.export({ type: 'spki', format: 'der' })).digest('base64')
const missingGame = !live && !existsSync('dist/play/engine/rustcraft_bg.wasm')
const servingsReport = process.env.RUSTCRAFT_SERVINGS_REPORT
if (missingGame && servingsReport) throw new Error('Build the browser engine before replaying a validation report')
test.skip(missingGame, 'Build the browser engine first')
test.use({
  viewport: { width: 1280, height: 720 },
  launchOptions: {
    ...(process.platform === 'darwin' ? { channel: 'chromium' } : {}),
    // On headless Linux, put the WebGPU canvas and the compositor on the
    // same software backend. Otherwise a game can run behind a blank page.
    args: [
      '--enable-unsafe-webgpu',
      ...(process.platform === 'darwin' ? ['--use-angle=metal'] : ['--enable-unsafe-swiftshader', '--use-angle=swiftshader']),
      ...(pin ? ['--ignore-certificate-errors-spki-list=' + pin] : []),
      ...(process.platform === 'linux' ? [
        '--enable-features=Vulkan,SkiaGraphite', '--enable-skia-graphite',
        '--skia-graphite-backend=dawn-vulkan',
      ] : []),
    ],
  },
})
test.beforeEach(async ({ page }) => {
  test.setTimeout(softwareGPU ? 300000 : 120000)
  // Surface WebGPU validation and Wasm exceptions alongside screen timeouts.
  page.on('pageerror', error => console.error(error.message))
  page.on('console', message => {
    if (message.type() === 'error') console.error(message.text())
  })
})

// egui draws directly into the canvas. After the game changes screens,
// allow a measurement pass and a paint pass before pressing a menu button.
async function frames(page, count = 3) {
  await page.evaluate(n => new Promise(resolve => {
    const frame = () => --n > 0 ? requestAnimationFrame(frame) : resolve()
    requestAnimationFrame(frame)
  }), count)
}
async function screen(page, name) {
  await expect(page.locator('#world')).toHaveAttribute('data-screen', name, { timeout: 30000 })
  await frames(page)
}

// Check the composited page, not just the simulation's current menu. Crop
// out both the pointer-lock hint and the hotbar to sample the game world.
async function expectRenderedWorld(page, clip = { x: 80, y: 160, width: 1120, height: 400 }) {
  const frame = await page.screenshot({ clip })
  const colors = await page.evaluate(async base64 => {
    const bytes = Uint8Array.from(atob(base64), c => c.charCodeAt(0))
    const bitmap = await createImageBitmap(new Blob([bytes], { type: 'image/png' }))
    const ctx = new OffscreenCanvas(56, 20).getContext('2d')
    ctx.drawImage(bitmap, 0, 0, 56, 20)
    bitmap.close()
    return new Set(new Uint32Array(ctx.getImageData(0, 0, 56, 20).data.buffer)).size
  }, frame.toString('base64'))
  expect(colors, 'The browser should display textured terrain').toBeGreaterThan(16)
}

// Fresh Overworld saves use format 3. The index starts at Y = -64.
function* terrainEdits(terrain) {
  const bytes = Buffer.from(terrain, 'base64')
  expect(bytes.readUInt16LE(8)).toBe(3)
  const count = Number(bytes.readBigUInt64LE(20))
  expect(bytes.length).toBe(28 + count * 14 + 32)
  for (let i = 28; i < bytes.length - 32; i += 14) {
    yield {
      chunkX: bytes.readInt32LE(i), chunkZ: bytes.readInt32LE(i + 4),
      index: bytes.readUInt32LE(i + 8), state: bytes.readUInt16LE(i + 12),
    }
  }
}

async function savedWorld(page, preserveIntegers = false) {
  return page.evaluate(async preserveIntegers => {
    const db = await new Promise((resolve, reject) => {
      const open = indexedDB.open('rustcraft')
      open.onsuccess = () => resolve(open.result)
      open.onerror = () => reject(open.error)
    })
    try {
      const rows = await new Promise((resolve, reject) => {
        const records = db.transaction('worlds').objectStore('worlds').getAll()
        records.onsuccess = () => resolve(records.result)
        records.onerror = () => reject(records.error)
      })
      // Fixtures that write a save back must preserve Rust u64 values.
      // Number rounds u64::MAX past the maximum accepted by serde.
      return JSON.parse(rows[0].data, preserveIntegers ? (_, value, context) =>
        Number.isInteger(value) && !Number.isSafeInteger(value) && /^-?\d+$/.test(context.source)
          ? BigInt(context.source) : value : undefined)
    } finally {
      db.close()
    }
  }, preserveIntegers)
}

// Keep the real audio graph and its browser activation rules. Delay only
// the connection to the default output until after the first gesture.
function observeAudio(page, holdOutput = false) {
  return page.addInitScript(hold => {
    window.outputs = []
    window.AudioContext = class extends AudioContext {
      constructor(options) {
        super(options)
        window.outputs.push(this)
      }
    }
    if (hold) {
      AudioContext.prototype.setSinkId = () => new Promise((_, reject) => {
        window.refuseOutput = () => reject(new DOMException('No output selection', 'NotAllowedError'))
      })
    }
  }, holdOutput)
}

// Menus are painted into the WebGPU canvas. Verify the opposing highlights of
// the stone frame as well as its dark interior, including overlays that keep
// the title screen's data-screen value.
async function expectMenuFrame(page, width) {
  const { default: sharp } = await import('sharp')
  // On fast displays the first painted frames may still be fading in.
  await expect.poll(async () => {
    const { data, info } = await sharp(await page.screenshot()).removeAlpha().raw()
      .toBuffer({ resolveWithObject: true })
    const left = (info.width - width - 36) / 2
    const near = (x, y, gray) => {
      const i = (y * info.width + x) * info.channels
      return [0, 1, 2].every(c => Math.abs(data[i + c] - gray) <= 4)
    }
    let rows = 0
    for (let y = 0; y < info.height; y++) {
      const right = info.width - 1 - left
      if (near(left + 2, y, 255) && near(left + 5, y, 198) && near(left + 12, y, 42) &&
          near(right - 2, y, 85) && near(right - 5, y, 198)) rows++
    }
    return rows
  }, { message: 'Opposing stone bevels should flank the menu', timeout: 15000 }).toBeGreaterThan(90)
}

test('home opens the character and settings menus and keeps the chosen outfit', async ({ page }) => {
  await scaleSoftwareWorld(page)
  await page.goto('/play/')
  await screen(page, 'title')
  const prefs = () => page.evaluate(() => JSON.parse(localStorage.getItem('rustcraft/preferences')))
  await page.mouse.click(640, 461)
  await frames(page, 6)
  await expectMenuFrame(page, 600)
  await page.mouse.click(690, 298) // Shore scout
  await expect.poll(async () => (await prefs())?.skin).toBe('coast')
  await page.keyboard.press('Escape')
  await frames(page, 5)
  await page.mouse.click(530, 523)
  await frames(page, 6)
  await expectMenuFrame(page, 516)
  await page.mouse.click(534, 229) // Audio
  await frames(page, 4)
  await page.mouse.click(420, 272) // Music
  await frames(page, 4)
  await page.mouse.click(771, 531) // Done
  await expect.poll(async () => (await prefs())?.music).toBeLessThan(0.25)
  expect((await prefs()).skin).toBe('coast')
  await page.reload()
  await screen(page, 'title')
  await page.mouse.click(640, 461)
  await frames(page, 6)
  await expectMenuFrame(page, 600)
  await page.mouse.click(690, 349) // Orchard hand
  await expect.poll(async () => (await prefs())?.skin).toBe('grove')
})

test('home reaches world selection, creation and the join form and returns safely', async ({ page }) => {
  await scaleSoftwareWorld(page)
  await page.goto('/play/')
  await screen(page, 'title')
  for (const [y, menu, width] of [[356, 'load', 492], [306, 'new', 430], [410, 'join', 430]]) {
    await page.mouse.click(640, y)
    await screen(page, menu)
    await expectMenuFrame(page, width)
    await page.keyboard.press('Escape')
    await screen(page, 'title')
  }
  expect(await savedRecords(page, 'worlds')).toHaveLength(0)
})

test('an early click opens the menu and audio recovers if the browser declines output selection', async ({ page }) => {
  await observeAudio(page, true)
  await page.goto('/play/')
  await screen(page, 'title')
  await page.mouse.click(640, 306)
  await screen(page, 'new')
  const states = () => page.evaluate(() => window.outputs.map(o => o.state))
  expect(await states()).toEqual(['suspended'])
  await page.evaluate(() => window.refuseOutput())
  await expect.poll(states).toEqual(['closed', 'running'])
})

test('solo world saves a changed hotbar and reloads into playable terrain', async ({ page }) => {
  const errors = []
  page.on('pageerror', error => errors.push(error.message))
  await page.goto('/')
  await page.getByRole('link', { name: 'Play in browser' }).click()
  await screen(page, 'title')
  await expect(page.locator('main')).toBeHidden()
  await page.mouse.click(640, 306)
  await screen(page, 'new')
  await page.mouse.click(750, 512)
  await screen(page, 'solo')
  await expect(page.locator('#touch')).toBeHidden()
  await expectRenderedWorld(page)
  expect((await savedWorld(page)).info.player.slot).toBe(0)
  await page.keyboard.down('ShiftLeft')
  await page.keyboard.press('Digit3')
  await page.keyboard.up('ShiftLeft')
  await page.keyboard.down('w')
  await frames(page, 8)
  await page.keyboard.up('w')
  await page.keyboard.press('Escape')
  await screen(page, 'paused')
  await page.mouse.click(640, 450)
  await screen(page, 'title')
  expect((await savedWorld(page)).info.player.slot).toBe(2)
  await page.reload()
  await screen(page, 'title')
  await page.mouse.click(640, 356)
  await screen(page, 'load')
  await page.mouse.click(...savedWorldRow)
  await screen(page, 'solo')
  await page.keyboard.press('e')
  await screen(page, 'inventory')
  expect(errors).toEqual([])
})

test('embedded solo freezes through a hidden tab and resumes from its checkpoint', async ({ page }) => {
  await page.goto('/play/')
  await screen(page, 'title')
  await page.mouse.click(640, 306)
  await screen(page, 'new')
  await page.mouse.click(750, 512)
  await screen(page, 'solo')
  await page.keyboard.press('4')
  await frames(page, 8)
  // Deliver visibility loss and restoration between draws, as a browser
  // can do when it suspends a tab before calling requestAnimationFrame.
  await page.evaluate(() => {
    Object.defineProperty(document, 'hidden', { configurable: true, value: true })
    document.dispatchEvent(new Event('visibilitychange'))
    delete document.hidden
    document.dispatchEvent(new Event('visibilitychange'))
  })
  await screen(page, 'paused')
  await expect.poll(async () => (await savedWorld(page)).info.player.slot).toBe(3)
  const paused = (await savedWorld(page)).info
  await frames(page, 12)
  await page.mouse.click(640, 450)
  await screen(page, 'title')
  const saved = (await savedWorld(page)).info
  expect(saved.life.time).toBe(paused.life.time)
  expect(saved.player).toEqual(paused.player)
  await page.reload()
  await screen(page, 'title')
  await page.mouse.click(640, 356)
  await screen(page, 'load')
  await page.mouse.click(...savedWorldRow)
  await screen(page, 'solo')
  await expectRenderedWorld(page)
})

async function insertWorld(page, data, name) {
  await page.evaluate(async ({ data, name }) => {
    const db = await new Promise((resolve, reject) => {
      const open = indexedDB.open('rustcraft')
      open.onsuccess = () => resolve(open.result)
      open.onerror = () => reject(open.error)
    })
    const tx = db.transaction('worlds', 'readwrite')
    tx.objectStore('worlds').put({
      key: crypto.randomUUID(), name, details: 'Travel', data,
      time: Date.now(), revision: crypto.randomUUID(),
    })
    await new Promise((resolve, reject) => {
      tx.oncomplete = resolve
      tx.onabort = () => reject(tx.error)
    })
    db.close()
  }, { data, name })
}

async function savedRecords(page, store) {
  return page.evaluate(store => new Promise((resolve, reject) => {
    const db = indexedDB.open('rustcraft')
    db.onerror = () => reject(db.error)
    db.onsuccess = () => {
      const transaction = db.result.transaction(store)
      const request = transaction.objectStore(store).getAll()
      transaction.oncomplete = () => resolve(request.result)
      transaction.onabort = () => reject(transaction.error)
      db.result.close()
    }
  }), store)
}

test('a portable v1 world keeps exact owner and banner values through import and download', async ({ page }) => {
  test.skip(!process.env.RUSTCRAFT_TEST_PORTAL, 'Generate the browser_portal_fixture first')
  // The eight-layer outpost banner written by 1.5.5 exceeds Number precision.
  // Patch the empty slot as text to avoid rounding other fields in the fixture.
  const banner = 7250917969934442969n
  const source = readFileSync(process.env.RUSTCRAFT_TEST_PORTAL, 'utf8')
    .replace('"owner":827', '"owner":18446744073709551599')
    .replace('"belt":[null,', `"belt":[{"id":4257,"meta":{"material":${banner}},"count":1},`)
  expect(source).toContain('"owner":18446744073709551599')
  expect(source).toContain(`"material":${banner}`)
  const body = Buffer.from('RCWORLD\x01' + source)
  const buffer = Buffer.concat([body, createHash('sha256').update(body).digest()])
  await page.goto('/play/')
  await screen(page, 'title')
  await page.mouse.click(640, 356)
  await screen(page, 'load')
  // Playwright enables file interception asynchronously. Subscribe before
  // hovering while the centered dialog measures the empty list. The game
  // can open the picker synchronously on the first pointer release.
  const chooser = page.waitForEvent('filechooser', { timeout: 5000 })
  await page.mouse.move(468, 340)
  await frames(page)
  await page.mouse.click(468, 340)
  const picker = await chooser
  await picker.setFiles({ name: 'portal.rcworld', mimeType: 'application/octet-stream', buffer })
  await expect.poll(async () => (await savedRecords(page, 'worlds')).length).toBe(1)
  const imported = await savedWorld(page, true)
  expect(imported.info.explorer.pack.items.belt[0]).toEqual({ id: 4257, meta: { material: banner }, count: 1 })
  await frames(page, 6)
  const [download] = await Promise.all([
    page.waitForEvent('download', { timeout: 5000 }),
    page.mouse.click(824, 412),
  ])
  const bytes = readFileSync(await download.path())
  expect(bytes.subarray(0, 8).toString()).toBe('RCWORLD\x02')
  expect(createHash('sha256').update(bytes.subarray(0, -32)).digest()).toEqual(bytes.subarray(-32))
  const saved = bytes.subarray(8, -32).toString()
  expect(saved).toContain('"owner":18446744073709551599')
  expect(saved).toContain(`"material":${banner}`)
  expect(JSON.parse(saved).terrain).toBe(JSON.parse(source).terrain)
  expect(await savedRecords(page, 'recovery')).toEqual([])
  await download.saveAs(test.info().outputPath('portal-v2.rcworld'))
})

test('a conflicting Hardcore marker blocks browser conversion before publication', async ({ page }) => {
  test.skip(!process.env.RUSTCRAFT_TEST_PORTAL, 'Generate the browser_portal_fixture first')
  const data = readFileSync(process.env.RUSTCRAFT_TEST_PORTAL, 'utf8')
  expect(JSON.parse(data).info.explorer.mode).toBe('Survival')
  await page.goto('/play/')
  await screen(page, 'title')
  await insertWorld(page, data, 'Portal')
  const before = await savedRecords(page, 'worlds')
  const key = 'rustcraft/' + before[0].key
  await page.reload()
  await screen(page, 'title')
  await page.mouse.click(640, 356)
  await screen(page, 'load')
  await page.evaluate(key => {
    localStorage.setItem(key, 'fallen')
    const get = Storage.prototype.getItem
    Storage.prototype.getItem = function (name) {
      if (this === localStorage && name === key) window.markerChecked = true
      return get.call(this, name)
    }
  }, key)
  await page.mouse.click(...savedWorldRow)
  await page.waitForFunction(() => window.markerChecked)
  await frames(page, 8)
  await screen(page, 'load')
  expect(await savedRecords(page, 'worlds')).toEqual(before)
  expect(await savedRecords(page, 'recovery')).toEqual([])
  expect(await page.evaluate(key => localStorage.getItem(key), key)).toBe('fallen')
  // Undo only the injected fault. The same checkpoint must remain playable.
  await page.evaluate(key => localStorage.removeItem(key), key)
  await reopenWorld(page)
  await frames(page, 16)
  await saveAndLeave(page)
  expect((await savedWorld(page)).info.explorer.journey.dimension).toBe('End')
  expect(await savedRecords(page, 'recovery')).toHaveLength(1)
})

test('an aborted upgrade cannot enter play or advance the portal before retry', async ({ page }) => {
  test.skip(!process.env.RUSTCRAFT_TEST_PORTAL, 'Generate the browser_portal_fixture first')
  const data = readFileSync(process.env.RUSTCRAFT_TEST_PORTAL, 'utf8')
  await page.goto('/play/')
  await screen(page, 'title')
  await insertWorld(page, data, 'Portal')
  await page.reload()
  await screen(page, 'title')
  await page.mouse.click(640, 356)
  await screen(page, 'load')
  const before = await savedRecords(page, 'worlds')
  await page.evaluate(() => {
    window.abortedUpgrade = false
    window.leakedSession = false
    const canvas = document.getElementById('world')
    new MutationObserver(() => {
      if (canvas.dataset.screen !== 'load') window.leakedSession = true
    }).observe(canvas, { attributes: true, attributeFilter: ['data-screen'] })
    const put = IDBObjectStore.prototype.put
    IDBObjectStore.prototype.put = function (...args) {
      const request = put.apply(this, args)
      if (this.name === 'worlds') {
        request.addEventListener('success', () => {
          this.transaction.abort()
          window.abortedUpgrade = true
        })
      }
      return request
    }
  })
  await page.mouse.click(...savedWorldRow)
  await page.waitForFunction(() => window.abortedUpgrade)
  await frames(page, 8)
  expect(await page.evaluate(() => window.leakedSession)).toBe(false)
  expect(await savedRecords(page, 'worlds')).toEqual(before)
  expect(await savedRecords(page, 'recovery')).toHaveLength(0)
  await reopenWorld(page)
  await frames(page, 16)
  await saveAndLeave(page)
  expect((await savedWorld(page)).info.explorer.journey.dimension).toBe('End')
  expect(await savedRecords(page, 'recovery')).toHaveLength(1)
})

test('offline browser travels from a native portal checkpoint and restores both layers', async ({ page, context }) => {
  test.skip(!process.env.RUSTCRAFT_TEST_PORTAL, 'Generate the browser_portal_fixture first')
  const data = readFileSync(process.env.RUSTCRAFT_TEST_PORTAL, 'utf8')
  // Older private worlds can have a full-width owner. Compare with the
  // desktop source, including after the second trip through IndexedDB.
  const originalOwner = JSON.parse(data, (key, value, context) =>
    key === 'owner' && typeof value === 'number' ? BigInt(context.source) : value).info.explorer.owner
  expect(originalOwner).toBeGreaterThan(0n)
  await page.goto('/play/')
  await screen(page, 'title')
  await insertWorld(page, data, 'Portal')
  for (const key of ['6', '4']) {
    await page.reload()
    await screen(page, 'title')
    await context.setOffline(true)
    await page.mouse.click(640, 356)
    await screen(page, 'load')
    await page.mouse.click(...savedWorldRow)
    await screen(page, 'solo')
    await frames(page, 16)
    await page.keyboard.press(key)
    await frames(page, 6)
    await page.keyboard.press('Escape')
    await screen(page, 'paused')
    await page.mouse.click(640, 450)
    await screen(page, 'title')
    const record = await savedWorld(page, true)
    expect(record.info.player.slot).toBe(Number(key) - 1)
    expect(record.info.explorer.journey.dimension).toBe('End')
    expect(BigInt(record.info.explorer.owner)).toBe(originalOwner)
    expect(record.info.explorer.pack.items.belt[5].id).toBe(264)
    expect(record.others.Overworld).toBe(JSON.parse(data).terrain)
    const copies = await savedRecords(page, 'recovery')
    expect(copies).toHaveLength(1)
    expect(copies[0].original.data).toBe(data)
    await context.setOffline(false)
  }
  await page.mouse.click(640, 356)
  await screen(page, 'load')
  const [current] = await savedRecords(page, 'worlds')
  await page.mouse.click(611, 299)
  await frames(page, 6)
  const [download] = await Promise.all([
    page.waitForEvent('download', { timeout: 8000 }),
    page.mouse.click(620, 529),
  ])
  const original = readFileSync(await download.path())
  expect(original.subarray(0, 8).toString()).toBe('RCWORLD\x01')
  expect(original.subarray(8, -32).toString()).toBe(data)
  expect(createHash('sha256').update(original.subarray(0, -32)).digest()).toEqual(original.subarray(-32))
  await download.saveAs(test.info().outputPath('recovered-v1.rcworld'))
  expect(await savedRecords(page, 'worlds')).toEqual([current])
  await page.keyboard.press('Escape')
  await frames(page, 6)
  await page.mouse.click(611, 299)
  await frames(page, 6)
  await page.mouse.click(458, 529)
  await expect.poll(async () => (await savedRecords(page, 'worlds')).length).toBe(2)
  const rows = await savedRecords(page, 'worlds')
  expect(rows.find(row => row.key === current.key)).toEqual(current)
  expect(rows.find(row => row.key !== current.key).data).toBe(data)
  expect(await savedRecords(page, 'recovery')).toHaveLength(1)
})

async function cycleViews(page, camera, debug) {
  const world = page.locator('#world')
  await expect(world).toHaveAttribute('data-view', 'first')
  await page.keyboard.down(camera)
  await expect(world).toHaveAttribute('data-view', 'rear')
  await page.keyboard.down(camera) // repeated keydown while held
  await frames(page)
  await expect(world).toHaveAttribute('data-view', 'rear')
  await page.keyboard.up(camera)
  await expectRenderedWorld(page)
  await page.keyboard.press(camera)
  await expect(world).toHaveAttribute('data-view', 'front')
  await expectRenderedWorld(page)
  await page.keyboard.press(camera)
  await expect(world).toHaveAttribute('data-view', 'first')
  await page.keyboard.press(debug)
  await expect(world).toHaveAttribute('data-debug', '')
  await page.keyboard.press(debug)
  await expect(world).not.toHaveAttribute('data-debug', '')
}

test('camera and statistics use browser defaults and restore changed keys on reload', async ({ page }) => {
  await page.goto('/play/')
  await screen(page, 'title')
  await page.mouse.click(640, 306)
  await screen(page, 'new')
  await page.mouse.click(750, 512)
  await screen(page, 'solo')
  await cycleViews(page, 'v', 'g')
  await saveAndLeave(page)
  await changeRideKeys(page)
  await reopenWorld(page)
  await page.keyboard.press('v')
  await page.keyboard.press('g')
  await frames(page)
  await expect(page.locator('#world')).not.toHaveAttribute('data-debug', '')
  await cycleViews(page, 'k', 'j')
})

async function changeRideKeys(page, paused = false) {
  // Drive the same Controls window in a new profile and from an occupied seat.
  await page.mouse.click(...(paused ? [640, 409] : [550, 515]))
  await frames(page, 5)
  await page.mouse.click(640, 225)
  await frames(page, 5)
  for (const [search, key] of [['perspective', 'k'], ['debug', 'j'], ['place', 'u'], ['sneak', 'z']]) {
    await page.mouse.click(510, 270)
    await frames(page, 5)
    await expect(page.locator('input[type=text]')).toBeFocused()
    await page.keyboard.press('ControlOrMeta+a')
    await page.keyboard.insertText(search)
    await frames(page, 5)
    await page.mouse.click(...filteredBinding)
    await frames(page)
    await page.keyboard.press(key)
    await frames(page)
  }
  await page.mouse.click(771, 531)
  await expect.poll(() => page.evaluate(() =>
    JSON.parse(localStorage.getItem('rustcraft/preferences'))?.bindings
  )).toMatchObject({ perspective: 'K', debug: 'J', sneak: 'Z', use: 'U' })
}

test('saved controls take effect immediately in an occupied boat', async ({ page }) => {
  test.skip(!process.env.RUSTCRAFT_TEST_RIDES, 'Generate browser_riding_courses first')
  const data = readFileSync(join(process.env.RUSTCRAFT_TEST_RIDES, 'river.json'), 'utf8')
  await page.goto('/play/')
  await screen(page, 'title')
  await insertWorld(page, data, 'river')
  await reopenWorld(page)
  await page.mouse.click(640, 360, { button: 'right' })
  const game = page.locator('#world')
  await expect(game).toHaveAttribute('data-mounted', '')
  await cycleViews(page, 'v', 'g')
  await page.keyboard.press('Escape')
  await screen(page, 'paused')
  await changeRideKeys(page, true)
  await page.keyboard.press('Escape')
  await screen(page, 'solo')
  await expect(game).toHaveAttribute('data-mounted', '')
  await page.keyboard.press('v')
  await page.keyboard.press('g')
  await frames(page)
  await expect(game).not.toHaveAttribute('data-debug', '')
  await cycleViews(page, 'k', 'j')
  await page.keyboard.down('z')
  await expect(game).not.toHaveAttribute('data-mounted', '')
  await page.keyboard.up('z')
  await saveAndLeave(page)
})

for (const route of ['cart_chest', 'cart_furnace', 'cart_tnt', 'cart_drop', 'cart_push', 'cart_loop', 'cart_block']) {
  test('minecart course ' + route, async ({ page }) => {
    test.skip(!process.env.RUSTCRAFT_TEST_RIDES, 'Generate browser_riding_courses first')
    const data = readFileSync(join(process.env.RUSTCRAFT_TEST_RIDES, route + '.json'), 'utf8')
    await page.goto('/play/')
    await screen(page, 'title')
    await insertWorld(page, data, route)
    await reopenWorld(page)
    const use = async () => {
      // A synthetic move to the canvas center turns the locked camera on reload.
      await page.mouse.down({ button: 'right' })
      await page.mouse.up({ button: 'right' })
      await frames(page, 6)
    }
    if (route === 'cart_chest') {
      // Holding another cart must open the window without placing or storing it.
      await use()
      await screen(page, 'inventory')
      await page.keyboard.press('e')
      await screen(page, 'solo')
      await saveAndLeave(page)
      const before = (await savedWorld(page)).info
      expect(before.explorer.pack.items.belt[0]?.id).toBe(407)
      expect(before.life.fleet.crafts).toHaveLength(1)
      expect(before.life.fleet.crafts[0].cargo).toHaveLength(27)
      await reopenWorld(page)
      await use()
      await screen(page, 'inventory')
      await page.keyboard.down('Shift')
      await page.mouse.click(...workMenu.belt(0))
      await frames(page, 4)
      await page.keyboard.up('Shift')
      await page.keyboard.press('e')
      await screen(page, 'solo')
    } else if (route === 'cart_block') {
      // Stay on the track under sustained pressure, reload and step aside.
      await Promise.all([frames(page, 46), page.waitForTimeout(2300)])
      await saveAndLeave(page)
      const { life, player } = (await savedWorld(page)).info
      const [engine, front] = life.fleet.crafts
      expect(player.feet[0]).toBeCloseTo(6.5)
      expect(front.view.at[0]).toBeCloseTo(5.72)
      expect(front.view.at[0] - engine.view.at[0]).toBeCloseTo(0.98)
      await reopenWorld(page)
      await page.keyboard.down('a')
      await Promise.all([frames(page, 10), page.waitForTimeout(500)])
      await page.keyboard.up('a')
      await Promise.all([frames(page, 36), page.waitForTimeout(1800)])
    } else if (route === 'cart_loop') {
      // Let the furnace take the pig and the chest through the first U-turn.
      await Promise.all([frames(page, 80), page.waitForTimeout(4000)])
    } else if (route === 'cart_push' || route === 'cart_drop') {
      if (route === 'cart_push') {
        await page.keyboard.down('w')
        await Promise.all([frames(page, 8), page.waitForTimeout(220)])
        await page.keyboard.up('w')
      }
      await Promise.all([frames(page, 25), page.waitForTimeout(1250)])
      if (route === 'cart_drop') {
        // Verify the fall alone seated the cow. After reopening, a walker
        // behind the occupied cart must be able to start it rolling.
        await saveAndLeave(page)
        const { life } = (await savedWorld(page)).info
        expect(life.fleet.crafts[0].view.at[0]).toBeCloseTo(0.5)
        expect(life.fleet.crafts[0].rider).toBeTruthy()
        await reopenWorld(page)
        await page.keyboard.down('w')
        await Promise.all([frames(page, 25), page.waitForTimeout(1000)])
        await page.keyboard.up('w')
      }
    } else {
      await use()
      // The TNT course targets the lever directly beside the activator.
      if (route === 'cart_tnt') await Promise.all([frames(page, 90), page.waitForTimeout(4500)])
    }
    await expect(page.locator('#world')).not.toHaveAttribute('data-mounted', '')
    await saveAndLeave(page)
    const { life, explorer } = (await savedWorld(page)).info
    // Guarded item identities, including TNT carts in storage, wrap the fleet.
    const carts = (Array.isArray(life.fleet) ? life.fleet[1] : life.fleet).crafts
    if (route === 'cart_block') {
      const [engine, front] = carts
      expect(carts).toHaveLength(2)
      expect(engine.view.at[0]).toBeGreaterThan(7)
      expect(front.view.at[0] - engine.view.at[0]).toBeGreaterThanOrEqual(0.979)
      return
    }
    if (route === 'cart_loop') {
      expect(carts).toHaveLength(3)
      const ride = carts.find(c => c.view.kind === 'Cart')
      const pig = life.entities.find(e => e.body.Creature === 'Pig')
      expect(ride.rider).toBeTruthy()
      expect(life.passengers[pig.id]).toBe(ride.rider)
      expect(pig.at[0]).toBeCloseTo(ride.view.at[0])
      expect(pig.at[2]).toBeCloseTo(ride.view.at[2])
      expect(carts.find(c => c.view.kind === 'FurnaceCart').fuel).toBeGreaterThan(0)
      expect(carts.some(c => c.view.at[2] > -2)).toBe(true)
      return
    }
    expect(carts).toHaveLength(route === 'cart_tnt' ? 0 : 1)
    if (route === 'cart_chest') {
      expect(carts[0].cargo.filter(slot => slot[2])).toEqual([[407, 0, 1]])
      expect(explorer.pack.items.belt[0]).toBeNull()
      expect(explorer.pack.cursor).toBeNull()
      await reopenWorld(page)
      await use()
      await screen(page, 'inventory')
      await page.keyboard.down('Shift')
      await page.mouse.click(...workMenu.at(16, 9))
      await frames(page, 4)
      await page.keyboard.up('Shift')
      await page.keyboard.press('e')
      await screen(page, 'solo')
      await saveAndLeave(page)
      const recovered = (await savedWorld(page)).info
      expect(recovered.explorer.pack.items.belt[0]).toMatchObject({ id: 407, count: 1 })
      expect(recovered.explorer.pack.cursor).toBeNull()
      expect(recovered.life.fleet.crafts[0].cargo.some(slot => slot[2])).toBe(false)
    } else if (route === 'cart_furnace') {
      expect(carts[0].fuel).toBeGreaterThan(0)
      expect(carts[0].view.at[0]).toBeGreaterThan(0.5)
      expect(explorer.pack.items.belt[0]).toBeNull()
    } else if (route !== 'cart_tnt') {
      expect(carts[0].rider).toBeTruthy()
      const cow = life.entities.find(entity => entity.body.Creature === 'Cow')
      expect(cow).toBeDefined()
      expect(life.passengers[cow.id]).toBe(carts[0].rider)
      if (route === 'cart_drop') expect(carts[0].view.at[0]).toBeGreaterThan(1)
    }
  })
}

for (const route of ['river', 'raft', 'station']) {
  test(`saved controls board, ride and dismount on the ${route} course`, async ({ page }) => {
    test.skip(!process.env.RUSTCRAFT_TEST_RIDES, 'Generate browser_riding_courses first')
    const data = readFileSync(join(process.env.RUSTCRAFT_TEST_RIDES, route + '.json'), 'utf8')
    await page.goto('/play/')
    await screen(page, 'title')
    await insertWorld(page, data, route)
    await changeRideKeys(page)
    await reopenWorld(page)
    const world = page.locator('#world')
    await page.mouse.click(640, 360, { button: 'right' })
    await frames(page)
    await expect(world).not.toHaveAttribute('data-mounted', '')
    await page.keyboard.press('u')
    await expect(world).toHaveAttribute('data-mounted', '')
    await cycleViews(page, 'k', 'j')
    await page.keyboard.press('Shift')
    await page.keyboard.press('u')
    await frames(page, 6)
    await expect(world).toHaveAttribute('data-mounted', '')
    await page.keyboard.down('w')
    await frames(page, 12)
    await page.keyboard.up('w')
    await expect(world).toHaveAttribute('data-mounted', '')
    await page.keyboard.down('z')
    await expect(world).not.toHaveAttribute('data-mounted', '')
    await page.keyboard.up('z')
    await saveAndLeave(page)
    const saved = (await savedWorld(page)).info
    expect(saved.explorer.mount).toBeNull()
    expect(saved.life.fleet.crafts[0].view.at).not.toEqual(JSON.parse(data).info.life.fleet.crafts[0].view.at)
  })
}

test('legacy browser inventory key takes priority and survives reload', async ({ page }) => {
  await page.addInitScript(() => {
    const key = 'rustcraft/preferences'
    if (!localStorage.getItem(key)) {
      localStorage.setItem(key, JSON.stringify({ bindings: ['W', 'S', 'A', 'D', 'Space', 'V'] }))
    }
  })
  await page.goto('/play/')
  await screen(page, 'title')
  await page.mouse.click(640, 306)
  await screen(page, 'new')
  await page.mouse.click(750, 512)
  await screen(page, 'solo')
  for (let run = 0; run < 2; run++) {
    if (run) await reopenWorld(page)
    const shortcuts = await page.locator('#world').evaluate(canvas =>
      ['F1', 'F2', 'F3', 'F5', 'F11', 'KeyO', 'KeyP', 'KeyS', 'KeyR', 'ArrowLeft', 'ArrowRight'].filter(code =>
        !canvas.dispatchEvent(new KeyboardEvent('keydown', {
          bubbles: true, cancelable: true, code,
          key: code.startsWith('Key') ? code.slice(3).toLowerCase() : code,
          ctrlKey: code.startsWith('Key'), metaKey: code.startsWith('Arrow'),
        }))))
    expect(shortcuts).toEqual([])
    await page.keyboard.press('e')
    await frames(page, 6)
    await screen(page, 'solo')
    await page.keyboard.press('v')
    await screen(page, 'inventory')
    await page.keyboard.press('v')
    await screen(page, 'solo')
    await saveAndLeave(page)
  }
})

test('number-row bindings work in menus and release held keys across inventory', async ({ page }) => {
  await page.addInitScript(() => {
    const key = 'rustcraft/preferences'
    if (!localStorage.getItem(key)) {
      localStorage.setItem(key, JSON.stringify({ bindings: { slot_6: null, debug: 'Semicolon' } }))
    }
  })
  await page.goto('/play/')
  await screen(page, 'title')
  const game = page.locator('#world')
  const send = (type, code, key, shiftKey = false) => game.evaluate((canvas, event) => {
    canvas.dispatchEvent(new KeyboardEvent(event.type, { bubbles: true, ...event }))
  }, { type, code, key, shiftKey })
  // On French AZERTY keyboards the unshifted 6 key produces a minus.
  const digit = async () => {
    await send('keydown', 'Digit6', '-')
    await send('keyup', 'Digit6', '-')
  }
  for (const [x, y] of [[550, 515], [640, 225], [510, 270]]) {
    await page.mouse.click(x, y)
    await frames(page, 5)
  }
  await expect(page.locator('input[type=text]')).toBeFocused()
  await page.keyboard.insertText('Open / close inventory')
  await frames(page, 5)
  await page.mouse.click(...filteredBinding)
  await frames(page)
  await digit()
  await frames(page)
  await page.mouse.click(771, 531)
  await expect.poll(() => page.evaluate(() =>
    JSON.parse(localStorage.getItem('rustcraft/preferences'))?.bindings
  )).toMatchObject({ inventory: '6', slot_6: null, debug: 'Semicolon' })

  await survivalFixture(page, () => {})
  await send('keydown', 'Semicolon', ';')
  await expect(game).toHaveAttribute('data-debug', '')
  await digit()
  await screen(page, 'inventory')
  await send('keyup', 'Semicolon', ':', true)
  await digit()
  await screen(page, 'solo')
  // An unmatched release would make egui discard this as an OS repeat.
  await send('keydown', 'Semicolon', ';')
  await send('keyup', 'Semicolon', ';')
  await expect(game).not.toHaveAttribute('data-debug', '')
  await saveAndLeave(page)
})

test('play keeps a held symbol stable and recognizes a shifted command slash', async ({ page }) => {
  await survivalFixture(page, () => {})
  const keys = await page.locator('#world').evaluate(canvas => {
    const seen = []
    const record = event => seen.push(event.key)
    const send = (type, key, code, shiftKey, repeat = false) =>
      canvas.dispatchEvent(new KeyboardEvent(type, { bubbles: true, key, code, shiftKey, repeat }))
    canvas.addEventListener('keydown', record, true)
    canvas.addEventListener('keyup', record, true)
    send('keydown', ';', 'Semicolon', false)
    send('keydown', ':', 'Semicolon', true, true)
    send('keyup', ':', 'Semicolon', true)
    send('keydown', '!', 'Digit1', true)
    send('keyup', '!', 'Digit1', true)
    send('keydown', '/', 'Digit7', true)
    send('keyup', '/', 'Digit7', true)
    canvas.removeEventListener('keydown', record, true)
    canvas.removeEventListener('keyup', record, true)
    return seen
  })
  expect(keys).toEqual([';', ';', ';', '1', '1', '/', '/'])
  await expect(page.locator('input[type=text]')).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(page.locator('input[type=text]')).not.toBeFocused()
  await saveAndLeave(page)
})

test('nine-key chat profiles migrate to named controls and keep custom shortcuts', async ({ page }) => {
  await page.addInitScript(() => {
    const key = 'rustcraft/preferences'
    if (!localStorage.getItem(key)) {
      localStorage.setItem(key, JSON.stringify({
        bindings: ['W', 'S', 'A', 'D', 'Space', 'V', 'K', 'U', 'J'],
      }))
    }
  })
  await survivalFixture(page, () => {})
  for (let run = 0; run < 2; run++) {
    if (run) await reopenWorld(page)
    await page.keyboard.press('j')
    await expect.poll(() => page.evaluate(() =>
      JSON.parse(localStorage.getItem('rustcraft/preferences'))
    )).toMatchObject({
      advanced_tooltips: run === 0,
      bindings: { inventory: 'V', perspective: null, chat: 'K', command: 'U', advanced: 'J' },
    })
    await page.keyboard.press('k')
    await expect(page.locator('input[type=text]')).toBeFocused()
    await page.keyboard.press('Escape')
    await expect(page.locator('input[type=text]')).not.toBeFocused()
    await saveAndLeave(page)
  }
})

test('Shift and movement held across inventory and pause need a fresh press', async ({ page }) => {
  // Hover in Creative so a leaked Shift press causes a measurable descent,
  // with no gravity, terrain or walking momentum to mask the result.
  const start = [0.5, 108, 0.5]
  await survivalFixture(page, info => {
    info.explorer.mode = 'Creative'
    info.explorer.flying = true
    info.player.feet = start
    info.player.yaw = 0
  })
  await page.keyboard.press('e')
  await screen(page, 'inventory')
  await page.keyboard.down('Shift')
  await page.keyboard.down('w')
  await page.keyboard.down('ArrowRight')
  await page.keyboard.press('e')
  await screen(page, 'solo')
  await frames(page, 6)
  await page.keyboard.press('Escape')
  await screen(page, 'paused')
  await page.keyboard.press('Escape')
  await screen(page, 'solo')
  await frames(page, 6)
  // Release outside the canvas, where egui cannot see the keyup events.
  const canvas = page.locator('#world')
  await canvas.blur()
  await screen(page, 'paused')
  await page.keyboard.up('ArrowRight')
  await page.keyboard.up('w')
  await page.keyboard.up('Shift')
  await canvas.focus()
  await page.keyboard.press('Escape')
  await screen(page, 'solo')
  await frames(page, 6)
  await page.keyboard.press('Escape')
  await screen(page, 'paused')
  const { info } = await savedWorld(page)
  expect(info.player.feet).toEqual(start)
  expect(info.player.yaw).toBe(0)
  expect(info.explorer.flying).toBe(true)

  await page.keyboard.press('Escape')
  await screen(page, 'solo')
  await page.keyboard.down('Shift')
  await page.keyboard.down('w')
  await frames(page, 6)
  await page.keyboard.up('w')
  await page.keyboard.up('Shift')
  await saveAndLeave(page)
  const { feet } = (await savedWorld(page)).info.player
  expect(feet[1]).toBeLessThan(start[1])
  expect(feet[2]).toBeLessThan(start[2])
})

test('browser wheel notches step the hotbar once and ignore inventory scrolling', async ({ page }) => {
  await page.goto('/play/')
  await screen(page, 'title')
  await page.mouse.click(640, 306)
  await screen(page, 'new')
  await page.mouse.click(750, 512)
  await screen(page, 'solo')
  const wheel = (deltaY, deltaMode = 0) => page.locator('#world').evaluate((canvas, init) => {
    canvas.dispatchEvent(new WheelEvent('wheel', { ...init, bubbles: true, cancelable: true }))
  }, { deltaY, deltaMode })
  await wheel(-120) // Slot 1 wraps to 9.
  await frames(page)
  await wheel(3, 1) // Three lines are one notch.
  await wheel(100)
  await frames(page)
  await page.keyboard.press('e')
  await screen(page, 'inventory')
  await wheel(120)
  await frames(page)
  await page.keyboard.press('e')
  await screen(page, 'solo')
  await page.keyboard.press('Escape')
  await screen(page, 'paused')
  await expect.poll(async () => (await savedWorld(page)).info.player.slot).toBe(1)
})

test('offline cheats use the world setting and save the new clock', async ({ page, context }) => {
  await survivalFixture(page, info => { info.cheats = true })
  await context.setOffline(true)
  await page.keyboard.press('/')
  await expect(page.locator('input[type=text]')).toBeFocused()
  await frames(page)
  await page.keyboard.insertText('time set night')
  await frames(page)
  await page.keyboard.press('Enter')
  await expect(page.locator('#chat-log > div')).toHaveText(['System · Set world time to 13000'])
  await page.keyboard.press('Escape')
  await screen(page, 'paused')
  await expect.poll(async () => (await savedWorld(page)).info.life.day_offset).toBeGreaterThan(0)
  expect((await savedWorld(page)).info.cheats).toBe(true)
})

test('offline achievements keep XP while muted and announce a new pickup only once', async ({ page, context }) => {
  test.setTimeout(softwareGPU ? 480000 : 180000)
  await scaleSoftwareWorld(page)
  await survivalFixture(page, info => {
    info.cheats = true
    info.explorer.pack.items.belt[0] = { id: 57, count: 1, meta: 0 }
    info.explorer.pack.items.belt[1] = null
    info.explorer.pack.items.belt[2] = null
    info.explorer.pack.items.belt[3] = { id: 264, count: 1, meta: 0 }
  })
  await context.setOffline(true)
  const lines = page.locator('#chat-log > div')
  const command = async text => {
    await page.keyboard.press('/')
    await expect(page.locator('input[type=text]')).toBeFocused()
    await frames(page)
    await page.keyboard.insertText(text)
    await frames(page)
    await page.keyboard.press('Enter')
    await frames(page)
  }
  // The diamond in the fourth slot came from the save. Only new receipts go to chat.
  await expect(lines).toHaveCount(0)
  await command('gamerule show_advancement_messages false')
  await command('advancement grant @s only netheriteHoe')
  await command('advancement revoke @s only diamonds')
  await command('gamerule show_advancement_messages true')
  const replies = [
    'System · show_advancement_messages = false',
    'System · Achievement changes · 1',
    'System · Achievement changes · 1',
    'System · show_advancement_messages = true',
  ]
  const earned = [...replies, 'System · Achievement unlocked · Owner · Recover a diamond']
  await expect(lines).toHaveText(replies)
  await page.keyboard.press('e')
  await screen(page, 'inventory')
  await expect(lines).toHaveText(replies)
  // Unpack the block. Neither the untouched diamond nor the nine new ones
  // on the cursor qualify. Only the first deposit should be announced.
  for (const [point, expected] of [
    [packMenu.belt(0), replies],
    [packMenu.at(106, 19), replies],
    [packMenu.at(162, 29), replies],
    [packMenu.belt(1), earned],
    [packMenu.belt(1), earned],
    [packMenu.belt(2), earned],
  ]) {
    await page.mouse.move(...point)
    await frames(page, 2)
    await page.mouse.click(...point)
    await frames(page, 4)
    await expect(lines).toHaveText(expected)
  }
  await page.keyboard.press('Escape')
  await screen(page, 'solo')
  await expect(lines).toHaveText(earned)
  // Pause saves locally. Keep the browser offline throughout this check.
  await page.keyboard.press('Escape')
  await screen(page, 'paused')
  await expect.poll(async () => (await savedWorld(page)).info.explorer.pack.items.belt[2]?.id).toBe(264)
  const { explorer, life } = (await savedWorld(page)).info
  expect(life.rules.show_advancement_messages).toBe(true)
  expect(explorer.pack.items.belt.slice(0, 4)).toEqual([
    null, null, { id: 264, count: 9, meta: 0 }, { id: 264, count: 1, meta: 0 },
  ])
  expect(explorer.journal.made['264']).toBe(9)
  expect(explorer.journal.earned & (1 << 17)).toBeTruthy()
  // The hoe challenge pays 100 XP. The first six levels cost 93.
  expect([explorer.gear.levels, explorer.gear.progress]).toEqual([6, 7])
})

test('offline chat recalls a line, completes commands privately and inspects the held sword', async ({ page, context }) => {
  if (!softwareGPU) test.setTimeout(180000)
  await survivalFixture(page, info => {
    info.explorer.pack.items.belt[0] = { id: 272, count: 1, meta: 0 }
  })
  await context.setOffline(true)
  const lines = page.locator('#chat-log > div')
  const open = async key => {
    await page.keyboard.press(key)
    await expect(page.locator('input[type=text]')).toBeFocused()
    await frames(page)
  }
  const enter = async () => {
    await page.keyboard.press('Enter')
    await frames(page)
  }

  await page.keyboard.down('w')
  await open('t')
  await page.keyboard.up('w')
  await page.keyboard.type('Found a cave')
  await enter()
  await expect(lines).toHaveText(['Player · <Owner> Found a cave'])
  await open('t')
  await page.keyboard.press('ArrowUp')
  await frames(page)
  await page.keyboard.press('End')
  await page.keyboard.insertText('! <b>茶</b>')
  await enter()
  await expect(lines.nth(1)).toHaveText('Player · <Owner> Found a cave! <b>茶</b>')
  await expect(lines.locator('b')).toHaveCount(0)

  await open('/')
  await page.keyboard.type('he')
  await frames(page)
  await page.keyboard.press('Tab')
  await frames(page)
  await expect(lines).toHaveCount(2)
  await enter()
  await expect(lines.nth(2)).toHaveText('System · /help  /list  /me · Try /help <command>')
  await open('/')
  await page.keyboard.insertText('time set night')
  await enter()
  await expect(lines.nth(3)).toHaveText(/Error · Cheats are disabled.*Try \/help/)
  await open('t')
  await page.keyboard.type('e123wi')
  await frames(page)
  await page.keyboard.press('Escape')
  await screen(page, 'solo')
  await expect(lines).toHaveCount(4)

  await page.keyboard.press('e')
  await screen(page, 'inventory')
  await page.mouse.move(...packMenu.belt(0))
  const sword = 'Stone Sword\n\nWhen in Main Hand:\n 5 Attack Damage\n 1.6 Attack Speed'
  await expect(page.locator('#world')).toHaveAttribute('aria-description', sword)
  await expect(page.locator('#game-activity')).toHaveText(sword)
  await page.keyboard.press('i')
  await expect(page.locator('#game-activity')).toContainText('Item ID 272')
  await page.mouse.move(...packMenu.belt(1))
  await expect(page.locator('#game-activity')).not.toContainText('Stone Sword')
  await page.keyboard.press('Escape')
  await screen(page, 'solo')
  await page.keyboard.press('Escape')
  await screen(page, 'paused')
  // Settings → Controls → Search controls. G belongs to Debug on the web.
  for (const [x, y] of [[640, 409], [640, 229], [510, 270]]) {
    await page.mouse.click(x, y)
    await frames(page, 5)
  }
  await expect(page.locator('input[type=text]')).toBeFocused()
  await page.keyboard.insertText('Open chat')
  await frames(page, 5)
  await page.mouse.click(...filteredBinding) // Current binding in the filtered row.
  await frames(page)
  await page.keyboard.press('k')
  await frames(page)
  await page.mouse.click(771, 531) // Done
  await expect.poll(() => page.evaluate(() =>
    JSON.parse(localStorage.getItem('rustcraft/preferences'))?.bindings?.chat
  )).toBe('K')
  await page.keyboard.press('Escape')
  await screen(page, 'solo')
  await open('k')
  await page.keyboard.insertText('New binding')
  await enter()
  await expect(lines.nth(4)).toHaveText('Player · <Owner> New binding')
  await saveAndLeave(page)
  await expect(lines).toHaveCount(0)
  await context.setOffline(false)
  await reopenWorld(page)
  await expect(lines).toHaveCount(0)
  await open('k')
  await page.keyboard.press('ArrowUp')
  await frames(page)
  await page.keyboard.press('Escape')
  await screen(page, 'solo')
  await page.keyboard.press('e')
  await screen(page, 'inventory')
  await page.mouse.move(...packMenu.belt(0))
  await expect(page.locator('#game-activity')).toContainText('Item ID 272')
})

test('inventory tooltips clear on blank slots and grow when a slot changes', async ({ page }) => {
  await scaleSoftwareWorld(page)
  await survivalFixture(page, info => {
    info.explorer.pack.items.belt[0] = { id: 1, count: 1, meta: 0 }
    info.explorer.pack.items.belt[2] = { id: 278, count: 1, meta: 0 }
  })
  await page.keyboard.press('e')
  await screen(page, 'inventory')
  // Measure the navy tooltip against the grey rim below the belt. Comparing PNG
  // bytes also picks up unrelated frame changes while the panel settles.
  const { default: sharp } = await import('sharp')
  const tooltip = async () => {
    const clip = { x: 398, y: packMenu.belt(0)[1] + 35, width: 112, height: 6 }
    const pixels = await sharp(await page.screenshot({ clip })).removeAlpha().raw().toBuffer()
    const covered = start => {
      let dark = 0
      for (let y = 0; y < clip.height; y++) {
        for (let x = start; x < start + 30; x++) {
          const i = 3 * (y * clip.width + x)
          if (pixels[i] < 48 && pixels[i + 2] > pixels[i] + 6) dark++
        }
      }
      return dark > 15 * clip.height
    }
    return [covered(0), covered(82)]
  }
  const checkTip = (near, far) => expect.poll(tooltip, { timeout: 15000 }).toEqual([near, far])
  await page.mouse.move(1100, 525)
  await frames(page)
  await checkTip(false, false)
  await page.screenshot({ path: test.info().outputPath('inventory.png') })
  await page.mouse.move(...packMenu.belt(0))
  await expect(page.locator('#game-activity')).toContainText('Stone', { timeout: 15000 })
  await checkTip(true, false)
  await page.screenshot({ path: test.info().outputPath('pack-stone.png') })
  await page.mouse.move(...packMenu.belt(1))
  await page.waitForTimeout(650) // Dwell past the tooltip delay on an empty slot.
  await frames(page)
  await checkTip(false, false)
  await page.mouse.move(...packMenu.belt(0))
  await frames(page)
  await page.keyboard.press('3')
  await expect(page.locator('#game-activity')).toContainText('Diamond Pickaxe', { timeout: 15000 })
  await checkTip(true, true)
  await page.mouse.down()
  await page.mouse.move(...packMenu.belt(1))
  await frames(page)
  await checkTip(false, false)
  await page.mouse.move(1100, 525)
  await page.mouse.up()
  await frames(page)
  await checkTip(false, false)
})

test('right-drag crosses slots once and crafts with the carried stack', async ({ page }) => {
  await scaleSoftwareWorld(page)
  // This covers both crafting grids, two guide visits and an IndexedDB
  // reload. Software WebGPU on Linux may take more than two minutes.
  await survivalFixture(page, info => {
    info.explorer.pack.items.belt[0] = { id: 5, count: 16, meta: 0 }
    info.player.pitch = -0.65
  })
  await page.keyboard.press('e')
  await screen(page, 'inventory')
  const click = async (x, y) => {
    await page.mouse.move(x, y)
    await frames(page, 2)
    await page.mouse.click(x, y)
    await frames(page, 4)
  }
  const spread = async ([x, y], ...rest) => {
    await page.mouse.move(x, y)
    await frames(page, 2)
    await page.mouse.down({ button: 'right' })
    // Deliver each turn separately. The five-slot row is crossed in one
    // mousemove in each direction, without an event at the middle cells.
    for (const point of rest) {
      await page.mouse.move(...point)
      await frames(page, 2)
    }
    await page.mouse.up({ button: 'right' })
    await frames(page, 4)
  }
  await click(...packMenu.belt(0))
  await spread(packMenu.at(106, 19), packMenu.at(124, 19), packMenu.at(124, 37), packMenu.at(106, 37), packMenu.at(106, 19))
  // The guide must leave the live grid and cursor alone. Typing the
  // inventory key inside a search must not dismiss the station.
  await click(...packMenu.at(114, 63)) // Recipe book
  await click(512, 163)
  await page.keyboard.type('pickaxe')
  await screen(page, 'inventory')
  await click(553, 210) // Wooden pickaxe
  await click(598, 350) // Stick
  await click(436, 110) // Back to the pickaxe
  await page.keyboard.press('Escape')
  await screen(page, 'inventory')
  await spread(packMenu.at(16, 86), packMenu.at(88, 86), packMenu.at(16, 86))
  await click(...packMenu.belt(0)) // Stow the seven remaining planks.
  await click(...packMenu.at(162, 29)) // Take the table.
  await click(...packMenu.belt(1))
  await page.keyboard.press('e')
  await screen(page, 'solo')
  await page.keyboard.press('Escape')
  await screen(page, 'paused')
  await expect.poll(async () => (await savedWorld(page)).info.explorer.pack.items.belt[1]?.id).toBe(58)
  const { items, grid, cursor } = (await savedWorld(page)).info.explorer.pack
  expect(cursor).toBeNull()
  expect(grid.slots.filter(Boolean)).toEqual([])
  expect(items.belt[0]).toEqual({ id: 5, count: 7, meta: 0 })
  expect(items.bag.filter(Boolean)).toEqual(Array(5).fill({ id: 5, count: 1, meta: 0 }))

  // Place and use the table. Only a real 3×3 grid can craft this row.
  await page.keyboard.press('Escape')
  await screen(page, 'solo')
  await page.keyboard.press('2')
  await frames(page, 5)
  for (let i = 0; i < 2; i++) {
    await page.mouse.click(640, 360, { button: 'right' })
    await frames(page, 7)
  }
  await screen(page, 'inventory')
  await click(...workMenu.belt(0))
  // Sweep the centered 3×3 crafting grid and take the output past the arrow.
  await spread(workMenu.at(38, 9), workMenu.at(74, 9), workMenu.at(38, 9))
  await click(...workMenu.recipes) // Check the guide with a partially filled table.
  await page.keyboard.press('Escape')
  await screen(page, 'inventory')
  await click(...workMenu.belt(0))
  await click(...workMenu.at(132, 27))
  await click(...workMenu.belt(1))
  await page.keyboard.press('e')
  await screen(page, 'solo')
  await page.keyboard.press('Escape')
  await screen(page, 'paused')
  await expect.poll(async () => (await savedWorld(page)).info.explorer.pack.items.belt[1])
    .toEqual({ id: 138, meta: 0, count: 6 }) // Three oak planks make six oak slabs.
  const after = (await savedWorld(page)).info.explorer.pack
  expect(after.cursor).toBeNull()
  expect(after.grid.slots.filter(Boolean)).toEqual([])
  expect(after.items.belt[0]).toEqual({ id: 5, count: 4, meta: 0 })
  expect(after.items.bag).toEqual(items.bag)
})

test('Creative can look and mine when pointer lock is unavailable', async ({ page }) => {
  await page.addInitScript(() => Object.defineProperty(Element.prototype, 'requestPointerLock', { value: undefined }))
  await page.goto('/play/')
  await screen(page, 'title')
  await page.mouse.click(640, 306)
  await screen(page, 'new')
  await page.mouse.click(544, 404)
  await frames(page)
  await page.mouse.click(568, 346)
  await page.keyboard.type('64')
  await frames(page)
  await page.mouse.click(750, 512)
  await screen(page, 'solo')
  await expect(page.locator('#capture')).toContainText('arrow keys')
  const initial = await savedWorld(page)
  expect(initial.info.explorer.mode).toBe('Creative')
  await page.mouse.move(640, 48)
  await page.keyboard.down('Alt')
  await page.mouse.move(640, 680, { steps: 4 })
  await page.keyboard.up('Alt')
  await frames(page)
  await page.mouse.down()
  await frames(page, 5)
  await page.mouse.up()
  await frames(page)
  await page.keyboard.press('Escape')
  await screen(page, 'paused')
  // Verify the in-game copy action without changing the user's clipboard.
  await page.evaluate(() => {
    navigator.clipboard.writeText = async text => { window.copiedSeed = text }
  })
  await page.mouse.click(600, 295)
  await expect.poll(() => page.evaluate(() => window.copiedSeed)).toBe('64')
  await page.mouse.click(640, 450)
  await screen(page, 'title')
  const saved = await savedWorld(page)
  expect(saved.info.player.pitch).toBeLessThan(initial.info.player.pitch - 0.5)
  expect(saved.terrain.length).toBeGreaterThan(initial.terrain.length)
})

test('Creative spreads one carried item across the belt and cancels an outside release', async ({ page }) => {
  // Each of the six sweeps needs real draws between pointer events.
  if (softwareGPU) test.setTimeout(480000)
  await page.goto('/play/')
  await screen(page, 'title')
  await page.mouse.click(640, 306)
  await screen(page, 'new')
  await page.mouse.click(544, 404)
  await frames(page)
  await page.mouse.click(750, 512)
  await screen(page, 'solo')
  await page.keyboard.press('e')
  await screen(page, 'inventory')

  const drag = async (button, start, ...slots) => {
    const move = async index => {
      await page.mouse.move(416 + 56 * index, 686)
      await frames(page)
    }
    await move(start)
    await page.mouse.down({ button })
    await frames(page)
    for (const index of slots) await move(index)
    await page.mouse.up({ button })
    await frames(page)
  }
  // Protect a different item while dragging through its slot.
  await page.mouse.move(433, 209)
  await frames(page)
  await page.keyboard.press('5')
  await frames(page)
  await page.mouse.click(483, 209) // Pick one Stone.
  await frames(page)
  await drag('right', 0, 2, 0)
  await drag('left', 3, 5, 3)
  await drag('middle', 6, 8, 6)
  // Revisit the first cells, crossing incompatible and full stacks.
  await drag('right', 0, 8, 0)
  await page.keyboard.down('Shift')
  await drag('right', 0, 3)
  await page.keyboard.up('Shift')
  await drag('left', 0, 3, 10) // Releasing outside cancels the sweep.
  await page.mouse.click(483, 209, { button: 'right' }) // Return the same Stone.
  await frames(page)
  await page.keyboard.press('e')
  await screen(page, 'solo')
  await saveAndLeave(page)
  const { items, cursor } = (await savedWorld(page)).info.explorer.pack
  expect(cursor).toBeNull()
  expect(items.bag.filter(Boolean)).toEqual([])
  expect(items.belt.map(stack => stack && [stack.id, stack.count])).toEqual([
    [1, 2], [1, 2], [1, 2], [1, 2], [4, 64], [1, 2], [1, 64], [1, 64], [1, 64],
  ])
})

test('Creative drag, number keys and Shift-click assign distinct stacks before closing', async ({ page }) => {
  await page.goto('/play/')
  await screen(page, 'title')
  await page.mouse.click(640, 306)
  await screen(page, 'new')
  await page.mouse.click(544, 404)
  await frames(page)
  await page.mouse.click(750, 512)
  await screen(page, 'solo')
  await page.keyboard.press('e')
  await screen(page, 'inventory')

  // Drag cobblestone from the catalog into the third hotbar slot.
  await page.mouse.move(433, 209)
  await frames(page)
  await page.mouse.down()
  await page.mouse.move(435, 230, { steps: 3 })
  await frames(page)
  await page.mouse.move(528, 686, { steps: 8 })
  await frames(page)
  await page.mouse.up()
  // Assign diamond ore to slot 7, then select an empty slot and Shift-click
  // stone. Immediately close to exercise the inventory command queue.
  await page.mouse.move(533, 209)
  await frames(page)
  const oreSlot = () => page.screenshot({ clip: { x: 736, y: 670, width: 32, height: 32 } })
  const empty = await oreSlot()
  await page.keyboard.press('7')
  // Wait for the stack inside the slot, excluding the selection border.
  // A belt change during the next press cancels that gesture.
  await expect.poll(async () => (await oreSlot()).equals(empty), { timeout: 30000 }).toBe(false)
  await page.mouse.move(864, 686)
  await frames(page)
  await page.mouse.click(864, 686)
  await frames(page)
  await page.mouse.move(483, 209)
  await frames(page)
  await page.keyboard.down('Shift')
  await page.mouse.click(483, 209)
  await page.keyboard.up('Shift')
  await page.keyboard.press('e')
  await screen(page, 'solo')
  await page.keyboard.press('Escape')
  await screen(page, 'paused')
  await page.mouse.click(640, 450)
  await screen(page, 'title')
  const { info } = await savedWorld(page)
  expect(info.player.slot).toBe(8)
  expect(info.explorer.pack.cursor).toBeNull()
  expect(info.explorer.pack.items.belt.map(stack => stack && [stack.id, stack.count])).toEqual([
    null, null, [4, 64], null, null, null, [56, 64], null, [1, 64],
  ])
})

test('Creative categories reset an empty search and keep the selected palette IDs after scrolling', async ({ page }) => {
  await page.goto('/play/')
  await screen(page, 'title')
  await page.mouse.click(640, 306)
  await screen(page, 'new')
  await page.mouse.click(544, 404)
  await frames(page)
  await page.mouse.click(750, 512)
  await screen(page, 'solo')
  await page.keyboard.press('e')
  await screen(page, 'inventory')
  await page.mouse.move(433, 219)
  await page.mouse.wheel(0, 840)
  await frames(page, 10)
  await page.mouse.click(565, 175)
  await page.keyboard.type('nothinghere')
  await frames(page)
  // Switch to Food, then back to All. Both must start at their first row.
  for (const [x, key] of [[743, '5'], [433, '8']]) {
    await page.mouse.click(x, 135)
    await frames(page)
    await page.mouse.move(433, 219)
    await frames(page)
    await page.keyboard.press(key)
    await frames(page)
  }
  await page.keyboard.press('e')
  await screen(page, 'solo')
  await saveAndLeave(page)
  const { info } = await savedWorld(page)
  const { belt } = info.explorer.pack.items
  expect(belt[4]).toMatchObject({ id: 260, count: 64 })
  expect(belt[7]).toMatchObject({ id: 4, count: 64 })
  expect(info.explorer.pack.cursor).toBeNull()
})

test('a spyglass zooms only while held and lowers on a hotbar switch', async ({ page }) => {
  await page.addInitScript(() => Object.defineProperty(Element.prototype, 'requestPointerLock', { value: undefined }))
  await page.goto('/play/')
  await screen(page, 'title')
  await page.mouse.click(640, 306)
  await screen(page, 'new')
  await page.mouse.click(544, 404)
  await frames(page)
  await page.mouse.click(568, 346)
  await page.keyboard.type('64')
  await frames(page)
  await page.mouse.click(750, 512)
  await screen(page, 'solo')
  await page.keyboard.press('e')
  await screen(page, 'inventory')
  await page.mouse.click(565, 175)
  await page.keyboard.type('spyglass')
  await frames(page)
  await page.mouse.click(433, 219)
  await frames(page)
  await page.mouse.click(416, 686)
  await frames(page)
  await page.keyboard.press('Escape')
  await screen(page, 'solo')
  await page.keyboard.press('1')
  await page.mouse.move(640, 360)
  await frames(page)

  // Both sides should be covered by the eyepiece, with terrain visible
  // through the lens. Sample above the horizon and clear of HUD labels.
  const { default: sharp } = await import('sharp')
  async function edges() {
    const frame = await page.screenshot()
    return Promise.all([100, 1040].map(async left => {
      const sample = await sharp(frame).extract({ left, top: 166, width: 140, height: 80 })
        .removeAlpha().greyscale().raw().toBuffer()
      return sample.reduce((a, b) => a + b, 0) / sample.length
    }))
  }
  const bright = await edges()
  expect(Math.min(...bright)).toBeGreaterThan(30)
  for (const cancel of ['release', 'switch']) {
    await page.mouse.down({ button: 'right' })
    await frames(page, 6)
    expect(Math.max(...await edges())).toBeLessThan(25)
    await expectRenderedWorld(page, { x: 480, y: 240, width: 320, height: 240 })
    if (cancel === 'switch') await page.keyboard.press('2')
    else await page.mouse.up({ button: 'right' })
    await frames(page, 6)
    expect(Math.min(...await edges())).toBeGreaterThan(30)
    if (cancel === 'switch') await page.mouse.up({ button: 'right' })
  }
  await saveAndLeave(page)
  const { info } = await savedWorld(page)
  expect(info.explorer.pack.items.belt[0]).toMatchObject({ id: 840, count: 1 })
  expect(info.player.slot).toBe(1)
})

test('Creative can use Flint and Steel on TNT and resume a single countdown', async ({ page }) => {
  await page.addInitScript(() => Object.defineProperty(Element.prototype, 'requestPointerLock', { value: undefined }))
  await page.goto('/play/')
  await screen(page, 'title')
  await page.mouse.click(640, 306)
  await screen(page, 'new')
  await page.mouse.click(544, 404)
  await frames(page)
  await page.mouse.click(568, 346)
  await page.keyboard.type('64')
  await frames(page)
  await page.mouse.click(750, 512)
  await screen(page, 'solo')
  const initial = await savedWorld(page)
  expect(initial.info.player.pitch).toBe(0)
  await page.keyboard.press('e')
  await screen(page, 'inventory')
  for (const [id, x] of [['46', 416], ['259', 472]]) {
    await page.mouse.click(564, 166)
    await page.keyboard.press('Control+a')
    await page.keyboard.type(id)
    await frames(page)
    await page.mouse.click(433, 209)
    await frames(page)
    await page.mouse.click(x, 686)
    await frames(page)
  }
  await page.keyboard.press('Escape')
  await screen(page, 'solo')
  await page.mouse.move(640, 48)
  await page.keyboard.down('Alt')
  await page.mouse.move(640, 455, { steps: 4 })
  await page.keyboard.up('Alt')
  for (const key of ['1', '2']) {
    await page.keyboard.press(key)
    await frames(page, 5)
    await page.mouse.click(640, 360, { button: 'right' })
    await frames(page, 7)
  }
  const save = async () => {
    await page.keyboard.press('Escape')
    await screen(page, 'paused')
    await page.mouse.click(640, 450)
    await screen(page, 'title')
    return savedWorld(page)
  }
  const primed = await save()
  expect(primed.info.explorer.pack.items.belt.slice(0, 2).map(s => s?.id)).toEqual([46, 259])
  const pending = Object.entries(primed.info.life.machines.fuses)
  expect(pending).toHaveLength(1)
  expect(pending[0][1]).toHaveLength(1)
  const due = Number(pending[0][0])
  expect(due - primed.info.life.time).toBeGreaterThan(0)
  expect(due - primed.info.life.time).toBeLessThanOrEqual(80)
  await page.mouse.click(640, 356)
  await screen(page, 'load')
  await page.mouse.click(...savedWorldRow)
  await screen(page, 'solo')
  // The game limits catch-up after a slow frame. Allow at least 80 frames
  // as well as four seconds of simulation on fast displays.
  await Promise.all([frames(page, 85), page.waitForTimeout(4300)])
  await expectRenderedWorld(page)
  const finished = await save()
  expect(finished.info.life.time).toBeGreaterThanOrEqual(due)
  expect(finished.info.life.machines.fuses).toEqual({})
  expect(finished.terrain).not.toBe(primed.terrain)
})

// A sparse browser gamepad list with the standard Xbox button ordering.
// Wait for engine polls so even a slow software GPU sees each edge.
async function virtualGamepad(page, overlay = 'Auto') {
  if (!softwareGPU) test.setTimeout(240000)
  await page.addInitScript(overlay => {
    // Keep the full-resolution UI while limiting software WebGPU load.
    localStorage.setItem('rustcraft/preferences', JSON.stringify({ world_resolution: 50, controller: { overlay } }))
    window.pad = {
      connected: true, mapping: 'standard', index: 1, axes: [0, 0, 0, 0],
      buttons: Array.from({ length: 16 }, () => ({ pressed: false, value: 0 })),
    }
    Object.defineProperty(navigator, 'getGamepads', { value() {
      if (window.remaining > 0 && --window.remaining === 0) window.sampled()
      return [null, window.pad.connected ? window.pad : null]
    } })
  }, overlay)
  async function update(changes, count = 2) {
    await page.evaluate(({ changes, count }) => {
      const { buttons = [], ...rest } = changes
      Object.assign(window.pad, rest)
      window.pad.buttons.forEach((b, i) => { b.pressed = buttons.includes(i) })
      window.remaining = count
      return new Promise(resolve => { window.sampled = resolve })
    }, { changes, count })
  }
  const press = async button => {
    await update({ buttons: [button] }, 1)
    await update({}, 2)
  }
  return { update, press }
}

test('gamepad changes and saves look speed using menu focus and tabs', async ({ page }) => {
  const { press, update } = await virtualGamepad(page)
  await page.goto('/play/')
  await screen(page, 'title')
  await press(0)
  await update({}, 5)
  for (let i = 0; i < 4; i++) await press(13)
  await press(14) // Settings is left of Website.
  await press(0)
  await update({}, 5)
  for (let i = 0; i < 3; i++) await press(5) // Display → Audio → Controls → Pad.
  await press(13)
  await press(15)
  await press(1)
  const prefs = await page.evaluate(() => JSON.parse(localStorage.getItem('rustcraft/preferences')))
  expect(prefs.controller.sensitivity).toBeGreaterThan(1)
  expect(prefs.bindings).toMatchObject({
    perspective: 'V', debug: 'G', hud: 'H', screenshot: 'P', fullscreen: 'M',
    chat: 'T', advanced: 'I',
    sprint: 'R', sneak: 'Left Shift', quick_move: 'Left Shift', use: 'Right-click',
  })
})

test('gamepad opens chat, cancels, completes and sends without pausing', async ({ page }) => {
  const { press, update } = await virtualGamepad(page)
  await survivalFixture(page, () => {})
  const editor = page.locator('input[type=text]')
  const log = page.locator('#chat-log > div')
  await update({}, 5)
  await press(15) // D-pad right.
  await expect(editor).toBeFocused()
  await page.keyboard.insertText('discard')
  await frames(page)
  await press(1) // B.
  await screen(page, 'solo')
  await expect(editor).not.toBeFocused()
  await expect(log).toHaveCount(0)
  await press(15)
  await expect(editor).toBeFocused()
  await page.keyboard.insertText('/he')
  await frames(page)
  await press(2) // X.
  await expect(log).toHaveCount(0)
  await press(0) // A.
  await expect(log).toHaveText(['System · /help  /list  /me · Try /help <command>'])
  await screen(page, 'solo')
})

test('gamepad recovers from keyboard dismissal and RT cannot also click the canvas', async ({ page }) => {
  const { press, update } = await virtualGamepad(page)
  await survivalFixture(page, () => {})
  const editor = page.locator('input[type=text]')
  const canvas = page.locator('#world')
  await update({}, 5)
  await press(15)
  await expect(editor).toBeFocused()
  await page.keyboard.insertText('unsent')
  await update({}, 3)
  await expect(editor).toBeFocused()
  await editor.evaluate(input => input.blur())
  await update({}, 4)
  await expect(canvas).toBeFocused()
  await expect(page.locator('#chat-log > div')).toHaveCount(0)
  await screen(page, 'solo')

  // The pointer press can beat the next gamepad sample. Release RT before
  // the compatibility click and make sure the entire sequence stays owned.
  await canvas.evaluate(el => {
    window.clicks = []
    for (const type of ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click']) {
      el.addEventListener(type, () => window.clicks.push(type), true)
    }
    window.pad.buttons[7].pressed = true
    el.dispatchEvent(new PointerEvent('pointerdown', { pointerType: 'mouse', bubbles: true, button: 0 }))
    el.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, button: 0 }))
  })
  await update({ buttons: [7] }, 5)
  await expect(page.locator('#capture')).toBeHidden()
  await update({})
  await canvas.evaluate(el => {
    el.dispatchEvent(new PointerEvent('pointerup', { pointerType: 'mouse', bubbles: true, button: 0 }))
    for (const type of ['mouseup', 'click']) el.dispatchEvent(new MouseEvent(type, { bubbles: true }))
  })
  expect(await page.evaluate(() => window.clicks)).toEqual([])
  await press(3)
  await screen(page, 'inventory')
  await canvas.click()
  expect(await page.evaluate(() => window.clicks)).toContain('click')
})

test('gamepad navigates title, creates a world and saves without pointer lock', async ({ page }) => {
  const { press, update } = await virtualGamepad(page)
  await page.goto('/play/')
  await screen(page, 'title')
  await press(0) // Activate controller focus.
  await update({}, 5)
  await press(0)
  await screen(page, 'new')
  await update({}, 5)
  await press(0) // Submit the default name.
  await screen(page, 'solo')
  await expect(page.locator('#capture')).toBeHidden()
  const start = (await savedWorld(page)).info.player
  await press(5) // RB advances one slot.
  await update({ axes: [0, -0.8, 0.65, 0] }, 6)
  await update({ axes: [0, 0, 0, 0] })
  await press(3)
  await screen(page, 'inventory')
  await press(1)
  await screen(page, 'solo')
  await press(9)
  await screen(page, 'paused')
  await update({}, 5)
  // Copy seed → Resume → Achievements → Settings → Save and return.
  for (let i = 0; i < 4; i++) await press(13)
  await press(0)
  await screen(page, 'title')
  const saved = (await savedWorld(page)).info.player
  expect(saved.slot).toBe(1)
  expect(saved.yaw).not.toBe(start.yaw)
})

// Reduce only the 3D pass on software renderers. The UI still draws at
// native density, including the 2× canvas used for touch hit testing.
async function scaleSoftwareWorld(page) {
  if (softwareGPU) {
    await page.addInitScript(() => {
      const key = 'rustcraft/preferences'
      if (!localStorage.getItem(key)) localStorage.setItem(key, JSON.stringify({ world_resolution: 50 }))
    })
  }
}

test.describe('touch controls', () => {
  test.beforeEach(async ({ page }) => scaleSoftwareWorld(page))
  test.use({ hasTouch: true, isMobile: true, deviceScaleFactor: 2 })

  test('touch audio waits for a tap and reuses the same output for play', async ({ page }) => {
    await observeAudio(page)
    await page.setViewportSize({ width: 390, height: 700 })
    await page.goto('/play/')
    await screen(page, 'title')
    const states = () => page.evaluate(() => window.outputs.map(o => o.state))
    expect(await states()).toEqual([])
    await page.touchscreen.tap(194, 277)
    await screen(page, 'new')
    await expect.poll(states).toEqual(['running'])
    await page.touchscreen.tap(275, 503)
    await screen(page, 'solo')
    expect(await states()).toEqual(['running'])
  })

  test('gamepad ignores drift and returns touch on wake or disconnect', async ({ page }) => {
    const { press, update } = await virtualGamepad(page)
    await page.setViewportSize({ width: 390, height: 700 })
    await page.goto('/play/')
    await screen(page, 'title')
    await page.touchscreen.tap(194, 277)
    await screen(page, 'new')
    await page.touchscreen.tap(275, 503)
    await screen(page, 'solo')
    const overlay = page.locator('#touch')
    const axes = [0, 0, 0, 0]
    await update({ axes: [0.08, 0.08, 0, -0.05] })
    await expect(overlay).toBeVisible()
    const pause = await page.getByRole('button', { name: 'Pause' }).boundingBox()
    await update({ axes: [0, -0.8, 0, 0] })
    await expect(overlay).toBeHidden()
    await expect(page.locator('#capture')).toBeHidden()
    await page.touchscreen.tap(pause.x + pause.width / 2, pause.y + pause.height / 2)
    await update({}, 4) // Still holding the stick.
    await expect(overlay).toBeVisible()
    await screen(page, 'solo')
    await update({ axes })
    await update({ buttons: [6] })
    await expect(overlay).toBeHidden()
    await update({ connected: false })
    await expect(overlay).toBeVisible()
    await update({ connected: true, buttons: [6] })
    await expect(overlay).toBeVisible()
    await update({})
    await press(2) // Crafting guide inside the pack.
    await screen(page, 'inventory')
    await press(1)
    await screen(page, 'inventory')
    await press(1)
    await screen(page, 'solo')
    await expect(overlay).toBeHidden()
    await update({ connected: false })
    await expect(overlay).toBeVisible()
    await expect(page.locator('#capture')).toBeHidden()
    await page.getByRole('button', { name: 'Pause' }).tap()
    await screen(page, 'paused')
  })

  for (const overlay of ['Always', 'Never']) {
    test('gamepad touch preference ' + overlay + ' keeps a phone playable', async ({ page }) => {
      const { update } = await virtualGamepad(page, overlay)
      await page.setViewportSize({ width: 390, height: 700 })
      await page.goto('/play/')
      await screen(page, 'title')
      await page.touchscreen.tap(194, 277)
      await screen(page, 'new')
      await page.touchscreen.tap(275, 503)
      await screen(page, 'solo')
      const touch = page.locator('#touch')
      await update({ buttons: [5] })
      if (overlay === 'Always') await expect(touch).toBeVisible()
      else await expect(touch).toBeHidden()
      // A nonstandard device cannot take over the phone.
      await update({ mapping: '' })
      await expect(touch).toBeVisible()
      await update({ connected: false })
      await expect(touch).toBeVisible()
      await page.getByRole('button', { name: 'Pause' }).tap()
      await screen(page, 'paused')
    })
  }

  async function controlPaint(page) {
    await page.addInitScript(() => {
      const next = window.requestAnimationFrame.bind(window)
      window.requestAnimationFrame = fn => next(function paint(t) {
        if (window.pausePaint) next(paint)
        else fn(t)
      })
    })
  }

  test('a click-only Use wakes a touch player without repeating a finger tap', async ({ page }) => {
    await survivalFixture(page, info => {
      info.life.day_offset = 15500
      info.life.rules.spawn_monsters = false
      info.explorer.pack.items.belt[0] = { id: 355, count: 1, meta: 0 }
      info.player.pitch = -0.78
    })
    const canvas = page.locator('#world')
    const use = page.locator('#touch [data-action=use]')
    const resting = 'Resting · Tap Use to wake'
    await page.setViewportSize({ width: 844, height: 390 })
    await frames(page)
    await page.touchscreen.tap(422, 195)
    await expect(use).toBeVisible()
    await use.tap()
    await frames(page, 5)
    await expect(canvas).not.toHaveAttribute('data-resting', '')
    await use.tap()
    await expect(canvas).toHaveAttribute('aria-description', resting)
    const announcements = page.locator('#game-activity[aria-live=polite][aria-atomic=true]')
    await expect(announcements).toHaveText(resting)
    // Some browsers send a compatibility click after a real tap. It must
    // neither wake the player nor use the bed again after the actual wake.
    const followup = () => use.evaluate(button => {
      button.dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 1 }))
      button.dispatchEvent(new PointerEvent('click', { bubbles: true, pointerType: 'touch' }))
    })
    await followup()
    await frames(page, 5)
    await expect(canvas).toHaveAttribute('aria-description', resting)
    await use.evaluate(button => button.click())
    await frames(page, 6)
    await expect(canvas).not.toHaveAttribute('data-resting', '', { timeout: 1800 })
    await expect(announcements).not.toHaveText(resting)
    await followup()
    await frames(page, 6)
    await expect(canvas).not.toHaveAttribute('data-resting', '')
    // A second ordinary touch cycle still responds once in each direction.
    await use.tap()
    await expect(announcements).toHaveText(resting)
    await use.tap()
    await expect(canvas).not.toHaveAttribute('aria-description', resting, { timeout: 1800 })
  })

  test('a cancelled touch keeps the meal and a held Use feeds a hungry player', async ({ page, context }) => {
    await survivalFixture(page, info => {
      info.explorer.pack.items.belt[0] = { id: 366, count: 1, meta: 0 }
      info.explorer.vitals.food = 0
      info.explorer.vitals.saturation = 0
      info.player.pitch = 0.6
    })
    // Switching to a real finger in a running mouse session also exercises
    // the handoff from the desktop controls to the mobile toolbar.
    const desktop = page.viewportSize()
    await page.setViewportSize({ width: 844, height: 390 })
    await frames(page)
    await page.touchscreen.tap(422, 195)
    const canvas = page.locator('#world')
    const use = page.locator('#touch [data-action=use]')
    await expect(use).toBeVisible()
    const box = await use.boundingBox()
    const session = await context.newCDPSession(page)
    const touch = type => session.send('Input.dispatchTouchEvent', {
      type, touchPoints: type === 'touchStart' ? [{ x: box.x + box.width / 2, y: box.y + box.height / 2 }] : [],
    })
    await touch('touchStart')
    await expect(canvas).toHaveAttribute('aria-description', 'Eating')
    await touch('touchCancel')
    // An OS cancellation clears the action. Only a deliberate short tap
    // asks the player to hold the button longer.
    await expect(canvas).not.toHaveAttribute('aria-description')
    await touch('touchStart')
    await expect(canvas).toHaveAttribute('aria-description', 'Eating')
    // Solo play advances by at most 100 ms per rendered frame. The full
    // hold needs at least 16 more paints even on a slow software adapter.
    await expect(canvas).toHaveAttribute('aria-description', 'Meal finished', { timeout: 45000 })
    await touch('touchEnd')
    await page.locator('#touch [data-action=pause]').tap()
    await screen(page, 'paused')
    await page.setViewportSize(desktop)
    await frames(page)
    await page.touchscreen.tap(640, 450)
    await screen(page, 'title')
    const { info } = await savedWorld(page)
    expect(info.explorer.vitals.food).toBe(6)
    expect(info.explorer.pack.items.belt[0]).toBeNull()
    expect(info.explorer.journal.used['366']).toBe(1)
  })

  test('Eat bypasses a dispenser in reach while Use loads it', async ({ page, context }) => {
    // A slow display can deliver a cancellation and a second deliberate
    // press before the game draws another frame.
    await controlPaint(page)
    await survivalFixture(page, info => {
      const belt = info.explorer.pack.items.belt
      belt[0] = { id: 23, count: 1, meta: 0 }
      belt[1] = { id: 366, count: 1, meta: 0 }
      belt[2] = { id: 1, count: 1, meta: 0 }
      belt[3] = { id: 373, count: 1, meta: 0 }
      info.explorer.vitals.food = 0
      info.explorer.vitals.saturation = 0
      info.player.pitch = -0.78
    })
    const desktop = page.viewportSize()
    await page.setViewportSize({ width: 844, height: 390 })
    await frames(page)
    await page.touchscreen.tap(422, 195)
    const world = page.locator('#world')
    const use = page.locator('#touch [data-action=use]')
    const meal = page.locator('#touch [data-action=consume]')
    const select = async slot => {
      await page.getByRole('button', { name: 'Hotbar slot ' + slot }).tap()
      await frames(page)
    }
    await expect(use).toBeVisible()
    await expect(meal).toBeHidden()
    await use.tap()
    await frames(page, 5)
    await select(4)
    await expect(meal).toBeVisible()
    await expect(meal).toHaveText('Drink')
    // An OS resize resets gestures. The action must still be hittable.
    for (const [width, height] of [[320, 568], [810, 304], [844, 390]]) {
      await page.setViewportSize({ width, height })
      await frames(page)
      const accessible = await meal.evaluate(button => {
        const { x, y, width, height } = button.getBoundingClientRect()
        return width >= 44 && height >= 44 &&
          document.elementFromPoint(x + width / 2, y + height / 2) === button
      })
      expect(accessible).toBe(true)
    }
    // On phones with a cutout the canvas can cross both compact layout
    // thresholds while the viewport stays the same. Leave the timer row
    // at y=49 clear and keep Drink inside the playable area.
    await page.setViewportSize({ width: 375, height: 336 })
    await page.evaluate(() => {
      const style = document.body.style
      style.setProperty('--left', '25px')
      style.setProperty('--right', '30px')
      style.setProperty('--top', '8px')
      style.setProperty('--bottom', '12px')
    })
    await frames(page)
    const safe = await world.boundingBox()
    const tools = await page.locator('#tools').boundingBox()
    const drink = await meal.boundingBox()
    expect([safe.width, safe.height]).toEqual([320, 316])
    expect(tools.x).toBeGreaterThanOrEqual(safe.x)
    expect(tools.x + tools.width).toBeLessThan(drink.x)
    expect(drink.x + drink.width).toBeLessThanOrEqual(safe.x + safe.width)
    for (const button of [tools, drink]) {
      expect(button.y).toBeGreaterThanOrEqual(safe.y)
      expect(button.height).toBeGreaterThanOrEqual(44)
      expect(button.y + button.height).toBeLessThan(safe.y + 49)
    }
    await page.evaluate(() => {
      for (const edge of ['--left', '--right', '--top', '--bottom']) document.body.style.removeProperty(edge)
    })
    await frames(page)
    const normal = await meal.boundingBox()
    expect(normal.y).toBeGreaterThan(49)
    await page.setViewportSize({ width: 844, height: 390 })
    await frames(page)
    await select(2)
    await expect(meal).toHaveText('Eat')
    await meal.tap()
    await expect(world).toHaveAttribute('aria-description', 'Hold to finish')
    await select(3)
    await expect(meal).toBeHidden()
    await expect(world).not.toHaveAttribute('aria-description')
    await select(2)
    const box = await meal.boundingBox()
    const session = await context.newCDPSession(page)
    const touch = type => session.send('Input.dispatchTouchEvent', {
      type, touchPoints: type === 'touchStart' ? [{ x: box.x + box.width / 2, y: box.y + box.height / 2 }] : [],
    })
    await touch('touchStart')
    await expect(world).toHaveAttribute('aria-description', 'Eating')
    await touch('touchCancel')
    await expect(world).not.toHaveAttribute('aria-description')
    await touch('touchStart')
    await expect(world).toHaveAttribute('aria-description', 'Eating')
    await page.evaluate(() => { window.pausePaint = true })
    try {
      await touch('touchCancel')
      await touch('touchStart')
    } finally {
      await page.evaluate(() => { window.pausePaint = false })
    }
    await frames(page, 6)
    await expect(world).toHaveAttribute('aria-description', 'Eating')
    await page.screenshot({ path: test.info().outputPath('touch-eating.png') })
    await expect(world).toHaveAttribute('aria-description', 'Meal finished', { timeout: 45000 })
    await touch('touchEnd')
    await expect(meal).toBeHidden()
    // Deposit stone from the same position to verify the crosshair.
    await select(3)
    await use.tap()
    await frames(page, 5)
    await page.locator('#touch [data-action=pause]').tap()
    await screen(page, 'paused')
    await page.setViewportSize(desktop)
    await frames(page)
    await page.touchscreen.tap(640, 450)
    await screen(page, 'title')
    const { info } = await savedWorld(page)
    expect(info.explorer.vitals.food).toBe(6)
    expect(info.explorer.pack.items.belt.slice(0, 3)).toEqual([null, null, null])
    expect(info.explorer.journal.used['366']).toBe(1)
    expect(info.life.machines.nodes.filter(([, n]) => n.id === 23).map(([, n]) => n.magazine))
      .toEqual([[[1, 0, 1]]])
  })

  test('a tap on Use followed by a direct hold before the next paint preserves both gestures', async ({ page, context }) => {
    await controlPaint(page)
    await survivalFixture(page, info => {
      info.explorer.pack.items.belt[0] = { id: 23, count: 1, meta: 0 }
      info.explorer.pack.items.belt[1] = { id: 366, count: 2, meta: 0 }
      info.explorer.vitals.food = 15
      info.explorer.vitals.saturation = 0
      info.player.pitch = -0.78
    })
    const desktop = page.viewportSize()
    await page.setViewportSize({ width: 844, height: 390 })
    await frames(page)
    await page.touchscreen.tap(422, 195)
    const use = page.locator('#touch [data-action=use]')
    await use.tap()
    await frames(page, 5)
    await page.getByRole('button', { name: 'Hotbar slot 2' }).tap()
    const eat = page.locator('#touch [data-action=consume]')
    await expect(eat).toBeVisible()
    await expect(eat).toHaveText('Eat')
    const session = await context.newCDPSession(page)
    const touch = box => session.send('Input.dispatchTouchEvent', {
      type: box ? 'touchStart' : 'touchEnd',
      touchPoints: box ? [{ x: box.x + box.width / 2, y: box.y + box.height / 2 }] : [],
    })
    const useBox = await use.boundingBox()
    const eatBox = await eat.boundingBox()
    await page.evaluate(() => { window.pausePaint = true })
    try {
      await touch(useBox)
      await touch()
      await touch(eatBox)
    } finally {
      await page.evaluate(() => { window.pausePaint = false })
    }
    await expect(page.locator('#world')).toHaveAttribute('aria-description', 'Meal finished', { timeout: 45000 })
    await touch()
    await page.locator('#touch [data-action=pause]').tap()
    await screen(page, 'paused')
    await page.setViewportSize(desktop)
    await frames(page)
    await page.touchscreen.tap(640, 450)
    await screen(page, 'title')
    const { info } = await savedWorld(page)
    expect(info.explorer.vitals.food).toBe(20)
    expect(info.explorer.pack.items.belt[1]).toBeNull()
    expect(info.explorer.journal.used['366']).toBe(1)
    expect(info.life.machines.nodes.filter(([, n]) => n.id === 23).map(([, n]) => n.magazine))
      .toEqual([[[366, 0, 1]]])
  })

  for (const sneakFirst of [false, true]) {
    const title = sneakFirst
      ? 'touching Sneak before Use eats the carrot instead of composting it'
      : 'touching Use before Sneak composts the carrot instead of eating it'
    test(title, async ({ page, context }) => {
      await controlPaint(page)
      await survivalFixture(page, info => {
        info.explorer.pack.items.belt[0] = { id: 4289, count: 1, meta: 0 }
        info.explorer.pack.items.belt[1] = { id: 585, count: 1, meta: 0 }
        info.explorer.vitals.food = 15
        info.explorer.vitals.saturation = 0
        info.player.pitch = -0.78
      })
      const desktop = page.viewportSize()
      await page.setViewportSize({ width: 844, height: 390 })
      await frames(page)
      await page.touchscreen.tap(422, 195)
      const use = page.locator('#touch [data-action=use]')
      await use.tap()
      await frames(page, 5)
      await page.getByRole('button', { name: 'Hotbar slot 2' }).tap()
      const meal = page.locator('#touch [data-action=consume]')
      await expect(meal).toBeVisible()
      await expect(meal).toHaveText('Eat')
      const session = await context.newCDPSession(page)
      const point = ({ x, y, width, height }, id) => ({ x: x + width / 2, y: y + height / 2, id })
      const contacts = [
        point(await use.boundingBox(), 1),
        point(await page.locator('#touch [data-action=sneak]').boundingBox(), 2),
      ]
      if (sneakFirst) contacts.reverse()
      await page.evaluate(() => { window.pausePaint = true })
      try {
        for (const count of [1, 2]) {
          await session.send('Input.dispatchTouchEvent', {
            type: 'touchStart', touchPoints: contacts.slice(0, count),
          })
        }
      } finally {
        await page.evaluate(() => { window.pausePaint = false })
      }
      await frames(page, 6)
      await expect(meal).toBeHidden({ timeout: 45000 })
      await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
      await page.locator('#touch [data-action=pause]').tap()
      await screen(page, 'paused')
      await page.setViewportSize(desktop)
      await frames(page)
      await page.touchscreen.tap(640, 450)
      await screen(page, 'title')
      const { info } = await savedWorld(page)
      expect(info.explorer.vitals.food).toBe(sneakFirst ? 18 : 15)
      expect(info.life.compost_roll).toBe(sneakFirst ? 0 : 1)
      expect(info.explorer.pack.items.belt.slice(0, 2)).toEqual([null, null])
      expect(info.explorer.journal.used['585']).toBe(1)
    })
  }

  test('a phone can build and mine, then move, look and jump together without mouse capture', async ({ page, context }) => {
    const errors = []
    page.on('pageerror', error => errors.push(error.message))
    await page.setViewportSize({ width: 844, height: 390 })
    await controlPaint(page)
    await page.addInitScript(() => {
      Element.prototype.requestPointerLock = () => { window.triedToLock = true }
    })
    await page.goto('/play/')
    const tap = async (x, y) => {
      await page.touchscreen.tap(x, y)
      await frames(page)
    }
    const control = action => page.locator('#touch [data-action="' + action + '"]')
    await screen(page, 'title')
    await tap(422, 144)
    await screen(page, 'new')
    await tap(331, 194) // Creative in compact landscape
    await tap(505, 172)
    await page.keyboard.insertText('64') // text supplied by the on-screen keyboard
    await frames(page)
    await tap(530, 286)
    await screen(page, 'solo')
    await expect(page.locator('#capture')).toBeHidden()
    // The center excludes the stick, action buttons and toolbar.
    await expectRenderedWorld(page, { x: 170, y: 80, width: 500, height: 240 })
    const initial = await savedWorld(page)
    expect(initial.info.explorer.mode).toBe('Creative')
    await control('3').tap()
    await frames(page)
    await control('pack').tap()
    await screen(page, 'inventory')
    await expect(page.locator('#touch')).toBeHidden()
    await tap(218, 123) // first stack
    await tap(636, 80) // Close the Creative inventory
    await screen(page, 'solo')

    // Dispatch real simultaneous touches. Playwright's touchscreen.tap alone
    // cannot hold the stick and a button while dragging another finger.
    const session = await context.newCDPSession(page)
    const touch = (type, ...touchPoints) => session.send('Input.dispatchTouchEvent', { type, touchPoints })
    await touch('touchStart', { x: 420, y: 90 })
    await touch('touchMove', { x: 435, y: 247 })
    await touch('touchEnd')
    await frames(page)
    // Lose capture before a WebGPU frame can sample Use. The next deliberate
    // tap must still be the only placement in the saved journal.
    await page.evaluate(() => {
      const use = document.querySelector('#touch [data-action=use]')
      const pad = document.querySelector('#touch')
      const capture = pad.setPointerCapture
      pad.setPointerCapture = () => {}
      try {
        for (const type of ['pointerdown', 'pointercancel']) {
          use.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerType: 'touch', pointerId: 71 }))
        }
      } finally {
        pad.setPointerCapture = capture
      }
    })
    await frames(page, 4)
    await expect(control('use')).not.toHaveClass(/pressed/)
    await control('use').tap()
    await frames(page, 6)
    await control('drop').tap()
    await frames(page, 4)
    const save = async () => {
      await control('pause').tap()
      await screen(page, 'paused')
      await tap(420, 281)
      await screen(page, 'title')
      return savedWorld(page)
    }
    const placed = await save()
    expect(placed.info.player.slot).toBe(2)
    expect(placed.info.player.pitch).toBeLessThan(initial.info.player.pitch - 0.5)
    const held = placed.info.explorer.pack.items.belt[2]
    expect(held, 'Creative placement is free and the toss costs one item').toMatchObject({ count: 63 })
    expect(placed.info.explorer.journal.used[held.id]).toBe(1)
    const drops = placed.info.life.entities.filter(e => e.body.Drop?.id === held.id)
    expect(drops).toHaveLength(1)
    expect(drops[0].body.Drop.count).toBe(1)
    // A throw saved before its pickup delay expires must stay a throw on reload.
    if (drops[0].age < 40) expect(placed.info.life.pickups[drops[0].id].tossed).toBe(true)
    expect(placed.terrain.length).toBeGreaterThan(initial.terrain.length)
    await tap(420, 179)
    await screen(page, 'load')
    await tap(362, 196)
    await screen(page, 'solo')
    // Stay over the tossed block until its two-second pickup delay expires.
    // Slow renderers cap simulation time per frame.
    await Promise.all([frames(page, 45), page.waitForTimeout(2200)])
    await control('mine').tap()
    await frames(page, 6)
    const stick = { id: 1, x: 79, y: 213 }
    const look = { id: 2, x: 451, y: 105 }
    const jump = { id: 3, x: 795, y: 292 }
    // Hold Jump through one launch. Six paints plus the browser round trips
    // can span multiple landings on a software GPU. Each simulation frame
    // advances at most 100 ms, so bound the press while checking all fingers.
    await page.evaluate(() => { window.pausePaint = true })
    try {
      await touch('touchStart', stick, look, jump)
      await touch('touchMove', { ...stick, y: 183 }, { ...look, x: 515 }, jump)
      await expect(control('walk')).toHaveClass(/sprint/)
      await expect(control('jump')).toHaveClass(/pressed/)
      await page.evaluate(() => new Promise(resolve => {
        let remaining = 4
        window.pausePaint = false
        requestAnimationFrame(function sample() {
          if (--remaining) return requestAnimationFrame(sample)
          window.pausePaint = true
          resolve()
        })
      }))
      await touch('touchCancel')
    } finally {
      await page.evaluate(() => { window.pausePaint = false })
    }
    await expect(page.locator('#touch .pressed, #touch .sprint')).toHaveCount(0)
    // Let the player reach the ground again to catch a stuck jump button.
    await Promise.all([frames(page, 12), page.waitForTimeout(900)])
    const moved = await save()
    expect(moved.info.life.entities.some(e => e.id === drops[0].id)).toBe(false)
    expect(moved.info.explorer.pack.items.belt[2]).toEqual({ ...held, count: 64 })
    expect(moved.info.explorer.pack.items.belt[0]).toBeNull()
    expect(moved.terrain).not.toBe(placed.terrain)
    expect(moved.info.player.yaw).toBeGreaterThan(placed.info.player.yaw + 0.1)
    expect(moved.info.explorer.journal.travel_cm).toBeGreaterThan(0)
    expect(moved.info.explorer.journal.jumps).toBe(1)
    expect(await page.evaluate(() => window.triedToLock)).toBeFalsy()
    expect(errors).toEqual([])
  })

  test('a phone can collect a log at a stump and craft a table using Stack, Split and Quick', async ({ page, context }) => {
    // This full trip through mining, pickup and crafting needs over 150
    // rendered frames at 2× density. Keep the minimum holds and the 30 s
    // screen checks intact on software WebGPU runners.
    test.setTimeout(softwareGPU ? 720000 : 360000)
    await page.setViewportSize({ width: 390, height: 700 })
    await page.goto('/play/')
    const tap = async (x, y) => {
      await page.touchscreen.tap(x, y)
      await frames(page, 4)
    }
    const session = await context.newCDPSession(page)
    const touch = (type, ...touchPoints) => session.send('Input.dispatchTouchEvent', { type, touchPoints })
    const hold = async (x, y, ms, minimumFrames) => {
      await touch('touchStart', { x, y })
      await Promise.all([frames(page, minimumFrames), page.waitForTimeout(ms)])
      await touch('touchEnd')
      await frames(page, 4)
    }
    await screen(page, 'title')
    await tap(194, 277)
    await screen(page, 'new')
    await tap(114, 325)
    await page.keyboard.insertText('5652')
    await frames(page)
    await tap(275, 503)
    await screen(page, 'solo')
    await touch('touchStart', { x: 191, y: 256 })
    await touch('touchMove', { x: 162, y: 267 })
    await touch('touchEnd')
    await frames(page, 4)
    // The current generator leaves the first eight blocks clear. On seed
    // 5652 the level path to the oak at (4, 68, -10) needs no jump.
    await hold(78, 461, 1340, 18)
    // Aim just above the stump. Walk to the trunk without jumping.
    await hold(269, 470, 3650, 46)
    // At 5.61 blocks/s the original 620 ms stops just outside pickup
    // range at full frame rate. Reach the stump even on a fast renderer.
    await hold(78, 461, 875, 12)
    await frames(page, 16)
    await page.getByRole('button', { name: 'Inventory' }).tap()
    await screen(page, 'inventory')
    await tap(307, 179) // Quick to the bag and back to the hotbar
    await tap(47, 500)
    await tap(47, 380)
    await tap(84, 179) // Stack
    await tap(47, 500)
    await tap(232, 242)
    // Browse a 3×3 recipe and its stick ingredient while the log is in
    // the 2×2 grid. The book must return to the same pending plank result.
    await tap(249, 333) // Recipe book
    await tap(101, 394) // Wooden pickaxe
    await tap(148, 344) // Stick
    await tap(48, 100) // Back
    await tap(348, 102) // Close the recipe book
    await screen(page, 'inventory')
    await tap(348, 263) // Carry four planks
    await hold(232, 242, 850, 6) // Hold to place just one
    await tap(195, 179) // Place 1 for the remaining three
    await tap(269, 242)
    await tap(232, 279)
    await tap(269, 279)
    await tap(307, 179) // Quick craft the result directly into storage
    await tap(348, 263)
    await tap(342, 333)
    await screen(page, 'solo')
    await page.getByRole('button', { name: 'Pause' }).tap()
    await screen(page, 'paused')
    await tap(195, 464)
    await screen(page, 'title')
    const data = await savedWorld(page, true)
    const { info } = data
    const { items, cursor, grid } = info.explorer.pack
    expect(info.explorer.mode).toBe('Survival')
    expect(info.explorer.journal.jumps).toBe(0)
    expect(cursor).toBeNull()
    expect(grid.slots.filter(Boolean)).toEqual([])
    expect([...items.belt, ...items.bag].filter(Boolean)).toEqual([{ id: 58, meta: 0, count: 1 }])

    // Use the same save and crafted item. Timed walking and swiping can
    // end at a flower or the stump on slow renderers. Face the clear grass
    // at (1.5, 68, -7.5) from the path beside the stump on seed 5652.
    Object.assign(info.player, {
      feet: [4.1, 68, -8.6],
      yaw: Math.atan2(-2.6, -1.1),
      pitch: -Math.atan2(1.62, Math.hypot(2.6, 1.1)),
    })
    await updateSavedWorld(page, data)
    await page.reload()
    await screen(page, 'title')
    await tap(194, 329)
    await screen(page, 'load')
    await tap(...phoneWorldRow)
    await screen(page, 'solo')
    const use = page.locator('#touch [data-action="use"]')
    await use.tap()
    await frames(page, 6)
    await use.tap()
    await screen(page, 'inventory')
    await page.keyboard.press('e')
    await screen(page, 'solo')
    await page.getByRole('button', { name: 'Pause' }).tap()
    await screen(page, 'paused')
    await tap(195, 464)
    await screen(page, 'title')
    const after = (await savedWorld(page)).info.explorer
    expect(after.journal.used[58]).toBe(1)
    expect([...after.pack.items.belt, ...after.pack.items.bag].filter(Boolean)).toEqual([])
  })

  test('Creative uses the time between taps even if both arrive before the next frame', async ({ page, context }) => {
    await page.setViewportSize({ width: 390, height: 700 })
    await controlPaint(page)
    await page.goto('/play/')
    await screen(page, 'title')
    await page.touchscreen.tap(194, 277)
    await screen(page, 'new')
    await page.touchscreen.tap(125, 383)
    await frames(page)
    await page.touchscreen.tap(275, 503)
    await screen(page, 'solo')
    await expect(page.getByRole('button', { name: 'Pick block' })).toBeVisible()
    const session = await context.newCDPSession(page)
    const jump = await page.getByRole('button', { name: 'Jump or swim' }).boundingBox()
    const point = { x: jump.x + jump.width / 2, y: jump.y + jump.height / 2 }
    const pair = async gap => {
      // Deliver two complete taps to the overlay during one delayed frame.
      // Set the input timestamps explicitly so the GPU speed cannot affect the gap.
      await page.evaluate(() => { window.pausePaint = true })
      const start = Date.now() / 1000 - 0.6
      try {
        for (const delay of [0, gap]) {
          const timestamp = start + delay
          await session.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [point], timestamp })
          await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [], timestamp: timestamp + 0.05 })
        }
      } finally {
        await page.evaluate(() => { window.pausePaint = false })
      }
      await frames(page, 6)
      await page.getByRole('button', { name: 'Pause' }).tap()
      await screen(page, 'paused')
      await expect(page.getByRole('button', { name: 'Close chat' })).toBeHidden()
      await page.touchscreen.tap(195, 464)
      await screen(page, 'title')
      return (await savedWorld(page)).info.explorer.flying
    }
    expect(await pair(0.48)).toBe(false)
    await page.touchscreen.tap(194, 329)
    await screen(page, 'load')
    await page.touchscreen.tap(...phoneWorldRow)
    await screen(page, 'solo')
    expect(await pair(0.18)).toBe(true)
  })

  test('Survival inventory and the ninth slot stay reachable across phone and tablet rotations', async ({ page, context }) => {
    await page.setViewportSize({ width: 810, height: 304 })
    await page.addInitScript(() => Object.defineProperty(Element.prototype, 'requestPointerLock', { value: undefined }))
    await page.goto('/play/')
    await screen(page, 'title')
    await page.touchscreen.tap(405, 107)
    await screen(page, 'new')
    await page.touchscreen.tap(493, 220)
    await screen(page, 'solo')
    await expect(page.getByRole('button', { name: 'Pick block' })).toBeHidden()
    const session = await context.newCDPSession(page)
    for (const [width, height] of [[390, 700], [1024, 768]]) {
      const mine = await page.locator('#touch [data-action=mine]').boundingBox()
      await session.send('Input.dispatchTouchEvent', {
        type: 'touchStart', touchPoints: [{ x: mine.x + mine.width / 2, y: mine.y + mine.height / 2 }],
      })
      await expect(page.locator('#touch [data-action=mine]')).toHaveClass(/pressed/)
      await page.setViewportSize({ width, height })
      await frames(page, 6)
      await expect(page.locator('#touch .pressed')).toHaveCount(0)
      await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
      const canvas = page.locator('#world')
      await expect(canvas).toHaveJSProperty('width', width * 2)
      await expect(canvas).toHaveJSProperty('height', height * 2)
      const last = page.getByRole('button', { name: 'Hotbar slot 9' })
      await expect(last).toBeInViewport({ ratio: 0.99 })
      await last.tap()
      await frames(page)
      // A menu opened while the stick is down must release movement.
      const stick = await page.locator('#touch [data-action=walk]').boundingBox()
      await session.send('Input.dispatchTouchEvent', {
        type: 'touchStart', touchPoints: [{ x: stick.x + stick.width / 2, y: stick.y + 8 }],
      })
      await frames(page, 3)
      await page.keyboard.press('e')
      await screen(page, 'inventory')
      await expect(page.locator('#touch .pressed')).toHaveCount(0)
      await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
      await page.touchscreen.tap(...(width === 390 ? [342, 333] : [725, 354]))
      await screen(page, 'solo')
    }
    // Switch from the tablet to a connected mouse and back during play.
    await page.mouse.click(512, 384)
    await expect(page.locator('#touch')).toBeHidden()
    await expect(page.locator('#capture')).toContainText('arrow keys')
    await page.touchscreen.tap(512, 384)
    await expect(page.locator('#touch')).toBeVisible()
    await expect(page.locator('#capture')).toBeHidden()
    await page.setViewportSize({ width: 810, height: 304 })
    await frames(page, 6)
    await page.getByRole('button', { name: 'Pause' }).tap()
    await screen(page, 'paused')
    await page.touchscreen.tap(401, 222)
    await screen(page, 'title')
    expect((await savedWorld(page)).info.player.slot).toBe(8)
  })
})

test('the loopback launcher opens the packaged game and its Join menu', async ({ page }) => {
  // Exercise the same Python file map players use, with the exact browser
  // artifact supplied to this test job. Never connect to the example LAN.
  const engine = 'dist/play/engine'
  test.skip(!existsSync(engine + '/rustcraft_bg.wasm'), 'Needs the local game package')
  const windows = process.platform === 'win32'
  const server = spawn(windows ? 'py' : 'python3', [
    ...(windows ? ['-3'] : []), '../scripts/lan-browser.py', '192.168.1.25', '--port', '0', '--engine', engine,
  ])
  let output = ''
  server.stdout.on('data', bytes => { output += bytes })
  server.stderr.on('data', bytes => { output += bytes })
  try {
    await once(server, 'spawn')
    await expect.poll(() => output).toContain('Open http://127.0.0.1:')
    const url = output.match(/http:\/\/127\.0\.0\.1:\d+\/play\//)[0]
    await page.goto(url)
    await screen(page, 'title')
    await page.mouse.click(640, 411)
    await screen(page, 'join')
  } finally {
    server.kill()
  }
})

const hybridTest = test.extend({ hasTouch: true })
hybridTest('a browser joins a private dedicated server with its invite and receives game frames', async ({ page, context, baseURL }) => {
  const executable = '../target/desktop/rustcraft-server' + (process.platform === 'win32' ? '.exe' : '')
  test.skip(!existsSync(executable), 'Build the matching desktop server for the multiplayer check')
  const world = mkdtempSync(join(tmpdir(), 'rustcraft-web-'))
  const workshop = process.env.RUSTCRAFT_TEST_WORKSHOP
  if (workshop) cpSync(workshop, world, { recursive: true })
  // Exercise the server's built-in origins even when the developer trusts extra sites.
  const env = { ...process.env }
  delete env.RUSTCRAFT_WEB_ORIGINS
  const origin = new URL(baseURL).origin
  const host = spawn(executable, [
    '--world', world, '--bind', '127.0.0.1:0', '--web', '127.0.0.1:0', '--no-lan', '--private',
    ...(cert ? ['--web-tls-cert', cert, '--web-tls-key', key] : []),
  ], { env })
  let output = ''
  host.stdout.on('data', bytes => { output += bytes })
  host.stderr.on('data', bytes => { output += bytes })
  const errors = []
  page.on('pageerror', error => errors.push(error.message))
  try {
    await expect.poll(() => output).toContain(cert ? 'Browser WSS listening' : 'Browser WebSocket listening')
    const address = output.match(/Browser (?:WebSocket|WSS) listening on (127\.0\.0\.1:\d+)/)[1]
    const code = readFileSync(join(world, 'join-code'), 'utf8').trim()
    const endpoint = (cert ? 'wss://' : 'ws://') + address
    let received = 0
    const packets = []
    page.on('websocket', socket => {
      if (new URL(socket.url()).origin !== endpoint) return
      socket.on('framereceived', ({ payload }) => {
        received++
        // Skip the challenge and welcome. Keep only host game frames.
        if (workshop && received > 2) packets.push(Array.from(payload))
      })
    })
    // A public page needs permission to reach the test server on loopback.
    // Headless Chromium cannot show the prompt a player would accept.
    const permissions = ['clipboard-read', 'clipboard-write']
    if (origin === 'https://rustcraft.breadsticklabs.com') permissions.push('local-network-access')
    await context.grantPermissions(permissions, { origin })
    await page.goto('/play/')
    await screen(page, 'title')
    if (workshop) {
      // This disposable fixture already has a player facing the circuit.
      await page.evaluate(({ endpoint, seed }) => {
        localStorage.setItem('rustcraft/player/' + endpoint, seed)
      }, { endpoint, seed: Buffer.alloc(32, 42).toString('base64') })
    }
    let local
    if (!workshop) {
      await page.mouse.click(640, 306)
      await screen(page, 'new')
      await page.mouse.click(750, 512)
      await screen(page, 'solo')
      await page.keyboard.press('4')
      await frames(page)
      await page.keyboard.press('Escape')
      await screen(page, 'paused')
      await page.mouse.click(640, 450)
      await screen(page, 'title')
      local = await savedWorld(page)
      expect(local.info.player.slot).toBe(3)
    }
    const joinServer = async () => {
      await page.mouse.click(640, 411)
      await screen(page, 'join')
      await expect(page.locator('#local-server')).toBeVisible()
      // Paste through real clipboard events, as a player copying an invite does.
      for (const [y, value] of [[333, endpoint], [454, code]]) {
        await page.mouse.click(555, y)
        await frames(page)
        await page.keyboard.press('ControlOrMeta+a')
        await frames(page)
        await page.evaluate(text => navigator.clipboard.writeText(text), value)
        await page.keyboard.press('ControlOrMeta+v')
        // Let the canvas process the paste before the next click transfers focus.
        await frames(page, 12)
      }
      await page.mouse.click(745, 504)
      await screen(page, 'online')
    }
    await joinServer()
    await expect(page.locator('#local-server')).toBeHidden()
    await expect.poll(() => received, { timeout: 15000 }).toBeGreaterThan(10)
    await expectRenderedWorld(page)
    if (workshop) {
      // Let the 20 Hz host advance beyond tick 100 even on a slow renderer.
      await page.waitForTimeout(4100)
      await expectRenderedWorld(page)
      await page.screenshot({ path: test.info().outputPath('wire-output.png') })
      writeFileSync(join(workshop, 'frames.json'), JSON.stringify(packets), { flag: 'wx' })
    }
    host.stdin.write('list\n')
    await expect.poll(() => output).toContain('Explorer')
    await page.keyboard.press('e')
    await screen(page, 'inventory')
    await page.keyboard.press('e')
    await screen(page, 'online')
    await page.touchscreen.tap(640, 360)
    const chat = page.getByRole('button', { name: 'Chat', exact: true })
    // Safari needs keyboard focus during the tap, retained through the
    // first frame. A later asynchronous focus can leave the keyboard down.
    await page.evaluate(() => {
      window.chatFocus = []
      window.addEventListener('touchend', () => window.chatFocus.push(document.activeElement.tagName),
        { once: true, capture: true })
      document.querySelector('canvas').addEventListener('focus', () => window.chatFocus.push('CANVAS'), { once: true })
    })
    await chat.tap()
    const close = page.getByRole('button', { name: 'Close chat' })
    await expect(close).toBeVisible()
    await frames(page)
    await expect(page.locator('input[type=text]')).toBeFocused()
    expect(await page.evaluate(() => window.chatFocus)).toEqual(['INPUT'])
    await close.tap()
    await expect(chat).toBeVisible()
    await chat.tap()
    await expect(close).toBeVisible()
    await page.keyboard.insertText('/help')
    await frames(page)
    await page.keyboard.press('Enter')
    await expect(chat).toBeVisible()
    const lines = page.locator('#chat-log > div')
    const help = lines.filter({ hasText: 'Try /help <command>' })
    await expect(help).toHaveCount(1)
    await expect(help).toContainText('/tell')
    await expect(help).not.toContainText('/op')
    await chat.tap()
    await expect(close).toBeVisible()
    await page.keyboard.insertText('Touch delivery')
    await frames(page)
    await page.keyboard.press('Enter')
    await expect(lines.filter({ hasText: 'Player · <Explorer> Touch delivery' })).toHaveCount(1)
    host.stdin.write('tell Explorer private reply\n')
    await expect(lines.filter({ hasText: 'Whisper · From Server: private reply' })).toHaveCount(1)
    if (!workshop) {
      await page.keyboard.press('Escape')
      await screen(page, 'paused')
      await page.mouse.click(640, 450)
      await screen(page, 'title')
      const before = received
      await joinServer()
      await expect.poll(() => received, { timeout: 15000 }).toBeGreaterThan(before + 10)
      await page.keyboard.press('Escape')
      await screen(page, 'paused')
      await page.mouse.click(640, 450)
      await screen(page, 'title')
      expect(await savedWorld(page)).toEqual(local)
      await page.mouse.click(640, 356)
      await screen(page, 'load')
      await page.mouse.click(...savedWorldRow)
      await screen(page, 'solo')
      await expectRenderedWorld(page)
    }
    expect(errors).toEqual([])
  } finally {
    if (host.exitCode === null) {
      const done = once(host, 'exit')
      host.stdin.end('stop\n')
      await done
    }
    rmSync(world, { recursive: true, force: true })
  }
})

test('browsers without WebGPU see the desktop download link', async ({ page }) => {
  await page.addInitScript(() => Object.defineProperty(navigator, 'gpu', { value: undefined }))
  await page.goto('/play/')
  await expect(page.getByRole('status')).toContainText('Couldn’t start')
  await expect(page.getByRole('link', { name: 'Download the desktop game' })).toHaveAttribute('href', '/#download')
})

// Prepare a small, private Survival save and reload it through the normal
// IndexedDB path. All actions after loading use ordinary player controls.
async function survivalFixture(page, setup, capture = false) {
  if (!capture) {
    await page.addInitScript(() => Object.defineProperty(Element.prototype, 'requestPointerLock', { value: undefined }))
  }
  await page.goto('/play/')
  await screen(page, 'title')
  await page.mouse.click(640, 306)
  await screen(page, 'new')
  await page.mouse.click(568, 346)
  await page.keyboard.type('64')
  await frames(page)
  await page.mouse.click(750, 512)
  await screen(page, 'solo')
  await saveAndLeave(page)
  const data = await savedWorld(page, true)
  setup(data.info)
  await updateSavedWorld(page, data)
  await reopenWorld(page)
}

async function updateSavedWorld(page, data) {
  await page.evaluate(async data => {
    const db = await new Promise((resolve, reject) => {
      const open = indexedDB.open('rustcraft')
      open.onsuccess = () => resolve(open.result)
      open.onerror = () => reject(open.error)
    })
    const tx = db.transaction('worlds', 'readwrite')
    const store = tx.objectStore('worlds')
    const rows = store.getAll()
    rows.onsuccess = () => store.put({
      ...rows.result[0],
      data: JSON.stringify(data, (_, value) => typeof value === 'bigint' ? JSON.rawJSON(String(value)) : value),
    })
    await new Promise((resolve, reject) => {
      tx.oncomplete = resolve
      tx.onabort = () => reject(tx.error)
    })
    db.close()
  }, data)
}

async function reopenWorld(page) {
  await page.reload()
  await screen(page, 'title')
  await page.mouse.click(640, 356)
  await screen(page, 'load')
  await page.mouse.click(...savedWorldRow)
  await screen(page, 'solo')
}

async function saveAndLeave(page) {
  await page.keyboard.press('Escape')
  await screen(page, 'paused')
  await page.mouse.click(640, 450)
  await screen(page, 'title')
}

if (servingsReport) {
  registerServingTests(servingsReport, {
    survivalFixture, reopenWorld, saveAndLeave, savedWorld, screen, frames,
  })
}

test('a sign keeps its lettering and dye when glow ink is washed off with ordinary ink', async ({ page }) => {
  const sac = id => ({ id, count: 1, meta: { material: 0 } })
  await survivalFixture(page, ({ player, explorer, life }) => {
    Object.assign(player, { pitch: -0.57, yaw: Math.atan(0.5), slot: 0 })
    Object.assign(life.rules, { spawn_animals: false, spawn_monsters: false })
    explorer.pack.items.belt.splice(0, 4,
      { id: 323, count: 1, meta: 0 }, { id: 351, count: 1, meta: 14 }, sac(602), sac(601))
  })
  const use = async key => {
    await page.keyboard.press(key)
    await frames(page, 3)
    await page.mouse.click(640, 360, { button: 'right' })
    await frames(page, 7)
  }
  const check = async glowing => {
    await saveAndLeave(page)
    const { info: { life, explorer } } = await savedWorld(page)
    const signs = life.furnishings.signs
    expect(signs).toHaveLength(1)
    const [[at, board]] = signs
    expect(board.front).toEqual(['Harbor', '', '', ''])
    expect(board.dyes).toEqual([14, 0])
    expect(board.glow).toEqual(glowing ? [true, false] : undefined)
    expect(explorer.pack.items.belt.slice(0, 4)).toEqual([null, null, null, glowing ? sac(601) : null])
    return at
  }
  await use('1')
  await screen(page, 'inventory')
  await page.mouse.click(640, 332)
  await page.keyboard.type('Harbor')
  await frames(page, 4)
  await page.keyboard.press('Enter')
  await frames(page, 8)
  await page.keyboard.press('Escape')
  await screen(page, 'solo')
  await use('2')
  await use('3')
  const cell = await check(true)
  await reopenWorld(page)
  await use('4')
  expect(await check(false)).toEqual(cell)
})

test('a five-slot hopper merges glow berries and keeps the remainder across reloads', async ({ page }) => {
  await scaleSoftwareWorld(page)
  const stack = (id, count) => ({ id, count, meta: { material: 0 } })
  const berries = count => stack(199, count)
  await survivalFixture(page, ({ player, explorer, life }) => {
    Object.assign(player, { pitch: -0.62, yaw: Math.atan(0.5), slot: 0 })
    Object.assign(life.rules, { spawn_animals: false, spawn_monsters: false })
    explorer.pack.items.belt.splice(0, 3, stack(210, 1), berries(63), berries(4))
  })
  const use = async () => {
    await page.mouse.click(640, 360, { button: 'right' })
    await frames(page, 7)
  }
  const transfer = async (x, y) => {
    await page.keyboard.down('Shift')
    await page.mouse.click(x, y)
    await frames(page, 4)
    await page.keyboard.up('Shift')
  }
  const inspect = async (contents, returned) => {
    await page.keyboard.press('e')
    await screen(page, 'solo')
    await saveAndLeave(page)
    const { info: { life, explorer } } = await savedWorld(page)
    expect(life.hoppers.cells).toHaveLength(1)
    const [[position, hopper]] = life.hoppers.cells
    expect(position).toEqual([1, expect.any(Number), -2])
    expect(hopper.slots).toEqual(contents)
    const { belt, bag } = explorer.pack.items
    expect([...belt, ...bag].filter(Boolean)).toEqual(returned)
    expect(explorer.pack.cursor).toBeNull()
    return position
  }
  await use() // Place on solid ground so nothing drains.
  await use()
  await screen(page, 'inventory')
  await transfer(...hopperMenu.belt(1))
  await transfer(...hopperMenu.belt(2))
  const cell = await inspect([berries(64), berries(3), null, null, null], [])
  await reopenWorld(page)
  await use()
  await screen(page, 'inventory')
  await transfer(...hopperMenu.at(52, 9))
  expect(await inspect([null, berries(3), null, null, null], [berries(64)])).toEqual(cell)
})

for (const station of ['furnace', 'stand']) {
  test('Shift-click starts a batch in the ' + station, async ({ page }) => {
    const cooking = station === 'furnace'
    // Two reloads and a 400-tick brew can exceed two minutes on
    // software WebGPU. Keep the full frame count and real-time wait.
    test.setTimeout(softwareGPU ? 480000 : cooking ? 180000 : 240000)
    await scaleSoftwareWorld(page)
    await survivalFixture(page, info => {
      info.player.pitch = -0.62
      info.player.yaw = Math.atan(0.5)
      Object.assign(info.explorer.vitals, { health: 20, food: 7, saturation: 0, exhaustion: 0 })
      const ids = cooking ? [61, 365, 263] : [379, 373, 372, 377]
      info.explorer.pack.items.belt.splice(0, ids.length, ...ids.map(id => ({ id, count: 1, meta: 0 })))
    })
    const shot = label => page.screenshot({
      path: test.info().outputPath(station + '-' + label + '.png'),
      clip: { x: 368, y: 64, width: 544, height: 592 },
    })
    for (let i = 0; i < 2; i++) {
      await page.mouse.click(640, 360, { button: 'right' })
      await frames(page, 7)
    }
    await screen(page, 'inventory')
    const move = async (x, y) => {
      await page.keyboard.down('Shift')
      await page.mouse.click(x, y)
      await frames(page, 4)
      await page.keyboard.up('Shift')
    }
    const menu = cooking ? workMenu : brewMenu
    await move(...menu.belt(1))
    await shot('waiting')
    await move(...menu.belt(2))
    if (!cooking) {
      // A valid recipe waits for fuel. Reload that idle stand before paying.
      await shot('needs-powder')
      await page.keyboard.press('e')
      await screen(page, 'solo')
      await saveAndLeave(page)
      const { info } = await savedWorld(page)
      expect(info.life.brewing[0][1]).toEqual({
        bottles: [{ id: 373, count: 1, meta: 0 }, null, null],
        ingredient: { id: 372, count: 1, meta: 0 },
        active_ingredient: null, remaining: 0,
      })
      expect(info.explorer.pack.items.belt[3]).toEqual({ id: 377, count: 1, meta: 0 })
      await reopenWorld(page)
      await page.mouse.click(640, 360, { button: 'right' })
      await screen(page, 'inventory')
      await move(...menu.belt(3))
      await frames(page, 12)
    }
    await shot('active')
    if (cooking) {
      // Finish a real 200-tick batch and eat the result while facing the furnace.
      // Slow renderers limit the amount of simulation time per frame.
      await Promise.all([frames(page, 128), page.waitForTimeout(11000)])
      await shot('finished')
      await move(...menu.at(124, 27))
    }
    await page.keyboard.press('e')
    await screen(page, 'solo')
    if (cooking) {
      await page.keyboard.press('Digit1')
      await frames(page)
      await page.keyboard.down('f')
      await Promise.all([frames(page, 26), page.waitForTimeout(2100)])
      await page.keyboard.up('f')
      await frames(page)
    }
    await saveAndLeave(page)
    const { info } = await savedWorld(page)
    expect(info.explorer.pack.items.belt.slice(0, 3)).toEqual([null, null, null])
    expect(info.explorer.pack.cursor).toBeNull()
    if (cooking) {
      const furnace = info.life.furnaces[0][1]
      expect(furnace).toMatchObject({ input: null, fuel: null, output: null, cook_ticks: 0 })
      expect(furnace.burn_left).toBeGreaterThan(0)
      expect(info.explorer.vitals.food).toBe(13)
      expect(info.explorer.journal.used['366']).toBe(1)
    } else {
      const { brewing_stand: stand, fuel } = info.life.brewing[0][1]
      expect(fuel).toEqual({ powder: null, charges: 19 })
      expect(info.explorer.pack.items.belt[3]).toBeNull()
      expect(stand.bottles).toEqual([{ id: 373, count: 1, meta: 0 }, null, null])
      expect(stand.ingredient).toEqual({ id: 372, count: 1, meta: 0 })
      expect(stand.active_ingredient).toBe(372)
      expect(stand.remaining).toBeGreaterThan(0)
      expect(stand.remaining).toBeLessThan(400)

      // A paid batch finishes after reload with no viewer and no second charge.
      await reopenWorld(page)
      await Promise.all([frames(page, 256), page.waitForTimeout(21000)])
      await saveAndLeave(page)
      const finished = (await savedWorld(page)).info.life.brewing[0][1]
      expect(finished.fuel).toEqual(fuel)
      expect(finished.brewing_stand).toEqual({
        bottles: [{ id: 373, count: 1, meta: 16 }, null, null],
        ingredient: null, active_ingredient: null, remaining: 0,
      })
    }
  })
}

test('pausing again during a save flushes the latest slot and releases the tab warning', async ({ page }) => {
  await survivalFixture(page, () => {})
  // Delay delivery of one real transaction completion. The store is still
  // readable, just as it would be before the browser runs the callback.
  await page.evaluate(() => {
    const open = IDBDatabase.prototype.transaction
    window.worldWrites = 0
    IDBDatabase.prototype.transaction = function (...args) {
      const tx = open.apply(this, args)
      if (args[1] === 'readwrite' && tx.objectStoreNames.contains('worlds') && ++window.worldWrites === 1) {
        tx.addEventListener('complete', event => {
          event.stopImmediatePropagation()
          window.finishCheckpoint = () => tx.oncomplete.call(tx, event)
        })
      }
      return tx
    }
  })
  const selectAndPause = async key => {
    await page.keyboard.press(key)
    await frames(page, 4)
    await page.keyboard.press('Escape')
    await screen(page, 'paused')
  }
  const resume = async () => {
    await page.keyboard.press('Escape')
    await screen(page, 'solo')
  }
  const savedSlot = async () => (await savedWorld(page)).info.player.slot
  await selectAndPause('Digit3')
  await page.waitForFunction(() => typeof window.finishCheckpoint === 'function')
  expect(await savedSlot()).toBe(2)
  await resume()
  await selectAndPause('Digit4')
  await resume()
  await selectAndPause('Digit7')
  expect(await page.evaluate(() => window.worldWrites)).toBe(1)
  expect(await savedSlot()).toBe(2)
  expect(await page.evaluate(() => window.dispatchEvent(new Event('beforeunload', { cancelable: true })))).toBe(false)
  await page.evaluate(() => window.finishCheckpoint())
  await expect.poll(savedSlot, { timeout: 15000 }).toBe(6)
  await frames(page, 6)
  expect(await page.evaluate(() => window.worldWrites)).toBe(2)
  expect(await page.evaluate(() => window.dispatchEvent(new Event('beforeunload', { cancelable: true })))).toBe(true)
  await page.reload()
  await screen(page, 'title')
  expect(await savedSlot()).toBe(6)
})

test('the browser prevents leaving a failed local checkpoint and retries on save', async ({ page }) => {
  await survivalFixture(page, () => {})
  await page.evaluate(() => {
    // Keep storage unavailable through the leave attempt. An autosave can
    // race the pause checkpoint on a slow renderer.
    const put = IDBObjectStore.prototype.put
    window.restoreWorldWrites = () => { IDBObjectStore.prototype.put = put }
    window.abortedWorldWrites = 0
    IDBObjectStore.prototype.put = function (...args) {
      if (this.name === 'worlds') {
        const req = put.apply(this, args)
        req.addEventListener('success', () => {
          this.transaction.abort()
          window.abortedWorldWrites++
        })
        return req
      }
      return put.apply(this, args)
    }
  })
  await page.keyboard.press('Digit8')
  await frames(page, 4)
  await page.keyboard.press('Escape')
  await screen(page, 'paused')
  await expect.poll(() => page.evaluate(() => window.abortedWorldWrites)).toBeGreaterThan(0)
  const before = await savedWorld(page)
  expect(before.info.player.slot).toBe(0)
  await page.screenshot({ path: test.info().outputPath('failed-save.png') })
  const opening = page.waitForEvent('dialog', { timeout: 10000 })
  await page.evaluate(() => { setTimeout(() => location.reload(), 10) })
  const dialog = await opening
  expect(dialog.type()).toBe('beforeunload')
  await dialog.dismiss()
  await page.evaluate(() => window.restoreWorldWrites())
  await frames(page, 6)
  await screen(page, 'paused')
  await page.keyboard.press('Escape')
  await screen(page, 'solo')
  await frames(page, 3)
  // Resuming does not rescue the failed checkpoint. Keep protecting
  // the tab unless an automatic retry already wrote the latest slot.
  if (await page.evaluate(() => window.dispatchEvent(new Event('beforeunload', { cancelable: true })))) {
    expect((await savedWorld(page)).info.player.slot).toBe(7)
  }
  await saveAndLeave(page)
  expect((await savedWorld(page)).info.player.slot).toBe(7)
  expect(await page.evaluate(() => window.dispatchEvent(new Event('beforeunload', { cancelable: true })))).toBe(true)
  await page.reload()
  await screen(page, 'title')
  expect((await savedWorld(page)).info.player.slot).toBe(7)
})

test('analog trigger release interrupts a serving and a fresh digital hold stops at full food', async ({ page }) => {
  const { update } = await virtualGamepad(page)
  await survivalFixture(page, info => {
    info.explorer.pack.items.belt[0] = { id: 366, count: 2, meta: 0 }
    info.explorer.vitals.food = 15
    info.explorer.vitals.saturation = 0
    info.player.pitch = 0.9
  })
  const canvas = page.locator('#world')
  const trigger = async value => {
    await page.evaluate(value => { window.pad.buttons[6].value = value }, value)
    await update({})
  }
  await trigger(0.3)
  await expect(canvas).not.toHaveAttribute('aria-description', 'Eating')
  await trigger(0.8)
  await expect(canvas).toHaveAttribute('aria-description', 'Eating')
  await trigger(0.3)
  await expect(canvas).toHaveAttribute('aria-description', 'Hold to finish')
  await update({ buttons: [6] })
  await expect(canvas).toHaveAttribute('aria-description', 'Eating')
  await expect(canvas).toHaveAttribute('aria-description', 'Meal finished', { timeout: 45000 })
  await update({})
  await saveAndLeave(page)
  const { info } = await savedWorld(page)
  expect(info.explorer.vitals.food).toBe(20)
  expect(info.explorer.pack.items.belt[0]?.count).toBe(1)
  expect(info.explorer.journal.used['366']).toBe(1)
})

test('hold to eat cooked chicken while starving, even on the first pointer capture', async ({ page }) => {
  await page.addInitScript(() => {
    // Observe the original PCM buffers as they reach Web Audio. Keep playback
    // intact and distinguish the short bite from the longer finish.
    const start = AudioBufferSourceNode.prototype.start
    window.mealCues = []
    AudioBufferSourceNode.prototype.start = function (...args) {
      const sample = this.buffer
      if (sample?.sampleRate === 24000 &&
          (sample.length === 4080 || sample.length === 9120)) {
        const pcm = sample.getChannelData(0)
        window.mealCues.push({
          kind: sample.length < 5000 ? 'bite' : 'finish',
          peak: pcm.reduce((m, v) => Math.max(m, Math.abs(v)), 0),
        })
      }
      return start.apply(this, args)
    }
  })
  await survivalFixture(page, info => {
    info.explorer.pack.items.belt[0] = { id: 366, count: 1, meta: 0 }
    info.explorer.vitals.food = 0
    info.explorer.vitals.saturation = 0
    info.player.pitch = -0.74
  }, true)
  const canvas = page.locator('#world')
  await page.mouse.move(640, 360)
  await page.mouse.down({ button: 'right' })
  await expect(canvas).toHaveAttribute('aria-description', 'Eating')
  await frames(page, 6)
  await page.screenshot({ path: test.info().outputPath('eating.png') })
  await expect(canvas).not.toHaveAttribute('aria-description', 'Eating', { timeout: 20000 })
  await page.mouse.up({ button: 'right' })
  await frames(page, 4)
  await page.screenshot({ path: test.info().outputPath('satisfied.png') })
  const cues = await page.evaluate(() => window.mealCues)
  expect(cues.map(c => c.kind)).toEqual(['bite', 'bite', 'bite', 'finish'])
  expect(cues.every(c => c.peak > 0 && c.peak < 1)).toBe(true)
  expect(new Set(cues.slice(0, 3).map(c => c.peak)).size).toBe(3)
  await saveAndLeave(page)
  const { info } = await savedWorld(page)
  expect(info.explorer.vitals.food).toBe(6)
  expect(info.explorer.pack.items.belt[0]).toBeNull()
  expect(info.explorer.journal.used['366']).toBe(1)
})

test('recipe search accepts a second food query at the previous caret', async ({ page }) => {
  await page.goto('/play/')
  await screen(page, 'title')
  await page.mouse.click(640, 306)
  await screen(page, 'new')
  await page.mouse.click(544, 404) // Creative
  await frames(page)
  await page.mouse.click(750, 512)
  await screen(page, 'solo')
  await page.keyboard.press('e')
  await screen(page, 'inventory')
  const click = async (x, y) => {
    await page.mouse.click(x, y)
    await frames(page, 6)
  }
  const input = page.locator('body > input[type=text]')
  await click(854, 165) // Recipe book
  await click(512, 163)
  await expect(input).toBeFocused()
  await page.keyboard.type('Pumpkin Pie')
  await frames(page, 8)
  await click(553, 210) // Open the pie
  await expect(input).not.toBeFocused()
  await click(436, 110) // Back
  // The browser's transparent IME input stays over the former caret.
  // Clicking there must reach the canvas and reactivate the search.
  const caret = await input.boundingBox()
  expect(caret).toBeTruthy()
  await click(caret.x + caret.width / 2, caret.y + caret.height / 2)
  await expect(input).toBeFocused()
  await page.keyboard.press('ControlOrMeta+a')
  await page.keyboard.type('beetroot')
  await frames(page, 8)
  await expect(input).toBeFocused()
  await screen(page, 'inventory')
})

test('a short tap cancels eating and a held food shortcut finishes one serving', async ({ page }) => {
  await survivalFixture(page, info => {
    info.explorer.pack.items.belt[0] = { id: 366, count: 2, meta: 0 }
    info.explorer.vitals.food = 15
    info.explorer.vitals.saturation = 0
    info.player.pitch = 0.9
  })
  const canvas = page.locator('#world')
  await page.mouse.click(640, 360, { button: 'right' })
  await frames(page, 6)
  await expect(canvas).not.toHaveAttribute('aria-description', 'Eating')
  await page.keyboard.down('f')
  await expect(canvas).toHaveAttribute('aria-description', 'Eating')
  await expect(canvas).not.toHaveAttribute('aria-description', 'Eating', { timeout: 20000 })
  await page.keyboard.up('f')
  await saveAndLeave(page)
  const { info } = await savedWorld(page)
  expect(info.explorer.vitals.food).toBe(20)
  expect(info.explorer.pack.items.belt[0]?.count).toBe(1)
  expect(info.explorer.journal.used['366']).toBe(1)
})

async function drinkAtFullFood(page, image, id, meta) {
  await survivalFixture(page, info => {
    info.explorer.pack.items.belt[0] = { id, count: 1, meta }
    info.explorer.vitals.food = 20
    info.explorer.vitals.health = 20
    info.player.pitch = 0.9
  })
  // Start listening only when the world is ready. The title and load
  // screens play button clicks of the same length as a sip.
  await page.evaluate(() => {
    const start = AudioBufferSourceNode.prototype.start
    window.drinkCues = []
    AudioBufferSourceNode.prototype.start = function (...args) {
      const sample = this.buffer
      if (sample?.sampleRate === 24000 &&
          (sample.length === 5040 || sample.length === 6720)) {
        const pcm = sample.getChannelData(0)
        window.drinkCues.push({
          kind: sample.length < 6000 ? 'sip' : 'gulp',
          peak: pcm.reduce((m, v) => Math.max(m, Math.abs(v)), 0),
        })
      }
      return start.apply(this, args)
    }
  })
  const canvas = page.locator('#world')
  await page.mouse.click(640, 360, { button: 'right' })
  await expect(canvas).toHaveAttribute('aria-description', 'Hold to finish')
  expect(await page.evaluate(() => window.drinkCues)).toEqual([])
  await page.mouse.down({ button: 'right' })
  await expect(canvas).toHaveAttribute('aria-description', id === 335 ? 'Drinking milk' : 'Drinking')
  await frames(page, 6)
  await page.screenshot({ path: test.info().outputPath(image + '.png') })
  await expect(canvas).toHaveAttribute('aria-description', id === 335 ? 'Milk · Effects cleared' : 'Drink finished', { timeout: 20000 })
  await page.mouse.up({ button: 'right' })
  const cues = await page.evaluate(() => window.drinkCues)
  expect(cues.map(c => c.kind)).toEqual(['sip', 'sip', 'sip', 'gulp'])
  expect(cues.every(c => c.peak > 0 && c.peak < 1)).toBe(true)
  await saveAndLeave(page)
  const { info } = await savedWorld(page)
  expect(info.explorer.pack.items.belt[0]).toEqual({ id: id === 335 ? 325 : 374, count: 1, meta: 0 })
  expect(info.explorer.vitals.food).toBe(20)
  expect(info.explorer.journal.used[id]).toBe(1)
  return info.explorer.gear.effects
}

test('a short tap keeps a full bottle and holding Use drinks it at full food', async ({ page }) => {
  const [speed] = await drinkAtFullFood(page, 'drinking', 373, 8194)
  expect(speed.effect).toBe('Speed')
  expect(speed.ticks).toBeGreaterThan(0)
  expect(speed.ticks).toBeLessThanOrEqual(3600)
})

test('a short tap keeps honey and a full drink returns one glass bottle', async ({ page }) => {
  expect(await drinkAtFullFood(page, 'honey', 620, { material: 0 })).toEqual([])
})

for (const [name, id] of [['water', 373], ['milk', 335]]) {
  test('a full player can finish ' + name + ' and keep the empty container', async ({ page }) => {
    expect(await drinkAtFullFood(page, name, id, 0)).toEqual([])
  })
}

test('till and grow a crop to maturity, then reload with the remaining fertilizer', async ({ page }) => {
  await page.addInitScript(() => {
    const start = AudioBufferSourceNode.prototype.start
    window.farmSounds = []
    AudioBufferSourceNode.prototype.start = function (...args) {
      const buffer = this.buffer
      if (buffer?.sampleRate === 24000 && [6480, 7056].includes(buffer.length) &&
          buffer.getChannelData(0).some(sample => Math.abs(sample) > 0.001)) {
        window.farmSounds.push(buffer.length)
      }
      return start.apply(this, args)
    }
  })
  await survivalFixture(page, info => {
    info.player.pitch = -0.74
    Object.assign(info.explorer.vitals, { health: 20, food: 7, saturation: 0, exhaustion: 3.99 })
    info.explorer.pack.items.belt.splice(0, 3,
      { id: 290, meta: 0, count: 1 },
      { id: 295, meta: 0, count: 1 },
      { id: 351, meta: 15, count: 5 })
  })
  const use = async key => {
    await page.keyboard.press(key)
    await frames(page, 3)
    await page.mouse.click(640, 360, { button: 'right' })
    await frames(page, 6)
  }
  const heard = () => page.evaluate(() => window.farmSounds)
  await use('Digit1')
  await expect.poll(heard).toEqual([6480])
  await use('Digit1')
  await use('Digit2')
  // The terrain records ripe wheat as state 59. Compare its
  // position across saves independently of the sound and item counters.
  const ripeWheat = terrain => {
    const cells = []
    for (const { chunkX, chunkZ, index, state } of terrainEdits(terrain)) {
      if (state === 59) cells.push([chunkX, chunkZ, index])
    }
    expect(cells).toHaveLength(1)
    return cells[0]
  }
  // Wheat grows two to five stages at a time. Even the slowest rolls
  // reach stage seven in four uses. A fifth use must do nothing.
  await use('Digit3')
  await expect.poll(heard).toEqual([6480, 7056])
  for (let i = 1; i < 4; i++) await use('Digit3')
  const before = await heard()
  await use('Digit3')
  await page.screenshot({ path: test.info().outputPath('ripe-wheat.png') })
  await saveAndLeave(page)
  const { info, terrain } = await savedWorld(page)
  const crop = ripeWheat(terrain)
  const used = info.explorer.journal.used[351]
  expect(used).toBeGreaterThanOrEqual(2)
  expect(used).toBeLessThanOrEqual(4)
  expect(before).toEqual([6480, ...Array(used).fill(7056)])
  expect(await heard()).toEqual(before)
  const remaining = { id: 351, meta: 15, count: 5 - used }
  const harvestBelt = [{ id: 290, meta: { equipment: 1 }, count: 1 }, null, remaining]
  expect(info.explorer.pack.items.belt.slice(0, 3)).toEqual(harvestBelt)
  expect(info.explorer.vitals.food).toBe(7)
  expect(info.explorer.vitals.exhaustion).toBeCloseTo(3.99)
  await page.reload()
  await screen(page, 'title')
  await page.mouse.click(640, 356)
  await screen(page, 'load')
  await page.mouse.click(...savedWorldRow)
  await screen(page, 'solo')
  await use('Digit3')
  expect(await heard()).toEqual([])
  await saveAndLeave(page)
  const saved = await savedWorld(page)
  expect(ripeWheat(saved.terrain)).toEqual(crop)
  const reloaded = saved.info.explorer
  expect(reloaded.pack.items.belt.slice(0, 3)).toEqual(harvestBelt)
  expect(reloaded.journal.used[351]).toBe(used)
})

test('a door sounds once on opening and closing, and stays silent on reload', async ({ page }) => {
  await page.addInitScript(() => {
    const start = AudioBufferSourceNode.prototype.start
    window.hinges = []
    AudioBufferSourceNode.prototype.start = function (...args) {
      const buffer = this.buffer
      if (buffer?.sampleRate === 24000 && [7560, 6048].includes(buffer.length) &&
          buffer.getChannelData(0).some(v => Math.abs(v) > 0.001)) {
        window.hinges.push(buffer.length)
      }
      return start.apply(this, args)
    }
  })
  await survivalFixture(page, info => {
    info.explorer.pack.items.belt[0] = { id: 324, count: 1, meta: 0 }
    // Aim across the hinge so the ray meets both panel orientations.
    Object.assign(info.player, { yaw: -0.18, pitch: -0.585 })
  })
  const hear = () => page.evaluate(() => window.hinges)
  const use = async () => {
    await page.mouse.click(640, 360, { button: 'right' })
    await frames(page, 5)
  }
  await use()
  expect(await hear()).toEqual([])
  await use()
  await page.screenshot({ path: test.info().outputPath('open-door.png') })
  await expect.poll(hear).toEqual([7560])
  await saveAndLeave(page)
  expect(await hear()).toEqual([7560])
  await page.reload()
  await screen(page, 'title')
  await page.mouse.click(640, 356)
  await screen(page, 'load')
  await page.mouse.click(...savedWorldRow)
  await screen(page, 'solo')
  await frames(page, 6)
  expect(await hear()).toEqual([])
  await use()
  await page.screenshot({ path: test.info().outputPath('closed-door.png') })
  await expect.poll(hear).toEqual([6048])
})

test('a tuned note sounds once per press and a tap plays the saved pitch', async ({ page }) => {
  await page.addInitScript(() => {
    const start = AudioBufferSourceNode.prototype.start
    window.workshopNotes = []
    AudioBufferSourceNode.prototype.start = function (...args) {
      // Single notes have a 300 ms envelope. Keep playback intact and
      // count positive crossings to measure the string's pitch.
      const buffer = this.buffer
      if (buffer?.sampleRate === 24000 && buffer.length === 7200) {
        const pcm = buffer.getChannelData(0)
        let cycles = 0
        for (let i = 1; i < pcm.length; i++) {
          if (pcm[i - 1] <= 0 && pcm[i] > 0) cycles++
        }
        window.workshopNotes.push(cycles)
      }
      return start.apply(this, args)
    }
  })
  await survivalFixture(page, info => {
    info.explorer.pack.items.belt[0] = { id: 25, count: 1, meta: 0 }
    info.player.pitch = -0.78
  })
  const click = async button => {
    await page.mouse.click(640, 360, { button })
    await frames(page, 4)
  }
  await click('right')
  await click('right')
  await expect.poll(() => page.evaluate(() => window.workshopNotes.length)).toBe(1)
  await page.screenshot({ path: test.info().outputPath('note.png') })
  await click('right')
  await expect.poll(() => page.evaluate(() => window.workshopNotes.length)).toBe(2)
  await click('left')
  await expect.poll(() => page.evaluate(() => window.workshopNotes.length)).toBe(3)
  const [first, second, tap] = await page.evaluate(() => window.workshopNotes)
  expect(first).toBeGreaterThan(0)
  expect(second).toBeGreaterThan(first)
  expect(tap).toBe(second)
  await saveAndLeave(page)
  const { info } = await savedWorld(page)
  expect(info.life.machines.nodes.filter(([, n]) => n.id === 25).map(([, n]) => n.setting)).toEqual([2])
})

test('horse gear, seat and steering survive an IndexedDB restart', async ({ page }) => {
  const form = { Horse: { color: 'Creamy', marking: 'Stockings' } }
  const saddle = { id: 329, count: 1, meta: 0 }
  const armor = { id: 512, count: 1, meta: { horse_item: 0x246fd7 } }
  let id
  await survivalFixture(page, ({ player, life, explorer }) => {
    const [x, y, z] = player.feet
    Object.assign(life.rules, { spawn_animals: false, spawn_monsters: false })
    id = ++life.next_id
    life.entities.push({
      id, at: [x, y, z], form, kit: 0, body: { Creature: 'Horse' }, age: 0, health: 28,
    })
    life.horses ??= {}
    life.horses[id] = {
      traits: { health: 28, speed: 0.22, jump: 0.65 },
      tack: { saddle: null, armor: null }, tamer: explorer.owner, temper: 60,
      threshold: null, wound: 0, seat: { owner: explorer.owner, last: life.time },
      motion: { vertical: 0, peak: null },
    }
    explorer.mount = { Horse: id }
    Object.assign(player, { feet: [x, y + 0.95, z], yaw: 0, pitch: -0.28, slot: 2, grounded: false })
    explorer.pack.items.belt[0] = saddle
    explorer.pack.items.belt[1] = armor
  })
  await page.keyboard.press('e')
  await screen(page, 'inventory')
  for (const [belt, slot] of [[0, 9], [1, 27]]) {
    await page.mouse.click(...workMenu.belt(belt))
    await frames(page)
    await page.mouse.click(...workMenu.at(16, slot))
    await frames(page)
  }
  await page.screenshot({ path: test.info().outputPath('horse-gear.png') })
  await page.keyboard.press('Escape')
  await screen(page, 'solo')
  await saveAndLeave(page)
  const before = (await savedWorld(page)).info
  expect(before.explorer.mount).toEqual({ Horse: id })
  expect(before.life.horses[id].tack).toEqual({ saddle, armor })
  expect(before.explorer.pack.items.belt.slice(0, 2)).toEqual([null, null])

  await reopenWorld(page)
  await page.keyboard.press('v')
  await page.keyboard.down('w')
  await frames(page, 10)
  await page.keyboard.up('w')
  await page.screenshot({ path: test.info().outputPath('horse-ride.png') })
  await page.keyboard.down('Shift')
  await frames(page, 4)
  await page.keyboard.up('Shift')
  await saveAndLeave(page)
  const after = (await savedWorld(page)).info
  expect(after.explorer.mount).toBeNull()
  expect(after.life.horses[id].seat).toBeNull()
  expect(after.life.horses[id].tack).toEqual({ saddle, armor })
  const horse = info => info.life.entities.find(e => e.id === id)
  for (const save of [before, after]) {
    expect(horse(save).form).toEqual(form)
  }
  expect(horse(after).at[2]).toBeLessThan(horse(before).at[2] - 0.1)
})

test('feed both chickens with seeds and save a new chick', async ({ page }) => {
  await survivalFixture(page, info => {
    const [x, y, z] = info.player.feet
    const angle = Math.atan(0.5)
    Object.assign(info.player, { yaw: -angle, pitch: -0.49, slot: 0 })
    info.explorer.pack.items.belt[0] = { id: 295, count: 3, meta: 0 }
    Object.assign(info.life.rules, { spawn_monsters: false, spawn_animals: false })
    for (const side of [-1, 1]) {
      info.life.entities.push({
        at: [x + side, y, z - 2], id: ++info.life.next_id, form: 'Natural', kit: 0,
        body: { Creature: 'Chicken' }, age: 0, health: 4,
      })
    }
  })
  const canvas = page.locator('#world')
  await page.mouse.click(340, 360, { button: 'right' })
  await expect(canvas).toHaveAttribute('aria-description', 'Fed · Ready to pair')
  // Turn from the chicken on the left to the one on the right using the
  // browser's unlocked-look fallback. Keep the same food and position.
  await page.keyboard.down('Alt')
  await page.mouse.move(782, 360)
  await page.keyboard.up('Alt')
  await frames(page, 4)
  await page.mouse.click(782, 360, { button: 'right' })
  await frames(page, 5)
  await page.screenshot({ path: test.info().outputPath('courtship.png') })
  await expect(canvas).toHaveAttribute('aria-description', 'New offspring', { timeout: 35000 })
  await page.screenshot({ path: test.info().outputPath('chick.png') })
  await saveAndLeave(page)
  const { info } = await savedWorld(page)
  const adults = info.life.entities.filter(e => e.body.Creature === 'Chicken')
  const chicks = info.life.entities.filter(e => e.body.Young === 'Chicken')
  expect(adults).toHaveLength(2)
  expect(chicks).toHaveLength(1)
  expect(info.explorer.pack.items.belt[0]).toEqual({ id: 295, count: 1, meta: 0 })
  expect(info.explorer.journal.used['295']).toBe(2)
  for (const parent of adults) {
    expect(info.life.environment.love[parent.id]).toBeUndefined()
    expect(info.life.environment.cooldown[parent.id]).toBeGreaterThan(info.life.time)
  }
})

test('trying to place a bed over a ledge explains the refusal and keeps the item', async ({ page }) => {
  await survivalFixture(page, info => {
    info.life.day_offset = 15500
    info.life.rules.spawn_monsters = false
    info.explorer.pack.items.belt[0] = { id: 355, count: 1, meta: 0 }
    // The north edge of this grass shelf drops by one under the head.
    info.player.feet = [-12.5, 81, 10.5]
    info.player.yaw = 0
    info.player.pitch = -0.78
  })
  const hint = 'Beds need two clear spaces on level ground'
  await page.mouse.click(640, 360, { button: 'right' })
  await expect(page.locator('#world')).toHaveAttribute('aria-description', hint)
  await expect(page.locator('#game-activity')).toHaveText(hint)
  await page.screenshot({ path: test.info().outputPath('ledge.png') })
  await saveAndLeave(page)
  const { info } = await savedWorld(page)
  expect(info.explorer.pack.items.belt[0]).toEqual({ id: 355, count: 1, meta: 0 })
  expect(info.explorer.journal.used['355']).toBeUndefined()
  expect(info.explorer.bed).toBeFalsy()
})

test('use a placed bed, wake early, then rest to dawn', async ({ page }) => {
  await survivalFixture(page, info => {
    info.life.day_offset = 15500
    info.life.rules.spawn_monsters = false
    info.explorer.pack.items.belt[0] = { id: 355, count: 1, meta: 0 }
    info.player.pitch = -0.78
  })
  const canvas = page.locator('#world')
  const use = async () => {
    await page.mouse.click(640, 360, { button: 'right' })
    await frames(page, 5)
  }
  const captureHint = page.locator('#capture')
  const resting = 'Resting · Right-click to wake'
  await use()
  await expect(captureHint).toBeVisible()
  await page.screenshot({ path: test.info().outputPath('evening.png') })
  await use()
  await expect(canvas).toHaveAttribute('aria-description', resting)
  await expect(page.locator('#game-activity')).toHaveText(resting)
  await expect(captureHint).toBeHidden()
  await use()
  await expect(canvas).not.toHaveAttribute('aria-description', resting)
  await expect(captureHint).toBeVisible()
  await use()
  await expect(canvas).toHaveAttribute('aria-description', resting)
  await expect(captureHint).toBeHidden()
  await frames(page, 16)
  await page.screenshot({ path: test.info().outputPath('resting.png') })
  await expect(canvas).not.toHaveAttribute('aria-description', resting, { timeout: 40000 })
  await frames(page, 40)
  await expect(captureHint).toBeVisible()
  await page.screenshot({ path: test.info().outputPath('daybreak.png') })
  await saveAndLeave(page)
  const { info } = await savedWorld(page)
  expect(info.explorer.pack.items.belt[0]).toBeNull()
  expect(info.explorer.bed).toHaveLength(3)
  expect(info.life.time + info.life.day_offset).toBeGreaterThanOrEqual(24000)
  expect(info.life.time + info.life.day_offset).toBeLessThan(30000)
})

test('stonecutter choices, full slab yields and the station survive an IndexedDB restart', async ({ page }) => {
  const saw = { id: 149, count: 1, meta: { material: 0 } }
  await survivalFixture(page, ({ player, explorer }) => {
    Object.assign(player, { pitch: -0.62, yaw: Math.atan(0.5), slot: 0 })
    explorer.pack.items.belt.splice(0, 2, { ...saw, count: 2 }, { id: 1, count: 3, meta: 0 })
  })
  const use = async () => {
    await page.mouse.click(640, 360, { button: 'right' })
    await frames(page, 7)
  }
  const quick = async (x, y) => {
    await page.keyboard.down('Shift')
    await page.mouse.click(x, y)
    await frames(page, 4)
    await page.keyboard.up('Shift')
  }
  const verify = async () => {
    await page.keyboard.press('e')
    await screen(page, 'solo')
    await saveAndLeave(page)
    const { explorer } = (await savedWorld(page)).info
    const { cursor, grid, items } = explorer.pack
    expect(cursor).toBeNull()
    expect(grid.slots.filter(Boolean)).toEqual([])
    expect(items.belt[0]).toEqual(saw)
    expect([...items.belt, ...items.bag].filter(Boolean)).toEqual([saw, { id: 44, count: 6, meta: 0 }])
    expect(explorer.journal.made['44']).toBe(6)
  }
  await page.screenshot({ path: test.info().outputPath('stonecutter-held.png') })
  await use()
  // The compositor can still show the prior frame after the simulation
  // accepts placement. Sample fresh frames without repeating the click.
  await expect.poll(async () => {
    const world = await page.screenshot({ path: test.info().outputPath('stonecutter-world.png') })
    // A fallback gray mesh has the right shape but loses the entire atlas row.
    // Check for the warm wood rails across the front of the placed base.
    return page.evaluate(async base64 => {
      const bytes = Uint8Array.from(atob(base64), c => c.charCodeAt(0))
      const image = await createImageBitmap(new Blob([bytes], { type: 'image/png' }))
      const ctx = new OffscreenCanvas(1280, 720).getContext('2d')
      ctx.drawImage(image, 0, 0, 1280, 720)
      image.close()
      const pixels = ctx.getImageData(598, 342, 150, 57).data
      let painted = 0
      for (let i = 0; i < pixels.length; i += 4) {
        if (pixels[i] > pixels[i + 1] + 22 && pixels[i + 1] > pixels[i + 2] + 5) painted++
      }
      return painted
    }, world.toString('base64'))
  }, { timeout: 30000 }).toBeGreaterThan(100)
  await use()
  await screen(page, 'inventory')
  await page.screenshot({ path: test.info().outputPath('stonecutter-open.png') })
  await quick(...workMenu.belt(1))
  await page.screenshot({ path: test.info().outputPath('stonecutter-choices.png') })
  await page.mouse.click(...workMenu.at(78, 9))
  await frames(page, 4)
  await page.screenshot({ path: test.info().outputPath('stonecutter-slab.png') })
  await quick(...workMenu.at(151, 27))
  await verify()
  await reopenWorld(page)
  await use()
  await screen(page, 'inventory')
  await verify()
})

// Seed 64 puts the south-facing stonecutter at (1, 80, -2). Generated
// liquids elsewhere keep flowing between saves. Check the work area,
// including the exact material and facing, on both sides of a reload.
function expectQuarryEdits(terrain, placedState) {
  const actual = []
  for (const { chunkX, chunkZ, index, state } of terrainEdits(terrain)) {
    const x = chunkX * 16 + index % 16
    const y = Math.floor(index / 256) - 64
    const z = chunkZ * 16 + Math.floor(index / 16) % 16
    if (x >= 0 && x <= 3 && z >= -3 && z <= 1 && Math.abs(y - 80) <= 1) {
      actual.push({ x, y, z, state })
    }
  }
  // A random tick can turn the covered grass under the cutter into dirt.
  const expected = []
  if (actual.some(({ x, y, z }) => x === 1 && y === 79 && z === -2)) {
    expected.push({ x: 1, y: 79, z: -2, state: 2 })
  }
  expected.push({ x: 1, y: 80, z: -2, state: 1615 })
  if (placedState !== undefined) expected.push({ x: 2, y: 80, z: 0, state: placedState })
  expect(actual).toEqual(expected)
}

test('cut, carry and place a cobblestone wall across IndexedDB restarts', async ({ page }) => {
  await survivalFixture(page, ({ player, explorer }) => {
    Object.assign(player, { pitch: -0.62, yaw: Math.atan(0.5), slot: 0 })
    explorer.pack.items.belt.splice(0, 2,
      { id: 149, count: 1, meta: { material: 0 } }, { id: 4, count: 2, meta: 0 })
  })
  const use = async () => {
    await page.mouse.click(640, 360, { button: 'right' })
    await frames(page, 7)
  }
  const quick = async (x, y) => {
    await page.keyboard.down('Shift')
    await page.mouse.click(x, y)
    await frames(page, 4)
    await page.keyboard.up('Shift')
  }
  await use()
  await use()
  await screen(page, 'inventory')
  await quick(...workMenu.belt(1))
  await page.mouse.click(...workMenu.at(96, 9))
  await frames(page, 4)
  await page.screenshot({ path: test.info().outputPath('wall-cut.png') })
  await quick(...workMenu.at(151, 27))
  await page.keyboard.press('e')
  await screen(page, 'solo')
  await saveAndLeave(page)
  const verify = async count => {
    const { info: { explorer }, terrain } = await savedWorld(page)
    const { cursor, grid, items } = explorer.pack
    expect(cursor).toBeNull()
    expect(grid.slots.filter(Boolean)).toEqual([])
    expect([...items.belt, ...items.bag].filter(Boolean)).toEqual([{ id: 150, count, meta: { material: 1 } }])
    expect(explorer.journal.made['150']).toBe(2)
    return terrain
  }
  expectQuarryEdits(await verify(2))
  await reopenWorld(page)
  await page.mouse.move(320, 360)
  await page.keyboard.down('Alt')
  await page.mouse.move(820, 360, { steps: 4 })
  await page.keyboard.up('Alt')
  await frames(page, 5)
  await page.screenshot({ path: test.info().outputPath('wall-held.png') })
  await use()
  await page.screenshot({ path: test.info().outputPath('wall-placed.png') })
  await saveAndLeave(page)
  expectQuarryEdits(await verify(1), 1618)
  await reopenWorld(page)
  await frames(page, 7)
  await page.screenshot({ path: test.info().outputPath('wall-reloaded.png') })
  await saveAndLeave(page)
  expectQuarryEdits(await verify(1), 1618)
})

for (const [finish, source, result, state, x, y, outputX] of [
  ['polished diorite stairs', [161, 1], [165, 4], 2229, 60, 27, 151],
  ['polished deepslate wall', [167, 0], [173, 3], 2362, 116, 45, 156],
  ['polished blackstone brick wall', [174, 3], [177, 1], 2589, 96, 45, 151],
]) {
  test('quarry cuts survive placement and reload for ' + finish, async ({ page }) => {
    const material = ([id, variant], count) => ({ id, count, meta: { material: variant } })
    await survivalFixture(page, ({ player, explorer }) => {
      Object.assign(player, { pitch: -0.62, yaw: Math.atan(0.5), slot: 0 })
      explorer.pack.items.belt.splice(0, 2, material([149, 0], 1), material(source, 2))
    })
    const use = async () => {
      await page.mouse.click(640, 360, { button: 'right' })
      await frames(page, 7)
    }
    const quick = async (x, y) => {
      await page.keyboard.down('Shift')
      await page.mouse.click(x, y)
      await frames(page, 4)
      await page.keyboard.up('Shift')
    }
    const verify = async count => {
      await saveAndLeave(page)
      const { info: { explorer }, terrain } = await savedWorld(page)
      const { cursor, grid, items } = explorer.pack
      expect(cursor).toBeNull()
      expect(grid.slots.filter(Boolean)).toEqual([])
      expect([...items.belt, ...items.bag].filter(Boolean)).toEqual([material(result, count)])
      expect(explorer.journal.made[result[0]]).toBe(2)
      return terrain
    }
    await use()
    await use()
    await screen(page, 'inventory')
    await quick(...workMenu.belt(1))
    // The deepslate wall is the seventeenth tile, in the last row.
    await page.mouse.click(...workMenu.at(x, y))
    await frames(page, 4)
    await page.screenshot({ path: test.info().outputPath('quarry-offer.png') })
    await quick(...workMenu.at(outputX, 27))
    await page.keyboard.press('e')
    await screen(page, 'solo')
    expectQuarryEdits(await verify(2))
    await reopenWorld(page)
    await page.mouse.move(320, 360)
    await page.keyboard.down('Alt')
    await page.mouse.move(820, 360, { steps: 4 })
    await page.keyboard.up('Alt')
    await frames(page, 5)
    await page.screenshot({ path: test.info().outputPath('quarry-held.png') })
    await use()
    expectQuarryEdits(await verify(1), state)
    await reopenWorld(page)
    await frames(page, 7)
    await page.screenshot({ path: test.info().outputPath('quarry-placed.png') })
    expectQuarryEdits(await verify(1), state)
  })
}

for (const [piece, id, kind, hinge] of [
  ['spruce fence', 85, 1, false],
  ['cherry door', 324, 7, true],
  ['bamboo gate', 107, 12, true],
  ['warped trapdoor', 96, 11, true],
  ['bamboo mosaic stairs', 141, 13, false],
]) {
  test('wood joinery places and reloads a ' + piece, async ({ page }) => {
    const stack = count => ({ id, meta: { material: kind }, count })
    await survivalFixture(page, ({ player, explorer }) => {
      // Aim through the gate's bottom rail, above the gap between the feet.
      Object.assign(player, { pitch: id === 107 ? -0.54 : -0.62, yaw: Math.atan(0.5), slot: 0 })
      explorer.pack.items.belt[0] = stack(2)
    })
    const use = async () => {
      await page.mouse.click(640, 360, { button: 'right' })
      await frames(page, 7)
    }
    const verify = async () => {
      await saveAndLeave(page)
      const { info: { explorer }, terrain } = await savedWorld(page)
      expect(explorer.pack.items.belt[0]).toEqual(stack(1))
      // Compare the target and eight neighbors in the save. Random ticks can change
      // distant foliage between the two saves.
      const cells = []
      for (const { chunkX, chunkZ, index, state } of terrainEdits(terrain)) {
        if (chunkX !== 0 || chunkZ !== -1) continue
        if (index % 16 <= 2 && index % 256 >= 13 * 16) {
          expect(index % 256).toBe(14 * 16 + 1)
          expect(state).toBeGreaterThan(0)
          cells.push([index, state])
        }
      }
      expect(cells).toHaveLength(id === 324 ? 2 : 1)
      return cells
    }
    await use()
    await page.screenshot({ path: test.info().outputPath('placed.png') })
    let state = await verify()
    await reopenWorld(page)
    await frames(page, 7)
    if (hinge) {
      await use()
      await page.screenshot({ path: test.info().outputPath('open.png') })
      const opened = await verify()
      expect(opened).not.toEqual(state)
      state = opened
      await reopenWorld(page)
      await frames(page, 7)
    }
    await page.screenshot({ path: test.info().outputPath('reloaded.png') })
    expect(await verify()).toEqual(state)
  })
}

for (const [food, portions] of [[18, 1], [12, 2]]) {
  test('lush caves keep each garden stack, litter layers and glow berry meals at hunger ' + food, async ({ page }) => {
    const stack = (id, count) => ({ id, meta: { material: 0 }, count })
    const samples = Array.from({ length: 20 }, (_, n) => stack(182 + n, 1))
    await survivalFixture(page, ({ player, explorer, life }) => {
      Object.assign(player, { pitch: -0.62, yaw: Math.atan(0.5), slot: 0 })
      Object.assign(life.rules, { spawn_animals: false, spawn_monsters: false })
      Object.assign(explorer.vitals, { food, saturation: 0, exhaustion: 0 })
      const { belt, bag } = explorer.pack.items
      belt[0] = stack(198, 5)
      belt[1] = stack(199, 2)
      bag.splice(0, samples.length, ...samples)
    })
    const addPair = async () => {
      for (let n = 0; n < 2; n++) {
        await page.mouse.click(640, 360, { button: 'right' })
        await frames(page, 7)
      }
    }
    const savePile = async (layers, eaten) => {
      await saveAndLeave(page)
      const { info: { explorer }, terrain } = await savedWorld(page)
      const { belt, bag } = explorer.pack.items
      expect(bag.slice(0, samples.length)).toEqual(samples)
      expect(belt[0]).toEqual(stack(198, 5 - layers))
      const used = eaten ? portions : 0
      expect(belt[1]).toEqual(used === 2 ? null : stack(199, 2 - used))
      expect(explorer.journal.used[199] ?? 0).toBe(used)
      expect(explorer.journal.used[198]).toBe(layers)
      expect(explorer.vitals.food).toBe(food + used * 2)
      const cells = []
      for (const { chunkX, chunkZ, index, state } of terrainEdits(terrain)) {
        if (chunkX !== 0 || chunkZ !== -1) continue
        if (index % 256 === 14 * 16 + 1) cells.push([index, state])
      }
      expect(cells).toHaveLength(1)
      // The four facings for the second and fourth layers start at states 4093 and 4101.
      const facing = cells[0][1] - (layers === 2 ? 4093 : 4101)
      expect(facing).toBeGreaterThanOrEqual(0)
      expect(facing).toBeLessThan(4)
      return [cells[0][0], facing]
    }
    await addPair()
    const start = await savePile(2, false)
    await reopenWorld(page)
    await frames(page, 5)
    await addPair()
    await page.keyboard.press('2')
    await frames(page, 4)
    const canvas = page.locator('#world')
    // A held shortcut repeats until the stack is empty or hunger reaches 20.
    await page.keyboard.down('f')
    await expect(canvas).toHaveAttribute('aria-description', 'Eating')
    await expect(canvas).not.toHaveAttribute('aria-description', 'Eating', { timeout: softwareGPU ? 90000 : 20000 })
    await page.keyboard.up('f')
    expect(await savePile(4, true)).toEqual(start)
    await reopenWorld(page)
    await frames(page, 7)
    await page.screenshot({ path: test.info().outputPath('garden-reloaded.png') })
    expect(await savePile(4, true)).toEqual(start)
  })
}

for (const [piece, id, meta, bodies, strength] of [
  ['cherry button', 206, 7, 0, 15],
  ['bamboo pressure plate', 72, 12, 1, 15],
  ['heavy weighted pressure plate', 208, 0, 11, 2],
]) {
  test('switches retain the placement and timer of a ' + piece, async ({ page }) => {
    const stack = count => ({ id, meta: { material: meta }, count })
    await survivalFixture(page, ({ player, explorer, life }) => {
      Object.assign(player, { pitch: -0.61, yaw: Math.atan(0.5), slot: 0 })
      explorer.pack.items.belt[0] = stack(2)
      Object.assign(life.rules, { spawn_monsters: false, spawn_animals: false })
      // Full stacks cannot merge. Eleven bodies weigh two on iron.
      const [x, y, z] = player.feet
      for (let i = 0; i < bodies; i++) {
        life.entities.push({
          at: [x + 1, y, z - 2], id: ++life.next_id, form: 'Natural', kit: 0,
          health: 1, age: 0,
          body: { Drop: { id: 4, meta: 0, count: 64 } },
        })
      }
    })
    const use = async () => {
      await page.mouse.click(640, 360, { button: 'right' })
      // Five draws at 144 Hz can finish before a single 20 Hz tick.
      // Let the server consume the press before pausing to inspect the save.
      await Promise.all([frames(page, 5), page.waitForTimeout(100)])
    }
    const verify = async power => {
      await saveAndLeave(page)
      const { info: { life, explorer }, terrain } = await savedWorld(page)
      expect(explorer.pack.items.belt[0]).toEqual(stack(1))
      const entries = life.machines.nodes.filter(([[x, , z]]) => x === 1 && z === -2)
      expect(entries).toHaveLength(1)
      const [[[x, y, z], node]] = entries
      expect(node.id).toBe(id === 206 ? 77 : 72)
      expect(node.attachment).toEqual([0, -1, 0])
      expect(node.signal).toBe(power)
      expect(node.manual).toBe(power > 0)
      if (power) {
        expect(node.pending[0]).toBeGreaterThan(life.time)
        expect(node.pending[0] - life.time).toBeLessThanOrEqual(id === 206 ? 30 : id === 72 ? 20 : 10)
        expect(node.pending[1]).toBe(id === 208 ? bodies : 0)
      } else {
        expect(node.pending).toBeNull()
      }
      const cells = []
      for (const { chunkX, chunkZ, index, state } of terrainEdits(terrain)) {
        if (chunkX !== 0 || chunkZ !== -1) continue
        if (index % 16 <= 2 && index % 256 >= 13 * 16) {
          expect(index).toBe(((y + 64) * 16 + z + 16) * 16 + x)
          cells.push(state)
        }
      }
      expect(cells).toHaveLength(1)
      expect(cells[0]).toBeGreaterThan(0)
      return cells[0]
    }
    await use()
    await page.screenshot({ path: test.info().outputPath('placed.png') })
    const original = await verify(bodies ? strength : 0)
    await reopenWorld(page)
    if (id === 206) {
      await use()
      expect(await verify(strength)).not.toBe(original)
      await reopenWorld(page)
    }
    // Cross the saved deadline so a released button and a plate held by
    // surviving drops are both observed after the next simulation sample.
    await Promise.all([frames(page, 40), page.waitForTimeout(1800)])
    await page.screenshot({ path: test.info().outputPath('resumed.png') })
    expect(await verify(bodies ? strength : 0)).toBe(original)
  })
}
