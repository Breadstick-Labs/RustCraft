// Optional browser checks for feeding an animal while the player is hungry.
import assert from 'node:assert/strict'
import { expect, test } from '@playwright/test'

export function feedPairs(cases) {
  const testedPairs = new Map()
  for (const [name, trial] of Object.entries(cases.farm_pair)) {
    const [kind, token, mode] = name.split('/')
    const id = Number(token)
    const meta = id === 585 ? { elixir_item: 0 } : [659, 684, 685, 687, 688].includes(id) ? { material: 0 } : 0
    assert.deepEqual(trial.hand, { id, meta, count: mode === 'Creative' ? 3 : 1 }, name)
    testedPairs.set(kind + '/' + token, trial.hand.meta)
  }
  assert.deepEqual(new Set(Object.keys(cases.family)), new Set(testedPairs.keys()), 'Incomplete farm animal and food list')
  const pairs = Object.entries(cases.family).map(([key, row]) => {
    const [kind, item] = key.split('/')
    assert.equal(key, kind + '/' + row.food)
    assert.equal(row.servings, 2)
    return { kind, id: Number(item), meta: testedPairs.get(key), health: row.health, cooldown: row.cooldown_ticks }
  })
  // Owned wolves have additional owner, health and sitting rules. They do
  // not participate in the simulation's unowned farm animal scenarios.
  const health = cases.husbandry.wolf.tamed_health
  for (const id of [319, 320, 363, 364, 365, 366]) {
    assert(cases.food[id]?.food_gain > 0, 'Missing meat ' + id)
    pairs.push({ kind: 'Wolf', id, health, cooldown: 6000 })
  }
  return pairs
}

function pasture(info, { kind, id, health, meta = 0 }, variant = 'pair') {
  const { explorer, player, life } = info
  const [x, y, z] = player.feet
  const shorter = kind === 'Chicken' || kind === 'Wolf'
  const pitch = variant === 'young' ? -0.515 : shorter ? -0.46 : -0.38
  Object.assign(player, { yaw: -Math.atan(0.5), pitch, slot: 0 })
  explorer.owner = 123
  explorer.pack.items.belt[0] = { id, count: 3, meta }
  Object.assign(explorer.vitals, { food: 4, saturation: 0 })
  Object.assign(life.rules, { spawn_monsters: false, spawn_animals: false })
  // World generation may already have spawned members of this species.
  // Only the two named parents should be present for the count below.
  life.entities = []
  for (const side of variant === 'pair' ? [-1, 1] : [-1]) {
    const animal = ++life.next_id
    life.entities.push({
      id: animal, at: [x + side, y, z - 2], age: 0, kit: 0,
      form: kind === 'Sheep' ? { Wool: { dye: 0, shorn: false } } : 'Natural',
      body: variant === 'young' ? { Young: kind } : { Creature: kind },
      health: variant === 'hurt' ? 14 : health,
    })
    if (kind === 'Wolf') {
      life.environment.owner[animal] = variant === 'guest' ? 456 : explorer.owner
      if (variant === 'seated') life.environment.sitting.push(animal)
    }
  }
}

function checkFamily({ life, explorer }, { kind, id, health, cooldown, meta = 0 }) {
  const parents = life.entities.filter(e => e.body.Creature === kind)
  const babies = life.entities.filter(e => e.body.Young === kind)
  expect(parents).toHaveLength(2)
  expect(babies).toHaveLength(1)
  const baby = babies[0]
  expect(baby.health).toBe(health)
  expect(explorer.pack.items.belt[0]).toEqual({ id, meta, count: 1 })
  expect(explorer.journal.used[id]).toBe(2)
  expect(explorer.vitals.food).toBe(4)
  const born = life.time - baby.age
  for (const parent of parents) {
    expect(life.environment.love[parent.id]).toBeUndefined()
    expect(life.environment.cooldown[parent.id]).toBe(born + cooldown)
  }
  if (kind === 'Wolf') {
    for (const wolf of [...parents, baby]) {
      expect(life.environment.owner[wolf.id]).toBe(explorer.owner)
      expect(life.environment.sitting).not.toContain(wolf.id)
    }
  }
  return { id: baby.id, born }
}

const care = [
  ['guest', 'Fed · Ready to pair'],
  ['seated', 'Fed · Wolf is sitting'],
  ['hurt', 'Wolf fed'],
  ['young', 'Fed · Growing faster'],
  ['meal', 'Meal finished'],
]

