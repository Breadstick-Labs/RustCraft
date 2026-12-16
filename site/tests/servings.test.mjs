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
  cases.farm_pair = { 'Chicken/295/Survival/lane': {}, 'Sheep/124/Survival/gate': {} }
  cases.husbandry = { wolf: { tamed_health: 20 } }
  for (const id of [319, 320, 363, 364, 365]) cases.food[id] = { food_gain: 2 }
  const rows = feedPairs(cases)
  assert.deepEqual(rows.slice(0, 2).map(r => [r.kind, r.id]), [['Chicken', 295], ['Sheep', 124]])
  assert.deepEqual(rows.filter(r => r.kind === 'Wolf').map(r => r.id), [319, 320, 363, 364, 365, 366])
  delete cases.farm_pair['Sheep/124/Survival/gate']
  assert.throws(() => feedPairs(cases), /Incomplete farm/)
  cases.farm_pair['Sheep/124/Survival/gate'] = {}
  delete cases.food[319]
  assert.throws(() => feedPairs(cases), /Missing meat 319/)
  cases.family['Sheep/124'].food = 296
  assert.throws(() => feedPairs(cases), /Sheep\/124/)
})
