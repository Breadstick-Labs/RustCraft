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
    args: ['--enable-unsafe-webgpu', '--enable-features=Vulkan', '--enable-unsafe-swiftshader', '--use-angle=swiftshader'],
  },
})
test.beforeEach(() => test.setTimeout(90000))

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

async function savedPlayer(page) {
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
      return JSON.parse(rows[0].data).info.player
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
  expect((await savedPlayer(page)).slot).toBe(0)
  await page.keyboard.press('3')
  await page.keyboard.down('w')
  await frames(page, 8)
  await page.keyboard.up('w')
  await page.keyboard.press('Escape')
  await screen(page, 'paused')
  await page.mouse.click(640, 450)
  await screen(page, 'title')
  expect((await savedPlayer(page)).slot).toBe(2)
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

test('a browser joins a private dedicated server with its invite and receives game frames', async ({ page, context }) => {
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
    await context.grantPermissions(['clipboard-read', 'clipboard-write'])
    await page.goto('/play/')
    await screen(page, 'title')
    await page.mouse.click(640, 411)
    await screen(page, 'join')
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
    await expect.poll(() => received, { timeout: 15000 }).toBeGreaterThan(10)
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
