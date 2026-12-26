import { createHash } from 'node:crypto'
import { appendFileSync, lstatSync, readFileSync, readdirSync } from 'node:fs'
import { createServer } from 'node:http'
import { basename, dirname, resolve } from 'node:path'
import { connect, host, serve } from './hub.mjs'
import { fileURLToPath } from 'node:url'
import { gpuStatus } from './gpu.mjs'
import { summary } from './factory.mjs'

const script = fileURLToPath(import.meta.url)
const root = resolve('.worktrees/factory')
const valid = run => typeof run === 'string' && /^[a-z0-9][a-z0-9_-]*$/i.test(run)
const sourceId = root => hash(root).slice(0, 12)
const files = { '/': 'index.html', '/ui.js': 'ui.js', '/style.css': 'style.css', '/scene.js': 'scene.js' }
const mime = { html: 'text/html', js: 'text/javascript', css: 'text/css' }

function hash(text) {
  return createHash('sha256').update(text).digest('hex')
}

// Workers append observations without competing for the coordinator's board.
function report(run, id, actor, proof) {
  if (![run, id].every(valid) ||
      !actor || !proof?.trim() || proof.length > 500) throw Error('Use report RUN CARD OWNER "short progress note"')
  const board = JSON.parse(readFileSync(resolve(root, run, 'board.json'), 'utf8'))
  const card = board.cards.find(c => c.id === id)
  if (board.paused || card?.owner !== actor) throw Error('Only an active assignee can report')
  const event = { id, actor, proof, stage: card.stage, at: new Date().toISOString(), action: 'note' }
  appendFileSync(resolve(root, run, 'reports.ndjson'), JSON.stringify(event) + '\n', { mode: 0o600 })
}

function includeReports(root, run, cards) {
  const path = resolve(root, run, 'reports.ndjson')
  try {
    if (!lstatSync(path).isFile()) return
    const index = new Map(cards.map(c => [c.id, c]))
    for (const line of readFileSync(path, 'utf8').split('\n')) {
      if (!line) continue
      try {
        const entry = JSON.parse(line)
        if (entry.action === 'note' && typeof entry.at === 'string') index.get(entry.id)?.history.push(entry)
      } catch { /* Ignore incomplete lines until the next refresh. */ }
    }
  } catch { /* Reports are optional. */ }
}

function checkpoint(root, run) {
  for (const file of ['board.json', 'recovery.json', 'intake.json']) {
    try {
      const path = resolve(root, run, file)
      if (!lstatSync(path).isFile()) continue
      const board = JSON.parse(readFileSync(path, 'utf8'))
      if (file === 'intake.json') {
        const { goal, questions, version, updatedAt } = board
        return { goal, version, updatedAt, cards: [], questions: questions.length }
      }
      if (Array.isArray(board.cards) && board.cards.every(c => Array.isArray(c?.history))) return { ...board, recovery: file === 'recovery.json' }
    } catch { /* Recover from an interrupted write or wait for the next poll. */ }
  }
  return { cards: [] }
}

