import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs'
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

test('the stack profile names the release workflow and active check jobs', () => {
  const profile = JSON.parse(readFileSync(new URL('../../.factory/github.json', import.meta.url)))
  const workflow = readFileSync(new URL('../../.github/workflows/ci.yml', import.meta.url), 'utf8').split(/\r?\n/)
  assert.equal(profile.repository, 'Breadstick-Labs/RustCraft')
  assert.equal(profile.trunk, 'main')
  assert.equal(profile.revision, 'git-sha1')
  assert.ok(workflow.includes('name: ' + profile.workflow))
  assert.equal(profile.gate, 'Gate')
  assert.deepEqual(profile.tip, [['Verify website and release tooling'], ['Check Windows workspace', 'Test core gameplay and input']])
  assert.deepEqual(profile.whenTitleContains['[full ci]'], ['Check Windows workspace'])
  for (const job of [profile.gate, ...profile.tip.flat()]) {
    assert.ok(workflow.includes('    name: ' + job), 'Update the delivery profile for ' + job)
  }
})

test('only the published Factory skill files count as maintenance', t => {
  const before = repository(t)
  const skill = '.agents/skills/breadstick-factory'
  mkdirSync(skill + '/agents', { recursive: true })
  for (const file of ['SKILL.md', 'agents/openai.yaml']) {
    const path = skill + '/' + file
    writeFileSync(path, readFileSync(new URL('../../' + path, import.meta.url)))
    const after = commit()
    assert.deepEqual(pullRequest(before, after), { siteOnly: true })
    const push = { ref: 'refs/heads/main', before, after }
    assert.deepEqual(scope('push', push, () => assert.fail('release lookup')), { siteOnly: true })
    assert.equal(canPublish('website', before, after), true)
  }
  const clean = git('rev-parse', 'HEAD')
  for (const path of [skill + '/agents/other.yaml', skill + '/runner.mjs', '.agents/skills/other/SKILL.md', 'Cargo.toml']) {
    git('checkout', '-q', '--detach', clean)
    mkdirSync('.agents/skills/other', { recursive: true })
    writeFileSync(path, 'unexpected change')
    const mixed = commit()
    assert.deepEqual(pullRequest(before, mixed), { siteOnly: false })
    assert.equal(canPublish('game', before, mixed), false)
  }
})

test('installing and editing the Factory catalog retain CI without publishing', t => {
  const before = repository(t)
  mkdirSync('.factory')
  writeFileSync('factory.yaml', 'catalog')
  writeFileSync('.factory/github.json', 'profile')
  writeFileSync('.factory/.gitignore', '/runs/')
  const tooling = commit()
  writeFileSync('factory.yaml', 'edited catalog')
  const catalog = commit()
  mkdirSync('.github/workflows', { recursive: true })
  mkdirSync('site/tests', { recursive: true })
  mkdirSync('scripts')
  writeFileSync('.github/workflows/ci.yml', 'workflow')
  writeFileSync('scripts/ci-scope.mjs', 'detector')
  writeFileSync('site/tests/ci-scope.test.mjs', 'tests')
  writeFileSync('CONTRIBUTING.md', 'guide')
  const after = commit()
  const checks = (base, head, title = '') => suite('pull_request', {
    pull_request: { base: { sha: base }, head: { sha: head }, title },
  }, pullRequest(base, head))
  for (const [base, head, suiteName] of [[before, tooling, 'site'], [tooling, catalog, 'site'], [before, after, 'quick']]) {
    assert.equal(checks(base, head), suiteName)
    assert.equal(checks(base, head, '[full ci]'), 'full')
    const push = { ref: 'refs/heads/main', before: base, after: head }
    const result = scope('push', push, () => assert.fail('release lookup'))
    assert.deepEqual(result, { siteOnly: true })
    assert.equal(suite('push', push, result), 'site')
  }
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
  git('checkout', '-q', '--detach', catalog)
  writeFileSync('.factory/unreviewed.mjs', 'code')
  assert.equal(pullRequest(before, commit()).siteOnly, false)
})

test('handbook Markdown is maintenance and cannot mask game changes or scripts', t => {
  const before = repository(t)
  mkdirSync('.agents/guides', { recursive: true })
  writeFileSync('.agents/guides/engine.md', 'guide')
  const guide = commit()
  const push = after => scope('push', { ref: 'refs/heads/main', before, after }, () => assert.fail('release lookup'))
  assert.deepEqual(pullRequest(before, guide), { siteOnly: true })
  assert.deepEqual(push(guide), { siteOnly: true })
  assert.equal(canPublish('website', before, guide), true)
  for (const path of ['Cargo.toml', '.agents/guides/engine.mjs']) {
    git('checkout', '-q', '--detach', guide)
    writeFileSync(path, 'code')
    const mixed = commit()
    assert.deepEqual(pullRequest(before, mixed), { siteOnly: false })
    assert.deepEqual(push(mixed), { siteOnly: false })
    assert.equal(canPublish('game', before, mixed), false)
  }
})

