// Run under the GPU queue against a locally served browser build. Screenshots
// stay in memory. Only the composited pixels can confirm what the player saw.
import { createRequire } from 'node:module'
import { savedWorldRow } from './menu.mjs'

const viewport = { width: 1280, height: 720 }
const seed = 64

// One-based slot numbers here and in the report, as on the keyboard.
export function checkFrame(rgb, expected) {
  if (rgb.length !== viewport.width * viewport.height * 3) throw Error('Expected a 1280x720 RGB frame')
  const at = (x, y) => (y * viewport.width + x) * 3
  function near(x, y, r, g, b) {
    const i = at(x, y)
    return Math.abs(rgb[i] - r) <= 4 && Math.abs(rgb[i + 1] - g) <= 4 && Math.abs(rgb[i + 2] - b) <= 4
  }

  // Nine touching 54px wells, with a three-pixel bevel and an inner
  // selection outline. Check all four edges so partial frames fail.
  const rows = [], highlights = []
  const gold = (x, y) => near(x, y, 255, 232, 148)
  for (let y = 310; y < 610; y++) {
    let wells = 0
    for (let x = 397; x < 883; x += 54) {
      if (!near(x + 27, y, 55, 55, 55) || near(x + 27, y - 1, 55, 55, 55)) continue
      if (near(x + 27, y + 52, 255, 255, 255) && near(x + 27, y + 27, 139, 139, 139)) wells++
      if (!gold(x + 27, y + 4) || !gold(x + 27, y + 49)) continue
      let edges = 0
      for (let d = 6; d < 48; d++) {
        if (gold(x + d, y + 4) && gold(x + d, y + 49) && gold(x + 4, y + d) && gold(x + 49, y + d)) edges++
      }
      if (edges >= 38) highlights.push([x, y])
    }
    if (wells >= 7) rows.push(y)
  }
  if (expected === 'inventory') {
    const [first, second, third, belt] = rows
    if (rows.length !== 4 || second - first !== 54 || third - second !== 54 ||
        belt - third !== 66 || highlights.length !== 1 || highlights[0][0] !== 613 || highlights[0][1] !== belt ||
        !near(640, belt + 27, 139, 139, 139)) {
      throw Error('Expected inventory grid and only belt slot 5 selected: ' + JSON.stringify({ rows, highlights }))
    }
    return expected
  }
  if (rows.length || highlights.length) throw Error('Inventory still visible in play: ' + JSON.stringify({ rows, highlights }))

  // Require local contrast across the lower world on each side. A sky
  // gradient can contain many colors but has no horizontal texture.
  for (const left of [80, 800]) {
    const colors = new Set()
    let textured = 0
    for (let y = 400; y < 560; y += 8) {
      let changes = 0
      for (let x = left; x < left + 395; x += 5) {
        const i = at(x, y), j = at(x + 5, y)
        colors.add(rgb.readUIntBE(i, 3))
        if (Math.abs(rgb[i] - rgb[j]) + Math.abs(rgb[i + 1] - rgb[j + 1]) +
            Math.abs(rgb[i + 2] - rgb[j + 2]) >= 18) changes++
      }
      if (changes >= 6) textured++
    }
    if (colors.size <= 16 || textured < 8) {
      throw Error('Blank terrain at x=' + left + ', colors=' + colors.size + ', textured rows=' + textured)
    }
  }

  // At 1x scale, survival_ui/belt.rs raises the selected 56px slot
  // by a 3px rim. Require its light and shadow on all four edges.
  const slots = []
  for (let i = 0; i < 9; i++) {
    const x = 385 + i * 56
    let edges = 0
    for (let d = 8; d < 54; d++) {
      if (near(x + d, 655, 255, 248, 220) && near(x, 655 + d, 255, 248, 220) &&
          near(x + d, 717, 151, 143, 126) && near(x + 62, 655 + d, 151, 143, 126)) edges++
    }
    if (edges >= 36) slots.push(i + 1)
  }
  if (slots.length !== 1 || slots[0] !== expected) {
    const x = 385 + (expected - 1) * 56
    const samples = [[x + 28, 655], [x, 682], [x + 28, 717], [x + 62, 682]]
      .map(([x, y]) => rgb.toString('hex', at(x, y), at(x, y) + 3))
    throw Error('Expected hotbar slot ' + expected + ', found ' + JSON.stringify(slots) + ', edge colors ' + samples)
  }
  return slots[0]
}