function snapshot(sources, requested, source) {
  const roots = new Map()
  for (const { root, run } of sources) {
    if (!roots.has(root)) roots.set(root, new Set())
    if (valid(run)) roots.get(root).add(run)
  }
  const factories = []
  let selected
  for (const [root, names] of roots) {
    const checkout = dirname(dirname(root))
    try {
      if (!lstatSync(checkout, { throwIfNoEntry: false })?.isDirectory()) continue
      if (!lstatSync(dirname(root)).isDirectory() || !lstatSync(root).isDirectory()) continue
      for (const entry of readdirSync(root, { withFileTypes: true })) {
        if (entry.isDirectory() && valid(entry.name)) names.add(entry.name)
      }
    } catch (error) {
      if (error.code !== 'ENOENT') continue
    }
    for (const run of [...names].sort()) {
      const id = sourceId(root)
      let board
      try {
        if (!lstatSync(resolve(root, run)).isDirectory()) continue
        board = checkpoint(root, run)
      } catch (error) {
        if (error.code !== 'ENOENT') continue
        board = { cards: [] }
      }
      const { goal, paused, bound, updatedAt, questions, cards, recovery } = board
      const version = board.brief?.version ?? board.version
      const stack = board.manifest?.stack
      const poll = board.lastPoll
      const info = { source: id, checkout: basename(checkout), run, goal, paused, updatedAt, questions, version,
        stack, bound, recovery, gate: poll?.state, total: cards.length,
        tested: cards.filter(c => c.stage === 'pr').length, assigned: cards.filter(c => c.owner).length,
        rework: cards.filter(c => c.stage === 'implement' && c.history.some(h => h.action === 'return')).length }
      factories.push(info)
      if (run === requested && (!source || source === id)) selected = { root, board, info }
    }
  }
  const matches = factories.filter(f => f.run === requested)
  const state = { factories, run: requested, source, runs: factories.map(f => f.run) }
  if (matches.length > 1 && !source) return { ...state, ambiguous: true }
  if (!selected) return state
  const { board, info } = selected
  state.source = info.source
  state.recovery = info.recovery
  if (info.questions !== undefined) state.board = { ...board, ready: [] }
  else if (board.cards.length) {
    const { ready, syncPending, cards } = summary(board)
    includeReports(selected.root, requested, board.cards)
    state.board = {
      goal: info.goal, version: info.version, paused: board.paused, next: board.next, updatedAt: board.updatedAt,
      ready, syncPending, issue: board.tracking?.number, bound: board.bound,
      stack: info.stack, layers: board.manifest?.layers, poll: board.lastPoll,
      cards: board.cards.map((c, i) => ({ ...c, blockedBy: cards[i].blockedBy, issue: board.tracking?.rows[i]?.issue })),
    }
  }
  return state
}

export function server(sources = () => [{ root }], identity = hash(root)) {
  // Keep serving other runs even if the first coordinator removes its worktree.
  const assets = new Map(Object.values(files).map(file => [file, readFileSync(new URL('../portal/' + file, import.meta.url))]))
  return createServer((req, res) => {
    const address = host + ':' + res.socket.localPort
    const origin = 'http://' + address
    res.setHeader('Cache-Control', 'no-store')
    res.setHeader('X-Content-Type-Options', 'nosniff')
    res.setHeader('Cross-Origin-Resource-Policy', 'same-origin')
    res.setHeader('Referrer-Policy', 'no-referrer')
    res.setHeader('Content-Security-Policy', "default-src 'self'; frame-ancestors 'none'; base-uri 'none'; object-src 'none'; form-action 'none'")
    if (req.method !== 'GET' || req.headers.host !== address ||
        (req.headers.origin && req.headers.origin !== origin) ||
        !['same-origin', 'none', undefined].includes(req.headers['sec-fetch-site'])) {
      return res.writeHead(403).end()
    }
    try {
      const { pathname, searchParams } = new URL(req.url, origin)
      if (pathname === '/health') return res.end(identity)
      if (pathname === '/state') {
        if (req.headers['x-factory'] !== 'local') return res.writeHead(403).end()
        const state = snapshot(sources(), searchParams.get('run'), searchParams.get('source'))
        try { state.gpu = gpuStatus() }
        catch { state.gpu = null }
        const body = JSON.stringify(state)
        const tag = '"' + hash(body) + '"'
        if (req.headers['if-none-match'] === tag) return res.writeHead(304).end()
        return res.writeHead(200, { 'Content-Type': 'application/json', ETag: tag }).end(body)
      }
      if (!Object.hasOwn(files, pathname)) return res.writeHead(404).end()
      const file = files[pathname]
      const data = assets.get(file)
      res.writeHead(200, { 'Content-Type': mime[file.split('.').pop()] + '; charset=utf-8' }).end(data)
    } catch { res.writeHead(500).end() }
  })
}

async function launch([action = 'start', run, ...args]) {
  if (action === 'report') return report(run, ...args)
  if (action === 'serve') return serve(server, run, ...args)
  if (!['start', 'stop'].includes(action) || (run && !valid(run))) throw Error('Use start [run] or stop')
  const url = await connect(root, run, action === 'stop')
  if (url) console.log(url + (run ? '?run=' + run + '&source=' + sourceId(root) : ''))
}

if (process.argv[1] === script) launch(process.argv.slice(2)).catch(error => {
  console.error(error.message)
  process.exitCode = 1
})