export function registerFeedingTests(cases, entries, controls, helpers) {
  const pairs = feedPairs(cases)
  const chicken = entries.find(e => e.stack.id === 366)
  const wolf = pairs.find(e => e.kind === 'Wolf' && e.id === chicken.stack.id)
  const { survivalFixture, reopenWorld } = helpers
  for (const touch of [false, true]) {
    test.describe('@families ' + (touch ? 'touch' : 'mouse'), () => {
      test.use({ hasTouch: touch, isMobile: touch })
      for (const pair of pairs) {
        test('feed and reload ' + pair.kind + ' with ' + pair.id, async ({ page, context }) => {
          const input = await controls(page, context, touch, helpers)
          await survivalFixture(page, info => pasture(info, pair))
          await input.toolbar()
          const world = page.locator('#world')
          await input.use(340)
          await expect(world).toHaveAttribute('aria-description', 'Fed · Ready to pair')
          await input.use(340)
          if (pair.kind === 'Wolf') {
            // On an already fed pet the owner issues a sit or stand order.
            await expect(world).toHaveAttribute('aria-description', 'Already fed · Wolf is sitting')
            await input.use(340)
          }
          await expect(world).toHaveAttribute('aria-description', 'Already fed · Ready to pair')
          await input.faceRightAnimal()
          await input.use(782)
          await expect(world).toHaveAttribute('aria-description', 'Fed · Ready to pair')
          await expect(world).toHaveAttribute('aria-description', 'New offspring', { timeout: 35000 })
          const before = checkFamily(await input.checkpoint(), pair)
          await reopenWorld(page)
          await input.toolbar()
          expect(checkFamily(await input.checkpoint(), pair)).toEqual(before)
          expect(input.errors).toEqual([])
        })
      }
      for (const [variant, hint] of care) {
        test('cooked chicken facing a wolf · ' + variant, async ({ page, context }) => {
          const input = await controls(page, context, touch, helpers)
          let start
          await survivalFixture(page, info => {
            start = info.life.time
            pasture(info, wolf, variant)
            info.explorer.pack.items.belt[1] = null
          })
          await input.toolbar()
          if (variant === 'meal') await input.eat(chicken, true)
          else await input.use(340)
          const world = page.locator('#world')
          await expect(world).toHaveAttribute('aria-description', hint)
          if (variant === 'guest') {
            // Anyone may offer a meal. The owner alone can issue orders.
            await input.use(340)
            await expect(world).toHaveAttribute('aria-description', 'Already fed · Ready to pair')
            await input.select(2)
            await input.use(340)
            await expect(world).toHaveAttribute('aria-description', 'Only the owner can do that')
          }
          const { life, explorer } = await input.checkpoint()
          const pet = life.entities.find(e => e.body.Creature === 'Wolf' || e.body.Young === 'Wolf')
          expect(pet.health).toBe(variant === 'hurt' ? 14 + 2 * chicken.gain : wolf.health)
          expect(life.environment.sitting.includes(pet.id)).toBe(variant === 'seated')
          const until = life.environment.love[pet.id]
          if (variant === 'guest' || variant === 'seated') {
            expect(until).toBeGreaterThanOrEqual(start + 600)
            expect(until).toBeLessThanOrEqual(life.time + 600)
          } else expect(until).toBeUndefined()
          expect(life.environment.owner[pet.id]).toBe(variant === 'guest' ? 456 : explorer.owner)
          expect(explorer.vitals.food).toBe(variant === 'meal' ? 4 + chicken.gain : 4)
          expect(explorer.journal.used[366]).toBe(1)
          expect(explorer.pack.items.belt[0]).toEqual({ id: 366, count: 2, meta: 0 })
          if (variant === 'young') {
            const elapsed = life.time - start
            // Feeding advances one tenth of the remaining growth in whole
            // seconds. The action can land on any tick before the save.
            const boost = pet.age - elapsed
            expect(boost % 20).toBe(0)
            expect(boost).toBeGreaterThanOrEqual(Math.floor((24000 - elapsed) / 200) * 20)
            expect(boost).toBeLessThanOrEqual(2400)
          }
          expect(input.errors).toEqual([])
        })
      }
    })
  }
}
