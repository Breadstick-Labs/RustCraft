// Optional end-to-end replay of the Survival simulation. Each test starts
// with an empty browser profile. The normal CI suite keeps its short samples.
import { expect, test } from '@playwright/test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { registerFeedingTests } from './feeding.mjs'

// Buffer lengths for RustCraft's 24 kHz cues in the browser audio engine.
const samples = { Bite: 4080, Finish: 9120, Sip: 5040, Gulp: 6720 }

export function servingEntries(report) {
  assert.equal(report.schema, 1, 'Expected a RustCraft validation report')
  const cases = report.cases
  const probe = cases.direct_meal['state/23']
  assert.equal(cases.state['23'].name, 'Dispenser')
  const foods = Object.keys(cases.food).map(id => id + ':0')
  const drinks = []
  for (const [label, row] of Object.entries(cases.bottle_use)) {
    if (row.mode !== 'Survival') continue
    assert.equal(label, 'Survival/' + row.meta)
    if (row.thrown) {
      assert.equal(row.ticks, 0, label)
      continue
    }
    assert.equal(row.ticks, 32, label)
    drinks.push('373:' + row.meta)
  }
  const keys = [...foods, '335:0', ...drinks]
  // Older reports share this schema but predate these servings.
  for (const id of [620, 677, 682]) {
    if (Object.hasOwn(cases.item ?? {}, id)) keys.push(id + ':0')
  }
  if (cases.elixir) {
    const held = Object.entries(cases.elixir)
      .filter(([, row]) => row.form === 'Drink')
      .map(([key]) => key.replace('/', ':'))
    assert.deepEqual([...drinks].sort(), held.sort(), 'Incomplete set of drinkable bottles')
    assert.deepEqual(Object.keys(cases.serving_stack || {}).sort(), [...keys].sort(), 'Incomplete save fixtures')
  }
  assert(foods.length && drinks.length, 'The simulation must include both food and bottles')
  assert.deepEqual(Object.keys(probe.servings).sort(), [...keys].sort(), 'Incomplete set of servings')
  assert.equal(probe.cancelled, keys.length)
  assert.equal(probe.completed, keys.length)
  return keys.map(key => {
    const [id, meta] = key.split(':').map(Number)
    assert.match(key, /^[1-9]\d*:(0|[1-9]\d*)$/)
    const [gain, container, used] = probe.servings[key]
    const honey = id === 620
    const drink = honey || id === 335 || id === 373 || id === 677
    const special = {
      335: [0, 325], 373: [0, 374], 620: [6, 374], 677: [0, null], 682: [6, 281],
    }
    const [points, returned] = special[id] ?? [cases.food[id].food_gain, cases.food[id].container]
    assert.equal(container, returned, key)
    assert.equal(gain, points, key)
    assert.equal(used, 1, key)
    const beat = honey ? 10 : 8
    const duration = id === 656 ? 16 : 4 * beat
    const cue = id === 373 ? cases.bottle_use['Survival/' + meta] : cases.meal_cue[id + '/' + duration]
    assert(cue, 'Missing serving cues for ' + key)
    const first = drink ? 'Sip' : 'Bite'
    const last = drink ? 'Gulp' : 'Finish'
    const expected = []
    for (let tick = beat; tick < duration; tick += beat) expected.push([tick, first])
    expected.push([duration, last])
    assert.deepEqual(cue.sounds, expected, key)
    const sounds = cue.sounds.map(([, name]) => samples[name])
    // Early reports predate serving_stack. Even those saves round-trip
    // aquatic stacks as tagged objects. Keep the replay key numeric.
    let data = meta
    if ([199, 411, 412, 413, 423, 424, 620, 650, 656, 657, 659, 660, 661, 677, 682, 685, 686, 701, 720].includes(id)) {
      data = { material: meta }
    } else if ((id >= 515 && id <= 518) || (id === 373 && [8205, 8269].includes(meta))) {
      data = { aquatic_item: meta }
    } else if ([584, 585].includes(id) || (id === 373 && (meta >> 12) === 1)) {
      data = { elixir_item: meta }
    }
    const expectedStack = { id, meta: data, count: 1 }
    const stack = cases.serving_stack ? cases.serving_stack[key] : expectedStack
    assert.deepEqual(stack, expectedStack, key)
    return { key, stack, drink, gain, container, sounds }
  })
}

function listen(lengths) {
  const start = AudioBufferSourceNode.prototype.start
  window.servingSounds = []
  AudioBufferSourceNode.prototype.start = function (...args) {
    const pcm = this.buffer
    if (pcm?.sampleRate === 24000 && lengths.includes(pcm.length)) {
      const peak = pcm.getChannelData(0).reduce((max, x) => Math.max(max, Math.abs(x)), 0)
      window.servingSounds.push({ length: pcm.length, peak })
    }
    return start.apply(this, args)
  }
}