// A golden apple adds a row of hearts and a timer above the belt. On
// short touch screens the two-line Drink hint must move above the sight.
export function checkDrink(rgb, stage = 'absorption') {
  if (rgb.length !== 320 * 240 * 3) throw Error('Expected a 320×240 RGB frame')
  const count = (x, y, w, h, match) => {
    let hits = 0
    for (let row = y; row < y + h; row++) {
      for (let i = (row * 320 + x) * 3, end = i + 3 * w; i < end; i += 3) {
        if (match(rgb[i], rgb[i + 1], rgb[i + 2])) hits++
      }
    }
    return hits
  }
  const ink = (r, g, b) => r > 170 && g > 160 && b > 132 && r > b && r - b < 60
  const dark = (r, g, b) => Math.max(r, g, b) < 95
  // Classic splits the same gold fill between a bright face and an amber
  // shadow. A half heart can fill 25 pixels on the left alone.
  const gold = (r, g, b) => (r > 220 && g > 150 && g < 230 && b < 100) ||
    (r > 205 && r < 225 && g > 125 && g < 145 && b < 36)
  for (const x of [6, 18]) {
    if (count(x, 164, 11, 12, gold) < 25 || count(x + 7, 164, 4, 12, gold) < 6) {
      throw Error('Missing absorption heart')
    }
  }
  for (const x of [128, 160]) {
    if (count(x, 148, 32, 14, ink) < 15 || count(x, 148, 32, 14, dark) < 210) {
      throw Error('Obscured absorption timer')
    }
  }
  const award = stage === 'pack'
  if (stage !== 'absorption') {
    // The omen strip, a real pack award and the renewed action hint have
    // separate rows. The first drink itself must leave the award row clear.
    const light = (r, g, b) => r > 136 && g > 145 && b > 150 && Math.abs(r - b) < 45
    for (const x of [8, 104]) {
      if (count(x, 49, 52, 12, light) < 20 || count(x, 49, 52, 12, dark) < 180) {
        throw Error('Missing omen timer')
      }
    }
    const halves = [132, 160].map(x =>
      count(x, 63, 28, 13, light) >= 14 && count(x, 63, 28, 13, dark) >= 145)
    if (award && !halves.every(Boolean)) throw Error('Hidden pack achievement')
    if (!award && halves.every(Boolean)) throw Error('Unexpected first drink banner')
  }
  // The renewed hint uses a narrower panel while sharing space with the award.
  const [left, width, height] = award ? [114, 90, 12] : [108, 100, 13]
  for (const y of award ? [88, 100] : [82, 95]) {
    if (count(left, y, width, height, ink) < 18 || count(left, y, width, height, dark) < 650) {
      throw Error('Missing Drink hint above sight')
    }
  }
  return stage
}


// The saved bit alone cannot prove the player saw a completed row, or
// that the filter left the remaining goals and controls within reach.
export function checkJournal(rgb, hidden, paths = false) {
  if (rgb.length !== viewport.width * viewport.height * 3) throw Error('Expected a 1280x720 journal')
  const pixels = (x, y, width, height, match) => {
    let hits = 0
    for (let row = y; row < y + height; row++) {
      for (let i = (row * viewport.width + x) * 3, end = i + 3 * width; i < end; i += 3) {
        if (match(rgb[i], rgb[i + 1], rgb[i + 2])) hits++
      }
    }
    return hits
  }
  // The stone menu uses white and light gray for controls. The goal
  // captions retain the warmer paper color, or green after completion.
  const control = (r, g, b) => Math.min(r, g, b) > 192 && Math.max(r, g, b) - Math.min(r, g, b) <= 7
  const paper = (r, g, b) => r > 198 && g > 186 && b > 153 && r > b
  const green = (r, g, b) => r > 80 && g > 165 && b > 80 && Math.abs(r - b) < 25 && g > r + 48
  if (pixels(402, 27, 200, 38, control) < 650 || pixels(645, 72, 68, 40, control) < 70 ||
      pixels(401, 116, 158, 35, control) < 210 || pixels(584, 116, 140, 35, control) < 260) {
    throw Error('Missing journal heading, controls or completion count')
  }
  // Keep the text samples clear of the artwork, the next row and the scrollbar.
  const completed = pixels(455, 176, 248, 26, green)
  const child = paths && !hidden
  const x = child ? 443 : 423, y = hidden ? 178 : 205
  const next = pixels(x + 32, y - 2, 125, 26, paper)
  if (hidden ? completed > 5 : completed < 400) throw Error('Unexpected completed pack row')
  if (next < 135) throw Error('Missing next journal goal')
  // Both the bundle and oak log have brown pixels inside their 24px
  // frames. A bare frame or a sprite without its backing must fail.
  const gray = level => (r, g, b) => Math.max(Math.abs(r - level), Math.abs(g - level), Math.abs(b - level)) <= 4
  const done = (r, g, b) => Math.abs(r - 54) <= 4 && Math.abs(g - 85) <= 4 && Math.abs(b - 42) <= 4
  const brown = (r, g, b) => r > 70 && r > g + 9 && g > b + 8
  const badge = (x, y, fill) => pixels(x, y, 24, 24, gray(139)) >= 50 &&
    pixels(x + 2, y + 2, 20, 20, fill) >= 110 && pixels(x + 4, y + 4, 16, 16, brown) >= 40
  if (!hidden && !badge(423, 178, done)) throw Error('Missing completed pack badge')
  if (!badge(x, y, gray(55))) throw Error('Missing log badge')
  if (child && (pixels(433, 202, 4, 15, gray(110)) < 18 || pixels(436, 215, 7, 4, gray(110)) < 8)) {
    throw Error('Missing journal path')
  }
  return hidden ? 'unfinished' : 'completed'
}

