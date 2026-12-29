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
export const tools = archives.map(name => name.replace('RustCraft-', 'RustCraft-tools-'))
export const studio = archives.map(name => name.replace('RustCraft-', 'RustCraft-studio-'))
export const web = 'RustCraft-web.tar.gz'
export const packages = [...archives, ...tools, ...studio, web]
export const sums = 'SHA256SUMS.txt'
export const server = 'compose.yaml'
export const tagPattern = /^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/

// The Rust workspace, package metadata, registry and site use one version.
export function workspaceTag(manifest = readFileSync(new URL('../Cargo.toml', import.meta.url), 'utf8')) {
  const section = manifest.split(/^\[workspace\.package\]\s*$/m)[1]?.split(/^\[/m)[0]
  const version = section?.match(/^version\s*=\s*"([^"]+)"\s*$/m)?.[1]
  if (!tagPattern.test('v' + version)) throw Error('Expected stable MAJOR.MINOR.PATCH in [workspace.package]')
  return 'v' + version
}

export function checkNextVersion(tag, tags) {
  if (!tagPattern.test(tag)) throw Error('Expected a stable release tag')
  const next = tag.slice(1).split('.').map(BigInt)
  for (const previous of tags.filter(t => tagPattern.test(t))) {
    const old = previous.slice(1).split('.').map(BigInt)
    const first = next.findIndex((component, i) => component !== old[i])
    if (first === -1 || next[first] < old[first]) {
      throw Error('Increase the workspace version in Cargo.toml and update Cargo.lock before shipping. ' +
        tag + ' must be greater than ' + previous)
    }
  }
}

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
  validateFiles(directory, packages)
  if (!/^ghcr\.io\/[a-z0-9-]+\/rustcraft-server@sha256:[a-f0-9]{64}$/.test(image)) {
    throw Error('Pin the server to the approved GHCR multi-platform digest')
  }
  const match = 'image: ${RUSTCRAFT_IMAGE:-ghcr.io/breadstick-labs/rustcraft-server:main}'
  if (compose.split(match).length !== 2) throw Error('Unexpected Compose image declaration')
  writeFileSync(join(directory, server), compose.replace(match, 'image: ' + image))

  writeChecksums(directory, [...packages, server])
}

export function writeChecksums(directory, names) {
  validateFiles(directory, names)
  const lines = names.map(name => {
    const bytes = readFileSync(join(directory, name))
    if (!bytes.length) throw Error('Empty release file ' + name)
    return checksum(bytes) + '  ' + name + '\n'
  })
  writeFileSync(join(directory, sums), lines.join(''))
}

// Check GitHub's digests against the actual uploads before advertising a build.
export function verify(directory, tag, remote, draft = false) {
  const expected = [...packages, server, sums]
  if (!tagPattern.test(tag) || remote.tag_name !== tag || remote.draft !== draft || remote.prerelease !== false) {
    throw Error('Expected a matching stable release and publication state')
  }
  verifyAssets(directory, expected, remote)
}

export function verifyAssets(directory, expected, remote) {
  validateFiles(directory, expected)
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
  if (command === 'tag') console.log(workspaceTag())
  else if (command === 'check') checkNextVersion(workspaceTag(), readFileSync(0, 'utf8').split(/\r?\n/))
  else if (command === 'stage') stage('dist', readFileSync('compose.yaml', 'utf8'), arg)
  else if (command === 'verify' || command === 'draft') {
    if (workspaceTag() !== arg) throw Error('Tag differs from workspace version')
    const remote = JSON.parse(readFileSync(0, 'utf8'))
    verify('dist', arg, remote, command === 'draft')
    const normalized = body => body?.replaceAll('\r\n', '\n').trim()
    if (normalized(remote.body) !== normalized(readFileSync('release-notes.md', 'utf8'))) {
      throw Error('Release notes differ from the generated changelog')
    }
  }
  else throw Error('Expected tag, check, stage IMAGE, draft TAG or verify TAG')
}
