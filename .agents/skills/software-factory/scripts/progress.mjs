import { spawnSync } from 'node:child_process'
import { createHash, randomUUID } from 'node:crypto'

const issues = 'repos/Breadstick-Labs/RustCraft/issues'
const digest = text => createHash('sha256').update(text).digest('hex')
const number = n => Number.isSafeInteger(n) && n > 0
const label = text => typeof text === 'string' && text.trim() && text.length <= 120 && !/[\r\n|<>@]/.test(text)

export function tracker(run, board, { title, items }) {
  if (!label(title) || !Array.isArray(items) || items.length !== board.cards.length) {
    throw Error('Supply a public title and one public item per card in plan order')
  }
  const rows = items.map(({ id, name, issue }, i) => {
    if (board.cards[i].id !== id || !label(name) || (issue !== undefined && !number(issue))) {
      throw Error('Check public item for ' + board.cards[i].id)
    }
    return { id, name, issue }
  })
  return { run, title, rows, key: randomUUID() }
}

// Publish an allowlist. Goals, proof, handoffs, paths and agent identities stay local.
export function dashboard(board) {
  const { cards, tracking, manifest, lastPoll } = board
  const done = cards.filter(c => c.stage === 'pr').length
  const gates = board.bound ? lastPoll?.results ?? [] : []
  const passed = gates.filter(g => g.state === 'green').length
  const rows = cards.map((card, i) => {
    const { name, issue } = tracking.rows[i]
    const layer = manifest?.layers.find(l => l.ids.includes(card.id))
    const gate = gates.find(g => g.pr === layer?.pr)
    const returned = card.history.some(h => h.action === 'return')
    const stage = { implement: returned ? 'Rework' : 'Implementation', review: 'Review', test: 'Testing', pr: 'PR queue' }
    let status = stage[card.stage]
    if (card.stage === 'pr' && board.bound) status = gate?.state === 'green' ? 'Checks passed' : 'Checking'
    else if (card.owner) status += ' in progress'
    else if (card.after.some(id => cards.find(c => c.id === id).stage !== 'pr')) status += ' (waiting on dependency)'
    return '| ' + (issue ? '#' + issue + ' ' : '') + name + ' | ' + status + ' | ' +
      (layer ? '#' + layer.pr : '—') + ' |'
  })
  const state = board.paused ? 'Paused' : board.bound ? (lastPoll?.state === 'green' ? 'Checks passed' : 'Checking stack')
    : manifest ? 'Repairing stack' : done === cards.length ? 'Ready to stack' : 'In progress'
  const summary = '**' + state + '** · ' + done + '/' + cards.length + ' through local testing' +
    (board.bound ? ' · ' + passed + '/' + manifest.layers.length + ' PRs green' : '')
  const content = [summary, '', '| Work item | Stage | PR |', '| --- | --- | --- |', ...rows, '',
    'Run `' + tracking.run + '` · Last change ' + board.updatedAt,
    '<!-- software-factory:' + tracking.key + ' -->'].join('\n')
  if (content.length > 65000) throw Error('Tracker too large. Split the working set before publishing.')
  return content
}

function request(method, path, body) {
  const args = ['api', path, '--method', method]
  if (body) args.push('--input', '-')
  const { status, stdout, stderr, error } = spawnSync('gh', args, {
    input: JSON.stringify(body), encoding: 'utf8', timeout: 30000,
  })
  if (error || status !== 0) throw error ?? Error(stderr.trim() || 'Issue sync failed')
  return JSON.parse(stdout)
}

export function pending(board) {
  return Boolean(board.tracking && board.tracking.sent !== digest(dashboard(board)))
}

// Only a fresh, explicitly authorized track command may POST. An ambiguous
// timeout is reconciled by issue number, never by creating another issue.
export function sync(board, mode = 'update', api = request) {
  const t = board.tracking
  if (!t) throw Error('No tracker configured')
  const body = dashboard(board)
  const hash = digest(body)
  if (mode === 'update' && t.number && t.sent === hash) return
  if (mode === 'create' && !t.number) {
    const result = api('POST', issues, { title: t.title, body })
    if (!number(result.number) || result.body !== body) throw Error('Confirm tracker creation on GitHub')
    t.number = result.number
  } else {
    const id = t.number ?? Number(mode)
    if (!number(id)) throw Error('Locate this run on GitHub and use sync ISSUE_NUMBER')
    const path = issues + '/' + id
    const current = api('GET', path)
    if (current.pull_request || current.state !== 'open' ||
        !current.body?.endsWith('<!-- software-factory:' + t.key + ' -->')) {
      throw Error('Expected this run’s open tracking issue')
    }
    if (current.body !== body) {
      if (digest(current.body) !== t.sent && !t.attempts?.includes(digest(current.body))) {
        throw Error('Tracker edited externally. Reconcile the issue before syncing.')
      }
      if (api('PATCH', path, { body }).body !== body) throw Error('Confirm tracker update on GitHub')
    }
    t.number = id
  }
  t.sent = hash
  delete t.attempts
}

export function prepare(board) {
  const t = board.tracking
  t.attempts = [...new Set([...(t.attempts ?? []), digest(dashboard(board))])]
}
