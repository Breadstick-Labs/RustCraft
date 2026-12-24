// Encode the approved 24-second master, then derive each poster from its own video.
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, statSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const master = process.argv[2]
if (!master || process.argv.length !== 3) {
  throw Error('Usage: node site/scripts/render-hero.mjs path/to/before-nightfall.mp4')
}
const output = fileURLToPath(new URL('../public/hero/', import.meta.url))
const variants = [
  { height: 540, rate: 945 },
  { height: 720, rate: 1640 },
  { height: 1080, rate: 3000 },
]

function ffmpeg(...args) {
  execFileSync('ffmpeg', ['-hide_banner', '-loglevel', 'error', '-y', ...args], { stdio: 'inherit' })
}

function verify(file, height, codec) {
  const { streams, format } = JSON.parse(execFileSync('ffprobe', [
    '-v', 'error', '-threads', '4', '-count_frames', '-show_streams', '-show_format', '-of', 'json', file,
  ]))
  const [video] = streams
  if (streams.length !== 1 || video.codec_name !== codec || video.height !== height ||
      video.width !== height * 16 / 9 || !['yuv420p', 'yuvj420p'].includes(video.pix_fmt) ||
      video.r_frame_rate !== '30/1' ||
      video.nb_read_frames !== '720' || Number(format.duration) !== 24) {
    throw Error('Expected one silent 24-second 30 fps ' + height + 'p ' + codec + ' stream in ' + file)
  }
}

// Some native players seek a few frames past zero. Verify the actual first
// decoded frame of both formats against the still before publishing.
function firstFrame(path) {
  return execFileSync('ffmpeg', [
    '-v', 'error', '-threads', '2', '-i', path, '-frames:v', '1',
    '-vf', 'scale=320:180:flags=lanczos,format=rgb24', '-f', 'rawvideo', '-',
  ])
}

function checkMatch(video, poster) {
  const frame = firstFrame(video)
  const still = firstFrame(poster)
  const error = frame.reduce((sum, v, i) => sum + Math.abs(v - still[i]), 0) / frame.length
  if (frame.length !== 320 * 180 * 3 || still.length !== frame.length || error >= 4) {
    throw Error('Frame zero does not match ' + poster + ' in ' + video)
  }
}

const hasWebp = execFileSync('ffmpeg', ['-hide_banner', '-encoders'], { encoding: 'utf8' }).includes(' libwebp ')

async function writePoster(video, poster, height) {
  const frame = ['-threads', '2', '-i', video, '-frames:v', '1']
  if (hasWebp) {
    // VP9 carries a BT.709 matrix. WebP decoders use BT.601 for lossy YUV.
    ffmpeg(...frame, '-vf', 'scale=in_color_matrix=bt709:out_color_matrix=bt601,format=yuv420p',
      '-c:v', 'libwebp', '-quality', '90', '-compression_level', '6', poster)
    return
  }

  // Some FFmpeg builds only decode WebP. Give Sharp full-range RGB from the same frame.
  const { default: sharp } = await import('sharp')
  const width = height * 16 / 9
  const pixels = execFileSync('ffmpeg', [
    '-v', 'error', ...frame, '-vf', 'scale=in_color_matrix=bt709,format=rgb24', '-f', 'rawvideo', '-',
  ], { maxBuffer: width * height * 3 })
  await sharp(pixels, { raw: { width, height, channels: 3 } })
    .webp({ quality: 90, effort: 6 }).toFile(poster)
}

async function render(folder, { height, rate }) {
  const name = 'before-nightfall-v2-' + height
  const video = join(folder, name + '.webm')
  const poster = join(folder, name + '.webp')
  console.log('Encoding', name)
  for (const pass of [1, 2]) {
    ffmpeg('-threads', '3', '-i', resolve(master), '-vf', 'scale=-2:' + height + ':flags=lanczos',
      '-an', '-c:v', 'libvpx-vp9', '-b:v', rate + 'k', '-g', '240', '-row-mt', '1',
      '-threads', '4', '-tile-columns', '1', '-deadline', 'good', '-cpu-used', pass === 1 ? '3' : '1',
      '-auto-alt-ref', '1', '-lag-in-frames', '25', '-pass', String(pass), '-passlogfile', join(folder, name),
      '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709',
      '-f', 'webm', pass === 1 ? (process.platform === 'win32' ? 'NUL' : '/dev/null') : video)
  }
  verify(video, height, 'vp9')
  await writePoster(video, poster, height)
  checkMatch(video, poster)
  console.log('WebM', statSync(video).size, 'bytes, WebP', statSync(poster).size, 'bytes')
}

verify(resolve(master), 1080, 'h264')
const scratch = mkdtempSync(join(tmpdir(), 'rustcraft-hero-'))
try {
  for (const variant of variants) await render(scratch, variant)
  const fallback = 'before-nightfall-v2-720.mp4'
  const mp4 = join(scratch, fallback)
  // Explicit full range keeps native H.264 players from washing out the colors.
  const filter = 'scale=1280:720:flags=lanczos:in_range=tv:out_range=full,format=yuvj420p,' +
    'setparams=range=full:color_primaries=bt709:color_trc=bt709:colorspace=bt709'
  ffmpeg('-threads', '3', '-i', resolve(master), '-vf', filter,
    '-an', '-c:v', 'libx264', '-profile:v', 'main', '-level:v', '3.1',
    '-preset', 'slow', '-threads', '4', '-b:v', '1800k', '-maxrate', '2800k', '-bufsize', '3600k',
    '-g', '120', '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709',
    '-movflags', '+faststart', mp4)
  verify(mp4, 720, 'h264')
  for (const { height } of variants) checkMatch(mp4, join(scratch, 'before-nightfall-v2-' + height + '.webp'))
  // Keep the current site usable if an encode fails.
  mkdirSync(output, { recursive: true })
  copyFileSync(mp4, join(output, fallback))
  for (const { height } of variants) {
    for (const ext of ['webp', 'webm']) {
      const file = 'before-nightfall-v2-' + height + '.' + ext
      copyFileSync(join(scratch, file), join(output, file))
    }
  }
} finally {
  rmSync(scratch, { recursive: true, force: true })
}
