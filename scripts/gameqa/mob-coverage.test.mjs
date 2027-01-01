import assert from 'node:assert/strict'
import { test } from 'node:test'
import { inspect, nominal, panel, reconcile, sampled } from './mob-coverage.mjs'

test('the old square fringe fails even though its pixels fit the sheet', () => {
  const part = { units: [16, 4, 6], skin: 'Cow', size: [16, 16, 6], marks: '000000006200' }
  const broken = inspect(part, 0, 1, nominal('Cow'))
  assert.equal(broken.stretch, 4)
  assert.equal(broken.reason, 'review')
  part.size[1] = 4
  const fixed = inspect(part, 0, 1, nominal('Cow'))
  assert.equal(fixed.stretch, 1)
  assert.equal(fixed.reason, 'detail')
  part.size[1] = 0
  assert.throws(() => inspect(part, 0, 1, 32), /Degenerate/)
})

test('reverse checks reject orphan sheets, missing command-only content or unlisted young forms', () => {
  const game = ['Cow', 'LanternMoth', 'Wither']
  const names = [...game, 'ChargedCreeper', 'SaddledPig', 'ZombieVillager', 'Dragon']
  const roster = names.map(name => ({ key: 'mob:' + name, name, young: name === 'Cow' }))
  const live = Object.fromEntries(names.map(name => [name, 1]))
  const page = { skins: { ...live }, gear: [] }
  const data = { game, live, young: ['Cow'], cages: { CowSpawner: 'Cow' },
    eggs: ['Dragon', 'LanternMoth', 'Wither'].map(skin => ({ skin, command: true })),
    looks: { classic: page } }
  reconcile(roster, data)
  assert.throws(() => reconcile(roster, { ...data, looks: { classic: page, other: page } }), /artwork/)
  assert.throws(() => reconcile(roster, { ...data, young: [] }), /Young/)
  assert.throws(() => reconcile(roster, { ...data, eggs: [] }), /Command-only/)
  const missing = data.eggs.filter(e => e.skin !== 'LanternMoth')
  assert.throws(() => reconcile(roster, { ...data, eggs: missing }), /Command-only/)
  const extra = [...data.eggs, { skin: 'Cow', command: true }]
  assert.throws(() => reconcile(roster, { ...data, eggs: extra }), /Command-only/)
  assert.throws(() => reconcile(roster, { ...data, cages: { Foo: 'Missing' } }), /cage/)
  page.skins.Extra = 1
  assert.throws(() => reconcile(roster, data), /inventory/)
})

test('the adult shaggy fringe has a named 9 by 4 panel beneath its crown', () => {
  const fringe = { size: [9, 4, 3], u: 58, v: 69 }
  assert.deepEqual([0, 1, 2, 3, 4, 5].map(side => panel(fringe, side)), [
    [70, 72], [58, 72], [70, 69], [61, 69], [61, 72], [73, 72],
  ])
})

test('a cropped, mirrored attachment reports sampled pixels and cannot escape the panel', () => {
  const part = { part: 'BeardTip', u: 7, v: 19, size: [8, 8, 4], units: [8, 8, 4],
    marks: '000000000000', directed: [] }
  part.directed[4] = [11, 4, 5, 12]
  const { origin, size } = sampled(part, 4)
  assert.deepEqual(origin, [12, 23])
  assert.deepEqual(size, [6, 8, 4])
  assert.equal(inspect(part, 0, 1, 32, size).reason, 'review')
  part.directed[4] = [13, 4, 5, 12]
  assert.throws(() => sampled(part, 4), /leaves its panel/)
})

test('mirrored panels retain their sampled origin and both directed axes', () => {
  const part = { u: 7, v: 19, size: [8, 8, 4], directed: [] }
  for (const [ends, mirror] of [
    [[4, 4, 12, 12], 'none'], [[12, 4, 4, 12], 'u'],
    [[4, 12, 12, 4], 'v'], [[12, 12, 4, 4], 'uv'],
  ]) {
    part.directed[4] = ends
    assert.deepEqual(sampled(part, 4), { origin: [11, 23], size: [8, 8, 4], mirror })
  }
})
