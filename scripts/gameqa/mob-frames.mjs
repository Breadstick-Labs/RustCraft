// Studio is the source of inspection keys. Capture/compare use the existing
// strict PNG decoder and 32-frame cap so all images can be checked offline.
import { createHash } from 'node:crypto'
import { createReadStream } from 'node:fs'
import { spawnSync } from 'node:child_process'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { compareCases, runFrames } from './frames.mjs'

const { looks } = JSON.parse(readFileSync(new URL('../../native/assets/mobs/manifest.json', import.meta.url)))

const poses = [
  'mob:Cow variant Cold front', 'mob:Cow young side', 'mob:Cow variant Cold young side walk frame 7',
  'mob:Sheep dye 14 shorn walk side frame 7', 'mob:Sheep dye 14 side', 'mob:Sheep shorn side',
  'mob:Wolf young sit collar LightBlue frame 20',
  'mob:Horse coat Brown marking Stockings saddle armor Leather tint 2A65BD walk frame 7',
  'mob:Skeleton shoot side frame 29', 'mob:TropicalFish pattern Kob base 0 accent 7 side',
  'mob:GlowSquid young ink night swim frame 18', 'mob:ChargedCreeper night field prime frame 39',
  'mob:Dragon front frame 6', 'mob:Goat walk frame 7', 'mob:Salmon side swim frame 8',
  'mob:Shulker open side', 'mob:Villager biome Taiga job Librarian walk frame 7',
  'mob:ZombieVillager biome Desert job Cleric curing front frame 3',
  'mob:HappyGhast harness 9 goggles hover frame 7', 'mob:SulfurCube carrying Tnt ignite frame 129',
  '260:0 9:16 meal', '#286 underside', 'mob:Sheep young dye 3 walk side frame 7', 'projectile:Egg side',
]

export function cases(mobs) {
  const unique = new Set(mobs.map(m => m.key))
  if (!mobs.length || unique.size !== mobs.length ||
      [...unique].some(key => typeof key !== 'string' || !/^mob:\w+$/.test(key))) {
    throw Error('Missing or duplicate inspector key')
  }
  const all = [...unique, ...mobs.filter(m => m.young).map(m => m.key + ' young'), ...poses]
  return Array.from({ length: Math.ceil(all.length / 32) }, (_, n) => all.slice(32 * n, 32 * n + 32))
}

export function verifyBatch(batch, manifest, look) {
  if (!Array.isArray(batch) || !batch.length || look !== manifest.look ||
      batch.length !== manifest.frames.length ||
      batch.some((key, i) => key !== manifest.frames[i].case)) {
    throw Error('The frame manifest does not match its roster')
  }
}

export async function studioHash(path) {
  const hash = createHash('sha256')
  for await (const data of createReadStream(path)) hash.update(data)
  return hash.digest('hex')
}

function indexCases(batches) {
  const map = new Map()
  if (!Array.isArray(batches) || !batches.length || batches.length > 128) throw Error('Invalid batch count')
  batches.forEach((batch, n) => {
    if (!Array.isArray(batch) || !batch.length || batch.length > 32) throw Error('Invalid batch length')
    for (const key of batch) {
      if (typeof key !== 'string' || !key || map.has(key)) throw Error('Invalid or duplicate case')
      map.set(key, n)
    }
  })
  return map
}

// Match all old cases once, even when adding a mob spills the last case
// into the next batch. Reject omissions independently of ordering.
export function additionPlan(before, after, additions) {
  const a = indexCases(before), b = indexCases(after)
  const extra = new Set(additions)
  if (!extra.size || extra.size !== additions.length ||
      additions.some(key => !/^mob:\w+(?: young)?$/.test(key) || a.has(key) || !b.has(key))) {
    throw Error('Name each added mob case exactly once')
  }
  for (const key of a.keys()) if (!b.has(key)) throw Error('Missing case ' + key)
  const groups = new Map()
  for (const [key, right] of b) {
    const left = a.get(key) ?? null
    if (left === null && !extra.has(key)) throw Error('Unexpected case ' + key)
    const id = (left ?? 'added') + '-' + right
    if (!groups.has(id)) groups.set(id, { id, left, right, keys: [] })
    groups.get(id).keys.push(key)
  }
  return [...groups.values()]
}

