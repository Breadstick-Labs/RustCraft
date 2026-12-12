import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { scope } from '../../scripts/ci-scope.mjs'
import { archives, server, sums } from '../../scripts/release.mjs'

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

test('site pushes reuse a promoted native build only when all game changes shipped', t => {
  const sha = repository(t)
  const tag = 'main-' + sha.slice(0, 12) + '-123-2'
  git('tag', tag)
  const release = {
    tag_name: tag, target_commitish: sha, draft: false, prerelease: true,
    assets: [...archives, server, sums].map(name => ({
      name, state: 'uploaded', size: 10, digest: 'sha256:' + 'a'.repeat(64),
    })),
  }
  const jobs = ['Publish verified packages', 'Prepare and deploy Cloudflare site']
    .map(name => ({ name, head_sha: sha, conclusion: 'success' }))
  function api(path) {
    if (path.startsWith('releases?')) return [{ tag_name: 'legacy-web-v2' }, release]
    assert.equal(path, 'actions/runs/123/attempts/2/jobs')
    return { jobs }
  }

  writeFileSync('site/index.html', 'update')
  const before = commit()
  writeFileSync('site/style.css', 'body {}')
  const push = { ref: 'refs/heads/main', before, after: commit() }
  const full = { siteOnly: false }
  assert.deepEqual(scope('push', push, api), { siteOnly: true, tag })
  assert.deepEqual(scope('workflow_dispatch', push, api), full)
  assert.deepEqual(scope('push', { ...push, forced: true }, api), full)
  assert.deepEqual(scope('push', push, () => []), full)
  jobs[1].conclusion = 'skipped'
  assert.deepEqual(scope('push', push, api), full)
  jobs[1].conclusion = 'success'
  jobs[0].conclusion = 'failure'
  assert.deepEqual(scope('push', push, api), full)
  jobs[0].conclusion = 'success'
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
