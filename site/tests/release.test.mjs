import { execFileSync, spawnSync } from 'node:child_process'
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { tmpdir } from 'node:os'
import { archives, server, stage, sums, verify } from '../../scripts/release.mjs'

const compose = readFileSync('../compose.yaml', 'utf8')
const tag = 'main-080a01433d0a-123456-1'
const image = 'ghcr.io/breadstick-labs/rustcraft-server@sha256:' + 'a'.repeat(64)
const hash = bytes => createHash('sha256').update(bytes).digest('hex')

function files(t) {
  const dir = mkdtempSync(join(tmpdir(), 'rustcraft-release-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  for (const name of archives) writeFileSync(join(dir, name), 'fixture for ' + name)
  return dir
}

test('stages four archives with a pinned standalone server and verifiable hashes', t => {
  const dir = files(t)
  stage(dir, compose, image)
  const deployed = readFileSync(join(dir, server), 'utf8')
  assert.ok(deployed.includes('image: ' + image))
  assert.doesNotMatch(deployed, /:main|build:|RUSTCRAFT_IMAGE/)
  const lines = readFileSync(join(dir, sums), 'utf8').trim().split('\n')
  assert.equal(lines.length, 5)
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
  const valid = { tag_name: tag, draft: false, assets }
  verify(dir, tag, valid)
  for (const invalid of [
    { draft: true }, { tag_name: 'legacy-web-v2' }, { assets: assets.slice(1) },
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
  assert.match(rejected.stderr.toString(), /Expected a published native build/)
})
