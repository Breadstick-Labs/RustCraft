import { execFileSync, spawnSync } from 'node:child_process'
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { tmpdir } from 'node:os'
import { archives as players, tools, studio, packages as archives, server, stage, sums, verify, checkNextVersion, workspaceTag } from '../../scripts/release.mjs'

const compose = readFileSync('../compose.yaml', 'utf8')
const tag = workspaceTag()
const image = 'ghcr.io/breadstick-labs/rustcraft-server@sha256:' + 'a'.repeat(64)
const hash = bytes => createHash('sha256').update(bytes).digest('hex')

test('Compose, the downloadable template and server guide cover every server env setting', () => {
  const cli = readFileSync('../multiplayer/src/bin/server.rs', 'utf8')
  const settings = Array.from(cli.matchAll(/env\s*=\s*"(RUSTCRAFT_\w+)"/g), match => match[1])
  // The console password is intentionally read by the listener, outside the CLI.
  settings.push('RUSTCRAFT_RCON_PASSWORD')
  const passed = Array.from(compose.matchAll(/^      (RUSTCRAFT_\w+):/gm), match => match[1])
  assert.deepEqual(passed.sort(), settings.sort())
  const template = readFileSync('../server.env.example', 'utf8')
  const guide = readFileSync('../docs/server.md', 'utf8')
  const variables = new Set(compose.match(/RUSTCRAFT_\w+/g))
  variables.delete('RUSTCRAFT_IMAGE') // Release builds pin a digest.
  for (const name of variables) {
    assert.match(template, new RegExp('\\b' + name + '\\b'))
    assert.ok(guide.includes('`' + name + '`'), 'Undocumented setting ' + name)
  }
})

