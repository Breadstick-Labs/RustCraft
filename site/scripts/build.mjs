import { fileURLToPath } from 'node:url'
import { copyFileSync, cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { archives, server, sums, tagPattern } from '../../scripts/release.mjs'

process.chdir(fileURLToPath(new URL('..', import.meta.url)))
const repo = process.env.GITHUB_REPOSITORY ?? 'Breadstick-Labs/RustCraft'
const tag = process.env.RUSTCRAFT_TAG ?? 'v1.0.0-preview.1'
const restricted = process.env.RUSTCRAFT_PRIVATE !== 'false'
const preview = tag === 'v1.0.0-preview.1'
if (!/^[a-z0-9-]+\/[a-z0-9_.-]+$/i.test(repo) || (!preview && !tagPattern.test(tag))) {
  throw Error('Unknown repository or release tag')
}

const github = 'https://github.com/' + repo
const assets = github + '/releases/download/' + tag + '/'
const fields = {
  github,
  release: github + '/releases/tag/' + tag,
  version: preview ? '1.0.0 Preview 1' : 'Build ' + tag.split('-')[1],
  access: restricted ? '<p class="notice">Sign in to GitHub with access to ' + repo + ' before downloading.</p>' : '',
  checksums: assets + sums,
  windows: assets + archives[0],
  silicon: assets + archives[1],
  intel: assets + archives[2],
  linux: assets + archives[3],
  guide: github + '/blob/' + (preview ? 'main' : tag) + '/docs/server.md',
  setup: preview
    ? 'To try the development server, open a source checkout and use a client built from the same commit. The archived preview uses an older protocol.'
    : 'Save <a href="' + assets + server + '">compose.yaml</a> in an empty folder. Open a terminal there with Docker running. The file pins the server to this build.',
  login: !preview && restricted
    ? 'Sign in to <code>ghcr.io</code> with package read access first. See the server guide for details.'
    : preview ? '' : 'If the registry asks you to sign in, follow the server guide.',
  start: preview ? 'docker compose up -d --build --wait' : 'docker compose up -d --wait',
}
const page = readFileSync('src/index.html', 'utf8').replace(/{{(\w+)}}/g, (_, field) => {
  if (!Object.hasOwn(fields, field)) throw Error('Unknown site field ' + field)
  return fields[field]
})

rmSync('dist', { recursive: true, force: true })
cpSync('public', 'dist', { recursive: true })
copyFileSync('../native/assets/icon.png', 'dist/icon.png')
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
