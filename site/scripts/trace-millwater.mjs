// Opt-in player trace for release checks. Only menu clicks, playing controls
// and normal saves affect the world. Use Playwright's clock for precise holds.
import { chromium } from '@playwright/test'
import assert from 'node:assert/strict'
import { mkdir, writeFile } from 'node:fs/promises'
import { resolve, join } from 'node:path'

const origin = process.env.RUSTCRAFT_TEST_URL || 'http://127.0.0.1:8793'
const out = resolve(process.argv[2] || '../target/millwater-trace')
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
async function point(state, x, y, z) {
  const [px, py, pz] = state.player.feet
  const dx = x + 0.5 - px
  const dz = z + 0.5 - pz
  await look(Math.atan2(dx, -dz), Math.atan2(y + 0.5 - py - 1.62, Math.hypot(dx, dz)))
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
  // The desktop gallery shows the normal captured-pointer view. Keep the
  // original fallback banner in the trace, hide it only for these stills.
  if (['01-path', '04-counter', '08-landing'].includes(name)) {
    const hint = page.locator('#capture')
    const hidden = await hint.evaluate(el => el.hidden)
    try {
      await hint.evaluate(el => { el.hidden = true })
      await page.screenshot({ path: join(out, name + '.jpg'), quality: 95 })
    } finally {
      await hint.evaluate((el, value) => { el.hidden = value }, hidden)
    }
  }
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
      return { player, ticks: life.time, mode: explorer.mode, items: explorer.pack.items.belt, trail: explorer.trail,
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
  console.log(name, state.player.feet, state.player.yaw, state.player.pitch, state.ticks, state.trail, state.items.filter(Boolean))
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
    await page.mouse.click(552, 354)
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

async function sizes(name) {
  for (const [width, height] of [[390, 700], [844, 390], [1024, 768]]) {
    await page.setViewportSize({ width, height })
    await ticks(5)
    await page.touchscreen.tap(width / 2, height / 2)
    await ticks(4)
    assert(await page.locator('#touch').isVisible())
    await capture(name + '-' + width)
  }
  await page.setViewportSize({ width: 1280, height: 720 })
  await ticks(4)
  // Switch back to mouse on an indestructible seal.
  await page.mouse.click(640, 360)
  await ticks(5)
  assert(!await page.locator('#touch').isVisible())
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
  if (process.argv[3] === '--shelter') await shelter()
  else await expedition()
  assert.deepEqual(errors, [])
} catch (error) {
  console.error(errors)
  await page.screenshot({ path: join(out, 'failure.png') }).catch(() => {})
  throw error
} finally {
  await browser.close()
}

async function expedition() {
  await look(Math.PI / 2)
  // Let the far bank and tree crowns stream in before the gallery still.
  await ticks(104)
  await capture('01-path')
  await hold('w', 86)
  await capture('02-wharf')
  assert.equal((await save('path')).mode, 'Survival')
  await look(0)
  await hold('w', 32)
  await look(Math.PI / 2)
  await hold('w', 12)
  const field = await save('field')
  for (const x of [21, 22]) {
    await point(field, x, 66, -8)
    if (x === 21) await capture('03-sunreed')
    await click('left')
    await ticks(11)
  }
  const harvest = await save('harvest')
  assert.deepEqual(harvest.items[0], { id: 124, count: 2, meta: 0 })
  await look(-Math.PI / 2)
  await hold('w', 12)
  await look(Math.PI)
  await hold('w', 32)
  await look(Math.PI / 2)
  await hold('w', 32)
  const desk = await save('counter')
  await point(desk, 26, 66, -2)
  await capture('04-counter')
  await click()
  await capture('05-sale')
  const sold = await save('sold')
  assert.equal(sold.trail.stage, 'Clue')
  assert.deepEqual(sold.items[0], { id: 297, count: 2, meta: 0 })
  await look(Math.PI / 2, -0.22)
  await hold('w', 28)
  await capture('06-inlet')
  await hold('w', 67)
  await capture('07-diving')
  await hold('w', 31)
  await save('bank')
  await page.keyboard.down('Space')
  await hold('w', 25)
  await page.keyboard.up('Space')
  await ticks(12)
  await look(Math.PI / 2)
  await capture('08-landing')
  const landing = await save('landing')
  assert.equal(landing.trail.stage, 'Landed')
  assert.equal(landing.air, 300)
  await hold('w', Math.round((71.4 - landing.player.feet[0]) / 0.22))
  await look(Math.PI / 2, -0.17)
  await capture('09-hall')
  const hall = await save('hall')
  assert(Math.abs(hall.player.feet[0] - 71.4) < 0.3, 'Bridge exit must allow walking without jumping')
  await point(hall, 72, 66, -2)
  await capture('10-tide')
  await sizes('10-tide')
  await click()
  const chosen = await save('chosen', true)
  assert.deepEqual(chosen.trail.stage, { Chosen: 'Waylamp' })
  assert.equal(chosen.items.filter(Boolean).length, 1)
  await point(chosen, 74, 66, 0)
  await capture('11-confirm')
  await click()
  const claimed = await save('claimed', true)
  assert.deepEqual(claimed.trail.stage, { Claimed: 'Waylamp' })
  assert.deepEqual(claimed.items[1], { id: 126, count: 1, meta: 0 })
  await click()
  await capture('12-claimed')
  const retry = await save('retry')
  assert.deepEqual(retry.items, claimed.items)
  await point(retry, 72, 66, 2)
  await click()
  const home = await save('home')
  assert.equal(home.player.feet[0], 28.5)
  await look(-Math.PI / 2)
  await hold('w', 54)
  const build = await save('build')
  await page.keyboard.press('2')
  await ticks(6)
  await point(build, 14, 65, 0)
  await click()
  await point(build, 14, 66, 0)
  await capture('13-waylamp')
  const placed = await save('placed', true)
  assert.equal(placed.items[1], null)
  await click()
  const returned = await save('returned')
  assert.equal(returned.player.feet[0], 28.5)
  assert.equal(returned.health, 20)
  assert.equal(returned.air, 300)
  assert.deepEqual(returned.trail.stage, { Claimed: 'Waylamp' })
  await capture('14-returned')
}
