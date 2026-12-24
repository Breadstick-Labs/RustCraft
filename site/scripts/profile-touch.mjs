// Optional release comparison. Supply extracted RustCraft-web archives to
// measure each engine with the same shell, viewport and real frame clock.
// This is a Chromium touch simulation and is not a physical device result.
import { chromium } from '@playwright/test'
import { resolve, basename } from 'node:path'
import assert from 'node:assert/strict'

const origin = process.env.RUSTCRAFT_TEST_URL || 'http://127.0.0.1:8793'
const engines = process.argv.slice(2).map(p => resolve(p))
if (!engines.length) throw new Error('Pass a folder containing rustcraft.js and rustcraft_bg.wasm')
const runs = Number(process.env.RUSTCRAFT_SAMPLES || 3)
assert(Number.isInteger(runs) && runs >= 1 && runs <= 10)

async function measure(directory) {
  const browser = await chromium.launch({ args: [
    '--enable-unsafe-webgpu', '--enable-unsafe-swiftshader', '--use-angle=swiftshader',
  ] })
  try {
    const context = await browser.newContext({
      hasTouch: true, isMobile: true, deviceScaleFactor: 2, viewport: { width: 390, height: 700 },
    })
    const page = await context.newPage()
    const errors = []
    page.on('pageerror', error => errors.push(error.message))
    page.on('console', message => {
      if (message.type() === 'error') console.error(basename(directory), message.text())
    })
    await page.route('**/play/engine/**', async route => {
      const file = new URL(route.request().url()).pathname.slice('/play/engine/'.length)
      assert(/^(rustcraft_bg\.wasm|rustcraft\.js|snippets\/[\w-]+\/src\/web\/[\w-]+\.js)$/.test(file))
      await route.fulfill({
        path: resolve(directory, file),
        contentType: file.endsWith('.wasm') ? 'application/wasm' : 'application/javascript',
      })
    })
    const frames = (n = 4) => page.evaluate(n => new Promise(resolve => {
      const next = () => --n > 0 ? requestAnimationFrame(next) : resolve()
      requestAnimationFrame(next)
    }), n)
    await page.goto(new URL('/play/', origin).href)
    await page.waitForSelector('#world[data-screen="title"]', { timeout: 60000 })
    await frames()
    await page.touchscreen.tap(194, 277)
    await page.waitForSelector('#world[data-screen="new"]')
    await frames()
    await page.touchscreen.tap(114, 325)
    await page.keyboard.insertText('64')
    await frames()
    // Count two paint opportunities after the game reports the solo screen.
    await page.evaluate(() => {
      const canvas = document.querySelector('#world')
      const start = performance.now()
      window.started = new Promise(resolve => {
        const observer = new MutationObserver(() => {
          if (canvas.dataset.screen !== 'solo') return
          observer.disconnect()
          requestAnimationFrame(() => requestAnimationFrame(() => resolve(performance.now() - start)))
        })
        observer.observe(canvas, { attributes: true, attributeFilter: ['data-screen'] })
      })
    })
    await page.touchscreen.tap(275, 503)
    await page.waitForSelector('#world[data-screen="solo"]')
    const startup = await page.evaluate(() => window.started)
    await frames(40)
    const session = await context.newCDPSession(page)
    const touch = (type, ...touchPoints) => session.send('Input.dispatchTouchEvent', { type, touchPoints })
    const info = await page.evaluate(async () => {
      const { default: init } = await import('/play/engine/rustcraft.js')
      // wasm-bindgen returns the live instance when already initialized.
      const { memory } = await init()
      const adapter = await navigator.gpu.requestAdapter()
      const { vendor, architecture, description } = adapter.info
      window.samples = []
      let previous
      window.allocated = 0
      const sample = () => {
        const now = performance.now()
        if (previous !== undefined) window.samples.push(now - previous)
        previous = now
        window.allocated = Math.max(window.allocated, memory.buffer.byteLength)
        window.next = requestAnimationFrame(sample)
      }
      window.next = requestAnimationFrame(sample)
      return { vendor, architecture, description }
    })
    // Two full sweeps from the starting view to the eastern horizon and back.
    await touch('touchStart', { x: 118, y: 245 })
    for (let step = 1; step <= 160; step++) {
      const x = 118 + (40 - Math.abs(step % 80 - 40)) * 5
      await touch('touchMove', { x, y: 245 })
      await frames(1)
    }
    await touch('touchEnd')
    const { samples, allocated } = await page.evaluate(() => {
      cancelAnimationFrame(window.next)
      return { samples: window.samples, allocated: window.allocated }
    })
    assert.deepEqual(errors, [])
    assert(samples.length >= 158)
    samples.sort((a, b) => a - b)
    const percentile = p => Number(samples[Math.ceil(p / 100 * samples.length) - 1].toFixed(2))
    return {
      build: basename(directory), browser: browser.version(), ...info,
      startup_ms: Number(startup.toFixed(1)), peak_wasm_bytes: allocated, samples: samples.length,
      p50_ms: percentile(50), p95_ms: percentile(95), p99_ms: percentile(99),
    }
  } finally { await browser.close() }
}

for (let run = 1; run <= runs; run++) {
  for (const engine of run % 2 ? engines : engines.toReversed()) {
    console.log(JSON.stringify({ run, ...await measure(engine) }))
  }
}
