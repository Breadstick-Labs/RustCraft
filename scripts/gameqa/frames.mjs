// Small, opt-in Studio previews. Only capture needs the shared GPU queue.
import { spawnSync } from 'node:child_process'
import { lstatSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { dirname, join } from 'node:path'
import { isDeepStrictEqual, parseArgs } from 'node:util'
import { crc32 } from 'node:zlib'

const presets = new Map([
  ['item', '260:0 9:16 meal'],
  ['block', '#286 underside'],
  ['actor', 'mob:Sheep young dye 3 walk side frame 7'],
])
const usage = `node scripts/gameqa/frames.mjs capture --studio PATH --out NEW_DIR [--look classic|storybook] [--case CASE]...
node scripts/gameqa/frames.mjs compare --baseline DIR --candidate DIR --out NEW_DIR
Capture inside the GPU queue. By default run all three cases. Select item, block, actor
or quote a Studio key and pose together, e.g. --case "mob:Wolf iso".
Compare reads frames.json and PNGs locally. Use the same GPU and driver.
Exit 0 for success, 1 for differences or blank frames, 2 for invalid input or errors.`

let sharp
const limit = 32
const maxPixels = 4096 * 4096
const brief = message => String(message).slice(0, 240)
const writeJson = (path, value) => writeFileSync(path, JSON.stringify(value, null, 2) + '\n', { flag: 'wx' })

function checkCase(spec) {
  if (typeof spec !== 'string' || spec.length > 160 ||
      !/^(?:\d+:\d+|#\d+|(?:mob|projectile):\w+)(?: [\w#:-]+)*$/.test(spec)) {
    throw Error('Expected a Studio stack, state or actor key and optional preview arguments')
  }
  return spec
}

function readFile(path, maxBytes) {
  const info = lstatSync(path)
  if (!info.isFile() || info.size > maxBytes) throw Error('Expected a small regular file')
  return readFileSync(path)
}

function manifest(dir) {
  const { format, look, host, frames, ...extra } = JSON.parse(readFile(join(dir, 'frames.json'), 65536))
  if (Object.keys(extra).length || format !== 1 || !['classic', 'storybook'].includes(look) ||
      typeof host?.platform !== 'string' || typeof host.arch !== 'string' ||
      !(host.backend === null || typeof host.backend === 'string') ||
      !Array.isArray(frames) || !frames.length || frames.length > limit) {
    throw Error('Expected a format 1 frames.json with look, host and 1–32 frames')
  }
  const byCase = new Map()
  const files = new Set()
  for (const frame of frames) {
    const { case: key, file, width, height, ...other } = frame
    const spec = checkCase(key)
    if (Object.keys(other).length || typeof file !== 'string' || !/^[\w-]{1,80}\.png$/.test(file) ||
        ![width, height].every(n => Number.isInteger(n) && n > 0) || width * height > maxPixels ||
        byCase.has(spec) || files.has(file.toLowerCase())) {
      throw Error('Unexpected fields, invalid dimensions, unsafe filename or duplicate frame in frames.json')
    }
    byCase.set(spec, frame)
    files.add(file.toLowerCase())
  }
  return { look, host, byCase }
}

function imageError(error) {
  return { status: error.code === 'ENOENT' ? 'missing' : 'corrupt', reason: brief(error.message) }
}

// The decoder may ignore damaged ancillary chunks, trailing data or later APNG frames.
function checkPng(bytes) {
  if (bytes.subarray(0, 8).toString('hex') !== '89504e470d0a1a0a') throw Error('Expected a PNG')
  let offset = 8
  while (offset + 12 <= bytes.length) {
    const size = bytes.readUInt32BE(offset)
    const type = bytes.toString('latin1', offset + 4, offset + 8)
    const end = offset + 8 + size
    if (end + 4 > bytes.length || crc32(bytes.subarray(offset + 4, end)) !== bytes.readUInt32BE(end)) {
      throw Error('Bad PNG chunk length or checksum')
    }
    if (['acTL', 'fcTL', 'fdAT'].includes(type)) throw Error('Animated PNGs are not single Studio frames')
    offset = end + 4
    if (type === 'IEND') {
      if (size !== 0 || offset !== bytes.length) throw Error('Unexpected data at end of PNG')
      return
    }
  }
  throw Error('Incomplete PNG')
}

async function decode(dir, file) {
  const bytes = readFile(join(dir, file), 32 * 1024 * 1024)
  checkPng(bytes)
  const image = sharp(bytes, { limitInputPixels: maxPixels, failOn: 'warning', ignoreIcc: true })
  const { width, height, depth, pages } = await image.metadata()
  if (depth !== 'uchar' || pages > 1) throw Error('Expected a single 8-bit PNG')
  const pixels = await image.ensureAlpha().raw().toBuffer()
  // Hidden RGB noise must not make a completely transparent image pass.
  let visible = false, varied = false
  for (let i = 0; i < pixels.length && !(visible && varied); i += 4) {
    visible ||= pixels[i + 3] !== 0
    varied ||= pixels.readUInt32LE(i) !== pixels.readUInt32LE(0)
  }
  return { width, height, pixels, blank: !visible || !varied }
}

async function difference(before, after, out, file) {
  const { width, height, pixels } = before
  if (pixels.equals(after.pixels)) return { status: 'equal' }
  const mask = Buffer.alloc(width * height)
  let changedPixels = 0, maxDelta = 0, left = width, top = height, right = 0, bottom = 0
  for (let i = 0; i < pixels.length; i += 4) {
    if (pixels.readUInt32LE(i) === after.pixels.readUInt32LE(i)) continue
    const p = i / 4, x = p % width, y = Math.floor(p / width)
    mask[p] = 255
    changedPixels++
    left = Math.min(left, x)
    top = Math.min(top, y)
    right = Math.max(right, x)
    bottom = Math.max(bottom, y)
    for (let j = i; j < i + 4; j++) maxDelta = Math.max(maxDelta, Math.abs(pixels[j] - after.pixels[j]))
  }
  const diff = 'diff-' + file
  const png = await sharp(mask, { raw: { width, height, channels: 1 } }).png().toBuffer()
  writeFileSync(join(out, diff), png, { flag: 'wx' })
  return { status: 'changed', changedPixels, maxDelta, diff,
    bounds: { x: left, y: top, width: right - left + 1, height: bottom - top + 1 } }
}

function mismatch(a, b, left, right) {
  if (!left) return 'absent from baseline'
  if (!right) return 'absent from candidate'
  if (a.look !== b.look) return 'different look'
  if (!isDeepStrictEqual(a.host, b.host)) return 'different host settings'
  if (left.width !== right.width || left.height !== right.height) return 'different dimensions'
}

async function comparePair({ baseline, candidate, out }, left, right) {
  const images = []
  for (const [side, dir, frame] of [['baseline', baseline, left], ['candidate', candidate, right]]) {
    let image
    try {
      image = await decode(dir, frame.file)
    } catch (error) {
      return { side, ...imageError(error) }
    }
    if (image.width !== frame.width || image.height !== frame.height) {
      return { status: 'incompatible', side, reason: 'PNG dimensions differ from frames.json' }
    }
    if (image.blank) return { status: 'blank', side }
    images.push(image)
  }
  return difference(...images, out, left.file)
}

async function compare(options, selected) {
  const a = manifest(options.baseline), b = manifest(options.candidate)
  const results = []
  for (const spec of selected ?? new Set([...a.byCase.keys(), ...b.byCase.keys()])) {
    const left = a.byCase.get(spec), right = b.byCase.get(spec)
    const reason = mismatch(a, b, left, right)
    const verdict = reason ? { status: 'incompatible', reason } : await comparePair(options, left, right)
    results.push({ case: spec, baseline: left?.file, candidate: right?.file, ...verdict })
  }
  return results
}

async function capture({ studio, out, look, specs }, run) {
  // The preview command does not report the selected adapter. Record the backend override only.
  const host = { platform: process.platform, arch: process.arch, backend: process.env.WGPU_BACKEND ?? null }
  const frames = []
  for (const spec of specs) {
    const file = String(frames.length + 1).padStart(3, '0') + '.png'
    const [key, ...pose] = spec.split(' ')
    const result = run(studio, ['--look', look, 'preview', key, join(out, file), ...pose],
      { encoding: 'utf8', timeout: 60000, windowsHide: true })
    if (result.status !== 0) {
      throw Error(spec + ' failed: ' + brief(result.error?.message || result.stderr || result.signal || result.status))
    }
    try {
      const { width, height, blank } = await decode(out, file)
      frames.push({ case: spec, file, width, height, status: blank ? 'blank' : 'captured' })
    } catch (error) {
      frames.push({ case: spec, file, ...imageError(error) })
    }
  }
  if (frames.every(frame => frame.status === 'captured')) {
    writeJson(join(out, 'frames.json'), { format: 1, look, host,
      frames: frames.map(({ status, ...frame }) => frame) })
  }
  return frames
}

export async function runFrames([command, ...args], run = spawnSync) {
  const string = { type: 'string' }
  const options = command === 'capture'
    ? { studio: string, look: { ...string, default: 'classic' }, case: { ...string, multiple: true } }
    : { baseline: string, candidate: string }
  const { values } = parseArgs({ args, options: { ...options, out: string } })
  const { out, studio, look, baseline, candidate } = values
  if (!out || !(command === 'capture' ? studio : command === 'compare' && baseline && candidate)) {
    throw Error('Use frames.mjs capture or compare with required paths. See --help.')
  }
  if (command === 'capture') {
    if (!/^\d+$/.test(process.env.RUSTCRAFT_GPU_TICKET)) throw Error('Capture requires the shared GPU queue')
    if (!['classic', 'storybook'].includes(look)) throw Error('Choose classic or storybook')
    const cases = values.case ?? [...presets.keys()]
    values.specs = cases.map(s => checkCase(presets.get(s) ?? s.trim().replace(/\s+/g, ' ')))
    if (cases.length > limit || new Set(values.specs).size !== cases.length) throw Error('Choose 1–32 distinct cases')
  }
  openOutput(out)
  const frames = await (command === 'capture' ? capture(values, run) : compare(values))
  return report(command, out, frames)
}

// The mob roster may grow between releases. A case can then move to the
// next batch. Keep all PNG, host and dimension checks on both full manifests.
export async function compareCases(baseline, candidate, out, keys) {
  if (!Array.isArray(keys) || !keys.length || keys.length > limit || new Set(keys).size !== keys.length) {
    throw Error('Choose 1–32 distinct cases')
  }
  const selected = keys.map(checkCase)
  openOutput(out)
  return report('compare', out, await compare({ baseline, candidate, out }, selected))
}

function openOutput(out) {
  try {
    sharp = createRequire(new URL('../../site/package.json', import.meta.url))('sharp')
  } catch {
    throw Error('Install sharp with npm ci --prefix site')
  }
  mkdirSync(dirname(out), { recursive: true })
  mkdirSync(out)
}

function report(command, out, frames) {
  const failures = frames.filter(f => !['equal', 'captured'].includes(f.status))
  const counts = {}
  for (const { status } of frames) counts[status] = (counts[status] ?? 0) + 1
  const summary = { command, ok: failures.length === 0, counts }
  const report = join(out, 'report.json')
  writeJson(report, { format: 1, ...summary, frames })
  const invalid = failures.some(f => !['changed', 'blank'].includes(f.status))
  return { ...summary, report, failures: failures.slice(0, 3), exitCode: invalid ? 2 : failures.length ? 1 : 0 }
}

if (import.meta.main) {
  const args = process.argv.slice(2)
  if (args.includes('--help')) console.log(usage)
  else try {
    const result = await runFrames(args)
    console.log(JSON.stringify(result))
    process.exitCode = result.exitCode
  } catch (error) {
    console.log(JSON.stringify({ ok: false, error: brief(error.message), exitCode: 2 }))
    process.exitCode = 2
  }
}
