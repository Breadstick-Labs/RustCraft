import { test, expect } from '@playwright/test'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { BlockList, isIPv4 } from 'node:net'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

// Explicit opt-in only. Never expose a listener on a CI runner by default.
const lan = process.env.RUSTCRAFT_TEST_LAN_IP
test.skip(!lan, 'Set RUSTCRAFT_TEST_LAN_IP to a local private IPv4 address')
test.use({ channel: 'chromium', viewport: { width: 1280, height: 720 } })

test('join a private LAN directly, sync a stack, leave and rejoin', async ({ page }, info) => {
  test.setTimeout(90000)
  const privateRange = new BlockList()
  privateRange.addSubnet('10.0.0.0', 8)
  privateRange.addSubnet('172.16.0.0', 12)
  privateRange.addSubnet('192.168.0.0', 16)
  expect(isIPv4(lan) && privateRange.check(lan)).toBe(true)
  const env = Object.fromEntries(Object.entries(process.env).filter(([key]) => !key.startsWith('RUSTCRAFT_')))
  const world = mkdtempSync(join(tmpdir(), 'rustcraft-lan-'))
  const windows = process.platform === 'win32'
  const host = spawn('../target/desktop/rustcraft-server' + (windows ? '.exe' : ''), [
    '--world', world, '--bind', '127.0.0.1:0', '--web', lan + ':0', '--private', '--no-lan', '--seed', '64',
  ], { env })
  let output = '', local = '', web
  host.stdout.on('data', bytes => { output += bytes })
  host.stderr.on('data', bytes => { output += bytes })
  const frames = []
  const errors = []
  page.on('pageerror', error => errors.push(error.message))
  try {
    await expect.poll(() => output).toContain('Browser WebSocket listening on ')
    const address = output.match(/Browser WebSocket listening on ([0-9.]+:\d+)/)[1]
    const code = readFileSync(join(world, 'join-code'), 'utf8').trim()
    web = spawn(windows ? 'py' : 'python3', [
      ...(windows ? ['-3'] : []), '../scripts/lan-browser.py', address, '--port', '0',
    ], { env })
    web.stdout.on('data', bytes => { local += bytes })
    web.stderr.on('data', bytes => { local += bytes })
    await expect.poll(() => local).toContain('Open http://127.0.0.1:')
    const url = local.match(/http:\/\/127\.0\.0\.1:\d+\/play\//)[0]
    const endpoint = 'ws://' + address
    const localPage = await page.request.get(url)
    const policy = localPage.headers()['content-security-policy']
    expect(policy).toContain("connect-src 'self' wss: ws://127.0.0.1:* ws://localhost:* " + endpoint)
    expect(policy).not.toMatch(/\sws:(?:[;\s]|$)/)
    expect((await page.request.get(new URL('/join-code', url).href)).status()).toBe(404)
    console.log('LAN', url, endpoint, page.context().browser().version())
    page.on('websocket', socket => {
      const link = { url: socket.url(), sent: 0, received: 0, closed: false }
      frames.push(link)
      socket.on('framereceived', () => link.received++)
      socket.on('framesent', () => link.sent++)
      socket.on('close', () => { link.closed = true })
    })
    const screen = async name => {
      await expect(page.locator('#world')).toHaveAttribute('data-screen', name, { timeout: 15000 })
      await page.evaluate(() => new Promise(resolve =>
        requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(() => resolve())))))
    }
    const capture = name => page.screenshot({ path: info.outputPath(name + '.png') })
    // Mask only the diamond and white count in slot one. Terrain behind
    // the translucent belt can legitimately vary between connections.
    const slot = async () => {
      const png = await page.screenshot({ clip: { x: 394, y: 660, width: 48, height: 50 } })
      return page.evaluate(async bytes => {
        const image = await createImageBitmap(new Blob([Uint8Array.from(atob(bytes), c => c.charCodeAt(0))]))
        const ctx = new OffscreenCanvas(48, 50).getContext('2d')
        ctx.drawImage(image, 0, 0)
        image.close()
        const pixels = ctx.getImageData(0, 0, 48, 50).data
        const digits = []
        let diamond = 0
        for (let i = 0; i < pixels.length; i += 4) {
          const r = pixels[i], g = pixels[i + 1], b = pixels[i + 2]
          if (r < 110 && g > 130 && b > 130) diamond++
          if (i / 4 % 48 >= 26 && i / 4 >= 34 * 48 && Math.min(r, g, b) > 200) digits.push(i)
        }
        return { diamond, digits }
      }, png.toString('base64'))
    }
    const connect = async index => {
      await page.goto(url)
      await screen('title')
      await page.mouse.click(640, 411)
      await screen('join')
      if (index === 0) {
        await capture('join')
        // Leaving the invite blank must fail before a world opens.
        await page.mouse.click(745, 504)
        await expect.poll(() => frames[0]?.closed).toBe(true)
        await screen('join')
        await capture('missing-invite')
        expect(frames.shift().received).toBe(2)
        await page.keyboard.press('Escape')
        await screen('title')
        await page.mouse.click(640, 411)
        await screen('join')
      }
      await page.mouse.click(555, 454)
      await screen('join')
      await page.keyboard.type(code)
      await screen('join')
      await page.mouse.click(745, 504)
      await screen('online')
      await expect.poll(() => frames[index].received).toBeGreaterThan(14)
      expect(new URL(frames[index].url).origin).toBe(endpoint)
      expect(frames[index].sent).toBeGreaterThan(5)
      host.stdin.write('list\n')
      await expect.poll(() => output).toContain('Explorer [')
      const key = output.match(/Explorer \[([0-9a-f]{64})\]/)[1]
      output = ''
      return key
    }
    const leave = async index => {
      await page.keyboard.press('Escape')
      await screen('paused')
      await page.mouse.click(640, 450)
      await screen('title')
      await expect.poll(() => frames[index].closed).toBe(true)
      host.stdin.write('tell Explorer offline\n')
      await expect.poll(() => output).toContain('Unknown player')
      output = ''
    }
    const identity = await connect(0)
    await capture('before')
    expect(await slot()).toEqual({ diamond: 0, digits: [] })
    host.stdin.write('give Explorer 264 17\n')
    await expect.poll(() => output).toContain('Gave 17 of item 264')
    const now = frames[0].received
    await expect.poll(() => frames[0].received).toBeGreaterThan(now + 10)
    await capture('given')
    const given = await slot()
    expect(given.diamond).toBeGreaterThan(200)
    expect(given.digits.length).toBeGreaterThan(20)
    await leave(0)
    expect(await connect(1)).toBe(identity)
    await capture('rejoined')
    expect(await slot()).toEqual(given)
    console.log('Diamond pixels', given.diamond, 'count pixels', given.digits.length)
    await leave(1)
    expect(errors).toEqual([])
    console.log('LAN links', frames)
  } finally {
    if (web && web.exitCode === null) web.kill()
    if (host.exitCode === null) {
      const done = once(host, 'exit')
      host.stdin.end('stop\n')
      await done
    }
    rmSync(world, { recursive: true, force: true })
  }
})
