#!/usr/bin/env node
// Local master only. Publishing the site's encodes is a separate review step.
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { mkdirSync, readFileSync, readdirSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

// Graded 1.5.0 master, Apple M2 Pro / Metal, Rust 1.100.1 desktop,
// FFmpeg 9.0.1 with libx264. Per-frame hashes use output order.
const reference = {
  scene: '52cef754e6d444027202f5ae4ac39c9310d2ecd63886714421efe6ed52626b8e',
  rgba: 'f462f396a88aa8bf94b116402603c32253592317e5783e00539d14b6acd27f94',
  mp4: '5f98707aeec6ebe209bca8bb4b0125babab8715ae78964bd5fe53a97a40f1381'
}

const usage = 'node scripts/record-hero.mjs OUTPUT [--pack terrain.png] [--verify]'
const root = fileURLToPath(new URL('../', import.meta.url))
const hash = input => createHash('sha256').update(input).digest('hex')

function options(args) {
  const output = args.shift()
  if (!output || output.startsWith('-')) throw new Error(usage)
  let pack
  let verify = false
  while (args.length) {
    const arg = args.shift()
    if (arg === '--pack' && !pack && args[0] && !args[0].startsWith('-')) {
      pack = resolve(args.shift())
    } else if (arg === '--verify' && !verify) {
      verify = true
    } else {
      throw new Error(usage)
    }
  }
  return { dir: resolve(output), pack, verify }
}

function record({ dir, pack, verify }) {
  const run = (app, args, cwd = root) => execFileSync(app, args, { cwd, stdio: 'inherit' })
  const read = (app, args) => execFileSync(app, args, { encoding: 'utf8' })
  mkdirSync(dir, { recursive: true })
  if (readdirSync(dir).length) throw new Error('Choose a new or empty output directory.')
  if (!read('ffmpeg', ['-hide_banner', '-encoders']).includes(' libx264 ')) {
    throw new Error('Use FFmpeg with the libx264 encoder.')
  }
  read('ffprobe', ['-version'])
  const frames = join(dir, 'frames')
  const movie = join(dir, 'before-nightfall.mp4')
  run('cargo', [
    'run', '--locked', '--profile', 'desktop', '-p', 'rustcraft-native',
    '--features', 'item-studio', '--bin', 'rustcraft-studio', '--',
    ...(pack ? ['--pack', pack] : []),
    'film', 'examples/shots/before-nightfall.shot', frames
  ])
  const take = JSON.parse(readFileSync(join(frames, 'film.json'), 'utf8'))
  if (take.format !== 1 || take.size.join('x') !== '1920x1080' || take.fps !== 30 ||
      take.samples !== 3 || take.shutter !== 0.55 || take.start !== 15 || take.length !== 720 ||
      take.frames.length !== 720 || take.frames.some((f, n) => f.number !== n)) {
    throw new Error('Incomplete take or changed master settings. Review the hero script.')
  }
  // FFmpeg treats every % in the input path as a pattern, including folder names.
  run('ffmpeg', [
    '-nostdin', '-n', '-v', 'error', '-framerate', '30', '-i', '%04d.png',
    '-frames:v', '720', '-vf',
    'eq=contrast=1.035:saturation=1.045:brightness=0.012,vignette=PI/6,scale=out_color_matrix=bt709:out_range=tv,format=yuv420p',
    '-an', '-c:v', 'libx264', '-crf', '14', '-preset', 'medium', '-colorspace', 'bt709',
    '-color_primaries', 'bt709', '-color_trc', 'bt709', '-movflags', '+faststart', movie
  ], frames)
  const { streams } = JSON.parse(read('ffprobe', ['-v', 'error', '-show_streams', '-of', 'json', movie]))
  const v = streams[0]
  if (streams.length !== 1 || v.codec_name !== 'h264' || v.width !== 1920 || v.height !== 1080 ||
      v.pix_fmt !== 'yuv420p' || v.avg_frame_rate !== '30/1' || Number(v.nb_frames) !== 720 ||
      Number(v.duration) !== 24 || v.color_range !== 'tv' || v.color_space !== 'bt709') {
    throw new Error('The encoded master does not meet the hero delivery settings.')
  }
  const result = {
    scene: hash(take.frames.map(f => f.scene_sha256).join('')),
    rgba: hash(take.frames.map(f => f.rgba_sha256).join('')),
    mp4: hash(readFileSync(movie))
  }
  console.log(movie)
  for (const [key, value] of Object.entries(result)) {
    console.log(key, value, value === reference[key] ? '(matches 1.5.0)' : '(different from 1.5.0)')
  }
  if (verify) {
    const keys = pack ? ['scene'] : Object.keys(result)
    for (const key of keys) {
      if (result[key] !== reference[key]) {
        throw new Error(`Changed ${key} hash. Compare takes on the same CPU architecture, adapter, driver, toolchain and encoder.`)
      }
    }
    console.log(pack ? 'Verified staging. Artwork changes allowed.' : 'Verified the original 1.5.0 master.')
  }
}

try {
  const args = process.argv.slice(2)
  if (args.length === 1 && args[0] === '--help') console.log(usage)
  else record(options(args))
} catch (err) {
  console.error(err.message)
  process.exitCode = 1
}
