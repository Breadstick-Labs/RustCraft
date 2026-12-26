import assert from 'node:assert/strict'
import test from 'node:test'
import { feedPairs } from './feeding.mjs'
import { servingEntries } from './servings.mjs'

function sample() {
  const sip = [[8, 'Sip'], [16, 'Sip'], [24, 'Sip'], [32, 'Gulp']]
  const bite = [[8, 'Bite'], [16, 'Bite'], [24, 'Bite'], [32, 'Finish']]
  const servings = {
    '366:0': [6, null, 1], '282:0': [6, 281, 1], '335:0': [0, 325, 1],
    '373:0': [0, 374, 1], '373:8197': [0, 374, 1],
  }
  const water = { meta: 0, mode: 'Survival', ticks: 32, thrown: 0, sounds: sip }
  return {
    schema: 1,
    cases: {
      state: { 23: { name: 'Dispenser' } },
      direct_meal: { 'state/23': { completed: 5, cancelled: 5, servings } },
      food: { 366: { food_gain: 6, container: null }, 282: { food_gain: 6, container: 281 } },
      meal_cue: { '366/32': { sounds: bite }, '282/32': { sounds: bite }, '335/32': { sounds: sip } },
      bottle_use: {
        'Survival/0': water,
        'Survival/8197': { ...water, meta: 8197 },
        'Survival/16384': { ...water, meta: 16384, thrown: 1, ticks: 0, sounds: [] },
        'Creative/0': { ...water, mode: 'Creative' },
        'Hardcore/0': { ...water, mode: 'Hardcore' },
      },
    },
  }
}

test('browser replay selects edible stacks, milk and each Survival drink once', () => {
  const list = servingEntries(sample())
  assert.deepEqual(list.map(x => x.key), ['282:0', '366:0', '335:0', '373:0', '373:8197'])
  assert.deepEqual(list.map(x => x.container), [281, null, 325, 374, 374])
  assert.deepEqual(list[4].stack, { id: 373, count: 1, meta: 8197 })
  assert.deepEqual(list[1].sounds, [4080, 4080, 4080, 9120])
  assert.deepEqual(list[4].sounds, [5040, 5040, 5040, 6720])
})

test('honey keeps its saved bottle and its longer sip schedule', () => {
  const report = sample()
  const c = report.cases
  const probe = c.direct_meal['state/23']
  const stack = { id: 620, meta: { material: 0 }, count: 1 }
  c.serving_stack = Object.fromEntries(servingEntries(report).map(entry => [entry.key, entry.stack]))
  c.item = { 620: { name: 'Honey Bottle' } }
  c.serving_stack['620:0'] = stack
  probe.servings['620:0'] = [6, 374, 1]
  probe.cancelled++
  probe.completed++
  c.meal_cue['620/40'] = { sounds: [[10, 'Sip'], [20, 'Sip'], [30, 'Sip'], [40, 'Gulp']] }
  const honey = servingEntries(report).filter(entry => entry.key === '620:0')
  assert.deepEqual(honey, [{
    key: '620:0', stack, drink: true, gain: 6, container: 374, sounds: [5040, 5040, 5040, 6720],
  }])
  for (const bad of [
    cases => { cases.serving_stack['620:0'].meta = 0 },
    cases => { cases.meal_cue['620/40'].sounds[3][0] = 32 },
    cases => { cases.meal_cue['620/40'].sounds[0][1] = 'Bite' },
    cases => { cases.direct_meal['state/23'].servings['620:0'][1] = 325 },
    cases => { delete cases.direct_meal['state/23'].servings['620:0'] },
  ]) {
    const copy = structuredClone(report)
    bad(copy.cases)
    assert.throws(() => servingEntries(copy), assert.AssertionError)
  }
})

