import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { canPublish, dependencyKey, scope, suite } from '../../scripts/ci-scope.mjs'
import { packages, studio, server, sums } from '../../scripts/release.mjs'

const git = (...args) => execFileSync('git', args, { encoding: 'utf8' }).trim()
function commit() {
  git('add', '-A')
  git('-c', 'user.name=Test', '-c', 'user.email=test@example.org', 'commit', '--no-gpg-sign', '-qm', 'fixture')
  return git('rev-parse', 'HEAD')
}

function repository(t) {
  const cwd = process.cwd()
  const dir = mkdtempSync(join(tmpdir(), 'rustcraft-scope-'))
  process.chdir(dir)
  t.after(() => {
    process.chdir(cwd)
    rmSync(dir, { recursive: true, force: true })
  })
  git('init', '-q', '-b', 'main')
  mkdirSync('site')
  writeFileSync('site/index.html', 'old')
  writeFileSync('Cargo.toml', 'game')
  return commit()
}

const pullRequest = (base, head) => scope('pull_request', {
  pull_request: { base: { sha: base }, head: { sha: head } },
})

test('PRs use the merge base and check every path, including both sides of moves', t => {
  const base = repository(t)
  writeFileSync('README.md', 'main moved forward')
  const main = commit()
  git('checkout', '-q', '-b', 'feature', base)
  writeFileSync('site/index.html', 'new')
  const site = commit()
  assert.equal(pullRequest(main, site).siteOnly, true)
  assert.equal(pullRequest(base, base).siteOnly, false)
  assert.equal(pullRequest(base, main).siteOnly, false)
  renameSync('Cargo.toml', 'site/Cargo.toml')
  const moved = commit()
  assert.equal(pullRequest(base, moved).siteOnly, false)
  assert.equal(pullRequest(site, moved).siteOnly, false)
  renameSync('site/Cargo.toml', 'Cargo.toml')
  assert.equal(pullRequest(moved, commit()).siteOnly, false)
})

test('factory-only work skips the gate and publication while mixed changes retain their checks', t => {
  const before = repository(t)
  mkdirSync('.agents/skills/software-factory/scripts', { recursive: true })
  writeFileSync('.agents/skills/software-factory/scripts/factory.mjs', 'tool')
  mkdirSync('site/tests')
  writeFileSync('site/tests/software-factory.test.mjs', 'test')
  const tooling = commit()
  mkdirSync('.github/workflows', { recursive: true })
  mkdirSync('scripts')
  writeFileSync('.github/workflows/ci.yml', 'workflow')
  writeFileSync('scripts/ci-scope.mjs', 'detector')
  writeFileSync('site/tests/ci-scope.test.mjs', 'tests')
  writeFileSync('CONTRIBUTING.md', 'guide')
  const after = commit()
  const checks = (base, head, title = '') => suite('pull_request', {
    pull_request: { base: { sha: base }, head: { sha: head }, title },
  }, pullRequest(base, head))
  for (const head of [tooling, after]) {
    assert.equal(checks(before, head), 'factory')
    assert.equal(checks(before, head, '[full ci]'), 'full')
    const push = { ref: 'refs/heads/main', before, after: head }
    const result = scope('push', push, () => assert.fail('release lookup'))
    assert.deepEqual(result, { siteOnly: true, factory: true })
    assert.equal(suite('push', push, result), 'factory')
  }
  assert.equal(checks(tooling, after), 'quick')
  assert.equal(canPublish('website', before, after), true)
  writeFileSync('site/index.html', 'website')
  const site = commit()
  assert.equal(checks(before, site), 'quick')
  assert.equal(canPublish('website', before, site), false)
  writeFileSync('Cargo.toml', 'mixed')
  const game = commit()
  assert.equal(checks(before, game), 'quick')
  assert.equal(pullRequest(before, game).siteOnly, false)
  assert.deepEqual(scope('push', { ref: 'refs/heads/main', before, after: game }), { siteOnly: false })
})

test('site pushes reuse a promoted native build only when all game changes shipped', t => {
  const sha = repository(t)
  const tag = 'v1.0.0'
  git('tag', tag)
  const release = {
    tag_name: tag, target_commitish: sha, draft: false, prerelease: false,
    assets: [...packages, server, sums].map(name => ({
      name, state: 'uploaded', size: 10, digest: 'sha256:' + 'a'.repeat(64),
    })),
  }
  function api(path) {
    assert.equal(path, 'releases/latest')
    return release
  }

  writeFileSync('SECURITY.md', 'guide')
  writeFileSync('site/index.html', 'update')
  const before = commit()
  // The website serves the license, so license-only pushes must redeploy it.
  writeFileSync('LICENSE', 'terms')
  const push = { ref: 'refs/heads/main', before, after: commit() }
  const full = { siteOnly: false }
  assert.deepEqual(scope('push', push, api), { siteOnly: true, tag })
  assert.deepEqual(scope('workflow_dispatch', push, api), { siteOnly: true, tag })
  assert.deepEqual(scope('push', { ...push, forced: true }, api), full)
  assert.deepEqual(scope('push', push, () => []), full)
  for (const invalid of [{ draft: true }, { prerelease: true }, { tag_name: 'legacy-web-v2' },
    { target_commitish: before }]) {
    assert.deepEqual(scope('push', push, () => ({ ...release, ...invalid })), full)
  }
  // An older or partial release must never supply broken Studio links.
  const noStudio = release.assets.filter(asset => !studio.includes(asset.name))
  assert.deepEqual(scope('push', push, () => ({ ...release, assets: noStudio })), full)
  const missing = release.assets.pop()
  assert.deepEqual(scope('push', push, api), full)
  release.assets.push(missing)

  writeFileSync('Cargo.toml', 'new game')
  const game = commit()
  writeFileSync('site/index.html', 'another update')
  const after = commit()
  assert.deepEqual(scope('push', { ...push, after }, api), full)
  assert.deepEqual(scope('push', { ...push, before: game, after }, api), full)
})

