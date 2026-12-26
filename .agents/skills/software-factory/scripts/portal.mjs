// One loopback-only, read-only dashboard per coordinator checkout.
import { spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { appendFileSync, lstatSync, mkdirSync, readFileSync, readdirSync, unlinkSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { resolve } from 'node:path'
import { setTimeout as sleep } from 'node:timers/promises'
import { fileURLToPath } from 'node:url'
import { gpuStatus } from './gpu.mjs'
import { summary } from './factory.mjs'

const script = fileURLToPath(import.meta.url)
const host = '127.0.0.1'
const root = resolve('.worktrees/factory')
const identity = hash(root)
const files = { '/': 'index.html', '/ui.js': 'ui.js', '/style.css': 'style.css', '/scene.js': 'scene.js' }
const mime = { html: 'text/html', js: 'text/javascript', css: 'text/css' }

function hash(text) {
  return createHash('sha256').update(text).digest('hex')
}

// Workers append observations without competing for the coordinator's board.
function report(run, id, actor, proof) {
  if (![run, id].every(v => typeof v === 'string' && /^[a-z0-9][a-z0-9_-]*$/i.test(v)) ||
      !actor || !proof?.trim() || proof.length > 500) throw Error('Use report RUN CARD OWNER "short progress note"')
  const board = JSON.parse(readFileSync(resolve(root, run, 'board.json'), 'utf8'))
  const card = board.cards.find(c => c.id === id)
  if (board.paused || card?.owner !== actor) throw Error('Only an active assignee can report')
  const event = { id, actor, proof, stage: card.stage, at: new Date().toISOString(), action: 'note' }
  appendFileSync(resolve(root, run, 'reports.ndjson'), JSON.stringify(event) + '\n', { mode: 0o600 })
}

function includeReports(run, cards) {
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

function snapshot(requested) {
  let runs = []
  try {
    if (!lstatSync('.worktrees').isDirectory() || !lstatSync(root).isDirectory()) throw Error()
    runs = readdirSync(root, { withFileTypes: true }).filter(entry =>
      entry.isDirectory() && /^[a-z0-9][a-z0-9_-]*$/i.test(entry.name)).map(entry => entry.name).sort()
  } catch { /* No factory run yet. */ }
  const run = requested || runs.at(-1)
  if (!runs.includes(run)) return { runs, run }
  for (const file of ['board.json', 'recovery.json']) {
    try {
      const path = resolve(root, run, file)
      if (!lstatSync(path).isFile()) continue
      const board = JSON.parse(readFileSync(path, 'utf8'))
      const { ready, syncPending, cards } = summary(board)
      includeReports(run, board.cards)
      return { runs, run, recovery: file === 'recovery.json', board: {
        goal: board.goal, version: board.brief?.version, paused: board.paused, next: board.next, updatedAt: board.updatedAt,
        ready, syncPending, issue: board.tracking?.number, bound: board.bound,
        stack: board.manifest?.stack, layers: board.manifest?.layers, poll: board.lastPoll,
        cards: board.cards.map((c, i) => ({ ...c, blockedBy: cards[i].blockedBy, issue: board.tracking?.rows[i]?.issue })),
      } }
    } catch { /* A checkpoint may be in the process of recovery. */ }
  }
  // Display the phase without exposing raw requests, answers or permissions.
  try {
    const path = resolve(root, run, 'intake.json')
    if (lstatSync(path).isFile()) {
      const { goal, questions, version, updatedAt } = JSON.parse(readFileSync(path, 'utf8'))
      return { runs, run, board: { goal, version, updatedAt, cards: [], ready: [], questions: questions.length } }
    }
  } catch { /* No intake yet. */ }
  return { runs, run }
}

export function server() {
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
      if (pathname === '/health') return res.end(identity + ':' + process.pid)
      if (pathname === '/state') {
        if (req.headers['x-factory'] !== 'local') return res.writeHead(403).end()
        const state = snapshot(searchParams.get('run'))
        try { state.gpu = gpuStatus() }
        catch { state.gpu = null }
        const body = JSON.stringify(state)
        const tag = '"' + hash(body) + '"'
        if (req.headers['if-none-match'] === tag) return res.writeHead(304).end()
        return res.writeHead(200, { 'Content-Type': 'application/json', ETag: tag }).end(body)
      }
      if (!Object.hasOwn(files, pathname)) return res.writeHead(404).end()
      const file = files[pathname]
      const data = readFileSync(new URL('../portal/' + file, import.meta.url))
      res.writeHead(200, { 'Content-Type': mime[file.split('.').pop()] + '; charset=utf-8' }).end(data)
    } catch { res.writeHead(500).end() }
  })
}

async function launch([action = 'start', run, ...args]) {
  if (action === 'report') return report(run, ...args)
  const port = Number(process.env.FACTORY_PORT || 4377)
  if (!Number.isInteger(port) || port < 1024 || port > 65535) throw Error('Invalid FACTORY_PORT')
  const marker = resolve(root, '.portal-' + port)
  if (action === 'serve') {
    mkdirSync(root, { recursive: true })
    return server().listen(port, host, () => {
      writeFileSync(marker, String(process.pid), { mode: 0o600 })
      setInterval(() => {
        try {
          if (readFileSync(marker, 'utf8') === String(process.pid)) return
        } catch { /* Stop when the coordinator removes the marker. */ }
        process.exit(0)
      }, 500)
    })
  }
  if (!['start', 'stop'].includes(action)) throw Error('Use start [run] or stop')
  const url = 'http://' + host + ':' + port
  const probe = async () => {
    try {
      const response = await fetch(url + '/health', { signal: AbortSignal.timeout(1000), redirect: 'error' })
      return await response.text()
    } catch (error) {
      if (error.cause?.code === 'ECONNREFUSED') return ''
      throw error
    }
  }
  let result = await probe()
  if (!result && action === 'start') {
    const child = spawn(process.execPath, [script, 'serve'], { detached: true, stdio: 'ignore' })
    child.unref()
    for (let i = 0; !result && i < 40; i++) {
      await sleep(100)
      result = await probe()
    }
  }
  if (!result && action === 'stop') return
  if (!result.startsWith(identity + ':')) throw Error('No matching portal. Select another FACTORY_PORT.')
  if (action === 'stop') {
    if (result !== identity + ':' + readFileSync(marker, 'utf8')) throw Error('Portal marker mismatch')
    unlinkSync(marker)
    await sleep(600)
  } else console.log(url + '/' + (run ? '?run=' + encodeURIComponent(run) : ''))
}

if (process.argv[1] === script) launch(process.argv.slice(2)).catch(error => {
  console.error(error.message)
  process.exitCode = 1
})
