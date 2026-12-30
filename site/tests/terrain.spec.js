// This exercises the packaged module and actual WebGPU draw path, including
// a Worker which stops with several immutable job snapshots outstanding.
import { expect, test } from '@playwright/test'
import { existsSync } from 'node:fs'
import sharp from 'sharp'
import { savedWorldRow } from '../../scripts/gameqa/menu.mjs'

test.skip(!process.env.RUSTCRAFT_TEST_URL && !existsSync('dist/play/engine/rustcraft_bg.wasm'), 'Build the browser engine first')
// Inline recovery takes about 280 draws (one generation, light solve or
// mesh per frame). Keep the full 81-mesh workload and rasterize fewer
// pixels on the Linux software renderer. Use the same viewport and lake
// sample for the healthy Worker and every failure mode.
const lakeScale = process.platform === 'linux' ? 0.5 : 1
const lake = { width: 854 * lakeScale, height: 480 * lakeScale }
test.use({
  viewport: lake,
  launchOptions: {
    ...(process.platform === 'darwin' ? { channel: 'chromium' } : {}),
    args: [
      '--enable-unsafe-webgpu',
      ...(process.platform === 'darwin' ? ['--use-angle=metal'] : ['--enable-unsafe-swiftshader', '--use-angle=swiftshader']),
      ...(process.platform === 'linux' ? [
        '--enable-features=Vulkan,SkiaGraphite', '--enable-skia-graphite',
        '--skia-graphite-backend=dawn-vulkan',
      ] : []),
    ],
  },
})