async function controls(page, context, touch, { frames, saveAndLeave, savedWorld, screen }) {
  const world = page.locator('#world')
  const desktop = page.viewportSize()
  const session = touch && await context.newCDPSession(page)
  async function toolbar() {
    if (!touch) return
    await page.setViewportSize({ width: 844, height: 390 })
    await frames(page)
    await page.touchscreen.tap(422, 195)
  }
  async function select(slot) {
    if (touch) await page.getByRole('button', { name: 'Hotbar slot ' + slot }).tap()
    else await page.keyboard.press(String(slot))
    await frames(page)
  }
  async function use(x = 640) {
    if (touch) await page.locator('#touch [data-action=use]').tap()
    else await page.mouse.click(x, 360, { button: 'right' })
    await frames(page, 6)
  }
  // Two animals are one block either side of the aim point at a distance of two.
  // Use the same turn as the basic chicken test, scaled for the touch viewport.
  async function faceRightAnimal() {
    if (touch) {
      const send = (type, x) => session.send('Input.dispatchTouchEvent', {
        type, touchPoints: x ? [{ x, y: 107, id: 2 }] : [],
      })
      await send('touchStart', 390)
      await send('touchMove', 564)
      await send('touchEnd')
    } else {
      await page.keyboard.down('Alt')
      await page.mouse.move(782, 360)
      await page.keyboard.up('Alt')
    }
    await frames(page, 4)
  }
  async function checkpoint() {
    if (touch) {
      await page.locator('#touch [data-action=pause]').tap()
      await screen(page, 'paused')
      await page.setViewportSize(desktop)
      await frames(page)
      await page.touchscreen.tap(640, 450)
      await screen(page, 'title')
    } else await saveAndLeave(page)
    return (await savedWorld(page)).info
  }
  async function serve({ active, done, sounds, drink }, finish) {
    await page.evaluate(() => { window.servingSounds = [] })
    if (touch) {
      const action = page.locator('#touch [data-action=consume]')
      await expect(action).toHaveText(drink ? 'Drink' : 'Eat')
      await expect(action).toBeVisible()
      const { x, y, width, height } = await action.boundingBox()
      await session.send('Input.dispatchTouchEvent', {
        type: 'touchStart', touchPoints: [{ x: x + width / 2, y: y + height / 2 }],
      })
    } else await page.keyboard.down('f')
    await expect(world).toHaveAttribute('aria-description', active)
    // Release on a real sound, independent of the adapter's frame rate.
    await page.waitForFunction(n => window.servingSounds.length >= n, finish ? sounds.length : 1, { timeout: 45000 })
    if (touch) await session.send('Input.dispatchTouchEvent', {
      type: finish ? 'touchEnd' : 'touchCancel', touchPoints: [],
    })
    else await page.keyboard.up('f')
    if (finish) await expect(world).toHaveAttribute('aria-description', done)
    else await expect(world).not.toHaveAttribute('aria-description', active)
    const audio = await page.evaluate(() => window.servingSounds)
    expect(audio.map(cue => cue.length)).toEqual(finish ? sounds : sounds.slice(0, 1))
    expect(audio.every(cue => cue.peak > 0 && cue.peak < 1)).toBe(true)
  }
  async function eat(entry, finish) {
    const expected = { ...messages(entry.stack.id, entry.drink), drink: entry.drink, sounds: entry.sounds }
    await serve(expected, finish)
  }
  const errors = []
  page.on('pageerror', error => errors.push(error.message))
  await page.addInitScript(listen, Object.values(samples))
  return { toolbar, use, select, checkpoint, faceRightAnimal, eat, errors }
}

function messages(id, drink) {
  if (id === 335) return { active: 'Drinking milk', done: 'Milk · Effects cleared' }
  if (drink) return { active: 'Drinking', done: 'Drink finished' }
  return { active: 'Eating', done: 'Meal finished' }
}

async function checkServing({ page, context }, entry, touch, helpers) {
  const { stack, drink, gain, container } = entry
  const { survivalFixture, reopenWorld } = helpers
  const { toolbar, select, use, checkpoint, eat, errors } = await controls(page, context, touch, helpers)
  // Honey can be drunk at full hunger too. Leave room to measure the gain here.
  const food = drink && !gain ? 20 : 0
  const stone = { id: 1, count: 1, meta: 0 }
  await survivalFixture(page, info => {
    const belt = info.explorer.pack.items.belt
    belt[0] = { id: 23, count: 1, meta: 0 }
    belt[1] = stack
    belt[2] = stone
    Object.assign(info.explorer.vitals, { food, saturation: 0 })
    info.player.pitch = -0.78
  })

  await toolbar()
  await use()
  await select(2)
  await eat(entry, false)
  const first = await checkpoint()
  expect(first.explorer.pack.items.belt.slice(0, 3)).toEqual([null, stack, stone])
  expect(first.explorer.vitals.food).toBe(food)
  expect(first.explorer.journal.used[stack.id] ?? 0).toBe(0)

  await reopenWorld(page)
  await toolbar()
  await eat(entry, true)
  // Chorus fruit can teleport the player away from the dispenser.
  const stationary = stack.id !== 650
  if (stationary) {
    await select(3)
    await use()
  }
  const last = await checkpoint()
  const empty = container === null ? null : { id: container, count: 1, meta: 0 }
  expect(last.explorer.pack.items.belt.slice(0, 3)).toEqual([null, empty, stationary ? null : stone])
  expect(last.explorer.vitals.food).toBe(food + gain)
  expect(last.explorer.journal.used[stack.id]).toBe(1)
  const devices = last.life.machines.nodes.filter(([, n]) => n.id === 23)
  expect(devices.map(([, n]) => n.magazine)).toEqual(stationary ? [[[1, 0, 1]]] : [[]])
  expect(errors).toEqual([])
}

export function registerServingTests(path, helpers) {
  const report = JSON.parse(readFileSync(path, 'utf8'))
  const entries = servingEntries(report)
  registerFeedingTests(report.cases, entries, controls, helpers)
  for (const touch of [false, true]) {
    test.describe('@servings ' + (touch ? 'touch' : 'keyboard'), () => {
      test.use({ hasTouch: touch, isMobile: touch })
      for (const entry of entries) {
        test('cancel, reload and finish ' + entry.key, async ({ page, context }) => {
          await checkServing({ page, context }, entry, touch, helpers)
        })
      }
    })
  }
}
