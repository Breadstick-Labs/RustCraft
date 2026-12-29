// Run from site/ with the Studio binary on PATH, or set STUDIO.
import { execFileSync } from 'node:child_process'
import { existsSync, mkdirSync, writeFileSync } from 'node:fs'
import sharp from 'sharp'

const studio = process.env.STUDIO || 'rustcraft-studio'
const cache = 'test-results/parade'
mkdirSync(cache, { recursive: true })
const { mobs } = JSON.parse(execFileSync(studio, ['actors', 'list'], { stdio: ['ignore', 'pipe', 'inherit'] }))
const entries = []
for (const mob of mobs) {
  const action = ['walk', 'hover', 'swim', 'hop'].find(key => mob[key])
  const lane = action === 'swim' ? 'water' :
    action === 'hover' || ['Dragon', 'Breeze'].includes(mob.name) ? 'sky' : 'land'
  const period = action === 'swim' && mob.name.includes('Squid') ? 40 : 20
  const count = action || mob.name === 'Dragon' ? 8 : 1
  for (const young of ['Chicken', 'Pig', 'Sheep'].includes(mob.name) ? [false, true] : [false]) {
    const name = mob.name + (young ? 'Young' : '')
    const frames = []
    for (let i = 0; i < count; i++) {
      const file = cache + '/' + name + i + '.png'
      const args = ['preview', mob.key, file, 'side']
      if (young) args.push('young')
      if (action) args.push(action)
      args.push('frame', String(Math.floor(i * period / count)))
      if (!existsSync(file)) execFileSync(studio, args, { stdio: 'inherit' })
      frames.push(file)
    }
    entries.push({ name, lane, frames })
  }
}

// Studio fits each actor to its own viewport. Set longest dimensions in CSS pixels.
const sizes = {
  Chicken: 34, ChickenYoung: 19, PigYoung: 32, SheepYoung: 33, Sheep: 55, Pig: 52,
  Cow: 66, Horse: 80, Camel: 92, CamelHusk: 92, IronGolem: 79, Giant: 91,
  Enderman: 83, Warden: 85, Sniffer: 86, Ravager: 80, PolarBear: 76,
  Armadillo: 36, Cat: 42, Ocelot: 42, Rabbit: 27, Fox: 48, Frog: 26, Turtle: 40,
  Silverfish: 24, Endermite: 23, CaveSpider: 36, Bee: 28, Parrot: 31, Bat: 26,
  Ghast: 53, HappyGhast: 52, Dragon: 155, Phantom: 60, Wither: 55,
  Cod: 25, TropicalFish: 23, Pufferfish: 20, Salmon: 35, Dolphin: 52,
}
const atlas = []
const roster = []
let y = 0
for (const { name, lane, frames } of entries) {
  // Use one crop for the entire cycle so the feet and wings don't shift the camera.
  const poses = []
  let left = Infinity, top = Infinity, right = 0, bottom = 0
  for (const file of frames) {
    const { data, info: { width, height } } = await sharp(file).ensureAlpha().raw().toBuffer({ resolveWithObject: true })
    const raw = { width, height, channels: 4 }
    for (let i = 0; i < data.length; i += 4) {
      if (data[i] === data[0] && data[i + 1] === data[1] && data[i + 2] === data[2]) {
        data[i + 3] = 0
        continue
      }
      const x = i / 4 % width
      const row = Math.floor(i / 4 / width)
      left = Math.min(left, x)
      top = Math.min(top, row)
      right = Math.max(right, x)
      bottom = Math.max(bottom, row)
    }
    poses.push(sharp(data, { raw }))
  }
  const crop = { left, top, width: right - left + 1, height: bottom - top + 1 }
  const size = sizes[name] ?? { land: 60, sky: 39, water: 30 }[lane]
  const scale = Math.min(size / Math.max(crop.width, crop.height), (lane === 'water' ? 30 : 90) / crop.height)
  const w = Math.round(crop.width * scale), h = Math.round(crop.height * scale)
  for (const [index, pose] of poses.entries()) {
    const input = await pose.extract(crop).resize(w, h, { fit: 'fill' })
      .modulate({ brightness: 1.42, saturation: 1.15 }).png().toBuffer()
    atlas.push({ input, left: index * w, top: y })
  }
  roster.push({ name, lane, y, w, h, count: poses.length })
  y += h
}
const width = Math.max(...roster.map(m => m.w * m.count))
await sharp({ create: { width, height: y, channels: 4, background: '#0000' } })
  .composite(atlas).webp({ quality: 88, effort: 5 }).toFile('public/parade.webp')
writeFileSync('public/mobs.json', '[\n  ' + roster.map(m => JSON.stringify(m)).join(',\n  ') + '\n]\n')

// A transparent, repeating foreground for visitors without animation or JavaScript.
const still = []
for (const [name, left, baseline] of [
  ['Sheep', 35, 144], ['SheepYoung', 101, 144], ['Bee', 141, 52], ['Creeper', 218, 144],
  ['Pig', 325, 144], ['Chicken', 436, 144], ['ChickenYoung', 480, 144], ['Fox', 559, 144],
  ['Parrot', 380, 49], ['Salmon', 55, 188], ['TropicalFish', 275, 190], ['Dolphin', 496, 193],
]) {
  const mob = roster.find(m => m.name === name)
  const frame = atlas.find(item => item.top === mob.y)
  still.push({ input: frame.input, left, top: baseline - mob.h })
}
await sharp({ create: { width: 640, height: 200, channels: 4, background: '#0000' } })
  .composite(still).webp().toFile('public/parade-still.webp')
