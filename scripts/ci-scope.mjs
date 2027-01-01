import { execFileSync, spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { appendFileSync, readFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'
import { packages, server, sums, tagPattern } from './release.mjs'

// Keep compiled dependencies warm across RustCraft patch releases. Cargo
// still checks the real lockfile and rebuilds changed workspace packages.
export function dependencyKey(lock) {
  const dependencies = lock.replace(/^(name = "rustcraft(?:-(?:native|voxel|survival|net))?"\n)version = "[0-9.]+"/gm, '$1version = "workspace"')
  return createHash('sha256').update(dependencies).digest('hex')
}

// Only deletion of these retired files is maintenance. Existing checkouts
// still need the ignore rule for private runs, so leave it in place.
const retired = [
  'factory.yaml', '.factory/github.json',
  '.agents/skills/breadstick-factory/SKILL.md', '.agents/skills/breadstick-factory/agents/openai.yaml',
]
// These paths affect neither the shipped game nor the deployed site.
// Keep the scope detector and its regression tests independently maintainable.
const support = ['CONTRIBUTING.md', '.agents/guides/*.md', 'scripts/ci-scope.mjs', 'site/tests/ci-scope.test.mjs']
const tooling = [...retired, 'scripts/gameqa/**']
const outsideTooling = [...tooling, ...support].map(path => ':(exclude)' + path)
const maintenance = [
  ...tooling, ...support, '.github/workflows/ci.yml',
  '.github/workflows/codeql.yml', '.github/ISSUE_TEMPLATE/**', '.github/PULL_REQUEST_TEMPLATE.md', 'SECURITY.md',
]
const sitePaths = ['site/', 'LICENSE', ...maintenance.filter(path => path.startsWith('site/')).map(path => ':(exclude)' + path)]
const outsideSite = [':(exclude)site/**', ':(exclude)LICENSE', ...maintenance.map(path => ':(exclude)' + path)]

// Diff the complete trees. A move across the site boundary must count on both sides.
function changed(range, ...paths) {
  const result = spawnSync('git', ['diff', '--quiet', '--no-renames', range, '--', ...paths])
  if (result.status === 0 || result.status === 1) return result.status === 1
  throw Error('Could not compare commits')
}

function changedOutside(range, paths) {
  if (changed(range, ...paths)) return true
  // Compare both sides of moves. A restored file, edit or replacement
  // directory must go through the normal game checks.
  const diff = execFileSync('git', ['diff', '--name-status', '--no-renames', range, '--', ...retired], { encoding: 'utf8' })
  return diff.split('\n').some(line => line && !retired.some(path => line === 'D\t' + path))
}

function scopeOfDiff(range) {
  if (changedOutside(range, outsideSite)) return 'game'
  if (changed(range, ...sitePaths)) return 'site'
  return changed(range, ...maintenance) ? 'maintenance' : 'game'
}

// A tip's PR diff omits the lower layers. Prove the chain from the full
// checkout's main through the immediate base before inspecting the whole stack.
function toolingStack(stack, base, head) {
  const ref = spawnSync('git', ['rev-parse', '--verify', 'refs/remotes/origin/main^{commit}'], { encoding: 'utf8' })
  if (ref.status !== 0) return false
  const main = ref.stdout.trim()
  // GitHub may report a null stack base SHA even when the PR SHAs are populated.
  if (stack.base.sha != null && stack.base.sha !== main) return false
  if (spawnSync('git', ['merge-base', '--is-ancestor', main, base]).status !== 0 ||
      spawnSync('git', ['merge-base', '--is-ancestor', base, head]).status !== 0) return false
  const range = main + '..' + head
  return changed(range, ...tooling) && !changedOutside(range, outsideTooling)
}

// Compare the tested commit to main without checking out or executing newer code.
export function canPublish(target, tested, head) {
  if (!['game', 'website'].includes(target)) throw Error('Unknown publication target')
  if (tested === head) return true
  const ancestor = spawnSync('git', ['merge-base', '--is-ancestor', tested, head])
  if (ancestor.status === 1) return false
  if (ancestor.status !== 0) throw Error('Could not check main ancestry')
  const range = tested + '..' + head
  if (changedOutside(range, outsideSite)) return false
  return target === 'game' || !changed(range, ...sitePaths)
}

function reusableTag(before, api) {
  const release = api('releases/latest')
  if (release.draft !== false || release.prerelease !== false || !tagPattern.test(release.tag_name)) return
  const { tag_name: tag, assets } = release
  const sha = execFileSync('git', ['rev-parse', '--verify', 'refs/tags/' + tag + '^{commit}'],
    { encoding: 'utf8' }).trim()
  // A superseded or failed game build must still ship, even if this push only edits the site.
  if (sha !== release.target_commitish ||
      spawnSync('git', ['merge-base', '--is-ancestor', sha, before]).status !== 0 ||
      changedOutside(sha + '..' + before, outsideSite)) return

  const files = [...packages, server, sums]
  if (assets.length !== files.length || !files.every(name => assets.some(asset =>
    asset.name === name && asset.state === 'uploaded' && asset.size > 0 && /^sha256:[a-f0-9]{64}$/.test(asset.digest)
  ))) return

  // Only the publication job can promote a draft after checking every
  // upload and pulling the pinned server without registry credentials.
  return tag
}

// Keep release eligibility independent of how much a PR needs to test.
export function suite(event, payload, result) {
  if (event !== 'pull_request') return result.siteOnly ? 'site' : 'full'
  if (result.intermediate) return 'layer'
  if (payload.pull_request.title?.includes('[full ci]')) return 'full'
  if (result.stackTip || !result.siteOnly) return 'quick'
  const { base, head } = payload.pull_request
  // Exercise the PR gate itself on workflow changes without publishing a game.
  return changed(base.sha + '...' + head.sha, '.github/workflows/ci.yml') ? 'quick' : 'site'
}

export function scope(event, payload, api) {
  if (event === 'pull_request') {
    const { base, head, number } = payload.pull_request
    if (![base?.sha, head?.sha].every(sha => /^[0-9a-f]{40}$/.test(sha))) return { siteOnly: false }
    // Native stacks land together. Only their tip exercises the combined tree.
    // An old event, missing stack data or API failure must never narrow CI.
    if (api && Number.isSafeInteger(number)) {
      const current = api('pulls/' + number)
      const stack = current.stack
      if (current.head?.sha !== head.sha || current.base?.sha !== base.sha) return { siteOnly: false }
      if (stack?.base?.ref === 'main' && Number.isSafeInteger(stack.position) &&
          Number.isSafeInteger(stack.size) && stack.position > 0) {
        if (stack.position < stack.size) return { siteOnly: false, intermediate: true }
        if (stack.position === stack.size && toolingStack(stack, base.sha, head.sha)) {
          return { siteOnly: true, stackTip: true }
        }
      }
      if (stack || (current.base.ref && current.base.ref !== 'main')) return { siteOnly: false }
    }
    // An unconfirmed branch above main could still have game changes below it.
    if (payload.pull_request.stack || (base.ref && base.ref !== 'main')) return { siteOnly: false }
    const kind = scopeOfDiff(base.sha + '...' + head.sha)
    return { siteOnly: kind !== 'game' }
  }
  if (event === 'workflow_dispatch' && payload.ref === 'refs/heads/main') {
    const tag = reusableTag('HEAD', api)
    if (tag) return { siteOnly: true, tag }
  }
  if (event === 'push' && payload.ref === 'refs/heads/main' && !payload.forced && !payload.created) {
    const kind = scopeOfDiff(payload.before + '..' + payload.after)
    // The workflow runs verification without publishing when site_only has no tag.
    if (kind === 'maintenance') return { siteOnly: true }
    if (kind !== 'site') return { siteOnly: false }
    const tag = reusableTag(payload.before, api)
    if (tag) return { siteOnly: true, tag }
  }
  return { siteOnly: false }
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  if (process.argv[2] === '--can-publish') {
    const { GITHUB_SHA, GITHUB_REPOSITORY } = process.env
    const head = execFileSync('gh', ['api', 'repos/' + GITHUB_REPOSITORY + '/commits/main', '--jq', '.sha'],
      { encoding: 'utf8' }).trim()
    if (!/^[0-9a-f]{40}$/.test(head)) throw Error('Invalid main SHA')
    if (head !== GITHUB_SHA) {
      execFileSync('git', ['-c', 'credential.helper=!gh auth git-credential', 'fetch', '--no-tags', 'origin', head])
    }
    console.log(canPublish(process.argv[3], GITHUB_SHA, head) ? 'yes' : 'no')
    process.exit(0)
  }
  const { GITHUB_EVENT_NAME, GITHUB_EVENT_PATH, GITHUB_REPOSITORY, GITHUB_OUTPUT } = process.env
  const api = path => JSON.parse(execFileSync('gh', ['api', 'repos/' + GITHUB_REPOSITORY + '/' + path],
    { encoding: 'utf8', maxBuffer: 8 * 1024 * 1024 }))
  let result = { siteOnly: false }
  let checks = 'full'
  try {
    const payload = JSON.parse(readFileSync(GITHUB_EVENT_PATH, 'utf8'))
    result = scope(GITHUB_EVENT_NAME, payload, api)
    if (!result.siteOnly && GITHUB_EVENT_NAME !== 'pull_request' && process.env.GITHUB_REF === 'refs/heads/main') {
      // Retrying the exact commit after a successful publish only needs the site.
      const tag = reusableTag('HEAD', api)
      if (tag) result = { siteOnly: true, tag }
    }
    checks = suite(GITHUB_EVENT_NAME, payload, result)
  } catch (error) {
    result = { siteOnly: false }
    console.warn('Could not establish CI scope. Running full CI.', error.message)
  }
  console.log('CI suite:', checks, result.tag ?? '')
  const dependencies = dependencyKey(readFileSync('Cargo.lock', 'utf8'))
  appendFileSync(GITHUB_OUTPUT, `dependencies=${dependencies}\nsuite=${checks}\nsite_only=${result.siteOnly}\ntag=${result.tag ?? ''}\n`)
}