test('old and new saves keep the full tagged item shape through cancellation', () => {
  const report = sample()
  const c = report.cases
  const probe = c.direct_meal['state/23']
  function add(key, food = 0) {
    const [id, meta] = key.split(':').map(Number)
    if (id === 373) c.bottle_use['Survival/' + meta] = { ...c.bottle_use['Survival/0'], meta }
    else {
      c.food[id] = { food_gain: food, container: null }
      c.meal_cue[id + '/32'] = c.meal_cue['366/32']
    }
    probe.servings[key] = [food, id === 373 ? 374 : null, 1]
    probe.cancelled++
    probe.completed++
  }
  for (const id of [515, 516, 517, 518]) add(id + ':0', 1)
  for (const meta of [8205, 8269]) add('373:' + meta)
  const old = servingEntries(report)
  for (const { key, stack } of old.slice(2).filter(x => x.stack.id >= 515 || x.key.match(/^373:82(05|69)$/))) {
    const [id, meta] = key.split(':').map(Number)
    assert.deepEqual(stack, { id, meta: { aquatic_item: meta }, count: 1 })
  }
  add('199:0', 2)
  add('584:0', 6)
  add('585:0', 3)
  add('373:4101')
  c.serving_stack = Object.fromEntries(old.map(({ key, stack }) => [key, stack]))
  c.serving_stack['199:0'] = { id: 199, count: 1, meta: { material: 0 } }
  for (const key of ['584:0', '585:0', '373:4101']) {
    const [id, meta] = key.split(':').map(Number)
    c.serving_stack[key] = { id, meta: { elixir_item: meta }, count: 1 }
  }
  c.elixir = Object.fromEntries(Object.keys(c.serving_stack).filter(k => k.startsWith('373:'))
    .map(key => [key.replace(':', '/'), { form: 'Drink' }]))
  c.elixir['580/4'] = { form: 'Lingering' }
  assert.equal(servingEntries(report).length, old.length + 4)
  for (const bad of [0, { elixir_item: 0 }, { material: 1 }, { material: 0, other: 0 }]) {
    const changed = structuredClone(report)
    changed.cases.serving_stack['199:0'].meta = bad
    assert.throws(() => servingEntries(changed), /199:0/)
  }
  for (const bad of [4101, { aquatic_item: 4101 }, { elixir_item: 4102 }, { elixir_item: 4101, other: 0 }]) {
    const changed = structuredClone(report)
    changed.cases.serving_stack['373:4101'].meta = bad
    assert.throws(() => servingEntries(changed), /373:4101/)
  }
  delete c.bottle_use['Survival/4101']
  assert.throws(() => servingEntries(report), /drinkable bottles/)
})

test('browser replay rejects missing, duplicate and substituted servings', () => {
  const broken = [
    c => { delete c.food[366] },
    c => { c.bottle_use['Survival/8197'].meta = 0 },
    c => { c.bottle_use['Survival/16384'].ticks = 32 },
    c => { c.direct_meal['state/23'].cancelled = 4 },
    c => { c.direct_meal['state/23'].servings['282:0'][1] = null },
    c => { c.direct_meal['state/23'].servings['366:0'][0] = 5 },
    c => { c.direct_meal['state/23'].servings['373:0'][2] = 0 },
    c => { c.meal_cue['366/32'].sounds[3][0] = 31 },
  ]
  for (const change of broken) {
    const report = sample()
    change(report.cases)
    assert.throws(() => servingEntries(report), assert.AssertionError, String(change))
  }
})

