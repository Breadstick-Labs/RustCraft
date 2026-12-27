// Start a local built site as for profile-touch.mjs. Each navigation starts
// a fresh synthetic world. A browser callback is not a physical refresh.
import { chromium } from '@playwright/test'
import assert from 'node:assert/strict'

const origin = process.env.RUSTCRAFT_TEST_URL || 'http://127.0.0.1:8793'
const runs = Number(process.env.RUSTCRAFT_SAMPLES || 3)
assert(Number.isInteger(runs) && runs >= 1 && runs <= 10)
const thermal = process.env.RUSTCRAFT_BENCHMARK_THERMAL === '1'
const singleSample = process.env.RUSTCRAFT_SINGLE_SAMPLE === '1'
const cases = process.argv.slice(2)
if (!cases.length) cases.push('land:100', 'land:75', 'land:50', 'water:100', 'water:75', 'water:50', 'pan:100', 'cave:100', 'camera:100')
for (const name of cases) assert.match(name, /^(land|water|cave|camera|pan):(50|75|100)$/)

if (thermal) assert(runs === 1 && cases.length === 1 && /^(land|water):/.test(cases[0]))
const browser = await chromium.launch({
  ...(process.platform === 'darwin' ? { channel: 'chromium' } : {}),
  args: ['--enable-unsafe-webgpu', ...(process.platform === 'darwin' ? ['--use-angle=metal'] : [])],
})

async function measure(name, run) {
  const [route, scale] = name.split(':')
  const page = await browser.newPage({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1 })
  // Keep this quality experiment out of both shipping shaders. Disable
  // only the two-tap ground filter. Fail if the shader under test changes.
  if (singleSample) await page.addInitScript(() => {
    window.groundFilterChanges = 0
    const create = GPUDevice.prototype.createShaderModule
    GPUDevice.prototype.createShaderModule = function (descriptor) {
      const code = descriptor.code.replace(
        /    if plain_face\(tile\) \{\s+let ratio = min\(x2, y2\) \/ major;[^}]+}/,
        '',
      )
      if (code !== descriptor.code) window.groundFilterChanges++
      return create.call(this, { ...descriptor, code })
    }
  })
  const errors = []
  page.on('pageerror', error => errors.push(error.message))
  page.on('console', message => {
    if (message.type() === 'error') console.error(message.text())
  })
  try {
    const url = new URL('/play/', origin)
    url.searchParams.set('benchmark', route)
    url.searchParams.set('scale', scale)
    if (thermal) url.searchParams.set('thermal', '1')
    await page.goto(url.href)
    const report = page.locator('#frame-report')
    await report.waitFor({ timeout: thermal ? 800_000 : 180_000 })
    const details = await page.evaluate(async () => {
      const { default: init } = await import('/play/engine/rustcraft.js')
      const { memory } = await init()
      const adapter = await navigator.gpu.requestAdapter()
      const { vendor, architecture, description } = adapter.info
      return { vendor, architecture, description, wasm_bytes: memory.buffer.byteLength }
    })
    if (singleSample) assert((await page.evaluate(() => window.groundFilterChanges)) > 0)
    const saved = page.waitForEvent('download')
    await report.click()
    const stream = await (await saved).createReadStream()
    const chunks = []
    for await (const bytes of stream) chunks.push(bytes)
    const result = JSON.parse(Buffer.concat(chunks))
    assert.deepEqual(errors, [])
    assert(!result.error, result.error)
    assert(!result.interrupted)
    assert.equal(result.route.toLowerCase(), route)
    assert.equal(result.world_resolution_percent, Number(scale))
    assert.deepEqual(result.world_pixels, [1920, 1080].map(n => Math.ceil(n * scale / 100)))
    assert.equal(result.view_chunks, 4)
    assert.equal(result.thermal, thermal)
    if (thermal) {
      assert.equal(result.stages.length, 11)
      assert(result.stages.slice(1).every(stage => stage.elapsed_ms >= 59_999))
    }
    assert.equal(result.seed, 9472)
    assert(result.stages[0].terrain.max_meshes === 81)
    assert(result.stages.slice(1).every(s => s.frames > 0 && !s.frames_outside_target))
    if (route === 'camera') {
      for (const leg of ['fresh_terrain', 'turn_back']) {
        assert(Math.abs(result.stages.find(s => s.phase === leg).travel_blocks - 384) < 12)
      }
      assert(result.stages.at(-1).observed_edits > 0)
    }
    console.log(JSON.stringify({ run, singleSample, browser: browser.version(), ...details, ...result }))
  } finally {
    await page.close()
  }
}

try {
  for (let i = 1; i <= runs; i++) {
    for (const name of i % 2 ? cases : cases.toReversed()) await measure(name, i)
  }
} finally {
  await browser.close()
}
