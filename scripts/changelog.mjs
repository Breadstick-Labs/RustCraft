// One reviewed changelog per GitHub release. The PR preview uses the same
// generator as publication, but stops at the PR base and adds the candidate.
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'
import { tagPattern, workspaceTag } from './release.mjs'

const groups = ['Features', 'Fixes', 'Compatibility']

function category({ title, labels = [] }) {
  const tags = labels.map(label => label.name.toLowerCase())
  if (tags.some(tag => ['skip-changelog', 'internal', 'dependencies', 'maintenance', 'ci'].includes(tag))) return
  if (tags.includes('breaking change') || tags.includes('compatibility') ||
      /^(?:breaking|compatibility|migration|upgrade)\b|^[a-z]+(?:\(.+?\))?!:/i.test(title)) return 'Compatibility'
  if (tags.includes('bug') || /^(?:fix(?:es|ed)?|hotfix|repair|restore|prevent|correct|resolve)\b/i.test(title)) return 'Fixes'
  if (tags.includes('enhancement') || tags.includes('feature')) return 'Features'
  if (/^(?:build|style)(?:\([^)]*\))?:|^(?:chore|ci|docs?|refactor|tests?|maintenance|bump|dependabot)\b/i.test(title)) return
  return 'Features'
}

// Titles come from contributors. Keep their text separate from our Markdown.
function plainTitle(title) {
  return title.replace(/^\w+(?:\([^)]*\))?!?:\s+/, '').replace(/\s+/g, ' ').trim()
    .replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;')
    .replaceAll('@', '&#64;').replace(/[\\`*_\[\]~|]/g, '\\$&')
}

export function changelog({ repo, tag, date, pulls, notes = '', author }) {
  if (!tagPattern.test(tag) || !/^\d{4}-\d{2}-\d{2}$/.test(date)) throw Error('Expected a stable tag and UTC date')
  const byNumber = new Map(pulls.map(pr => [pr.number, pr]))
  const sections = new Map(groups.map(group => [group, []]))
  const reviewed = new Set()
  function add(group, text, number) {
    if (number && !byNumber.has(number)) throw Error('PR #' + number + ' is outside this release')
    const link = number ? ' ([#' + number + '](https://github.com/' + repo + '/pull/' + number + '))' : ''
    sections.get(group).push('- ' + text + link)
  }

  // Reviewed bullets replace the automatic title for their PR. Unnumbered
  // bullets refer to the PR that supplied this version's notes.
  let group = 'Compatibility'
  for (const line of notes.split(/\r?\n/).map(s => s.trim()).filter(Boolean)) {
    const heading = line.match(/^## (Features|Fixes|Compatibility)$/)
    const omit = line.match(/^<!-- omit #(\d+) -->$/)
    if (heading) group = heading[1]
    else if (omit) {
      const number = Number(omit[1])
      if (!byNumber.has(number)) throw Error('PR #' + number + ' is outside this release')
      reviewed.add(number)
    } else {
      const bullet = line.match(/^- (.+?)(?: \(#(\d+)\))?$/)
      if (!bullet) throw Error('Expected a release heading or bullet in docs/releases/' + tag.slice(1) + '.md')
      const number = bullet[2] ? Number(bullet[2]) : author
      add(group, bullet[1], number)
      reviewed.add(number)
    }
  }
  for (const pr of byNumber.values()) {
    const kind = category(pr)
    if (kind && !reviewed.has(pr.number)) add(kind, plainTitle(pr.title), pr.number)
  }
  const output = ['## RustCraft ' + tag.slice(1) + ' · ' + date]
  for (const [heading, entries] of sections) {
    if (entries.length) output.push('### ' + heading, entries.join('\n'))
  }
  return output.join('\n\n')
}

export function releaseNotes({ repo, tag, sha, ...changes }) {
  const version = tag.slice(1)
  const tree = 'https://github.com/' + repo + '/blob/' + sha
  const image = 'ghcr.io/' + repo.split('/')[0].toLowerCase() + '/rustcraft-server:' + version
  const body = [
    '<!-- rustcraft-release:' + sha + ' -->\n' +
      '[Play in a WebGPU browser](https://rustcraft.breadsticklabs.com/play/) or download RustCraft ' +
      version + ' for your desktop. Use **Export** and **Import world** to move a copy of a solo world between desktop and browser. Browsers can join a compatible server. Use a desktop or dedicated server to host.',
    changelog({ repo, tag, ...changes }),
    '### Downloads',
    'Choose the player archive for your computer to play or host from the title screen. Use matching client and server builds. Back up existing worlds before upgrading.',
    '- Download **RustCraft Studio** separately to [inspect items and actors](' + tree + '/docs/item-studio.md), [script a scene](' + tree + '/docs/shot-scripting.md) or [export a movie](' + tree + '/docs/studio-video.md). Studio runs without the player.\n' +
      '- The optional **RustCraft-tools** download includes the dedicated server and headless agent.',
    '[Playing RustCraft](' + tree + '/README.md#play) · [Connect an agent to Studio](' + tree + '/docs/studio-agents.md) · [Docker quickstart](' + tree + '/docs/server.md)',
    'The public server image is ' + image + '. The standalone compose.yaml pins the tested Linux x64 and ARM64 server image by digest. Verify downloads with SHA256SUMS.txt. macOS builds are ad hoc signed and are not notarized.',
  ].join('\n\n') + '\n'
  if (/rustcraft\.[\w-]+\.workers\.dev/i.test(body)) throw Error('Use the production RustCraft domain')
  return body
}

function git(...args) {
  return execFileSync('git', args, { encoding: 'utf8' }).trim()
}

function associatedPulls(repo, sha) {
  return JSON.parse(execFileSync('gh', ['api', 'repos/' + repo + '/commits/' + sha + '/pulls'],
    { encoding: 'utf8', maxBuffer: 8 * 1024 * 1024 }))
}

// Only commits already shared with main can be merged PRs on main. Walking
// a stacked base directly spends one API request per unmerged commit.
export function previewHead(base) {
  return base ? git('merge-base', 'origin/main', base) : git('rev-parse', 'origin/main')
}

// Match actual merges on main, including squash and rebase merges. Commit
// titles alone cannot distinguish a pull request from a ticket reference.
export function mergedSince(repo, tag, head, lookup = sha => associatedPulls(repo, sha)) {
  const previous = git('tag', '--merged', head, '--sort=-version:refname', '--list', 'v*')
    .split('\n').find(t => tagPattern.test(t) && t !== tag)
  if (!previous) throw Error('Missing previous stable release. Fetch main history and tags.')
  const commits = git('rev-list', '--first-parent', '--reverse', previous + '..' + head)
  if (!commits) return []
  return commits.split('\n').flatMap(sha => lookup(sha).filter(pr =>
    pr.merged_at && pr.base.ref === 'main' && pr.merge_commit_sha === sha))
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  const repo = process.env.GITHUB_REPOSITORY || 'Breadstick-Labs/RustCraft'
  const tag = workspaceTag()
  const preview = process.argv.includes('--preview')
  const pr = preview && process.env.GITHUB_EVENT_NAME === 'pull_request'
    ? JSON.parse(readFileSync(process.env.GITHUB_EVENT_PATH, 'utf8')).pull_request : undefined
  const sha = git('rev-parse', 'HEAD')
  const head = preview ? previewHead(pr?.base.sha) : sha
  const pulls = mergedSince(repo, tag, head)
  const file = 'docs/releases/' + tag.slice(1) + '.md'
  const notes = existsSync(file) ? readFileSync(file, 'utf8') : ''
  const source = git('log', '-1', '--first-parent', '--format=%H', sha, '--', file)
  if (pr) pulls.push(pr)
  let author = pulls.find(p => p.merge_commit_sha === source)?.number ?? pr?.number
  // A rebase can put the notes on an earlier commit of the same merged PR.
  if (source && !author && !preview) {
    author = associatedPulls(repo, source).find(p => pulls.some(merged => merged.number === p.number))?.number
  }
  const date = new Date().toISOString().slice(0, 10)
  process.stdout.write(releaseNotes({ repo, tag, sha, date, pulls, notes, author }))
}
