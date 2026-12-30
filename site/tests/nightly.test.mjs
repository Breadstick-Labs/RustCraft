import assert from 'node:assert/strict'
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { source } from '../../scripts/nightly.mjs'
import { prepare } from '../../scripts/nightly-site.mjs'
import { packages, sums, web, writeChecksums } from '../../scripts/release.mjs'

const repo = 'Breadstick-Labs/RustCraft'
const main = 'a'.repeat(40)
function stack(version, id) {
  const refs = ['main', 'version/' + version, 'retire-preview', 'homepage']
  const side = i => ({ repo: { full_name: repo }, ref: refs[i], sha: 'abcd'[i].repeat(40) })
  return [1, 2, 3].map(position => ({
    number: id * 100 - position, draft: position === 2, head: side(position), base: side(position - 1),
    stack: { id, base: { ref: 'main' }, position, size: 3 },
  }))
}

test('nightly follows the newest version stack through drafts to the native tip', () => {
  const pulls = [...stack('1.10.0', 1).reverse(), ...stack('1.9.0', 2)]
  assert.deepEqual(source(pulls, repo, main, () => true), { label: '#97', sha: 'd'.repeat(40), version: '1.10.0' })
})

test('no release stack uses main, ignoring forks and unrelated PRs', () => {
  const [fork, other] = stack('1.6.0', 1)
  fork.head.repo.full_name = 'someone/RustCraft'
  assert.deepEqual(source([fork, other], repo, main), { sha: main, label: 'main' })
})

test('nightly fails on partial, forked or changing stacks', () => {
  const [root, middle, tip] = stack('1.6.0', 1)
  assert.throws(() => source([root, tip], repo, main), /Incomplete/)
  assert.throws(() => source([{ ...root, stack: null }], repo, main), /Invalid/)
  tip.base.ref = 'another-branch'
  assert.throws(() => source([root, middle, tip], repo, main), /changing/)
  tip.base.ref = middle.head.ref
  tip.head.repo.full_name = 'someone/RustCraft'
  assert.throws(() => source([root, middle, tip], repo, main), /Incomplete/)
})

test('a lower fix can land directly at the tip while an intermediate PR still reports an old base', () => {
  const [root, middle, tip] = stack('1.6.0', 1)
  middle.base.sha = main
  const ancestry = new Set([middle.head.sha])
  const contains = (sha, target) => target === tip.head.sha && ancestry.has(sha)
  assert.throws(() => source([root, middle, tip], repo, main, contains), /missing a layer/)
  ancestry.add(root.head.sha)
  assert.equal(source([root, middle, tip], repo, main, contains).sha, tip.head.sha)
})

function temp(t) {
  const dir = mkdtempSync(join(tmpdir(), 'nightly-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  return dir
}

test('nightly checksums cover only complete nonempty sets including the site archive', t => {
  const dir = temp(t)
  const names = [...packages, 'RustCraft-site.tar.gz']
  for (const name of packages) writeFileSync(join(dir, name), name)
  assert.throws(() => writeChecksums(dir, names), /Expected exactly/)
  writeFileSync(join(dir, names.at(-1)), '')
  assert.throws(() => writeChecksums(dir, names), /Empty/)
  writeFileSync(join(dir, names.at(-1)), 'site')
  writeChecksums(dir, names)
  assert.match(readFileSync(join(dir, sums), 'utf8'), /RustCraft-site.tar.gz/)
})

test('the preview keeps the real website and points all downloads at one prerelease', t => {
  const dir = temp(t)
  const identity = { repo, sha: main, tag: 'nightly-123-1', version: '1.6.0' }
  const github = 'https://github.com/' + repo
  const stable = 'https://rustcraft.breadsticklabs.com'
  const preview = 'https://rustcraft-preview.breadsticklabs.com'
  const downloads = [...packages.filter(name => name !== web), sums]
  const links = downloads.map(name => '<a href="' + github + '/releases/download/v1.6.0/' + name + '">').join('')
  for (const folder of ['play', 'studio']) {
    mkdirSync(join(dir, folder))
    writeFileSync(join(dir, folder, 'index.html'), stable + '/' + folder + '/ ' + github + '/blob/v1.6.0/docs/touch.md')
  }
  for (const file of ['_headers', 'sitemap.xml', 'play.js']) writeFileSync(join(dir, file), '')
  writeFileSync(join(dir, 'sitemap.xml'), stable + '/play/')
  writeFileSync(join(dir, 'index.html'), stable + '/ Version 1.6.0 ' + github + '/releases/tag/v1.6.0' +
    '<details name="server-setup" open>ghcr.io/image</details>' + links)
  assert.throws(() => prepare(dir, { ...identity, tag: 'v1.6.0' }), /Invalid/)
  prepare(dir, identity)
  const html = readFileSync(join(dir, 'index.html'), 'utf8')
  assert.match(html, /Nightly 1.6.0 · aaaaaaa/)
  assert.doesNotMatch(html, /v1.6.0|ghcr.io/)
  for (const path of ['', 'play/', 'studio/']) {
    const page = readFileSync(join(dir, path, 'index.html'), 'utf8')
    assert.ok(page.includes(preview + '/' + path))
    assert.ok(!page.includes(stable))
  }
  assert.equal(readFileSync(join(dir, 'sitemap.xml'), 'utf8'), preview + '/play/')
  for (const name of downloads) assert.ok(html.includes('/download/nightly-123-1/' + name))
  assert.ok(readFileSync(join(dir, 'play/index.html'), 'utf8').includes('/blob/' + main + '/'))
})
