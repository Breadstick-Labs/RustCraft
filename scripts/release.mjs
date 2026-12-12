// One allowlist drives staging, publication checks and website download links.
import { createHash } from 'node:crypto'
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

export const archives = [
  'RustCraft-windows-x64.zip',
  'RustCraft-macos-arm64.tar.gz',
  'RustCraft-macos-x64.tar.gz',
  'RustCraft-linux-x64.tar.gz',
]
export const sums = 'SHA256SUMS.txt'
export const server = 'compose.yaml'
export const tagPattern = /^main-[0-9a-f]{12}-\d+-\d+$/

function checksum(bytes) {
  return createHash('sha256').update(bytes).digest('hex')
}

function validateFiles(directory, names) {
  const entries = readdirSync(directory, { withFileTypes: true })
  if (entries.length !== names.length || entries.some(e => !e.isFile() || !names.includes(e.name))) {
    throw Error(`Expected exactly ${names.join(', ')} in ${directory}`)
  }
}

export function stage(directory, compose, image) {
  validateFiles(directory, archives)
  if (!/^ghcr\.io\/[a-z0-9-]+\/rustcraft-server@sha256:[a-f0-9]{64}$/.test(image)) {
    throw Error('Pin the server to the approved GHCR multi-platform digest')
  }
  const match = 'image: ${RUSTCRAFT_IMAGE:-ghcr.io/breadstick-labs/rustcraft-server:main}'
  if (compose.split(match).length !== 2) throw Error('Unexpected Compose image declaration')
  writeFileSync(join(directory, server), compose.replace(match, 'image: ' + image))

  const lines = [...archives, server].map(name => {
    const bytes = readFileSync(join(directory, name))
    if (!bytes.length) throw Error('Empty release file ' + name)
    return checksum(bytes) + '  ' + name + '\n'
  })
  writeFileSync(join(directory, sums), lines.join(''))
}

// Check GitHub's digests against the actual uploads before advertising a build.
export function verify(directory, tag, remote) {
  const expected = [...archives, server, sums]
  validateFiles(directory, expected)
  if (!tagPattern.test(tag) || remote.tag_name !== tag || remote.draft !== false) {
    throw Error('Expected a published native build with the matching tag')
  }
  if (!Array.isArray(remote.assets) || remote.assets.length !== expected.length) {
    throw Error('Unexpected set of published release files')
  }
  for (const name of expected) {
    const matches = remote.assets.filter(asset => asset.name === name)
    const bytes = readFileSync(join(directory, name))
    if (matches.length !== 1 || matches[0].state !== 'uploaded' ||
        matches[0].size !== bytes.length || matches[0].digest !== 'sha256:' + checksum(bytes)) {
      throw Error('Release verification failed for ' + name)
    }
  }
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  const [command, arg] = process.argv.slice(2)
  if (command === 'stage') stage('dist', readFileSync('compose.yaml', 'utf8'), arg)
  else if (command === 'verify') verify('dist', arg, JSON.parse(readFileSync(0, 'utf8')))
  else throw Error('Expected stage IMAGE or verify TAG')
}