async function savedSlot(page, afterDrink) {
  const { terrain, mode, slot } = await page.evaluate(async checkBottle => {
    const request = op => new Promise((resolve, reject) => {
      op.onsuccess = () => resolve(op.result)
      op.onerror = () => reject(op.error)
    })
    const db = await request(indexedDB.open('rustcraft'))
    try {
      const rows = await request(db.transaction('worlds').objectStore('worlds').getAll())
      if (rows.length !== 1) throw Error('Expected exactly one saved world')
      const { terrain, info } = JSON.parse(rows[0].data)
      const { earned } = info.explorer.journal
      if (!(earned & 1) || Boolean(earned & (1 << 28)) !== checkBottle) {
        throw Error('Unexpected pack or first drink achievement in the save')
      }
      if (checkBottle) {
        const belt = info.explorer.pack.items.belt
        if (belt[1] !== null || belt[2]?.id !== 677 || belt[2].count !== 1 || belt[2].meta?.material !== 4 ||
            info.explorer.journal.used['677'] !== 1) throw Error('Expected exactly one drink')
      }
      return { terrain: terrain.slice(0, 32), mode: info.explorer.mode, slot: info.player.slot }
    } finally {
      db.close()
    }
  }, afterDrink)
  // voxel/src/save.rs stores the seed after the magic, format and generator.
  const header = Buffer.from(terrain, 'base64')
  if (mode !== 'Survival' || header.readUInt16LE(8) !== 3 || header.readBigUInt64LE(12) !== BigInt(seed)) {
    throw Error('Expected a Survival world with seed ' + seed)
  }
  return slot + 1
}

