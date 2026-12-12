import { execFileSync, spawnSync } from 'node:child_process'
import { appendFileSync, readFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'
import { archives, server, sums, tagPattern } from './release.mjs'

const outsideSite = ':(exclude)site/**'

// Diff the complete trees. A move across the site boundary must count on both sides.
function changed(range, path) {
  const result = spawnSync('git', ['diff', '--quiet', '--no-renames', range, '--', path])
  if (result.status === 0 || result.status === 1) return result.status === 1
  throw Error('Could not compare commits')
}

function siteOnly(range) {
  return changed(range, 'site/') && !changed(range, outsideSite)
}

function reusableTag(before, api) {
  // GitHub's "latest" release can be the legacy web edition. Native builds are prereleases.
  const release = api('releases?per_page=100')
    .filter(r => r.draft === false && r.prerelease && tagPattern.test(r.tag_name))
    .sort((a, b) => b.published_at.localeCompare(a.published_at))[0]
  if (!release) return
  const { tag_name: tag, assets } = release
  const [, prefix, run, attempt] = tag.split('-')
  const sha = execFileSync('git', ['rev-parse', '--verify', 'refs/tags/' + tag + '^{commit}'],
    { encoding: 'utf8' }).trim()
  // A superseded or failed game build must still ship, even if this push only edits the site.
  if (!sha.startsWith(prefix) || sha !== release.target_commitish ||
      spawnSync('git', ['merge-base', '--is-ancestor', sha, before]).status !== 0 ||
      changed(sha + '..' + before, outsideSite)) return

  const files = [...archives, server, sums]
  if (assets.length !== files.length || !files.every(name => assets.some(asset =>
    asset.name === name && asset.state === 'uploaded' && asset.size > 0 && /^sha256:[a-f0-9]{64}$/.test(asset.digest)
  ))) return

  // publish.sh creates the release before verifying its uploads. Only a promoted build
  // emits the tag that lets the Cloudflare job start, even if that deployment later fails.
  const { jobs } = api(`actions/runs/${run}/attempts/${attempt}/jobs`)
  const result = name => jobs.find(job => job.head_sha === sha && job.name === name)?.conclusion
  if (result('Publish verified packages') === 'success' &&
      ['success', 'failure'].includes(result('Prepare and deploy Cloudflare site'))) return tag
}

export function scope(event, payload, api) {
  if (event === 'pull_request') {
    const { base, head } = payload.pull_request
    return { siteOnly: siteOnly(base.sha + '...' + head.sha) }
  }
  if (event === 'push' && payload.ref === 'refs/heads/main' && !payload.forced && !payload.created &&
      siteOnly(payload.before + '..' + payload.after)) {
    const tag = reusableTag(payload.before, api)
    if (tag) return { siteOnly: true, tag }
  }
  return { siteOnly: false }
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  const { GITHUB_EVENT_NAME, GITHUB_EVENT_PATH, GITHUB_REPOSITORY, GITHUB_OUTPUT } = process.env
  const api = path => JSON.parse(execFileSync('gh', ['api', 'repos/' + GITHUB_REPOSITORY + '/' + path],
    { encoding: 'utf8', maxBuffer: 8 * 1024 * 1024 }))
  let result = { siteOnly: false }
  try {
    result = scope(GITHUB_EVENT_NAME, JSON.parse(readFileSync(GITHUB_EVENT_PATH, 'utf8')), api)
  } catch (error) {
    console.warn('Could not establish website-only scope. Running full CI.', error.message)
  }
  console.log(result.siteOnly ? 'Website only' : 'Full CI', result.tag ?? '')
  appendFileSync(GITHUB_OUTPUT, `site_only=${result.siteOnly}\ntag=${result.tag ?? ''}\n`)
}