for (const failure of ['none', 'startup', 'mid-job', 'corrupt', 'silent', 'resume']) {
  test(`browser terrain settles with Worker failure = ${failure}`, async ({ page }) => {
    // The benchmark allows up to five minutes for progressing inline
    // recovery. Leave room for startup, the idle stage and the download.
    const fallback = !['none', 'resume'].includes(failure)
    const loading = fallback ? 300000 : 120000
    test.setTimeout(loading + 60000)
    const errors = []
    page.on('pageerror', error => errors.push(error.message))
    await page.addInitScript(mode => {
      localStorage.setItem('rustcraft/preferences', JSON.stringify({ world_resolution: 50 }))
      window.terrainWorkers = 0
      const Native = window.Worker
      window.Worker = class extends Native {
        constructor(url, options) {
          const terrain = options?.name === 'RustCraft terrain'
          if (terrain) {
            window.terrainWorkers++
            if (mode === 'startup') throw new DOMException('No worker', 'NotSupportedError')
          }
          super(url, options)
          if (terrain && mode === 'resume') {
            // Keep real replies out of the page's queue until two live
            // frames after resume. Otherwise a ready result can mask a
            // watchdog that incorrectly counts time in the background.
            const backlog = []
            let pause = true
            this.addEventListener('message', event => {
              if (!pause) return
              event.stopImmediatePropagation()
              backlog.push(event.data)
              window.heldTerrain = backlog.length
            })
            window.resumeTerrain = () => {
              pause = false
              for (const data of backlog) this.dispatchEvent(new MessageEvent('message', { data }))
            }
          }
          if (terrain && ['mid-job', 'corrupt', 'silent'].includes(mode)) {
            let messages = 0
            this.addEventListener('message', event => {
              if (++messages < 9) return
              if (mode === 'silent') return event.stopImmediatePropagation()
              if (messages !== 9) return
              if (mode === 'corrupt') event.data.result[0] ^= 64 // wrong serial
              else this.dispatchEvent(new ErrorEvent('error', { cancelable: true }))
            })
          }
        }
      }
    }, failure)
    await page.goto('/play/?benchmark=water&scale=75&trace=1')
    if (failure === 'resume') {
      // Headless Chromium keeps every tab visible even through a CDP
      // freeze. Deliver the same visibility events as the solo save test.
      // Hold real Worker replies beyond the watchdog's five seconds.
      await page.locator('#world[data-screen=solo]').waitFor()
      await page.waitForFunction(() => window.heldTerrain > 0)
      await page.evaluate(() => {
        Object.defineProperty(document, 'hidden', { configurable: true, value: true })
        document.dispatchEvent(new Event('visibilitychange'))
      })
      await new Promise(resolve => setTimeout(resolve, 5500))
      await page.evaluate(() => new Promise(resolve => {
        delete document.hidden
        document.dispatchEvent(new Event('visibilitychange'))
        requestAnimationFrame(() => requestAnimationFrame(() => {
          window.resumeTerrain()
          resolve()
        }))
      }))
    }
    // Sample the rendered lake after settlement. Avoid the reticle,
    // hotbar and pointer hint. Keep a small image for paired review.
    await page.waitForFunction(() => {
      if (performance.getEntriesByName('rustcraft-settled').length) return true
      if (document.querySelector('#frame-report')) throw Error(document.querySelector('main p').textContent)
      return false
    }, null, { timeout: loading + 20000 })
    const screenshot = await page.screenshot({
      clip: { x: 32 * lakeScale, y: 120 * lakeScale, width: 360 * lakeScale, height: 240 * lakeScale },
      path: test.info().outputPath('lake-' + failure + '.png'),
    })
    const stats = await sharp(screenshot).removeAlpha().stats()
    expect(stats.entropy).toBeGreaterThan(2)
    const report = page.locator('#frame-report')
    await report.waitFor({ timeout: 160000 })
    const saved = page.waitForEvent('download')
    await report.click()
    const stream = await (await saved).createReadStream()
    const chunks = []
    for await (const bytes of stream) chunks.push(bytes)
    const result = JSON.parse(Buffer.concat(chunks))
    expect(errors).toEqual([])
    expect(result.error).toBeUndefined()
    expect(result.interrupted).toBe(failure === 'resume')
    expect(result.world_resolution_percent).toBe(75)
    expect(result.framebuffer_pixels).toEqual([lake.width, lake.height])
    expect(result.world_pixels).toEqual([Math.ceil(lake.width * 0.75), Math.ceil(lake.height * 0.75)])
    expect(await page.evaluate(() => JSON.parse(localStorage.getItem('rustcraft/preferences'))))
      .toEqual({ world_resolution: 50 })
    expect(result.stages).toHaveLength(2)
    const [load, idle] = result.stages
    expect(load.terrain.max_meshes).toBe(81)
    expect(idle.terrain.min_meshes).toBe(81)
    expect(idle.terrain.draws).toBeGreaterThan(0)
    expect(idle.max_jobs).toBe(0)
    const { remote, inline, peak } = load.terrain.work.transfer
    expect(await page.evaluate(() => window.terrainWorkers)).toBeGreaterThan(0)
    expect(remote > 0).toBe(failure !== 'startup')
    expect(inline > 0).toBe(fallback)
    expect(peak > 0).toBe(failure !== 'startup')
  })
}