function files(t) {
  const dir = mkdtempSync(join(tmpdir(), 'rustcraft-release-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  for (const name of archives) writeFileSync(join(dir, name), 'fixture for ' + name)
  return dir
}

test('the updater keeps the four player paths while standalone tools and QA Studio ship separately', () => {
  assert.deepEqual(players, [
    'RustCraft-windows-x64.zip', 'RustCraft-macos-arm64.tar.gz',
    'RustCraft-macos-x64.tar.gz', 'RustCraft-linux-x64.tar.gz',
  ])
  assert.deepEqual(tools, players.map(file => file.replace('RustCraft-', 'RustCraft-tools-')))
  assert.deepEqual(studio, players.map(file => file.replace('RustCraft-', 'RustCraft-studio-')))
  for (const name of [...players, ...tools, ...studio]) assert.ok(archives.includes(name))
  assert.equal(new Set(archives).size, archives.length)
})

test('stages both native and browser archives with a pinned standalone server and verifiable hashes', t => {
  const dir = files(t)
  stage(dir, compose, image)
  const deployed = readFileSync(join(dir, server), 'utf8')
  assert.ok(deployed.includes('image: ' + image))
  assert.doesNotMatch(deployed, /:main|build:|RUSTCRAFT_IMAGE/)
  const lines = readFileSync(join(dir, sums), 'utf8').trim().split('\n')
  assert.equal(lines.length, archives.length + 1)
  for (const name of [...archives, server]) {
    assert.ok(lines.includes(hash(readFileSync(join(dir, name))) + '  ' + name))
  }
})

test('fails closed on missing, unexpected or empty files and unpinned images', t => {
  const dir = files(t)
  assert.throws(() => stage(dir, compose, 'ghcr.io/example/server:main'), /digest/)
  assert.throws(() => stage(dir, '', image), /declaration/)
  writeFileSync(join(dir, 'host.key'), 'fixture')
  assert.throws(() => stage(dir, compose, image), /exactly/)
  rmSync(join(dir, 'host.key'))
  rmSync(join(dir, studio[1]))
  assert.throws(() => stage(dir, compose, image), /RustCraft-studio-macos-arm64/)
  writeFileSync(join(dir, studio[1]), 'fixture')
  rmSync(join(dir, archives[0]))
  assert.throws(() => stage(dir, compose, image), /exactly/)
  writeFileSync(join(dir, archives[0]), '')
  assert.throws(() => stage(dir, compose, image), /Empty/)
})

test('only a published matching tag with every uploaded checksum can reach the site', t => {
  const dir = files(t)
  stage(dir, compose, image)
  const assets = readdirSync(dir).map(name => {
    const bytes = readFileSync(join(dir, name))
    return { name, size: bytes.length, digest: 'sha256:' + hash(bytes), state: 'uploaded' }
  })
  const valid = { tag_name: tag, draft: false, prerelease: false, assets }
  verify(dir, tag, valid)
  verify(dir, tag, { ...valid, draft: true }, true)
  assert.throws(() => verify(dir, tag, valid, true))
  for (const invalid of [
    { draft: true }, { prerelease: true }, { tag_name: 'legacy-web-v2' }, { assets: assets.slice(1) },
    { assets: assets.map(asset => asset.name === studio[0] ? { ...asset, digest: 'sha256:' + 'f'.repeat(64) } : asset) },
    { assets: [...assets, assets[0]] }, { assets: [...assets, { name: 'world.rcnet' }] },
    { assets: [assets[0], ...assets.slice(0, -1)] },
    ...[{ state: 'new' }, { size: 0 }, { digest: 'sha256:bad' }].map(change => ({
      assets: [{ ...assets[0], ...change }, ...assets.slice(1)],
    })),
  ]) assert.throws(() => verify(dir, tag, { ...valid, ...invalid }))
})

test('the workflow command writes a standalone Compose file and fails on bad remote data', t => {
  const cwd = mkdtempSync(join(tmpdir(), 'rustcraft-stage-'))
  t.after(() => rmSync(cwd, { recursive: true, force: true }))
  mkdirSync(join(cwd, 'dist'))
  writeFileSync(join(cwd, server), compose)
  for (const name of archives) writeFileSync(join(cwd, 'dist', name), 'fixture')
  const script = resolve('../scripts/release.mjs')
  execFileSync(process.execPath, [script, 'stage', image], { cwd })
  assert.ok(readFileSync(join(cwd, 'dist', server), 'utf8').includes(image))
  const rejected = spawnSync(process.execPath, [script, 'verify', tag], { cwd, input: '{}' })
  assert.equal(rejected.status, 1)
  assert.match(rejected.stderr.toString(), /Expected a matching stable release/)
})

test('draft and published notes must match the reviewed body even after a retry', t => {
  const cwd = mkdtempSync(join(tmpdir(), 'rustcraft-notes-'))
  t.after(() => rmSync(cwd, { recursive: true, force: true }))
  const dir = join(cwd, 'dist')
  mkdirSync(dir)
  for (const name of archives) writeFileSync(join(dir, name), 'fixture')
  stage(dir, compose, image)
  const assets = readdirSync(dir).map(name => {
    const bytes = readFileSync(join(dir, name))
    return { name, size: bytes.length, digest: 'sha256:' + hash(bytes), state: 'uploaded' }
  })
  const script = resolve('../scripts/release.mjs')
  const notes = '## RustCraft ' + tag + '\n\n- Back up your worlds.\n'
  writeFileSync(join(cwd, 'release-notes.md'), notes)
  for (const draft of [true, false]) {
    const run = body => spawnSync(process.execPath, [script, draft ? 'draft' : 'verify', tag], {
      cwd, input: JSON.stringify({ tag_name: tag, prerelease: false, draft, assets, body }),
    })
    assert.equal(run(notes.replaceAll('\n', '\r\n')).status, 0)
    for (const changed of [undefined, 'Missing upgrade details', notes + notes]) {
      const result = run(changed)
      assert.equal(result.status, 1)
      assert.match(result.stderr.toString(), /Release notes differ/)
    }
  }
})

test('main publishes only increasing, stable semantic versions from the workspace', () => {
  const manifest = version => '[package]\nversion = "2.0.0"\n[workspace.package]\nversion = "' + version + '"\n'
  assert.equal(workspaceTag(manifest('1.10.0')), 'v1.10.0')
  for (const bad of ['1', '1.2','01.2.3','1.2.3-dev','1.2.3+sha','main-0123456789ab-1-1']) {
    assert.throws(() => workspaceTag(manifest(bad)), /stable/)
  }
  checkNextVersion('v1.0.0', ['legacy-web-v2', 'v1.0.0-preview.1'])
  checkNextVersion('v1.10.0', ['v1.9.9'])
  checkNextVersion('v2.0.0', ['v1.99.9'])
  checkNextVersion('v2.0.1', ['v2.0.0'])
  for (const bad of ['v1.10.0', 'v1.9.99', 'v0.99.99']) {
    assert.throws(() => checkNextVersion(bad, ['v1.0.0', 'v1.10.0']), /Increase/)
  }
})