async function compareAdded(base, next, out, ...additions) {
  const roster = path => JSON.parse(readFileSync(join(path, 'roster.json'), 'utf8'))
  const a = roster(base), b = roster(next)
  const groups = additionPlan(a, b, additions)
  mkdirSync(out)
  const counts = {}
  let code = 0
  for (const look of looks) {
    for (const [path, index] of [[base, a], [next, b]]) {
      for (const [n, batch] of index.entries()) {
        verifyBatch(batch, JSON.parse(readFileSync(join(path, look + '-' + n, 'frames.json'), 'utf8')), look)
      }
    }
    for (const { id, left, right, keys } of groups) {
      const candidate = join(next, look + '-' + right)
      // Added cases have no reference. Decode and reject blank/corrupt
      // images. Count a valid new image separately from pixel equality.
      const reference = left === null ? candidate : join(base, look + '-' + left)
      const result = await compareCases(reference, candidate, join(out, look + '-' + id), keys)
      for (const [status, n] of Object.entries(result.counts)) {
        const kind = left === null && status === 'equal' ? 'added' : status
        counts[kind] = (counts[kind] ?? 0) + n
      }
      code = Math.max(code, result.exitCode)
      console.log(JSON.stringify({ look, left, right, ...result }))
    }
  }
  const summary = { action: 'compare-added', additions, counts, ok: code === 0 }
  writeFileSync(join(out, 'summary.json'), JSON.stringify(summary, null, 2) + '\n', { flag: 'wx' })
  console.log(JSON.stringify(summary))
  return code
}

export async function main([action, ...args]) {
  if (action === 'compare-added' && args.length >= 4) return compareAdded(...args)
  const capture = action === 'capture' && args.length === 2
  if (!capture && (action !== 'compare' || args.length !== 3)) {
    throw Error('Use mob-frames.mjs capture STUDIO NEW_DIR or compare BASE CANDIDATE NEW_DIR or compare-added BASE CANDIDATE NEW_DIR mob:Name ...')
  }
  const [source, candidate] = args
  const out = args.at(-1)
  let batches, binary
  if (capture) {
    if (!/^\d+$/.test(process.env.RUSTCRAFT_GPU_TICKET)) throw Error('Use the shared GPU queue')
    binary = await studioHash(source)
    const list = spawnSync(source, ['actors', 'list'], { encoding: 'utf8', timeout: 60000 })
    if (list.status !== 0) throw Error('Studio actors list failed')
    batches = cases(JSON.parse(list.stdout).mobs)
  } else {
    const indexes = [source, candidate].map(path => JSON.parse(readFileSync(join(path, 'roster.json'), 'utf8')))
    if (JSON.stringify(indexes[0]) !== JSON.stringify(indexes[1])) throw Error('Different inspector inventories')
    batches = indexes[0]
    indexCases(batches)
  }
  mkdirSync(out)
  const counts = {}
  let code = 0
  for (const look of looks) {
    for (const [index, batch] of batches.entries()) {
      const name = look + '-' + index
      if (!capture) {
        for (const path of [source, candidate]) {
          verifyBatch(batch, JSON.parse(readFileSync(join(path, name, 'frames.json'), 'utf8')), look)
        }
      }
      const spec = capture
        ? ['--studio', source, '--look', look, ...batch.flatMap(key => ['--case', key])]
        : ['--baseline', join(source, name), '--candidate', join(candidate, name)]
      const result = await runFrames([action, ...spec, '--out', join(out, name)])
      for (const [status, n] of Object.entries(result.counts)) counts[status] = (counts[status] ?? 0) + n
      code = Math.max(code, result.exitCode)
      console.log(JSON.stringify(result))
      if (result.exitCode === 2 || (capture && result.exitCode)) return code
    }
  }
  if (capture) {
    if (binary !== await studioHash(source)) throw Error('Studio changed during capture')
    writeFileSync(join(out, 'studio.sha256'), binary + '\n', { flag: 'wx' })
  }
  writeFileSync(join(out, 'roster.json'), JSON.stringify(batches, null, 2) + '\n', { flag: 'wx' })
  console.log(JSON.stringify({ action, counts, ok: code === 0 }))
  return code
}

if (import.meta.main) {
  try {
    process.exitCode = await main(process.argv.slice(2))
  } catch (error) {
    console.error(error.message)
    process.exitCode = 2
  }
}