test('browser replay checks both parents with every listed feed and six meats for wolves', () => {
  const { cases } = sample()
  cases.family = {
    'Chicken/295': { food: 295, servings: 2, health: 4, cooldown_ticks: 6000 },
    'Sheep/124': { food: 124, servings: 2, health: 8, cooldown_ticks: 6000 },
  }
  const hand = id => ({ hand: { id, count: 1, meta: 0 } })
  cases.farm_pair = { 'Chicken/295/Survival/lane': hand(295), 'Sheep/124/Survival/gate': hand(124) }
  cases.husbandry = { wolf: { tamed_health: 20 } }
  for (const id of [319, 320, 363, 364, 365]) cases.food[id] = { food_gain: 2 }
  const rows = feedPairs(cases)
  assert.deepEqual(rows.slice(0, 2).map(r => [r.kind, r.id]), [['Chicken', 295], ['Sheep', 124]])
  assert.deepEqual(rows.filter(r => r.kind === 'Wolf').map(r => r.id), [319, 320, 363, 364, 365, 366])
  delete cases.farm_pair['Sheep/124/Survival/gate']
  assert.throws(() => feedPairs(cases), /Incomplete farm/)
  cases.farm_pair['Sheep/124/Survival/gate'] = hand(124)
  for (const [kind, id] of [['Pig', 659], ['Pig', 685], ['Chicken', 684], ['Chicken', 687], ['Chicken', 688]]) {
    const key = kind + '/' + id
    cases.family[key] = { food: id, servings: 2, health: 4, cooldown_ticks: 6000 }
    const pair = hand(id)
    cases.farm_pair[key + '/Survival/lane'] = pair
    assert.throws(() => feedPairs(cases), assert.AssertionError)
    pair.hand.meta = { material: 0 }
    assert.deepEqual(feedPairs(cases).find(row => row.id === id).meta, pair.hand.meta)
  }
  cases.family['Pig/585'] = { food: 585, servings: 2, health: 10, cooldown_ticks: 6000 }
  const carrot = { id: 585, count: 1, meta: { elixir_item: 0 } }
  cases.farm_pair['Pig/585/Survival/gate'] = { hand: carrot }
  assert.deepEqual(feedPairs(cases).find(r => r.kind === 'Pig' && r.id === 585).meta, carrot.meta)
  for (const bad of [0, { elixir_item: 1 }, { aquatic_item: 0 }]) {
    cases.farm_pair['Pig/585/Survival/gate'].hand = { ...carrot, meta: bad }
    assert.throws(() => feedPairs(cases), /Pig.585/)
  }
  cases.farm_pair['Pig/585/Survival/gate'].hand = carrot
  delete cases.food[319]
  assert.throws(() => feedPairs(cases), /Missing meat 319/)
  cases.family['Sheep/124'].food = 296
  assert.throws(() => feedPairs(cases), /Sheep\/124/)
})

test('current meals preserve short timing, bottle disposal, bowl returns and material tags', () => {
  const report = sample()
  const c = report.cases
  const probe = c.direct_meal['state/23']
  c.item = { 677: {}, 682: {} }
  c.meal_cue['677/32'] = c.meal_cue['335/32']
  c.meal_cue['682/32'] = c.meal_cue['282/32']
  c.meal_cue['656/16'] = { sounds: [[8, 'Bite'], [16, 'Finish']] }
  for (const [id, gain, container] of [
    [677, 0, null], [682, 6, 281], [656, 1, null], [650, 4, null], [720, 8, null], [411, 3, null],
  ]) {
    if (!c.item[id]) {
      c.food[id] = { food_gain: gain, container }
      if (id !== 656) c.meal_cue[id + '/32'] = c.meal_cue['366/32']
    }
    probe.servings[id + ':0'] = [gain, container, 1]
    probe.cancelled++
    probe.completed++
  }
  const meals = servingEntries(report)
  for (const id of [677, 682, 656, 650, 720, 411]) {
    const entry = meals.find(e => e.stack.id === id)
    assert.deepEqual(entry.stack.meta, { material: 0 })
    assert.equal(entry.drink, id === 677)
    assert.equal(entry.container, id === 682 ? 281 : null)
    if (id === 656) assert.deepEqual(entry.sounds, [4080, 9120])
  }
  c.meal_cue['656/16'] = c.meal_cue['366/32']
  assert.throws(() => servingEntries(report), /656:0/)
})
