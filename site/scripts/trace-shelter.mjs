// Opt-in player trace for release checks. Only menu clicks, playing controls
// and normal saves affect the world. Use Playwright's clock for precise holds.
import { chromium } from '@playwright/test'
import assert from 'node:assert/strict'
import { mkdir, writeFile } from 'node:fs/promises'
import { resolve, join } from 'node:path'
import { savedWorldRow } from '../../scripts/gameqa/menu.mjs'

const origin = process.env.RUSTCRAFT_TEST_URL || 'http://127.0.0.1:8793'
const out = resolve(process.argv[2] || '../target/shelter-trace')
await mkdir(out, { recursive: true })
const browser = await chromium.launch({ args: ['--enable-unsafe-webgpu', '--enable-unsafe-swiftshader', '--use-angle=swiftshader'] })
const context = await browser.newContext({ viewport: { width: 1280, height: 720 }, hasTouch: true })
const page = await context.newPage()
const errors = []
page.on('pageerror', err => errors.push(err.message))
page.on('console', message => {
  if (message.type() === 'error') console.error(message.text())
})
await page.clock.install()
await page.addInitScript(() => {
  Object.defineProperty(Element.prototype, 'requestPointerLock', { value: undefined })
  localStorage.setItem('rustcraft/preferences', JSON.stringify({ sound: 0, music: 0, view_bobbing: false }))
})
const screen = name => page.waitForSelector('#world[data-screen="' + name + '"]', { timeout: 30000 })
const frames = n => page.evaluate(n => new Promise(resolve => {
  const next = () => --n > 0 ? requestAnimationFrame(next) : resolve()
  requestAnimationFrame(next)
}), n)
async function ticks(n) {
  for (let i = 0; i < n; i++) {
    if (errors.length) throw errors[0]
    await page.clock.fastForward(50)
    await page.waitForTimeout(36)
  }
}
async function hold(key, n) {
  await page.keyboard.down(key)
  await ticks(n)
  await page.keyboard.up(key)
  await ticks(2)
}
let yaw = 0.53
let pitch = 0
async function look(toYaw, toPitch = 0) {
  let dx = Math.round(Math.atan2(Math.sin(toYaw - yaw), Math.cos(toYaw - yaw)) / 0.0021)
  let dy = Math.round((pitch - toPitch) / 0.0021)
  yaw += dx * 0.0021
  pitch -= dy * 0.0021
  while (dx || dy) {
    const x = Math.max(-580, Math.min(580, dx))
    const y = Math.max(-320, Math.min(320, dy))
    await page.mouse.move(640, 360)
    await page.keyboard.down('Alt')
    await page.mouse.move(640 + x, 360 + y)
    await page.keyboard.up('Alt')
    dx -= x
    dy -= y
  }
  await ticks(2)
}
async function click(button = 'right') {
  await page.mouse.down({ button })
  await ticks(2)
  await page.mouse.up({ button })
  await ticks(3)
}
async function capture(name) {
  await ticks(4)
  await page.screenshot({ path: join(out, name + '.png') })
}
async function readSave() {
  return page.evaluate(async () => {
    const db = await new Promise((resolve, reject) => {
      const open = indexedDB.open('rustcraft')
      open.onerror = () => reject(open.error)
      open.onsuccess = () => resolve(open.result)
    })
    try {
      const data = await new Promise((resolve, reject) => {
        const records = db.transaction('worlds').objectStore('worlds').getAll()
        records.onsuccess = () => resolve(records.result)
        records.onerror = () => reject(records.error)
      })
      const { info, terrain } = JSON.parse(data[0].data)
      const raw = Uint8Array.from(atob(terrain.slice(0, 28)), c => c.charCodeAt(0))
      if (new DataView(raw.buffer).getBigUint64(12, true) !== 64n) throw new Error('Expected seed 64')
      const { player, explorer, life } = info
      return { player, ticks: life.time, mode: explorer.mode, items: explorer.pack.items.belt,
        air: explorer.vitals.air, health: explorer.vitals.health, jumps: explorer.journal.jumps,
        tables: explorer.journal.used[58] ?? 0 }
    } finally {
      db.close()
    }
  })
}
const route = []
async function save(name, reopen = false) {
  await page.keyboard.press('Escape')
  await ticks(6)
  assert.equal(await page.locator('#world').getAttribute('data-screen'), 'paused')
  const state = await readSave()
  route.push({ name, ...state })
  console.log(name, state.player.feet, state.player.yaw, state.player.pitch, state.ticks, state.items.filter(Boolean))
  await writeFile(join(out, 'route.json'), JSON.stringify(route, null, 2))
  if (reopen) {
    await page.mouse.click(640, 450)
    await ticks(8)
    assert.equal(await page.locator('#world').getAttribute('data-screen'), 'title')
    await page.clock.resume()
    await page.reload()
    await screen('title')
    await frames(4)
    await page.mouse.click(640, 356)
    await screen('load')
    await frames(4)
    await page.mouse.click(...savedWorldRow)
    await screen('solo')
    await frames(12)
    await page.clock.pauseAt(new Date(await page.evaluate(() => Date.now() + 500)))
  } else {
    await page.keyboard.press('Escape')
    await ticks(4)
  }
  assert.equal(await page.locator('#world').getAttribute('data-screen'), 'solo')
  return state
}

