import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'
import { packages, sums, tagPattern, web, verifyAssets, writeChecksums } from './release.mjs'
import { verifyEngine, verifyPage } from '../site/scripts/verify-deployment.mjs'
import { setTimeout as delay } from 'node:timers/promises'

const origin = 'https://rustcraft-preview.breadsticklabs.com'
const pages = ['index.html', 'play/index.html', 'studio/index.html']
const engines = ['play/engine/rustcraft_bg.wasm', 'studio/engine/studio_bg.wasm']

// The pinned tree can predate nightly delivery. Adapt the already tested site
// without requiring a patch on the selected PR or changing production builds.
export function prepare(dir, { repo, version, sha, tag }) {
  if (!tagPattern.test('v' + version) || !/^[a-f0-9]{40}$/.test(sha) ||
      !/^nightly-\d+-\d+$/.test(tag) || !/^[\w.-]+\/[\w.-]+$/.test(repo)) throw Error('Invalid nightly identity')
  const github = 'https://github.com/' + repo
  const assets = github + '/releases/download/' + tag + '/'
  const read = file => readFileSync(join(dir, file), 'utf8')
  const write = (file, text) => writeFileSync(join(dir, file), text)
  for (const file of pages) {
    let page = read(file)
      .replaceAll('https://rustcraft.breadsticklabs.com', origin)
      .replaceAll('index,follow,max-image-preview:large', 'noindex,nofollow')
      .replaceAll(github + '/blob/v' + version + '/', github + '/blob/' + sha + '/')
      .replace('<title>', '<title>Nightly · ')
    if (file === 'index.html') {
      // Only the standalone server ships on this channel. Never suggest a
      // stable Docker image or Compose file for a development protocol.
      page = page.replace(/<details name="server-setup"(?: open)?>[\s\S]*?<\/details>/g, '')
        .replace('The image is public. Docker can pull it without a GitHub account.', 'Use matching nightly clients and server tools. Back up your worlds first.')
        .replace('run the dedicated server with Docker.', 'download the matching server tools.')
        .replaceAll('Version ' + version, 'Nightly ' + version + ' · ' + sha.slice(0, 7))
        .replaceAll(github + '/releases/tag/v' + version, github + '/releases/tag/' + tag)
        .replaceAll(github + '/releases/download/v' + version + '/', assets)
      const expected = [...packages.filter(name => name !== web), sums]
      if (!page.includes('Nightly ' + version) || !page.includes('/releases/tag/' + tag) ||
          expected.some(name => !page.includes('href="' + assets + name + '"')) ||
          page.includes('/releases/download/v') || page.includes('ghcr.io/') || page.includes('/compose.yaml')) {
        throw Error('Unexpected nightly download links')
      }
    }
    write(file, page)
  }
  // Older builds initialize the removed Docker command controls unconditionally.
  write('play.js', read('play.js').replace(/useSettings\.addEventListener\('change', updateRunCommand\)\s*updateRunCommand\(\)\s*useSettings\.parentElement.hidden = false/,
    'if (useSettings) { useSettings.addEventListener("change", updateRunCommand); updateRunCommand(); useSettings.parentElement.hidden = false }'))
  write('robots.txt', 'User-agent: *\nDisallow: /\n')
  write('_headers', read('_headers').trimEnd() + '\n  X-Robots-Tag: noindex, nofollow\n')
  write('sitemap.xml', read('sitemap.xml').replaceAll('https://rustcraft.breadsticklabs.com', origin))
}

async function verify(dir) {
  const get = path => fetch(origin + '/' + path, { redirect: 'error', signal: AbortSignal.timeout(30000) })
  for (let attempt = 1; ; attempt++) {
    try {
      for (const file of pages) await verifyPage(await get(file.replace('index.html', '')), readFileSync(join(dir, file), 'utf8'))
      for (const file of engines) await verifyEngine(await get(file), readFileSync(join(dir, file)))
      return
    } catch (error) {
      if (attempt >= 40) throw error
      console.log('Waiting for Pages:', error.message)
      await delay(15000)
    }
  }
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  const { GITHUB_REPOSITORY: repo, VERSION: version, SOURCE: sha, TAG: tag } = process.env
  const assets = [...packages, 'RustCraft-site.tar.gz']
  switch (process.argv[2]) {
    case 'origin': console.log(origin); break
    case 'prepare': prepare('preview', { repo, version, sha, tag }); break
    case 'checksums': writeChecksums('dist', assets); break
    case 'draft': {
      const remote = JSON.parse(readFileSync(0, 'utf8'))
      if (!remote.draft || !remote.prerelease || remote.target_commitish !== sha || remote.tag_name !== tag) {
        throw Error('Unexpected nightly draft')
      }
      verifyAssets('dist', [...assets, sums], remote)
      break
    }
    case 'verify': await verify('preview'); break
    default: throw Error('Unknown nightly operation')
  }
}
