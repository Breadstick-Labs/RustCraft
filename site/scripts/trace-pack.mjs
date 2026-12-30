// Use a disposable browser profile to capture seed 64 hands or to replay
// a solo save captured with the previous public release. No server keys.
import { chromium } from '@playwright/test'
import assert from 'node:assert/strict'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import { savedWorldRow } from '../../scripts/gameqa/menu.mjs'

const origin = process.env.RUSTCRAFT_TEST_URL || 'http://127.0.0.1:8793'
const directory = resolve(process.argv[2] || '../target/pack-trace')
const previous = process.argv[3] && JSON.parse(await readFile(process.argv[3], 'utf8'))
await mkdir(directory, { recursive: true })
const browser = await chromium.launch({
  args: ['--enable-unsafe-webgpu', '--enable-unsafe-swiftshader', '--use-angle=swiftshader'],
})
const context = await browser.newContext({ viewport: { width: 1280, height: 720 } })
const page = await context.newPage()
const errors = []
page.on('pageerror', e => errors.push(e.message))
await page.addInitScript(() => Object.defineProperty(Element.prototype, 'requestPointerLock', { value: undefined }))
const frames = (n = 4) => page.evaluate(n => new Promise(resolve => {
  const next = () => --n > 0 ? requestAnimationFrame(next) : resolve()
  requestAnimationFrame(next)
}), n)
async function screen(name) {
  await page.waitForSelector('#world[data-screen="' + name + '"]')
  await frames()
}
async function inventory() {
  await page.keyboard.press('e')
  await screen('inventory')
  for (const [slot, id] of [1, 278, 38, 260].entries()) {
    await page.mouse.click(564, 166)
    await page.keyboard.press('Control+a')
    await page.keyboard.type(String(id))
    await frames()
    await page.mouse.click(433, 209)
    await frames()
    await page.mouse.click(416 + 56 * slot, 686)
    await frames()
  }
  await page.mouse.click(640, 535)
  await screen('solo')
}
async function saved() {
  await page.keyboard.press('Escape')
  await screen('paused')
  await page.mouse.click(640, 450)
  await screen('title')
  return page.evaluate(async () => {
    const result = request => new Promise((resolve, reject) => {
      request.onsuccess = () => resolve(request.result)
      request.onerror = () => reject(request.error)
    })
    const db = await result(indexedDB.open('rustcraft'))
    try {
      const rows = await result(db.transaction('worlds').objectStore('worlds').getAll())
      return rows[0]
    } finally { db.close() }
  })
}
async function reopen() {
  await page.reload()
  await screen('title')
  await page.mouse.click(640, 356)
  await screen('load')
  await page.mouse.click(...savedWorldRow)
  await screen('solo')
}
async function capture(width, height) {
  await page.setViewportSize({ width, height })
  await frames(7)
  const still = name => page.screenshot({ path: join(directory, width + '-' + name + '.png') })
  for (const [slot, name] of ['block', 'tool', 'rose', 'apple', 'empty'].entries()) {
    await page.keyboard.press(String(slot + 1))
    await frames(2)
    await still(name + '-equip')
    await frames(8)
    await still(name + '-idle')
    await page.mouse.move(150, 260)
    await page.keyboard.down('Alt')
    await page.mouse.move(230, 260)
    await page.keyboard.up('Alt')
    await frames(2)
    await still(name + '-turn')
    await page.mouse.down()
    await frames(2)
    await still(name + '-swing')
    await page.mouse.up()
    await frames(6)
  }
}
function inspect(record) {
  const { info, terrain } = JSON.parse(record.data)
  const bytes = Buffer.from(terrain, 'base64')
  const version = bytes.readUInt16LE(8)
  assert([1, 2].includes(version))
  const edits = []
  for (let offset = 28; offset < bytes.length - 32; offset += version === 1 ? 11 : 12) {
    edits.push([bytes.readInt32LE(offset), bytes.readInt32LE(offset + 4),
      bytes.readUInt16LE(offset + 8), version === 1 ? bytes[offset + 10] : bytes.readUInt16LE(offset + 10)])
  }
  return { version, generator: bytes.readUInt16LE(10), seed: bytes.readBigUInt64LE(12).toString(), edits, belt: info.explorer.pack.items.belt, mode: info.explorer.mode }
}

try {
  await context.tracing.start({ screenshots: true })
  await page.goto(new URL('/play/', origin).href)
  await screen('title')
  if (previous) {
    // Copy the original browser row as a unit. The game owns migration.
    await page.evaluate(async row => {
      const db = await new Promise((resolve, reject) => {
        const req = indexedDB.open('rustcraft')
        req.onsuccess = () => resolve(req.result)
        req.onerror = () => reject(req.error)
      })
      try {
        await new Promise((resolve, reject) => {
          const tx = db.transaction('worlds', 'readwrite')
          tx.oncomplete = resolve
          tx.onabort = () => reject(tx.error)
          tx.objectStore('worlds').add(row)
        })
      } finally { db.close() }
    }, previous)
    await reopen()
    await page.keyboard.press('3')
    await frames()
  } else {
    await page.mouse.click(640, 306)
    await screen('new')
    await page.mouse.click(544, 404)
    await frames()
    await page.mouse.click(568, 346)
    await page.keyboard.type('64')
    await frames()
    await page.mouse.click(750, 496)
    await screen('solo')
    await inventory()
    // Mine a real cell. Look up into the sky before the hand study.
    await page.mouse.move(640, 50)
    await page.keyboard.down('Alt')
    await page.mouse.move(640, 600)
    await page.keyboard.up('Alt')
    await frames()
    await page.mouse.click(640, 360)
    await frames(8)
    await page.mouse.move(640, 680)
    await page.keyboard.down('Alt')
    await page.mouse.move(640, 55)
    await page.keyboard.up('Alt')
    await frames(5)
  }
  const save = await saved()
  const result = inspect(save)
  console.log(JSON.stringify(result))
  assert.equal(result.mode, 'Creative')
  assert.equal(result.seed, '64')
  assert(result.edits.length > 0)
  assert.deepEqual(result.belt.map(s => s?.id ?? null), [1, 278, 38, 260, null, null, null, null, null])
  if (previous) {
    const before = inspect(previous)
    assert.deepEqual(result, { ...before, version: 2 })
    assert.equal(JSON.parse(save.data).info.player.slot, 2)
  }
  await writeFile(join(directory, 'solo.json'), JSON.stringify(save))
  await reopen()
  await capture(1280, 720)
  await capture(390, 700)
  assert.deepEqual(errors, [])
} catch (error) {
  await page.screenshot({ path: join(directory, 'failure.png') }).catch(() => {})
  throw error
} finally {
  await context.tracing.stop({ path: join(directory, 'hands.zip') })
  await browser.close()
}