async function exercise(page, url, sharp, linux) {
  const settle = () => page.evaluate(() => new Promise(resolve => {
    let remaining = 8
    const frame = () => --remaining ? requestAnimationFrame(frame) : resolve()
    requestAnimationFrame(frame)
  }))
  async function screen(name) {
    await page.locator('#world[data-screen="' + name + '"]').waitFor()
    await settle()
  }
  async function rendered(stage, expected) {
    await screen(expected === 'inventory' ? 'inventory' : 'solo')
    const { data, info } = await sharp(await page.screenshot()).removeAlpha().raw().toBuffer({ resolveWithObject: true })
    if (info.width !== viewport.width || info.height !== viewport.height) throw Error('Unexpected viewport')
    try {
      return checkFrame(data, expected)
    } catch (error) {
      throw Error(stage + ': ' + error.message)
    }
  }
  const journal = []
  async function save(expected, afterDrink = false) {
    await page.keyboard.press('Escape')
    await screen('paused')
    if (expected === 5) {
      await page.mouse.click(548, 370)
      async function rows(hidden, paths) {
        await page.mouse.move(935, 250)
        await settle()
        const rgb = await sharp(await page.screenshot()).removeAlpha().raw().toBuffer()
        return checkJournal(rgb, hidden, paths)
      }
      journal.push(await rows(false, false))
      await page.mouse.click(750, 132)
      await rows(false, true)
      // Hide the completed parent and keep its unfinished child at the root.
      await page.mouse.click(575, 132)
      journal.push(await rows(true, true))
      await page.keyboard.press('Escape')
      await screen('paused')
    }
    await page.mouse.click(640, 450)
    await screen('title')
    const slot = await savedSlot(page, afterDrink)
    if (slot !== expected) throw Error('Expected saved slot ' + expected + ', found ' + slot)
    return slot
  }

  const response = await page.goto(new URL('/play/', url).href)
  if (!response?.ok()) throw Error('Could not load the local game')
  await screen('title')
  await page.mouse.click(640, 306)
  await screen('new')
  await page.mouse.click(568, 346)
  await page.keyboard.type(String(seed))
  await settle()
  await page.mouse.click(750, 512)
  const initial = await rendered('initial', 1)
  await page.keyboard.press('Digit5')
  const selected = await rendered('selected', 5)
  await page.keyboard.press('e')
  const overlay = await rendered('overlay', 'inventory')
  await page.keyboard.press('e')
  const closed = await rendered('closed', 5)
  // Opening directly returns to the world. Opening from Pause below
  // should instead return to that menu, with the pointer still free.
  await page.keyboard.press('l')
  await screen('paused')
  checkJournal(await sharp(await page.screenshot()).removeAlpha().raw().toBuffer(), false)
  await page.keyboard.press('l')
  await rendered('journal closed', 5)
  const saved = await save(5)

  await page.reload()
  await screen('title')
  await page.mouse.click(640, 356)
  await screen('load')
  await page.mouse.click(...savedWorldRow)
  const restored = await rendered('restored', 5)
  await page.mouse.wheel(0, 120)
  const scrolled = await rendered('scrolled', 6)
  const resaved = await save(6)
  // Keep the real seed, terrain and checkpoint. Select a different slot on
  // touch while a golden apple's timer and extra row of hearts are visible.
  await page.evaluate(async () => {
    const request = op => new Promise((resolve, reject) => {
      op.onsuccess = () => resolve(op.result)
      op.onerror = () => reject(op.error)
    })
    const db = await request(indexedDB.open('rustcraft'))
    try {
      const tx = db.transaction('worlds', 'readwrite')
      const store = tx.objectStore('worlds')
      const [row] = await request(store.getAll())
      // Preserve exact Rust time, ID and RNG fields when editing the save.
      const world = JSON.parse(row.data, (_, v, context) =>
        Number.isInteger(v) && !Number.isSafeInteger(v) && /^-?\d+$/.test(context.source)
          ? JSON.rawJSON(context.source) : v)
      const { explorer, player } = world.info
      player.pitch = 0.9
      // The two desktop saves already proved the pack award persisted.
      // Leave it unearned for the touch player to trigger on demand.
      explorer.journal.earned &= ~1
      // Separate slots stop repeat-use and provide a second action prompt.
      explorer.pack.items.belt[1] = { id: 677, count: 1, meta: { material: 4 } }
      explorer.pack.items.belt[2] = { id: 677, count: 1, meta: { material: 4 } }
      explorer.gear.absorption = { points: 4, ticks: 0, regular_ticks: 2000 }
      const life = world.info.life
      life.relics ??= { waves: [], eggs: [], claims: [], vaults: [] }
      life.relics.omens = { [explorer.owner]: { bad_until: [0, 0, 0, 0, life.time + 119960], trial_until: life.time + 89960 } }
      store.put({ ...row, data: JSON.stringify(world) })
      await new Promise((resolve, reject) => {
        tx.oncomplete = resolve
        tx.onabort = () => reject(tx.error)
      })
    } finally {
      db.close()
    }
  })
  await page.reload()
  await screen('title')
  await page.mouse.click(640, 356)
  await screen('load')
  await page.mouse.click(...savedWorldRow)
  await screen('solo')
  await page.setViewportSize({ width: 844, height: 390 })
  await settle()
  await page.touchscreen.tap(422, 195)
  await page.setViewportSize({ width: 320, height: 240 })
  await settle()
  const use = page.locator('#touch [data-action=consume]')
  if (await use.isVisible()) throw Error('Unexpected action on empty slot')
  await page.getByRole('button', { name: 'Hotbar slot 2' }).tap()
  await settle()
  if (!await use.isVisible() || await use.textContent() !== 'Drink') throw Error('Missing Drink action')
  const compact = await sharp(await page.screenshot({ scale: 'css' })).removeAlpha().raw().toBuffer()
  const timer = checkDrink(compact)
  const session = await page.context().newCDPSession(page)
  const box = await use.boundingBox()
  // SwiftShader can take several seconds to present one frame. Bound the
  // WebAssembly clock for this timed notice only. Keep the real input,
  // browser animation frames, pixels, and wall-clock timeouts.
  if (linux) await page.evaluate(() => {
    let elapsed = performance.now()
    let last = elapsed
    performance.now = () => elapsed
    const tick = time => {
      if (!Object.hasOwn(performance, 'now')) return
      elapsed += Math.min(100, Math.max(0, time - last))
      last = time
      requestAnimationFrame(tick)
    }
    requestAnimationFrame(tick)
  })
  await session.send('Input.dispatchTouchEvent', {
    type: 'touchStart', touchPoints: [{ x: box.x + box.width / 2, y: box.y + box.height / 2 }],
  })
  await page.locator('#world[aria-description="Drink finished"]').waitFor()
  await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
  await page.getByRole('button', { name: 'Hotbar slot 3' }).tap()
  await page.locator('#world:not([aria-description])').waitFor()
  await settle()
  if (!await use.isVisible() || await use.textContent() !== 'Drink') throw Error('Missing second Drink action')
  const after = await sharp(await page.screenshot({ scale: 'css' })).removeAlpha().raw().toBuffer()
  const intro = checkDrink(after, 'quiet')
  await page.getByRole('button', { name: 'Inventory' }).tap()
  await screen('inventory')
  await page.keyboard.press('Escape')
  await screen('solo')
  const notice = await sharp(await page.screenshot({ scale: 'css' })).removeAlpha().raw().toBuffer()
  if (linux) await page.evaluate(() => { delete performance.now })
  const award = checkDrink(notice, 'pack')
  await page.setViewportSize(viewport)
  await settle()
  const drink = await save(3, true)

  return { timer, intro, award, drink, seed, initial, selected, overlay, closed, journal, saved, restored, scrolled, resaved }
}

