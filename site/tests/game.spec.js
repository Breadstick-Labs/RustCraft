import { test, expect } from '@playwright/test'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs'

const live = process.env.RUSTCRAFT_TEST_URL
test.skip(!live && !existsSync('dist/play/engine/rustcraft_bg.wasm'), 'Build the browser engine first')
test.use({
  viewport: { width: 1280, height: 720 },
  launchOptions: {
    // On headless Linux, put the WebGPU canvas and the compositor on the
    // same software backend. Otherwise a game can run behind a blank page.
    args: [
      '--enable-unsafe-webgpu', '--enable-unsafe-swiftshader', '--use-angle=swiftshader',
      ...(process.platform === 'linux' ? [
        '--enable-features=Vulkan,SkiaGraphite', '--enable-skia-graphite',
        '--skia-graphite-backend=dawn-vulkan',
      ] : []),
    ],
  },
})
test.beforeEach(async ({ page }) => {
  test.setTimeout(120000)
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
async function expectRenderedWorld(page) {
  const frame = await page.screenshot({ clip: { x: 80, y: 160, width: 1120, height: 400 } })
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

async function savedWorld(page) {
  return page.evaluate(async () => {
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
      return JSON.parse(rows[0].data)
    } finally {
      db.close()
    }
  })
}

test('solo world saves a changed hotbar and reloads into playable terrain', async ({ page }) => {
  const errors = []
  page.on('pageerror', error => errors.push(error.message))
  await page.goto('/')
  await page.getByRole('link', { name: 'Play in browser' }).click()
  await screen(page, 'title')
  await expect(page.locator('main')).toBeHidden()
  await page.mouse.click(640, 306)
  await screen(page, 'new')
  await page.mouse.click(750, 493)
  await screen(page, 'solo')
  await expectRenderedWorld(page)
  expect((await savedWorld(page)).info.player.slot).toBe(0)
  await page.keyboard.press('3')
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
  await page.mouse.click(552, 354)
  await screen(page, 'solo')
  await page.keyboard.press('e')
  await screen(page, 'inventory')
  expect(errors).toEqual([])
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
  await page.mouse.click(750, 496)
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
  await page.mouse.click(640, 450)
  await screen(page, 'title')
  const saved = await savedWorld(page)
  expect(saved.info.player.pitch).toBeLessThan(initial.info.player.pitch - 0.5)
  expect(saved.terrain.length).toBeGreaterThan(initial.terrain.length)
})

test('a browser joins a private dedicated server with its invite and receives game frames', async ({ page, context, baseURL }) => {
  const executable = '../target/desktop/rustcraft-server'
  test.skip(!existsSync(executable), 'Build the matching desktop server for the multiplayer check')
  const world = mkdtempSync(join(tmpdir(), 'rustcraft-web-'))
  const host = spawn(executable, [
    '--world', world, '--bind', '127.0.0.1:0', '--web', '127.0.0.1:0', '--no-lan', '--private',
  ])
  let output = ''
  host.stdout.on('data', bytes => { output += bytes })
  host.stderr.on('data', bytes => { output += bytes })
  const errors = []
  page.on('pageerror', error => errors.push(error.message))
  try {
    await expect.poll(() => output).toContain('Browser WebSocket listening')
    const address = output.match(/Browser WebSocket listening on (127\.0\.0\.1:\d+)/)[1]
    const code = readFileSync(join(world, 'join-code'), 'utf8').trim()
    let received = 0
    page.on('websocket', socket => socket.on('framereceived', () => { received++ }))
    // A public page needs permission to reach the test server on loopback.
    // Headless Chromium cannot show the prompt a player would accept.
    const origin = new URL(baseURL).origin
    const permissions = ['clipboard-read', 'clipboard-write']
    if (origin === 'https://rustcraft.baileymiller.workers.dev') permissions.push('local-network-access')
    await context.grantPermissions(permissions, { origin })
    await page.goto('/play/')
    await screen(page, 'title')
    await page.mouse.click(640, 411)
    await screen(page, 'join')
    await expect(page.locator('#local-server')).toBeVisible()
    // Paste through real clipboard events, as a player copying an invite does.
    for (const [y, value] of [[333, 'ws://' + address], [454, code]]) {
      await page.mouse.click(555, y)
      await frames(page)
      await page.keyboard.press('ControlOrMeta+a')
      await page.evaluate(text => navigator.clipboard.writeText(text), value)
      await page.keyboard.press('ControlOrMeta+v')
      await frames(page)
    }
    await page.mouse.click(745, 504)
    await screen(page, 'online')
    await expect(page.locator('#local-server')).toBeHidden()
    await expect.poll(() => received, { timeout: 15000 }).toBeGreaterThan(10)
    await expectRenderedWorld(page)
    host.stdin.write('list\n')
    await expect.poll(() => output).toContain('Explorer')
    await page.keyboard.press('e')
    await screen(page, 'inventory')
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