test('local game QA is maintenance on ordinary PRs and main pushes', t => {
  const before = repository(t)
  mkdirSync('scripts/gameqa/tests', { recursive: true })
  writeFileSync('scripts/gameqa/tests/check.mjs', 'test')
  const qa = commit()
  writeFileSync('factory.yaml', 'catalog')
  writeFileSync('CONTRIBUTING.md', 'guide')
  const tooling = commit()
  for (const after of [qa, tooling]) {
    const pr = { pull_request: { base: { sha: before }, head: { sha: after } } }
    const result = scope('pull_request', pr)
    assert.deepEqual(result, { siteOnly: true })
    assert.equal(suite('pull_request', pr, result), 'site')
    const push = { ref: 'refs/heads/main', before, after }
    assert.deepEqual(scope('push', push, () => assert.fail('release lookup')), result)
    assert.equal(suite('push', push, result), 'site')
    assert.equal(canPublish('website', before, after), true)
  }
  writeFileSync('scripts/gameqa-other.mjs', 'game')
  const after = commit()
  assert.equal(pullRequest(before, after).siteOnly, false)
  assert.deepEqual(scope('push', { ref: 'refs/heads/main', before, after }), { siteOnly: false })
  assert.equal(canPublish('game', before, after), false)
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

test('only a verified combined tooling stack skips the version check and still runs quick CI', t => {
  const main = repository(t)
  mkdirSync('scripts/gameqa', { recursive: true })
  writeFileSync('scripts/gameqa/run.mjs', 'local QA')
  writeFileSync('scripts/ci-scope.mjs', 'detector')
  mkdirSync('site/tests')
  writeFileSync('site/tests/ci-scope.test.mjs', 'test')
  const lower = commit()
  mkdirSync('.agents/guides', { recursive: true })
  writeFileSync('.agents/guides/testing.md', 'guide')
  writeFileSync('factory.yaml', 'catalog')
  mkdirSync('.factory')
  writeFileSync('.factory/github.json', 'profile')
  writeFileSync('CONTRIBUTING.md', 'guide')
  const tip = commit()
  const stack = { number: 5, base: { ref: 'main', sha: null }, position: 2, size: 2 }
  const request = { number: 7, base: { ref: 'lower', sha: lower }, head: { sha: tip } }
  const check = (overrides = {}) => scope('pull_request', { pull_request: request }, path => {
    assert.equal(path, 'pulls/7')
    return { ...request, stack, ...overrides }
  })
  const guarded = { siteOnly: false }
  assert.deepEqual(check(), guarded) // missing origin/main
  git('update-ref', 'refs/remotes/origin/main', main)
  const result = check()
  assert.equal(result.siteOnly, true)
  assert.deepEqual(check({ stack: { ...stack, base: { ref: 'main' } } }), result)
  assert.deepEqual(check({ stack: { ...stack, base: { ref: 'main', sha: main } } }), result)
  const checks = title => suite('pull_request', { pull_request: { ...request, title } }, result)
  assert.equal(checks('QA'), 'quick')
  assert.equal(checks('QA [full ci]'), 'full')
  assert.deepEqual(check({ base: { sha: main } }), guarded)
  assert.deepEqual(check({ head: { sha: lower } }), guarded)
  assert.deepEqual(check({ stack: null }), guarded)
  assert.deepEqual(check({ stack: { ...stack, base: { ref: 'other' } } }), guarded)
  assert.deepEqual(check({ stack: { ...stack, base: { ref: 'main', sha: lower } } }), guarded)
  assert.deepEqual(check({ stack: { ...stack, position: '2' } }), guarded)
  git('checkout', '-q', '--detach', main)
  writeFileSync('CONTRIBUTING.md', 'separate branch')
  const diverged = commit()
  const other = { ...request, base: { sha: diverged } }
  assert.deepEqual(scope('pull_request', { pull_request: other }, () => ({ ...other, stack })), guarded)
  git('update-ref', 'refs/remotes/origin/main', diverged)
  assert.deepEqual(check(), guarded)
})

test('a QA tip cannot hide game, website or workflow changes in a lower layer', t => {
  const main = repository(t)
  git('update-ref', 'refs/remotes/origin/main', main)
  for (const path of ['Cargo.toml', 'site/index.html', '.github/workflows/ci.yml']) {
    git('checkout', '-q', '--detach', main)
    mkdirSync('.github/workflows', { recursive: true })
    writeFileSync(path, 'lower layer')
    const base = commit()
    mkdirSync('scripts/gameqa', { recursive: true })
    writeFileSync('scripts/gameqa/run.mjs', 'local QA')
    const head = commit()
    const pr = { number: 8, base: { sha: base }, head: { sha: head } }
    const payload = { pull_request: pr }
    const result = scope('pull_request', payload, () => ({
      ...pr, stack: { base: { ref: 'main' }, position: 2, size: 2 },
    }))
    assert.deepEqual(result, { siteOnly: false })
    assert.equal(suite('pull_request', payload, result), 'quick')
    if (path === 'Cargo.toml') {
      // The API can identify a non-main base even when the event omits its ref.
      const unconfirmed = { ...pr, base: { sha: base, ref: 'lower' }, stack: null }
      assert.deepEqual(scope('pull_request', payload, () => unconfirmed), { siteOnly: false })
      const push = { ref: 'refs/heads/main', before: main, after: head }
      const pushed = scope('push', push)
      assert.deepEqual(pushed, { siteOnly: false })
      assert.equal(suite('push', push, pushed), 'full')
    }
  }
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
