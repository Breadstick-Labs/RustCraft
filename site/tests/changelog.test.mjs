import { test } from 'node:test'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { changelog, mergedSince, previewHead, releaseNotes } from '../../scripts/changelog.mjs'

const release = {
  repo: 'Player/RustCraft', tag: 'v1.3.0', date: '2026-12-15', sha: 'a'.repeat(40),
  pulls: [
    { number: 10, title: 'feat: Choose world folders' },
    { number: 11, title: 'fix(net): Accept the new game domain' },
    { number: 12, title: 'World migration', labels: [{ name: 'compatibility' }] },
    { number: 13, title: 'ci: Install browser' },
    { number: 14, title: 'Fix the cache', labels: [{ name: 'internal' }] },
  ],
}

test('versioned player notes group merged work, skip maintenance and link once per change', () => {
  const notes = changelog({ ...release, pulls: [...release.pulls, release.pulls[1]] })
  assert.equal(notes, [
    '## RustCraft 1.3.0 · 2026-12-15',
    '### Features', '- Choose world folders ([#10](https://github.com/Player/RustCraft/pull/10))',
    '### Fixes', '- Accept the new game domain ([#11](https://github.com/Player/RustCraft/pull/11))',
    '### Compatibility', '- World migration ([#12](https://github.com/Player/RustCraft/pull/12))',
  ].join('\n\n'))
})

test('maintainer edits replace automatic titles and keep manual upgrade guidance on regeneration', () => {
  const input = { ...release, author: 10, notes: [
    '## Features', '- Choose a **different drive**.',
    '## Fixes', '- Play on the official site. (#11)',
    '## Compatibility', '- Back up every dimension before upgrading.', '<!-- omit #12 -->',
  ].join('\n') }
  const notes = releaseNotes(input)
  assert.equal(releaseNotes(input), notes)
  assert.equal(notes.match(/## RustCraft 1\.3\.0/g).length, 1)
  assert.match(notes, /Back up every dimension before upgrading\. \(\[#10\]/)
  assert.match(notes, /official site\. \(\[#11\]/)
  assert.doesNotMatch(notes, /World migration|Accept the new|Choose world folders|workers\.dev/)
  assert.match(notes, /\[Play in a WebGPU browser\]\(https:\/\/rustcraft\.breadsticklabs\.com\/play\/\)/)
  assert.match(notes, /ghcr\.io\/player\/rustcraft-server:1\.3\.0/)
  assert.throws(() => releaseNotes({ ...input, notes: '- Typo (#999)' }), /outside this release/)
  assert.throws(() => releaseNotes({ ...input, notes: '<!-- omit #999 -->' }), /outside this release/)
  assert.throws(() => releaseNotes({ ...input, notes: '- https://rustcraft.retired.workers.dev/play/' }), /production/)
})

test('downloads distinguish the player, standalone Studio and server tools', () => {
  const input = { ...release, tag: 'v1.5.0' }
  const downloads = releaseNotes(input).split('### Downloads')[1]
  assert.match(downloads, /player archive.*host from the title screen/)
  assert.match(downloads, /RustCraft Studio.*Studio runs without the player\./)
  assert.match(downloads, /RustCraft-tools.*dedicated server and headless agent/)
  for (const guide of ['item-studio', 'shot-scripting', 'studio-video', 'studio-agents']) {
    assert.ok(downloads.includes('https://github.com/' + input.repo + '/blob/' + input.sha + '/docs/' + guide + '.md'))
  }
})

test('Studio 1.5.0 release notes link the bundled guides and First Flight', () => {
  const notes = readFileSync(new URL('../../docs/releases/1.5.0.md', import.meta.url), 'utf8')
  const prefix = 'https://github.com/Breadstick-Labs/RustCraft/blob/v1.5.0/'
  for (const file of ['docs/item-studio.md', 'docs/shot-scripting.md', 'docs/studio-video.md',
    'docs/studio-agents.md', 'examples/shots/flight.shot']) {
    assert.ok(notes.includes('](' + prefix + file + ')'), file)
    assert.ok(existsSync(new URL('../../' + file, import.meta.url)), file)
  }
})

test('player actions stay visible while build tooling and internal fixes are filtered', () => {
  const notes = changelog({ ...release, pulls: [
    { number: 1, title: 'Build a flood harvester' },
    { number: 2, title: 'build(web): Refresh package cache' },
    { number: 3, title: 'Fix the nightly job', labels: [{ name: 'CI' }] },
    { number: 4, title: 'Update game libraries', labels: [{ name: 'dependencies' }] },
    { number: 5, title: 'Fix the tag lookup', labels: [{ name: 'skip-changelog' }] },
  ] })
  assert.match(notes, /Build a flood harvester/)
  assert.equal(notes.match(/\/pull\//g).length, 1)
})

test('contributor titles cannot add HTML or Markdown links to the generated notes', () => {
  const body = changelog({ ...release, pulls: [
    { number: 123, title: 'Fix <img> [click](https://example.com)\n@player' },
  ] })
  assert.doesNotMatch(body, /<img>|\[click\]\(|@player/)
  assert.match(body, /&lt;img&gt;/)
})

test('only merged PRs on main since the last reachable stable tag contribute', t => {
  const old = process.cwd()
  const folder = mkdtempSync(join(tmpdir(), 'rustcraft-notes-'))
  t.after(() => { process.chdir(old); rmSync(folder, { recursive: true, force: true }) })
  process.chdir(folder)
  const git = (...args) => execFileSync('git', args, { encoding: 'utf8' }).trim()
  git('init', '-q', '-b', 'main')
  const commit = (message = 'Change') => {
    git('-c', 'user.name=Test', '-c', 'user.email=test@example.org', 'commit', '--allow-empty', '-qm', message)
    return git('rev-parse', 'HEAD')
  }
  commit()
  git('tag', 'v1.1.0')
  commit()
  git('tag', 'v1.2.1')
  const first = commit()
  git('tag', 'v1.3.0-preview.1')
  const second = commit()
  git('tag', 'v1.3.0')
  // A stacked base has unmerged commits and may be behind current main.
  const base = commit('Unmerged stack')
  git('checkout', '-q', '--detach', second)
  const newer = commit()
  git('update-ref', 'refs/remotes/origin/main', newer)
  assert.equal(previewHead(), newer)
  assert.equal(previewHead(second), second)
  assert.equal(previewHead(base), second)
  const seen = []
  const results = mergedSince(release.repo, release.tag, previewHead(base), sha => {
    seen.push(sha)
    const pr = { merged_at: release.date, merge_commit_sha: sha, base: { ref: 'main' } }
    return [{ ...pr, number: sha === first ? 58 : 70 },
      { ...pr, number: 91, merged_at: null }, { ...pr, number: 92, base: { ref: 'other' } },
      { ...pr, number: 93, merge_commit_sha: 'unrelated' }]
  })
  assert.deepEqual(seen, [first, second])
  assert.deepEqual(results.map(p => p.number), [58, 70])
})
