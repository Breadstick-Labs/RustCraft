// This exercises the packaged module and actual WebGPU draw path, including
// a Worker which stops with several immutable job snapshots outstanding.
import { expect, test } from '@playwright/test'
import { existsSync } from 'node:fs'

test.skip(!process.env.RUSTCRAFT_TEST_URL && !existsSync('dist/play/engine/rustcraft_bg.wasm'), 'Build the browser engine first')
test.use({
  viewport: { width: 854, height: 480 },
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
    test.setTimeout(180000)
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
    await page.goto('/play/?benchmark=water&scale=75')
    if (failure === 'resume') {
      // Suspend the actual page for longer than the Worker watchdog. A
      // visibility transition must not waste the first frame on a replay.
      await page.locator('#world[data-screen=solo]').waitFor()
      const session = await page.context().newCDPSession(page)
      await session.send('Page.setWebLifecycleState', { state: 'frozen' })
      await new Promise(resolve => setTimeout(resolve, 5500))
      await session.send('Page.setWebLifecycleState', { state: 'active' })
      await session.detach()
    }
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
    expect(result.world_resolution_percent).toBe(75)
    expect(result.world_pixels).toEqual([641, 360])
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
    expect(inline > 0).toBe(!['none', 'resume'].includes(failure))
    expect(peak > 0).toBe(failure !== 'startup')
  })
}
