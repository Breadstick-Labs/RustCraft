import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'

for (const look of ['classic', 'storybook']) {
  const csv = new URL('../../native/assets/mobs/' + look + '/parts.csv', import.meta.url)
  const rows = readFileSync(csv, 'utf8').trim().split(/\r?\n/).slice(1).map(line => line.split(','))
  test(look + ' part names use the same local directions as the UV panels', () => {
    for (const [skin, name, joint, cx] of rows) {
      // The dragon records the segment ordinal instead of a rest center.
      // A wrist or hip at the origin takes its side from its parent.
      const side = skin === 'Dragon'
        ? ({ 4: -1, 5: 1, 6: -1, 7: 1 })[joint]
        : Math.sign(Number(cx))
      if (side) assert.ok(!name.includes(side > 0 ? 'West' : 'East'), skin + '/' + name)
    }
  })
  test(look + ' names the ages and attachments used by the painter', () => {
    const names = new Set(rows.map(([skin, name]) => skin + '/' + name))
    for (const age of ['Adult', 'Calf']) {
      for (const climate of ['', 'Cold']) assert.ok(names.has('Cow/' + age + climate + 'Coat'))
      for (const side of ['East', 'West']) assert.ok(names.has('Cow/' + age + 'Ear' + side))
    }
    for (const age of ['Adult', 'Pup']) {
      assert.ok(names.has('Wolf/' + age + 'Collar'))
      assert.ok(names.has('Wolf/' + age + 'Muzzle'))
    }
    for (const age of ['Adult', 'Hatchling']) {
      for (let arm = 0; arm < 8; arm++) {
        for (const segment of ['Root', 'Elbow', 'Tip']) {
          const key = 'GlowSquid/' + age + 'Arm' + arm + segment
          assert.ok(names.has(key), key)
        }
      }
    }
    for (const key of ['Goat/BeardTip', 'Goat/ThroatRuff', 'Pig/AdultWarmCoat', 'Pig/PigletWarmCoat',
      'Parrot/EyeWest', 'Chicken/ChickWingEast', 'Sheep/AdultShornCoat']) assert.ok(names.has(key), key)
  })
}
