import { strict as assert } from 'node:assert'
import { test } from 'node:test'
import { cases, verifyBatch } from './mob-frames.mjs'

test('batches cover the exact Studio roster and keep distinct alternate poses', () => {
  for (const size of [1, 31, 32, 33, 92, 113]) {
    const mobs = Array.from({ length: size }, (_, i) => ({ key: 'mob:Species' + i, young: i % 2 === 0 }))
    const batches = cases(mobs)
    const keys = batches.flat()
    assert.deepEqual(keys.slice(0, size), mobs.map(m => m.key))
    assert.deepEqual(keys.slice(size, size + Math.ceil(size / 2)),
      mobs.filter(m => m.young).map(m => m.key + ' young'))
    assert.equal(new Set(keys).size, keys.length)
    assert(batches.every(group => group.length > 0 && group.length <= 32))
    assert(keys.includes('mob:Dragon front frame 6'))
    assert(keys.includes('mob:Sheep dye 14 shorn walk side frame 7'))
  }
})

test('an empty, duplicated or non-mob listing never counts as coverage', () => {
  for (const rows of [[], [{}], [{ key: 'mob:Cow' }, { key: 'mob:Cow' }], [{ key: 'projectile:Egg' }]]) {
    assert.throws(() => cases(rows), /inspector key/)
  }
})

test('equal but incomplete captures cannot stand in for a complete batch', () => {
  const manifest = { look: 'classic', frames: [{ case: 'mob:Cow' }] }
  verifyBatch(['mob:Cow'], manifest, 'classic')
  for (const missing of [[], ['mob:Goat'], ['mob:Cow', 'mob:Goat']]) {
    assert.throws(() => verifyBatch(missing, manifest, 'classic'), /roster/)
  }
  assert.throws(() => verifyBatch(['mob:Cow'], manifest, 'storybook'), /roster/)
})
