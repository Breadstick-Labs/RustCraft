// Run from the coordinator checkout. Only the coordinator writes a board.
import { intake, applyBrief, handoff } from './intake.mjs'
import { dashboard, pending, prepare, sync, tracker } from './progress.mjs'
import { execFileSync, spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { setTimeout as sleep } from 'node:timers/promises'
import { pathToFileURL } from 'node:url'

const repo = 'Breadstick-Labs/RustCraft'
const stages = ['implement', 'review', 'test', 'pr']
const validId = s => typeof s === 'string' && /^[a-z0-9][a-z0-9_-]*$/i.test(s)
const sha = s => typeof s === 'string' && /^[0-9a-f]{40}$/.test(s)
const filled = s => typeof s === 'string' && s.trim().length > 0
const positive = n => Number.isSafeInteger(n) && n > 0

function requireThat(ok, message) {
  if (!ok) throw Error(message)
}

function find(board, id) {
  const card = board.cards.find(c => c.id === id)
  requireThat(card, 'Unknown card ' + id)
  return card
}

export function plan({ goal, cards }) {
  requireThat(filled(goal) && Array.isArray(cards) && cards.length, 'Need a goal and ordered cards')
  const seen = new Set()
  const queue = cards.map(({ id, task, accept, locks, after = [], covers }) => {
    requireThat(validId(id) && !seen.has(id) && filled(task) && filled(accept), 'Invalid or duplicate card ' + id)
    requireThat(Array.isArray(locks) && locks.length && locks.every(filled), 'List shared resource locks on ' + id)
    requireThat(Array.isArray(after) && after.every(parent => seen.has(parent)), 'Order parents before ' + id)
    seen.add(id)
    return { id, task, accept, locks, after, covers, stage: 'implement', history: [] }
  })
  return { goal, cards: queue }
}

function blocked(board, card) {
  return board.cards.filter(c => card.after.includes(c.id) && c.stage !== 'pr' ||
    c !== card && c.owner && card.locks.some(key => c.locks.includes(key))).map(c => c.id)
}

export function move(board, action, id, actor, proof, revision) {
  const card = find(board, id)
  const { stage, owner } = card
  requireThat(filled(actor), 'Supply the actor')
  if (action === 'claim') {
    requireThat(!owner && stage !== 'pr' && !blocked(board, card).length, 'Unavailable ' + id)
    requireThat(stage === 'implement' || actor !== card.author, 'Use an independent reviewer or tester')
    requireThat(stage !== 'test' || actor !== card.reviewer, 'Use a fresh tester')
    card.owner = actor
    card.claimedAt = new Date().toISOString()
    if (proof) card.workspace = proof
    return
  }
  requireThat(filled(proof), 'Supply evidence or a reason')
  requireThat(owner === actor || (!owner && action === 'return'), 'Check the current owner')
  if (action === 'note') {
    card.history.push({ at: new Date().toISOString(), stage, actor, action, proof })
    return
  }
  if (action === 'pass') {
    requireThat(!blocked(board, card).length && sha(revision), 'Check dependencies and full commit SHA')
    if (stage === 'implement') {
      card.sha = revision
      card.author = actor
    } else {
      requireThat(revision === card.sha, 'Review and test the same revision')
    }
    if (stage === 'review') card.reviewer = actor
    card.stage = stages[stages.indexOf(stage) + 1]
  } else if (action === 'return') {
    card.stage = 'implement'
    board.bound = false
    // Keep the previous manifest for reconciliation, never reuse its verdict.
    delete board.lastPoll
  } else {
    requireThat(action === 'release', 'Expected claim, pass, release or return')
  }
  card.history.push({ at: new Date().toISOString(), stage, actor, action, proof, sha: card.sha, claimedAt: card.claimedAt })
  delete card.owner
  delete card.claimedAt
}

export function bind(board, manifest) {
  const { base, stack, layers } = manifest
  requireThat(sha(base) && positive(stack) && Array.isArray(layers) && layers.length, 'Invalid stack')
  const seen = new Set(), prs = new Set(), branches = new Set()
  for (const { pr, branch, head, ids, proof } of layers) {
    requireThat(positive(pr) && !prs.has(pr) && filled(branch) && branch !== 'main' &&
      !branches.has(branch) && sha(head) && filled(proof), 'Check layer identity and integration proof')
    prs.add(pr)
    branches.add(branch)
    requireThat(Array.isArray(ids) && ids.length, 'Missing layer cards')
    for (const id of ids) {
      const card = find(board, id)
      requireThat(!seen.has(id) && card.stage === 'pr' && card.after.every(p => seen.has(p)),
        'Unready, duplicate or out-of-order card ' + id)
      seen.add(id)
    }
  }
  requireThat(seen.size === board.cards.length, 'Include the entire working set')
  // A new parent needs a freshly restacked child, even if the old checks passed.
  for (const [i, layer] of layers.entries()) {
    const previous = board.manifest
    const old = previous?.layers.findIndex(l => l.pr === layer.pr)
    if (old >= 0 && previous.layers[old].head === layer.head) {
      requireThat((previous.layers[old - 1]?.head ?? previous.base) === (layers[i - 1]?.head ?? base),
        'Restack #' + layer.pr + ' on its new parent')
    }
  }
  board.manifest = manifest
  board.bound = true
  delete board.lastPoll
}

// A sync can finish with a push warning. Verify the actual refs before watching.
export function verifyStack({ base, layers }, cwd, remote = 'origin', command = execFileSync) {
  const run = (tool, ...args) => command(tool, args, { cwd, encoding: 'utf8', timeout: 60000 }).trim()
  const { trunk, branches } = JSON.parse(run('gh', 'stack', 'view', '--json'))
  requireThat(trunk === 'main' && branches.length === layers.length, 'Check the native stack trunk and size')
  const tips = run('git', 'ls-remote', '--heads', '--', remote)
  const refs = new Map(tips.split('\n').map(line => line.split('\t').reverse()))
  requireThat(refs.get('refs/heads/main') === base, 'Remote main moved. Reconcile the stack.')
  let parent = base
  for (const [i, { branch, head }] of layers.entries()) {
    const actual = branches[i]
    const ref = 'refs/heads/' + branch
    requireThat(actual.name === branch && !actual.needsRebase && !actual.isMerged && !actual.isQueued,
      'Check native stack order and rebase status for ' + branch)
    requireThat(refs.get(ref) === head && run('git', 'rev-parse', '--verify', ref) === head,
      'Local, remote and tested heads must match for ' + branch)
    run('git', 'merge-base', '--is-ancestor', parent, head)
    parent = head
  }
}

function github(...args) {
  const { status, stdout, stderr, error } = spawnSync('gh', args, { encoding: 'utf8', timeout: 30000 })
  if (error) throw error
  if (args[0] === 'pr' && /no checks reported/i.test(stderr)) return []
  // gh pr checks may exit nonzero with valid pending or failed rows.
  if (status !== 0 && !(args[0] === 'pr' && [1, 8].includes(status) && stdout.trim().startsWith('['))) {
    throw Error(stderr.trim() || 'GitHub query failed')
  }
  return JSON.parse(stdout)
}

function inspect(manifest, i, gh) {
  const { layers, base, stack } = manifest
  const { pr, head, branch } = layers[i]
  const pull = () => gh('api', 'repos/' + repo + '/pulls/' + pr)
  function verify(p) {
    requireThat(p.state === 'open' && !p.draft && p.head.repo?.full_name === repo &&
      p.head.ref === branch && p.head.sha === head && p.base.ref === (layers[i - 1]?.branch ?? 'main') &&
      p.base.sha === (layers[i - 1]?.head ?? base) && p.stack?.number === stack &&
      p.stack.base?.ref === 'main' && p.stack.position === i + 1 && p.stack.size === layers.length,
      'Stack or revision changed on #' + pr + '. Reconcile before continuing.')
  }
  verify(pull())
  const checks = gh('pr', 'checks', String(pr), '-R', repo, '--json', 'name,state,bucket,link,event,workflow')
  const current = pull()
  verify(current)
  const failed = checks.filter(c => ['fail', 'cancel'].includes(c.bucket))
  if (failed.length) return { pr, state: 'failed', failed }
  const success = name => checks.find(c => c.event === 'pull_request' && c.workflow === 'RustCraft' &&
    c.name === name && c.state === 'SUCCESS' && c.bucket === 'pass')
  const tip = i === layers.length - 1
  // A site-only success from before the PR became the tip misses combined gameplay.
  const gate = success('Gate')
  const combined = success('Check Windows workspace') ||
    (!current.title?.includes('[full ci]') && success('Test core gameplay and input'))
  const green = gate && (!tip || (combined && success('Verify website and release tooling'))) &&
    checks.every(c => ['pass', 'skipping'].includes(c.bucket))
  return { pr, head, state: green ? 'green' : 'waiting', gate: gate?.link }
}

export function poll(board, gh = github) {
  requireThat(board.bound, 'Bind the tested stack before watching')
  const { layers } = board.manifest
  const results = layers.map((_, i) => inspect(board.manifest, i, gh))
  for (const [i, result] of results.entries()) {
    if (result.state !== 'failed') continue
    const reason = JSON.stringify({ ...result, head: layers[i].head })
    for (const id of layers[i].ids) move(board, 'return', id, 'watcher', reason)
  }
  const state = !board.bound ? 'rework' : results.every(r => r.state === 'green') ? 'green' : 'waiting'
  board.lastPoll = { at: new Date().toISOString(), state, results }
  return board.lastPoll
}

export function summary(board) {
  const cards = board.cards.map(c => ({
    id: c.id, stage: c.stage, owner: c.owner, claimedAt: c.claimedAt, workspace: c.workspace,
    blockedBy: blocked(board, c), task: c.task, sha: c.sha, last: c.history.at(-1),
  }))
  const ready = cards.filter(c => !c.owner && c.stage !== 'pr' && !c.blockedBy.length)
  return { ...board, cards, ready: ready.map(c => c.id), reconcile: cards.filter(c => c.owner).map(c => c.id),
    syncPending: pending(board) }
}

async function main([run, action, ...args]) {
  const root = '.worktrees/factory'
  if (run === 'list' && !action) {
    for (const id of existsSync(root) ? readdirSync(root).filter(validId) : []) {
      try {
        const dir = root + '/' + id
        if (existsSync(dir + '/intake.json') && !existsSync(dir + '/board.json') && !existsSync(dir + '/recovery.json')) {
          const draft = JSON.parse(readFileSync(dir + '/intake.json', 'utf8'))
          console.log(id, draft.updatedAt, draft.questions.length ? 'waiting for answers' : 'planning', draft.goal)
          continue
        }
        const b = JSON.parse(readFileSync(root + '/' + id + '/board.json', 'utf8'))
        console.log(id, b.updatedAt, b.paused ? 'paused' : b.lastPoll?.state ?? 'active',
          b.tracking?.number ? '#' + b.tracking.number : '', b.next ?? b.goal)
      } catch {
        console.log(id, 'Check board and recovery copy')
      }
    }
    return
  }
  requireThat(validId(run), 'Supply a run ID')
  const dir = root + '/' + run
  const file = dir + '/board.json'
  const copy = dir + '/recovery.json'
  const draft = dir + '/intake.json'
  const readBrief = () => JSON.parse(readFileSync(draft, 'utf8'))
  const stdin = () => JSON.parse(readFileSync(0, 'utf8'))
  function write(path, board) {
    const temp = path + '.' + process.pid
    writeFileSync(temp, JSON.stringify(board, null, 2), { mode: 0o600, flush: true })
    renameSync(temp, path)
  }
  if (action === 'intake') {
    requireThat(!existsSync(file) && !existsSync(copy), 'Existing run. Resume and reconcile instead.')
    const previous = existsSync(draft) ? readBrief() : undefined
    const brief = intake(stdin(), previous)
    mkdirSync(dir, { recursive: true })
    write(draft, brief)
    console.log(brief.questions.length ? 'Waiting for answers' : 'Ready to plan')
    return
  }
  if (['status', 'resume'].includes(action) && !existsSync(file) && !existsSync(copy) && existsSync(draft)) {
    const brief = readBrief()
    console.log(JSON.stringify({ phase: brief.questions.length ? 'intake' : 'planning', brief }, null, 2))
    return
  }
  if (action === 'init') {
    const brief = existsSync(draft) ? intake(readBrief()) : undefined
    const input = stdin()
    const board = { ...plan({ ...input, goal: brief?.goal ?? input.goal }), updatedAt: new Date().toISOString() }
    if (brief) applyBrief(board, brief)
    mkdirSync(dir, { recursive: true })
    requireThat(existsSync(file) || !existsSync(copy), 'Recovery copy exists. Use resume.')
    writeFileSync(file, JSON.stringify(board, null, 2), { flag: 'wx', mode: 0o600, flush: true })
    write(copy, board)
    return
  }
  let board
  try {
    board = JSON.parse(readFileSync(file, 'utf8'))
  } catch (error) {
    requireThat(action === 'resume' && existsSync(copy) && (error.code === 'ENOENT' || error instanceof SyntaxError),
      'Cannot read board. Check the run ID and checkout, then use resume for recovery.')
    board = JSON.parse(readFileSync(copy, 'utf8'))
    console.error('Recovered from recovery.json. Reconcile local and remote changes before dispatch.')
    write(file, board)
  }
  function save() {
    write(file, board)
    write(copy, board)
  }
  function publish(mode = 'update') {
    if (!board.tracking || (mode === 'update' && !pending(board))) return
    try {
      prepare(board)
      save()
      sync(board, mode)
      save()
      console.error('https://github.com/' + repo + '/issues/' + board.tracking.number)
    } catch (error) {
      console.error('Local checkpoint saved. GitHub sync pending. ' + error.message)
      return false
    }
  }
  function checkpoint(changed = true) {
    if (changed) board.updatedAt = new Date().toISOString()
    save()
    publish()
  }
  if (action === 'status' || action === 'resume') {
    if (action === 'resume') {
      const paused = board.paused
      board.paused = false
      if (board.bound) delete board.lastPoll
      checkpoint(Boolean(paused || board.bound))
    }
    console.log(JSON.stringify(summary(board), null, 2))
    return
  }
  if (action === 'prompt') {
    console.log(handoff(board, find(board, args[0]), run))
    return
  }
  if (action === 'show') {
    console.log(JSON.stringify(find(board, args[0]), null, 2))
    return
  }
  if (action === 'preview' || action === 'track') {
    requireThat(!board.tracking, 'Already configured. Use sync.')
    board.updatedAt ??= new Date().toISOString()
    board.tracking = tracker(run, board, stdin())
    console.log(board.tracking.title + '\n\n' + dashboard(board))
    if (action === 'track' && publish('create') === false) process.exitCode = 1
    return
  }
  if (action === 'sync') {
    requireThat(board.tracking, 'No tracker configured')
    requireThat(!args.length || positive(Number(args[0])) || args[0] === 'create', 'Use sync [ISSUE_NUMBER|create]')
    if (publish(args[0] ?? 'verify') === false) process.exitCode = 1
    return
  }
  requireThat(!board.paused, 'Paused. Reconcile the board and resume first.')
  if (action === 'watch') {
    const count = Number(args[0] ?? 1)
    requireThat(positive(count), 'Specify a positive poll count')
    for (let i = 0; i < count; i++) {
      const snapshot = JSON.stringify(board)
      const before = JSON.stringify(board.lastPoll?.results)
      const verdict = poll(board)
      requireThat(JSON.stringify(JSON.parse(readFileSync(file, 'utf8'))) === snapshot, 'Board changed. Restart watch.')
      checkpoint(before !== JSON.stringify(verdict.results))
      console.log(JSON.stringify(verdict))
      if (verdict.state !== 'waiting' || i === count - 1) {
        process.exitCode = { green: 0, waiting: 2, rework: 3 }[verdict.state]
        return
      }
      await sleep(Math.max(60000, board.manifest.layers.length * 4000))
    }
  } else {
    if (action === 'bind') {
      bind(board, stdin())
      verifyStack(board.manifest, args[0] ?? process.cwd(), args[1])
    } else if (action === 'pause' || action === 'checkpoint') {
      requireThat(filled(args[0]), 'Record the next action')
      board.next = args[0]
      board.paused = action === 'pause'
    } else move(board, action, ...args)
    checkpoint(!['checkpoint', 'note'].includes(action))
  }
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  main(process.argv.slice(2)).catch(error => {
    console.error(error.message)
    process.exitCode = 1
  })
}
