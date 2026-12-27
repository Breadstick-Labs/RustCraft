// Join the live, independent selectors to part names and dimensions only
// after Studio has baked and reconciled the actual meshes in both looks.
import { spawnSync } from 'node:child_process'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { isDeepStrictEqual } from 'node:util'
import { cases, studioHash, verifyBatch } from './mob-frames.mjs'
import { runFrames } from './frames.mjs'

const source = fileURLToPath(new URL('../../native/assets/mobs/', import.meta.url))
const sides = ['west', 'east', 'bottom', 'top', 'front', 'back']
const axes = [[2, 1], [2, 1], [0, 2], [0, 2], [0, 1], [0, 1]]
const { families } = JSON.parse(readFileSync(join(source, 'manifest.json'), 'utf8'))
const density = new Map(families.flatMap(family => family.skins.map(skin => [skin, family])))
const ratio = (x, y) => Math.max(x / y, y / x)
const equal = (left, right, message) => {
  if (!isDeepStrictEqual(left, right)) throw Error(message)
}

export function nominal(skin, story) {
  const family = density.get(skin)
  if (!family) throw Error('No density profile for ' + skin)
  return story ? family.storybook : family.classic
}

function load(look) {
  const text = readFileSync(join(source, look, 'parts.csv'), 'utf8')
  const index = new Map()
  for (const line of text.trim().split(/\r?\n/).slice(1)) {
    const [skin, part, joint, x, y, z, a, b, c, marks, u, v, w, h, d, mode] = line.split(',')
    const key = [skin, u, v].join(',')
    if (index.has(key)) throw Error('Duplicate UV origin ' + key)
    index.set(key, { skin, part, joint: +joint, center: [+x, +y, +z], grid: [+a, +b, +c],
      marks, u: +u, v: +v, size: [+w, +h, +d], mode })
  }
  return index
}

export function inspect(part, x, y, target, dimensions = part.size) {
  const { units, marks, skin } = part
  const size = dimensions
  const u = units[x] / size[x]
  const v = units[y] / size[y]
  if (![u, v].every(n => Number.isFinite(n) && n > 0)) throw Error('Degenerate face in ' + part.part)
  const stretch = ratio(u, v)
  const tiny = Math.min(size[x], size[y]) < 4
  const dynamic = skin === 'Dragon' && part.center[1] !== 0
  const detail = marks !== '000000000000'
  const capped = Math.max(...size) >= 52
  const deviations = [x, y].map(i => Math.abs(size[i] - units[i] * target / 32))
  const unexpected = !dynamic && ((!tiny && stretch > 1.4) || (!detail && !capped && Math.max(...deviations) > 1.12))
  const reason = unexpected ? 'review' : dynamic ? 'deforming' : tiny ? 'pixel-grid'
    : capped ? 'large' : detail ? 'detail' : 'regular'
  return { u, v, stretch, reason }
}

function neighbors(parts) {
  const largest = parts.map(() => 1)
  for (let i = 0; i < parts.length; i++) {
    const a = parts[i]
    if (a.skin === 'Dragon') continue // dynamic parts have no fixed center
    for (let j = i + 1; j < parts.length; j++) {
      const b = parts[j]
      if (a.center.some((n, axis) => Math.abs(n - b.center[axis]) * 2 > a.grid[axis] + b.grid[axis] + 2)) continue
      const gap = ratio(a.density, b.density)
      largest[i] = Math.max(largest[i], gap)
      largest[j] = Math.max(largest[j], gap)
    }
  }
  return largest
}

// Origin of a face in its source PNG. Keep these separate from page
// positions, which can move when a new sheet is added to a look.
export function panel({ u, v, size: [w, , d] }, side) {
  const [x, y] = [[d + w, d], [0, d], [d + w, 0], [d, 0], [d, d], [2 * d + w, d]][side]
  return [u + x, v + y]
}

// The rig or bridge may reverse or crop a face inside its assigned
// box net. Report the sampled rectangle rather than the entire allocation.
export function sampled(part, side) {
  const [left, top] = panel(part, side)
  const [x, y] = axes[side]
  const { size, directed } = part
  if (!directed) return { origin: [left, top], size, mirror: part.skin === 'Dragon' ? 'n/a' : 'none' }
  const [a, b, c, d] = directed[side]
  const u = part.u + Math.min(a, c), v = part.v + Math.min(b, d)
  const w = Math.abs(c - a), h = Math.abs(d - b)
  if (![u, v, w, h].every(Number.isInteger) || !w || !h ||
      u < left || v < top || u + w > left + size[x] || v + h > top + size[y]) {
    throw Error('Directed UV leaves its panel on ' + part.part)
  }
  const pixels = size.slice()
  pixels[x] = w
  pixels[y] = h
  const mirror = (a > c ? 'u' : '') + (b > d ? 'v' : '')
  return { origin: [u, v], size: pixels, mirror: mirror || 'none' }
}

