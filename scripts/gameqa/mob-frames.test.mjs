import { strict as assert } from 'node:assert'
import { test } from 'node:test'
import { mkdirSync, mkdtempDisposableSync, readFileSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { additionPlan, cases, main, verifyBatch } from './mob-frames.mjs'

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

test('explicit additions allow a case to move between batches without dropping an old case', () => {
  const old = [['mob:Cow', 'mob:Goat'], ['mob:Wolf']]
  const current = [['mob:Cow', 'mob:Moth'], ['mob:Goat', 'mob:Wolf']]
  const added = ['mob:Moth']
  assert.deepEqual(additionPlan(old, current, added).map(g => [g.left, g.right, g.keys]), [
    [0, 0, ['mob:Cow']], [null, 0, ['mob:Moth']], [0, 1, ['mob:Goat']], [1, 1, ['mob:Wolf']],
  ])
  assert.throws(() => additionPlan(old, [current[0]], added), /Missing case/)
  assert.throws(() => additionPlan(old, [...current, ['mob:Wolf']], added), /duplicate case/)
  assert.throws(() => additionPlan(old, [...current, ['mob:Dragon']], added), /Unexpected case/)
  assert.throws(() => additionPlan(old, current, [...added, ...added]), /exactly once/)
  assert.throws(() => additionPlan(old, current, [...added, 'mob:Cow']), /exactly once/)
  assert.throws(() => additionPlan(old, current, ['mob:Other']), /exactly once/)
  assert.throws(() => additionPlan(old, current, []), /exactly once/)
})

test('the strict path rejects additions and the explicit path verifies them in both looks', async t => {
  const dir = mkdtempDisposableSync(join(tmpdir(), 'rustcraft-roster-'))
  t.after(() => dir.remove())
  const sharp = createRequire(new URL('../../site/package.json', import.meta.url))('sharp')
  const pixel = (change = 0) => sharp(Buffer.from([1, 2, 3, 255, 4, 5, 6 + change, 255]),
    { raw: { width: 2, height: 1, channels: 4 } }).png().toBuffer()
  const base = join(dir.path, 'base'), next = join(dir.path, 'next')
  const out = name => join(dir.path, name)
  const host = { platform: 'test', arch: 'test', backend: null }
  for (const [path, batches] of [[base, [['mob:Goat', 'mob:Wolf']]], [next, [['mob:Moth'], ['mob:Goat', 'mob:Wolf']]]]) {
    mkdirSync(path)
    writeFileSync(join(path, 'roster.json'), JSON.stringify(batches))
    for (const look of ['classic', 'storybook']) {
      for (const [index, keys] of batches.entries()) {
        const batch = join(path, look + '-' + index)
        mkdirSync(batch)
        const frames = keys.map((key, i) => ({ case: key, file: i + '.png', width: 2, height: 1 }))
        writeFileSync(join(batch, 'frames.json'), JSON.stringify({ format: 1, look, host, frames }))
        for (const f of frames) writeFileSync(join(batch, f.file), await pixel())
      }
    }
  }
  await assert.rejects(main(['compare', base, next, out('strict')]), /Different inspector inventories/)
  const compare = name => main(['compare-added', base, next, out(name), 'mob:Moth'])
  assert.equal(await compare('match'), 0)
  assert.deepEqual(JSON.parse(readFileSync(join(out('match'), 'summary.json'))).counts, { added: 2, equal: 4 })
  writeFileSync(join(next, 'classic-1/0.png'), await pixel(10))
  assert.equal(await compare('diff'), 1)
  writeFileSync(join(next, 'storybook-0/0.png'), 'not an image')
  assert.equal(await compare('bad'), 2)
})