async function run(args) {
  if (!/^\d+$/.test(process.env.RUSTCRAFT_GPU_TICKET)) throw Error('Client requires the shared GPU queue')
  if (args.length !== 1) throw Error('Usage: node scripts/gameqa/client.mjs URL')
  const url = new URL(args[0])
  if (url.protocol !== 'http:' || !['127.0.0.1', 'localhost', '[::1]'].includes(url.hostname)) {
    throw Error('Expected a local HTTP game server')
  }
  const require = createRequire(new URL('../../site/package.json', import.meta.url))
  const { chromium } = require('@playwright/test')
  const sharp = require('sharp')
  // Match site/tests/game.spec.js so WebGPU and the compositor share a backend.
  const mac = process.platform === 'darwin'
  const linux = process.platform === 'linux'
  const browser = await chromium.launch({
    ...(mac ? { channel: 'chromium' } : {}),
    args: [
      '--enable-unsafe-webgpu',
      ...(mac ? ['--use-angle=metal'] : ['--enable-unsafe-swiftshader', '--use-angle=swiftshader']),
      ...(linux ? ['--enable-features=Vulkan,SkiaGraphite', '--enable-skia-graphite', '--skia-graphite-backend=dawn-vulkan'] : []),
    ],
  })
  let timer
  try {
    const page = await browser.newPage({ viewport, deviceScaleFactor: 1, hasTouch: true })
    page.setDefaultTimeout(linux ? 120000 : 30000)
    const failure = new Promise((_, reject) => {
      timer = setTimeout(() => reject(Error('Client timed out')), linux ? 900000 : 120000)
      page.on('pageerror', reject)
      page.on('console', message => {
        if (message.type() !== 'error') return
        const source = message.location().url
        // Chromium requests this even on a local build without an icon.
        if (source === url.origin + '/favicon.ico' && message.text().startsWith('Failed to load resource:') &&
            message.text().includes('404')) return
        reject(Error(message.text() + ' ' + source))
      })
    })
    return await Promise.race([failure, exercise(page, url, sharp, linux)])
  } finally {
    clearTimeout(timer)
    await browser.close()
  }
}

if (import.meta.main) {
  try {
    const observations = await run(process.argv.slice(2))
    console.log(JSON.stringify({ case: 'client', ok: true, observations }))
  } catch (error) {
    console.log(JSON.stringify({ case: 'client', ok: false, error: String(error.message).slice(0, 320) }))
    process.exitCode = 1
  }
}
