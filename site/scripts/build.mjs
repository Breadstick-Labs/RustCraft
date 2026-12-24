import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { copyFileSync, cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { archives, tools, studio, server, sums, tagPattern, workspaceTag } from '../../scripts/release.mjs'
import { metadata } from './metadata.mjs'

process.chdir(fileURLToPath(new URL('..', import.meta.url)))
const repo = process.env.GITHUB_REPOSITORY ?? 'Breadstick-Labs/RustCraft'
const tag = process.env.RUSTCRAFT_TAG || workspaceTag()
const restricted = process.env.RUSTCRAFT_PRIVATE === 'true'
if (!/^[a-z0-9-]+\/[a-z0-9_.-]+$/i.test(repo) || !tagPattern.test(tag) || tag !== workspaceTag()) {
  throw Error('Unknown repository or release tag')
}

const github = 'https://github.com/' + repo
const assets = github + '/releases/download/' + tag + '/'
const engine = '../target/web'
const hasStudio = ['studio_bg.wasm', 'studio.js'].every(file => existsSync(engine + '/studio/' + file))
const playable = existsSync(engine + '/rustcraft_bg.wasm')
const meta = metadata({ version: tag.slice(1), playable, github, site: process.env.RUSTCRAFT_SITE_URL })
const fields = {
  metadata: meta.home,
  browserStudio: hasStudio ? '<p>Browse items, mobs and structures, edit shots and export previews in a WebGPU browser.</p>' +
    '<p><a class="button primary" href="/studio/">Open Studio in browser</a></p>' : '',
  touch: playable ? '<a href="' + github + '/blob/' + tag + '/docs/touch.md">iPhone &amp; iPad controls</a>' : '',
  play: playable ? '<a href="/play/" class="button ghost"><svg aria-hidden="true"><use href="/icons.svg#play"/></svg>Play in browser</a>' : '',
  github,
  release: github + '/releases/tag/' + tag,
  version: 'Version ' + tag.slice(1),
  access: restricted ? '<p class="notice">Sign in to GitHub with access to ' + repo + ' before downloading.</p>' : '',
  checksums: assets + sums,
  windows: assets + archives[0],
  silicon: assets + archives[1],
  intel: assets + archives[2],
  linux: assets + archives[3],
  studioWindows: assets + studio[0],
  studioSilicon: assets + studio[1],
  studioIntel: assets + studio[2],
  studioLinux: assets + studio[3],
  studioGuide: github + '/blob/' + tag + '/docs/item-studio.md',
  scriptGuide: github + '/blob/' + tag + '/docs/shot-scripting.md',
  videoGuide: github + '/blob/' + tag + '/docs/studio-video.md',
  agentGuide: github + '/blob/' + tag + '/docs/studio-agents.md',
  toolsWindows: assets + tools[0],
  toolsSilicon: assets + tools[1],
  toolsIntel: assets + tools[2],
  toolsLinux: assets + tools[3],
  guide: github + '/blob/' + tag + '/docs/server.md',
  image: 'ghcr.io/' + repo.split('/')[0].toLowerCase() + '/rustcraft-server:' + tag.slice(1),
  compose: assets + server,
  login: restricted ? 'Sign in to <code>ghcr.io</code> with package read access.' : 'The image is public. Docker can pull it without a GitHub account.',
}
const page = readFileSync('src/index.html', 'utf8').replace(/{{(\w+)}}/g, (_, field) => {
  if (!Object.hasOwn(fields, field)) throw Error('Unknown site field ' + field)
  return fields[field]
})

rmSync('dist', { recursive: true, force: true })
cpSync('public', 'dist', { recursive: true })
if (playable) {
  cpSync(engine, 'dist/play/engine', { recursive: true, filter: source => source !== join(engine, 'studio') })
  const launch = readFileSync('public/play/index.html', 'utf8').replace('{{metadata}}', () => meta.play)
  writeFileSync('dist/play/index.html', launch)
} else rmSync('dist/play', { recursive: true, force: true })
if (hasStudio) {
  copyFileSync('node_modules/mediabunny/dist/bundles/mediabunny.min.mjs', 'dist/studio/mediabunny.mjs')
  copyFileSync('node_modules/mediabunny/LICENSE', 'dist/studio/mediabunny-license.txt')
  cpSync(engine + '/studio', 'dist/studio/engine', { recursive: true })
  // A development preview can be used before its release tag exists.
  const sha = process.env.RUSTCRAFT_BUILD_SHA
  const guide = /^[a-f0-9]{40}$/.test(sha) ? github + '/blob/' + sha + '/docs/shot-scripting.md' : fields.scriptGuide
  const workspace = readFileSync('public/studio/index.html', 'utf8').replace('{{scriptGuide}}', guide)
  writeFileSync('dist/studio/index.html', workspace)
} else rmSync('dist/studio', { recursive: true, force: true })
writeFileSync('dist/robots.txt', meta.robots)
writeFileSync('dist/sitemap.xml', meta.sitemap)
copyFileSync('../native/assets/icon.png', 'dist/icon.png')
copyFileSync('../native/assets/studio.png', 'dist/studio.png')
copyFileSync('../server.env.example', 'dist/server.env.example')
copyFileSync('../LICENSE', 'dist/license.txt')
mkdirSync('dist/fonts')
for (const [pkg, name, weight] of [
  ['@fontsource-variable', 'space-grotesk', 'wght'],
  ['@fontsource', 'silkscreen', '400'],
  ['@fontsource', 'ibm-plex-mono', '500'],
]) {
  const root = 'node_modules/' + pkg + '/' + name
  copyFileSync(root + '/files/' + name + '-latin-' + weight + '-normal.woff2', 'dist/fonts/' + name + '.woff2')
  copyFileSync(root + '/LICENSE', 'dist/fonts/' + name + '-license.txt')
}
writeFileSync('dist/index.html', page)
console.log('Built for ' + fields.release + (restricted ? ' (sign-in required)' : ''))
