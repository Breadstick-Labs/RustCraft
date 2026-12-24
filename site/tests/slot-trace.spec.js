import { test, expect } from '@playwright/test'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

// Keep the test driver and its exports out of the production player.
test('embedded owner and host agree on the native and browser tick trace', async ({ page }) => {
  const folder = process.env.RUSTCRAFT_TEST_TRACE
  test.skip(!folder, 'Build the slot_trace fixture first')
  const native = JSON.parse(readFileSync(join(folder, 'native.json'), 'utf8'))
  expect(native.filter(row => row[2] !== 'death')).toHaveLength(360)
  expect(native.filter(row => row[2] === 'death')).toHaveLength(24)
  const glue = readFileSync(join(folder, 'slot_trace.js'), 'utf8')
  const binary = readFileSync(join(folder, 'slot_trace_bg.wasm')).toString('base64')
  const rows = await page.evaluate(async ({ glue, binary }) => {
    const url = URL.createObjectURL(new Blob([glue], { type: 'text/javascript' }))
    try {
      const { default: init, trace } = await import(url)
      await init({ module_or_path: Uint8Array.from(atob(binary), c => c.charCodeAt(0)) })
      return JSON.parse(trace())
    } finally {
      URL.revokeObjectURL(url)
    }
  }, { glue, binary })
  expect(rows).toEqual(native)
})
