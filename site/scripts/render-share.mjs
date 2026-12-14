// Use the shipped film as the source so a site-only checkout can refresh the cards.
import { execFileSync } from 'node:child_process'
import { mkdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

process.chdir(fileURLToPath(new URL('../public/', import.meta.url)))
mkdirSync('share', { recursive: true })

// Center both players within the square thumbnail as well as the wide card.
for (const [name, frame, crop] of [
  ['sunrise', 43, '1280:672:640:184'],
  ['cabin', 395, '1200:630:688:246'],
]) {
  const filter = [
    `select=eq(n\\,${frame})`, 'crop=' + crop,
    'scale=1200:630:in_color_matrix=bt709:out_color_matrix=bt601:out_range=full:flags=lanczos',
    'format=yuvj444p',
  ].join(',')
  execFileSync('ffmpeg', [
    '-v', 'error', '-y', '-threads', '3', '-i', 'hero/before-nightfall-1080.webm',
    '-vf', filter, '-frames:v', '1', '-q:v', '2', 'share/rustcraft-' + name + '.jpg',
  ], { stdio: 'inherit' })
}