test('changing worlds retires the old Worker even when its replies are late', async ({ page }) => {
  test.setTimeout(180000)
  await page.setViewportSize({ width: 1280, height: 720 })
  const errors = []
  page.on('pageerror', error => errors.push(error.message))
  await page.addInitScript(() => {
    const Native = window.Worker
    window.streams = []
    window.Worker = class extends Native {
      constructor(url, options) {
        super(url, options)
        if (options?.name !== 'RustCraft terrain') return
        const track = this.track = { stopped: false, replies: 0 }
        window.streams.push(track)
        const title = window.streams.length === 1
        let delayed = title
        this.addEventListener('message', event => {
          track.replies++
          if (!delayed) return
          event.stopImmediatePropagation()
          // Deliver a reply to the old target after its scene was dropped.
          window.lateTerrain = () => {
            delayed = false
            this.dispatchEvent(new MessageEvent('message', { data: event.data }))
          }
        })
      }
      terminate() {
        if (this.track) this.track.stopped = true
        super.terminate()
      }
    }
  })
  const screen = async name => {
    await expect(page.locator('#world')).toHaveAttribute('data-screen', name, { timeout: 60000 })
    await page.evaluate(() => new Promise(resolve => {
      requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(resolve)))
    }))
  }
  await page.goto('/play/')
  await screen('title')
  await page.waitForFunction(() => Boolean(window.lateTerrain))
  await page.mouse.click(640, 306)
  await screen('new')
  await page.mouse.click(750, 512)
  await page.waitForFunction(() => window.streams.length > 1)
  expect(await page.evaluate(() => window.streams[0].stopped)).toBe(true)
  await page.evaluate(() => window.lateTerrain())
  await screen('solo')
  await page.keyboard.press('Escape')
  await screen('paused')
  await page.mouse.click(640, 450)
  await screen('title')
  await page.mouse.click(640, 356)
  await screen('load')
  await page.mouse.click(...savedWorldRow)
  await screen('solo')
  const workers = await page.evaluate(() => window.streams)
  expect(workers.length).toBeGreaterThanOrEqual(4)
  expect(workers.filter(s => !s.stopped)).toEqual([workers.at(-1)])
  expect(workers.at(-1).replies).toBeGreaterThan(10)
  await page.keyboard.press('e')
  await screen('inventory')
  expect(errors).toEqual([])
})

test.describe('touch display', () => {
  test.use({ hasTouch: true, isMobile: true, deviceScaleFactor: 3 })

  test('Auto scales only the world and leaves the ninth slot reachable across rotation', async ({ page }) => {
    test.setTimeout(180000)
    await page.setViewportSize({ width: 810, height: 304 })
    const errors = []
    page.on('pageerror', error => errors.push(error.message))
    await page.addInitScript(() => {
      localStorage.setItem('rustcraft/preferences', JSON.stringify({
        world_resolution: 50, automatic_world_resolution: true, view_chunks: 4,
      }))
      // Observe real GPU allocations independently of Rust's reported size.
      window.worldSizes = []
      const make = GPUDevice.prototype.createTexture
      GPUDevice.prototype.createTexture = function (desc) {
        const texture = make.call(this, desc)
        if (desc.label === 'World color') window.worldSizes.push([texture.width, texture.height])
        return texture
      }
    })
    const canvas = page.locator('#world')
    async function screen(name) {
      await expect(canvas).toHaveAttribute('data-screen', name, { timeout: 60000 })
      await page.evaluate(() => new Promise(resolve => {
        requestAnimationFrame(() => requestAnimationFrame(() => requestAnimationFrame(resolve)))
      }))
    }
    await page.goto('/play/')
    await screen('title')
    await page.touchscreen.tap(405, 107)
    await screen('new')
    await page.touchscreen.tap(493, 220)
    await screen('solo')

    for (const [width, height] of [[810, 304], [390, 700]]) {
      await page.setViewportSize({ width, height })
      await expect(canvas).toHaveJSProperty('width', width * 3)
      await expect(canvas).toHaveJSProperty('height', height * 3)
      const size = [width, height].map(n => Math.ceil(n * 3 * 0.75))
      // The canvas can resize before the next WebGPU draw allocates its
      // world texture, especially on the software renderer.
      await expect.poll(() => page.evaluate(() => window.worldSizes), { timeout: 30000 }).toContainEqual(size)
      const slot = page.getByRole('button', { name: 'Hotbar slot 9' })
      await expect(slot).toBeInViewport({ ratio: 0.99 })
      await slot.tap()
    }
    const prefs = await page.evaluate(() => JSON.parse(localStorage.getItem('rustcraft/preferences')))
    expect(prefs).toMatchObject({ world_resolution: 50, automatic_world_resolution: true })
    expect(errors).toEqual([])
  })
})