async function shelter() {
  await look(0.375, -0.059)
  await capture('01-stump')
  await page.mouse.down()
  await ticks(8)
  await page.keyboard.press('e')
  await ticks(5)
  await page.mouse.up()
  await capture('02-interrupted')
  assert.equal(await page.locator('#world').getAttribute('data-screen'), 'inventory')
  await page.keyboard.press('e')
  await ticks(75)
  const before = await save('interrupted')
  assert.deepEqual(before.items.filter(Boolean), [])
  await page.mouse.down()
  await ticks(68)
  await page.mouse.up()
  await ticks(3)
  await page.keyboard.down('w')
  await look(0.37, -0.08)
  await ticks(19)
  await page.keyboard.up('w')
  await ticks(16)
  await capture('03-log')
  const wood = await save('log')
  assert.equal(wood.items[0]?.id, 17)
  await hold('Space', 3)
  await ticks(14)
  await page.keyboard.press('e')
  await ticks(5)
  await capture('04-pack')
  const slot = async (x, y, button = 'left') => {
    await page.mouse.click(x, y, { button })
    await ticks(4)
  }
  await slot(468, 520)
  await slot(658, 245)
  await slot(779, 267)
  for (const y of [245, 288]) {
    for (const x of [658, 701]) await slot(x, y, 'right')
  }
  await capture('05-recipe')
  await slot(779, 267)
  await slot(468, 520)
  await page.keyboard.press('e')
  await ticks(6)
  const table = await save('crafted')
  assert.equal(table.items[0]?.id, 58)
  assert.equal(table.jumps, 1)
  await look(Math.PI, -0.47)
  await capture('06-ground')
  await click()
  await capture('07-placed')
  await click()
  await capture('08-station')
  assert.equal(await page.locator('#world').getAttribute('data-screen'), 'inventory')
  await page.keyboard.press('e')
  await ticks(4)
  const built = await save('built', true)
  assert.equal(built.tables, 1)
  assert.deepEqual(built.items.filter(Boolean), [])
}

try {
  await page.goto(new URL('/play/', origin).href)
  await screen('title')
  await frames(4)
  await page.mouse.click(640, 306)
  await screen('new')
  await frames(4)
  await page.mouse.click(568, 346)
  await page.keyboard.type('64')
  await frames(3)
  await page.mouse.click(750, 496)
  await screen('solo')
  await frames(18)
  await page.clock.pauseAt(new Date(await page.evaluate(() => Date.now() + 500)))
  await shelter()
  assert.deepEqual(errors, [])
} catch (error) {
  console.error(errors)
  await page.screenshot({ path: join(out, 'failure.png') }).catch(() => {})
  throw error
} finally {
  await browser.close()
}