export function surfaces(look, page, csv) {
  const index = load(look)
  const counts = {}
  const coverage = {}
  for (const [skin, mapping] of Object.entries(page.skins)) {
    const target = nominal(skin, look === 'storybook')
    const parts = mapping.map(([u, v, size, extent, family, sockets, pivots, motion, directed]) => {
      const key = [skin, u, v].join(',')
      const part = index.get(key)
      if (!part) throw Error('Missing source part ' + key)
      index.delete(key)
      equal(size, part.size, 'Stale face resolution for ' + key)
      const units = extent.map(n => n / 1000)
      const density = 32 * Math.max(...size) / Math.max(...units)
      if (!family || !sockets || motion.some(m => (m & 255) !== part.joint)) throw Error('Stale joint ' + key)
      return { ...part, units, density, family, sockets, pivots, motion, directed }
    })
    const gaps = neighbors(parts)
    coverage[skin] = { parts: parts.length, target, faces: 0 }
    for (const [i, part] of parts.entries()) {
      for (const [side, [x, y]] of axes.entries()) {
        if (skin === 'Dragon' && part.center[1] === 2 && side !== 4) continue
        const { origin, size, mirror } = sampled(part, side)
        const { u, v, stretch, reason } = inspect(part, x, y, target, size)
        counts[reason] = (counts[reason] ?? 0) + 1
        coverage[skin].faces++
        csv.push([look, skin, part.part, part.joint, sides[side], part.mode, target,
          part.units[x], part.units[y], size[x], size[y],
          ...[u, v, stretch, gaps[i]].map(n => n.toFixed(4)), reason,
          part.family, JSON.stringify(part.sockets), part.pivots.map(p => p.join(' ')).join('|'),
          part.motion.join('|'), ...origin, mirror].join(','))
      }
    }
  }
  if (index.size) throw Error('Unclaimed source regions ' + [...index.keys()].slice(0, 3))
  return { coverage, counts }
}

function studioData(studio, mode) {
  const result = spawnSync(studio, ['actors', mode], { encoding: 'utf8', timeout: 120000, maxBuffer: 16 << 20 })
  if (result.status !== 0) throw Error(result.stderr || 'Studio failed to report ' + mode)
  return JSON.parse(result.stdout)
}

export function reconcile(roster, data) {
  const names = roster.map(row => row.key.replace(/^mob:/, ''))
  const live = Object.keys(data.live).sort()
  equal(names.slice().sort(), live, 'Studio and live views differ')
  equal([...data.game, 'ChargedCreeper', 'SaddledPig', 'ZombieVillager', 'Dragon'].sort(),
    live, 'Game and Studio rosters differ')
  equal(roster.filter(row => row.young).map(row => row.name).sort(), data.young, 'Young forms differ')
  for (const key of [...data.eggs.map(egg => egg.skin), ...Object.values(data.cages)]) {
    if (!live.includes(key)) throw Error('Missing configured cage ' + key)
  }
  equal(data.eggs.filter(e => e.command).map(e => e.skin).sort(), ['Dragon', 'LanternMoth', 'Wither'], 'Command-only actors differ')
  for (const look of ['classic', 'storybook']) {
    const page = data.looks[look]
    equal(Object.keys(page.skins).sort(), [...live, ...page.gear].sort(), look + ' skin inventory differs')
  }
}

async function verify(path, out, look, batches) {
  let verified = 0
  for (const [index, batch] of batches.entries()) {
    const name = look + '-' + index
    const dir = join(path, name)
    verifyBatch(batch, JSON.parse(readFileSync(join(dir, 'frames.json'), 'utf8')), look)
    // Re-read every actual PNG through the same bounded decoder used by
    // game QA. Equality to itself tests integrity and nonblank coverage,
    // never artistic approval or equivalence to a different renderer.
    const result = await runFrames(['compare', '--baseline', dir, '--candidate', dir, '--out', join(out, name)])
    if (!result.ok || result.counts.equal !== batch.length) throw Error('Invalid or blank render in ' + name)
    verified += batch.length
  }
  return verified
}

export async function main([studio, out, captures, extra]) {
  if (!studio || !out || extra) throw Error('Use mob-coverage.mjs STUDIO NEW_DIR [CAPTURE_DIR]')
  const binary = await studioHash(studio)
  const data = studioData(studio, 'coverage')
  const roster = studioData(studio, 'list').mobs
  reconcile(roster, data)
  const batches = cases(roster)
  if (captures) {
    equal(readFileSync(join(captures, 'studio.sha256'), 'utf8').trim(), binary, 'Stale Studio executable')
    equal(JSON.parse(readFileSync(join(captures, 'roster.json'), 'utf8')), batches, 'Stale capture cases')
  }
  equal(await studioHash(studio), binary, 'Studio changed during coverage')
  mkdirSync(out)
  const csv = ['look,skin,part,joint,face,material,target_px_per_block,units_u,units_v,texels_u,texels_v,units_per_texel_u,units_per_texel_v,anisotropy,neighbor_density_ratio,class,family,sockets,pivots_32,motion_words,png_x,png_y,mirror']
  let review = 0
  for (const [look, page] of Object.entries(data.looks)) {
    const { coverage, counts } = surfaces(look, page, csv)
    review += counts.review ?? 0
    const images = captures ? await verify(captures, out, look, batches) : 0
    page.skins = coverage
    page.faces = counts
    page.verifiedFrames = images
    page.entries = roster.map(({ key, name, young }) => ({ key, young, converted: !!coverage[name],
      verified: images > 0, liveRecipes: data.live[name] }))
    console.log(JSON.stringify({ look, converted: page.entries.length, verified: images ? roster.length : 0, images, faces: counts }))
  }
  data.studioSha256 = binary
  data.verification = 'Verified means all current Studio keys and supported young forms rendered nonblank frames. Review silhouettes, motion and individual markings separately.'
  writeFileSync(join(out, 'faces.csv'), csv.join('\n') + '\n', { flag: 'wx' })
  writeFileSync(join(out, 'coverage.json'), JSON.stringify(data, null, 2) + '\n', { flag: 'wx' })
  return review ? 1 : 0
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    process.exitCode = await main(process.argv.slice(2))
  } catch (error) {
    console.error(error.message)
    process.exitCode = 2
  }
}
