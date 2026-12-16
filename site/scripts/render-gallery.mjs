// Run after both RustCraft Studio captures and the native demo. See site/ARTWORK.md.
import { execFileSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { join, resolve } from 'node:path'
import { mkdirSync } from 'node:fs'

const root = resolve(process.argv[2] || 'target/cinema')
const out = fileURLToPath(new URL('../public/gallery/', import.meta.url))
mkdirSync(out, { recursive: true })

// Start the demo after the camera has acquired the outcrop. Only the
// approach, the break and the pickup are shown in the player.
const scenes = [
  ['chicks', 'gallery', 51, 0, 120],
  ['homestead', 'frames', 344, 168, 180],
  ['ore', 'native/demo', 121, 42, 150],
  ['supper', 'gallery', 165, 120, 96],
  ['rest', 'gallery', 216],
  ['ravine', 'frames', 485],
  ['wheat', 'gallery', 218],
  ['portal', 'gallery', 217],
]
const filter = 'scale=1280:720:flags=lanczos,eq=contrast=1.03:saturation=1.03:brightness=0.015'
function ffmpeg(...args) {
  execFileSync('ffmpeg', ['-v', 'error', '-y', ...args], { stdio: 'inherit' })
}
for (const [name, source, still, start, count] of scenes) {
  const input = join(root, source, (source === 'native/demo' ? 'game-' : '') + '%04d.png')
  ffmpeg('-i', input.replace('%04d', String(still).padStart(4, '0')), '-vf', filter,
    '-frames:v', '1', '-c:v', 'libwebp', '-quality', '87', '-compression_level', '6', join(out, name + '.webp'))
  if (!count) continue
  const video = join(out, name + '.webm')
  ffmpeg('-framerate', '30', '-start_number', String(start), '-i', input,
    '-frames:v', String(count), '-vf', filter, '-an', '-pix_fmt', 'yuv420p',
    '-c:v', 'libvpx-vp9', '-row-mt', '1', '-threads', '4', '-b:v', '0', '-crf', '32',
    '-deadline', 'good', '-cpu-used', '3', video)
  const { streams } = JSON.parse(execFileSync('ffprobe', [
    '-v', 'error', '-count_frames', '-show_streams', '-of', 'json', video,
  ]))
  const [v] = streams
  if (streams.length !== 1 || v.codec_name !== 'vp9' || v.width !== 1280 || v.height !== 720 ||
      v.r_frame_rate !== '30/1' || Number(v.nb_read_frames) !== count) {
    throw Error('Incomplete gallery clip ' + name)
  }
}
