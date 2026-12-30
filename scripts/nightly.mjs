import { execFileSync, spawnSync } from 'node:child_process'
import { appendFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'
import { tagPattern, workspaceTag } from './release.mjs'

const revision = /^[0-9a-f]{40}$/

// Use the native stack order. PR numbers and branch names above the root
// need not be chronological, and a draft can be an intermediate layer.
function isAncestor(sha, tip) {
  return spawnSync('git', ['merge-base', '--is-ancestor', sha, tip]).status === 0
}

export function source(pulls, repo, main, contains = isAncestor) {
  if (!revision.test(main)) throw Error('Invalid main revision')
  const local = pulls.filter(p => p.head.repo?.full_name === repo && p.base.repo?.full_name === repo)
  const roots = local.filter(p => p.base.ref === 'main' && p.head.ref.startsWith('version/') &&
    tagPattern.test('v' + p.head.ref.slice(8)))
  if (!roots.length) return { sha: main, label: 'main' }
  const root = roots.sort((a, b) => b.head.ref.localeCompare(a.head.ref, 'en', { numeric: true }))[0]
  const stack = root.stack
  if (stack?.base?.ref !== 'main' || !Number.isSafeInteger(stack.id) || stack.position !== 1 ||
      !Number.isSafeInteger(stack.size) || stack.size < 1) throw Error('Invalid version stack')
  const layers = local.filter(p => p.stack?.id === stack.id).sort((a, b) => a.stack.position - b.stack.position)
  if (layers.length !== stack.size || layers.some((p, i) =>
    p.stack.position !== i + 1 || p.stack.size !== stack.size || !revision.test(p.head.sha) ||
    (i && p.base.ref !== layers[i - 1].head.ref))) {
    throw Error('Incomplete or changing release stack')
  }
  const tip = layers.at(-1)
  // GitHub can report an old base.sha when a lower fix was merged
  // directly into the tip. Check every head against the full checkout.
  if (layers.slice(0, -1).some(p => !contains(p.head.sha, tip.head.sha))) {
    throw Error('Release stack tip is missing a layer')
  }
  return { sha: tip.head.sha, label: '#' + tip.number, version: root.head.ref.slice(8) }
}

export function resolve(mode, repo) {
  const api = path => JSON.parse(execFileSync('gh', ['api', 'repos/' + repo + '/' + path],
    { encoding: 'utf8', maxBuffer: 32 * 1024 * 1024 }))
  const pulls = []
  if (mode === 'nightly') {
    for (let page = 1; ; page++) {
      const batch = api('pulls?state=open&per_page=100&page=' + page)
      pulls.push(...batch)
      if (batch.length < 100) break
    }
  } else if (mode !== 'nightly-main') throw Error('Unknown nightly source')
  const selected = source(pulls, repo, api('commits/main').sha)
  const manifest = api('contents/Cargo.toml?ref=' + selected.sha)
  const version = workspaceTag(Buffer.from(manifest.content, 'base64').toString()).slice(1)
  if (selected.version && version !== selected.version) throw Error('Stack version mismatch')
  return { ...selected, version }
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  const { GITHUB_REPOSITORY, GITHUB_OUTPUT, GITHUB_STEP_SUMMARY } = process.env
  const { sha, label, version } = resolve(process.argv[2], GITHUB_REPOSITORY)
  console.log('Nightly', version, label, sha)
  if (GITHUB_OUTPUT) {
    appendFileSync(GITHUB_OUTPUT, 'sha=' + sha + '\nversion=' + version + '\n')
    appendFileSync(GITHUB_STEP_SUMMARY, 'Nightly ' + version + ' from ' + label + ' at ' + sha + '\n')
  }
}