test('community changes verify without publishing and never hide game changes', t => {
  const before = repository(t)
  mkdirSync('.github/ISSUE_TEMPLATE', { recursive: true })
  writeFileSync('.github/ISSUE_TEMPLATE/bug.yml', 'bug')
  writeFileSync('CONTRIBUTING.md', 'guide')
  const after = commit()
  const push = { ref: 'refs/heads/main', before, after }
  assert.deepEqual(scope('push', push, () => assert.fail('unexpected release lookup')), { siteOnly: true })
  assert.equal(pullRequest(before, after).siteOnly, true)
  writeFileSync('Cargo.toml', 'changed')
  const mixed = commit()
  assert.equal(pullRequest(before, mixed).siteOnly, false)
  assert.deepEqual(scope('push', { ...push, after: mixed }), { siteOnly: false })
})

test('a queued footer edit keeps the tested game release and replaces only its website', t => {
  const game = repository(t)
  const check = (head, expected) => {
    assert.deepEqual(['game', 'website'].map(target => canPublish(target, game, head)), expected)
  }
  check(game, [true, true])
  writeFileSync('SECURITY.md', 'guide')
  check(commit(), [true, true])
  writeFileSync('site/index.html', 'footer')
  const footer = commit()
  check(footer, [true, false])
  assert.equal(canPublish('game', footer, game), false)
  writeFileSync('Cargo.toml', 'new game')
  check(commit(), [false, false])
})

test('patch releases reuse compiled dependencies but dependency upgrades invalidate them', () => {
  const lock = 'name = "rustcraft-native"\nversion = "1.5.0"\n\nname = "serde"\nversion = "1.0.0"\n'
  assert.equal(dependencyKey(lock), dependencyKey(lock.replace('1.5.0', '1.5.1')))
  assert.notEqual(dependencyKey(lock), dependencyKey(lock.replace('1.0.0', '1.0.1')))
})

test('only confirmed lower layers use intermediate checks, even with a site-only tip', t => {
  const base = repository(t)
  writeFileSync('site/index.html', 'updated')
  const head = commit()
  const pr = { number: 7, base: { sha: base }, head: { sha: head } }
  const check = (position, size, overrides = {}) => scope('pull_request', { pull_request: pr }, path => {
    assert.equal(path, 'pulls/7')
    return { ...pr, stack: { base: { ref: 'main' }, position, size }, ...overrides }
  })
  assert.deepEqual(check(1, 3), { siteOnly: false, intermediate: true })
  assert.deepEqual(check(2, 3), { siteOnly: false, intermediate: true })
  assert.deepEqual(check(3, 3), { siteOnly: false })
  assert.deepEqual(check(0, 3), { siteOnly: false })
  assert.deepEqual(check(1, '3'), { siteOnly: false })
  assert.deepEqual(check(1, 3, { head: { sha: base } }), { siteOnly: false })
  assert.deepEqual(check(1, 3, { base: { sha: head } }), { siteOnly: false })
  assert.deepEqual(check(1, 3, { stack: null }), { siteOnly: true })
})

test('PR gates keep expensive verification on main and allow an explicit full run', t => {
  const base = repository(t)
  writeFileSync('site/index.html', 'updated')
  const site = commit()
  mkdirSync('.github/workflows', { recursive: true })
  writeFileSync('.github/workflows/ci.yml', 'workflow')
  const workflow = commit()
  writeFileSync('Cargo.toml', 'game update')
  const game = commit()
  const pr = (sha, title = '') => ({ pull_request: { base: { sha: base }, head: { sha }, title } })
  const checks = (sha, title) => suite('pull_request', pr(sha, title), pullRequest(base, sha))
  assert.equal(checks(site), 'site')
  assert.equal(checks(workflow), 'quick')
  assert.equal(checks(game), 'quick')
  assert.equal(checks(game, 'Rendering change [full ci]'), 'full')
  assert.equal(suite('pull_request', pr(game), { intermediate: true }), 'layer')
  assert.equal(suite('pull_request', pr(site), { siteOnly: false }), 'quick')
  const push = { ref: 'refs/heads/main', before: site, after: workflow }
  const maintenance = scope('push', push, () => assert.fail('must not publish a release'))
  assert.deepEqual(maintenance, { siteOnly: true })
  assert.equal(suite('push', push, maintenance), 'site')
  assert.equal(suite('push', {}, { siteOnly: false }), 'full')
  assert.equal(suite('workflow_dispatch', {}, { siteOnly: false }), 'full')
  assert.equal(suite('push', {}, { siteOnly: true, tag: 'v1.5.1' }), 'site')
})
