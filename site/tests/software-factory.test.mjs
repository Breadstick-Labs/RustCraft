import assert from 'node:assert/strict'
import { execFileSync, spawn } from 'node:child_process'
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { once } from 'node:events'
import { setTimeout as delay } from 'node:timers/promises'
import { gpuStatus } from '../../.agents/skills/software-factory/scripts/gpu.mjs'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { bind, move, plan, poll, verifyStack } from '../../.agents/skills/software-factory/scripts/factory.mjs'
import { dashboard, pending, prepare, sync, tracker } from '../../.agents/skills/software-factory/scripts/progress.mjs'

const first = 'a'.repeat(40), second = 'b'.repeat(40), base = 'c'.repeat(40)
const card = (id, after = [], locks = [id]) => ({ id, task: id, accept: 'verified', locks, after })
const input = { goal: 'exercise a stack', cards: [card('a'), card('b', ['a'])] }
const stack = {
  base, stack: 5, layers: [
    { pr: 21, branch: 'bottom', head: first, ids: ['a'], proof: 'unit' },
    { pr: 22, branch: 'tip', head: second, ids: ['b'], proof: 'combined' },
  ],
}

function finish(board, id, sha) {
  for (const actor of ['developer', 'reviewer', 'tester']) {
    move(board, 'claim', id, actor)
    move(board, 'pass', id, actor, 'proof', sha)
  }
}

function ready() {
  const board = plan(input)
  finish(board, 'a', first)
  finish(board, 'b', second)
  bind(board, stack)
  return board
}

const gate = { name: 'Gate', workflow: 'RustCraft', event: 'pull_request', bucket: 'pass', state: 'SUCCESS' }
const site = { ...gate, name: 'Verify website and release tooling' }
const gameplay = { ...gate, name: 'Test core gameplay and input' }
const full = { ...gate, name: 'Check Windows workspace' }
function remote(bottom = [gate], tip = [gate, site, gameplay], title = 'Feature') {
  return (command, path, number) => {
    if (command === 'pr') return number === '21' ? bottom : tip
    const i = path.endsWith('/21') ? 0 : 1
    const { branch, head } = stack.layers[i]
    return {
      state: 'open', draft: false, title,
      head: { ref: branch, sha: head, repo: { full_name: 'Breadstick-Labs/RustCraft' } },
      base: { ref: i ? 'bottom' : 'main', sha: i ? first : base },
      stack: { number: 5, position: i + 1, size: 2, base: { ref: 'main' } },
    }
  }
}

test('parallel claims honor dependencies, shared resources and independent review', () => {
  const board = plan({ ...input, cards: [...input.cards, card('c', [], ['a']), card('d')] })
  move(board, 'claim', 'a', 'worker')
  move(board, 'claim', 'd', 'other')
  for (const id of ['a', 'b', 'c']) assert.throws(() => move(board, 'claim', id, 'busy'), /Unavailable/)
  move(board, 'pass', 'a', 'worker', 'proof', first)
  assert.throws(() => move(board, 'claim', 'a', 'worker'), /independent/)
  move(board, 'claim', 'a', 'peer')
  assert.throws(() => move(board, 'pass', 'a', 'peer', 'proof', second), /same revision/)
  move(board, 'return', 'a', 'peer', 'missing test')
  finish(board, 'a', second)
  move(board, 'claim', 'b', 'worker')
  assert.equal(board.cards[0].history[1].proof, 'missing test')
})

test('binding requires the complete accepted set in dependency order', () => {
  assert.throws(() => bind(plan(input), stack), /Unready/)
  assert.throws(() => bind(ready(), { ...stack, layers: stack.layers.slice(0, 1) }), /entire/)
  assert.throws(() => bind(ready(), { ...stack, layers: [...stack.layers].reverse() }), /out-of-order/)
})

test('native stack verification checks remote publication even after a successful CLI exit', () => {
  const branches = [{ name: 'bottom' }, { name: 'tip' }]
  const ancestry = []
  let remoteTip = second
  function command(tool, args) {
    if (tool === 'gh') {
      assert.deepEqual(args, ['stack', 'view', '--json'])
      return JSON.stringify({ trunk: 'main', branches })
    }
    if (args[0] === 'ls-remote') {
      return base + '\trefs/heads/main\n' + first + '\trefs/heads/bottom\n' + remoteTip + '\trefs/heads/tip'
    }
    if (args[0] === 'rev-parse') return args.at(-1) === 'refs/heads/bottom' ? first : second
    assert.deepEqual(args.slice(0, 2), ['merge-base', '--is-ancestor'])
    ancestry.push(args.slice(2))
    return ''
  }
  const verify = () => verifyStack(stack, '.', 'origin', command)
  verify()
  assert.deepEqual(ancestry, [[base, first], [first, second]])
  remoteTip = 'd'.repeat(40)
  assert.throws(verify, /heads must match for tip/)
  branches[0].needsRebase = true
  assert.throws(verify, /rebase status/)
})

test('the tip must exercise combined changes and every PR needs its own successful gate', () => {
  for (const checks of [[], [{ ...gate, event: 'push' }], [{ ...gate, bucket: 'skipping' }],
    [gate, { bucket: 'pending' }]]) {
    assert.equal(poll(ready(), remote(checks)).state, 'waiting')
  }
  assert.equal(poll(ready(), remote([gate], [gate])).state, 'waiting')
  assert.equal(poll(ready(), remote([gate], [gate, site])).state, 'waiting')
  assert.equal(poll(ready(), remote([gate], [gate, site, gameplay], '[full ci]')).state, 'waiting')
  assert.equal(poll(ready(), remote([gate], [gate, site, full], '[full ci]')).state, 'green')
  assert.equal(poll(ready(), remote()).state, 'green')
})

test('a failed lower layer requires rework and a new upper head before rebinding', () => {
  const board = ready()
  const failure = { ...gate, bucket: 'fail', state: 'FAILURE', link: 'log' }
  assert.equal(poll(board, remote([failure])).state, 'rework')
  assert.equal(board.cards[0].stage, 'implement')
  assert.match(board.cards[0].history.at(-1).proof, /log/)
  assert.throws(() => poll(board, remote()), /Bind/)
  finish(board, 'a', 'd'.repeat(40))
  const fixed = structuredClone(stack)
  fixed.layers[0].head = 'd'.repeat(40)
  assert.throws(() => bind(board, fixed), /Restack/)
  fixed.layers[1].head = 'e'.repeat(40)
  bind(board, fixed)
  assert.equal(board.lastPoll, undefined)
  assert.throws(() => poll(board, remote()), /revision changed/)
})

test('cancelled checks requeue the affected cards and a concurrent push invalidates the poll', () => {
  const board = ready()
  assert.equal(poll(board, remote([gate], [{ ...gate, bucket: 'cancel' }])).state, 'rework')
  assert.deepEqual(board.cards.map(c => c.stage), ['pr', 'implement'])
  let reads = 0
  const gh = (...args) => {
    const result = remote()(...args)
    if (args[0] === 'api' && ++reads === 2) result.head.sha = second
    return result
  }
  assert.throws(() => poll(ready(), gh), /revision changed/)
})

test('a new process can recover ownership and return tester findings without overwriting a run', t => {
  const cwd = mkdtempSync(join(tmpdir(), 'rustcraft-board-'))
  t.after(() => rmSync(cwd, { recursive: true, force: true }))
  const script = fileURLToPath(new URL('../../.agents/skills/software-factory/scripts/factory.mjs', import.meta.url))
  const run = (...args) => execFileSync(process.execPath, [script, 'fixture', ...args], {
    cwd, encoding: 'utf8', input: JSON.stringify(input), stdio: 'pipe',
  })
  run('init')
  for (const actor of ['worker', 'reviewer']) {
    run('claim', 'a', actor)
    run('pass', 'a', actor, 'proof', first)
  }
  assert.throws(() => run('claim', 'a', 'reviewer'), /fresh tester/)
  run('claim', 'a', 'tester', 'private-worktree')
  assert.throws(() => run('init'), /EEXIST/)
  assert.equal(JSON.parse(run('status')).cards[0].owner, 'tester')
  run('pause', 'reconcile test run')
  assert.throws(() => run('return', 'a', 'tester', 'too soon'), /Paused/)
  const path = join(cwd, '.worktrees/factory/fixture/board.json')
  writeFileSync(path, '{')
  const restored = JSON.parse(run('resume'))
  assert.deepEqual(restored.reconcile, ['a'])
  assert.equal(restored.next, 'reconcile test run')
  assert.equal(restored.cards[0].workspace, 'private-worktree')
  assert.equal(restored.cards[0].sha, first)
  rmSync(path)
  assert.throws(() => run('init'), /Recovery copy/)
  assert.equal(JSON.parse(run('resume')).cards[0].owner, 'tester')
  run('return', 'a', 'tester', 'failed replay')
  assert.equal(JSON.parse(run('show', 'a')).stage, 'implement')
  assert.deepEqual(JSON.parse(run('status')).ready, ['a'])
})

function tracked(board = plan(input)) {
  board.updatedAt = '2026-01-01T00:00:00Z'
  board.tracking = tracker('fixture', board, {
    title: 'Public progress',
    items: [{ id: 'a', name: 'Crops', issue: 17 }, { id: 'b', name: 'Replay' }],
  })
  return board
}

test('the dashboard shows tickets, stack gates and rework while keeping local evidence private', () => {
  const board = tracked(ready())
  poll(board, remote())
  assert.match(dashboard(board), /2\/2 PRs green/)
  assert.match(dashboard(board), /#17 Crops \| Checks passed \| #21/)
  poll(board, remote([{ ...gate, bucket: 'fail', link: 'private-reproducer' }]))
  move(board, 'claim', 'a', 'secret-owner', '/secret/path')
  board.next = 'private-handoff'
  const body = dashboard(board)
  assert.match(body, /1\/2 through local testing/)
  assert.match(body, /Rework in progress/)
  assert.doesNotMatch(body, /secret|private|proof|exercise a stack|PRs green/)
  board.paused = true
  assert.match(dashboard(board), /Paused/)
})

test('a lost create response recovers one tracker and refuses to overwrite a manual edit', () => {
  const board = tracked()
  let issue
  const calls = []
  function api(method, path, data) {
    calls.push(method)
    if (method === 'POST') {
      issue = { ...data, number: 98, state: 'open' }
      throw Error('connection reset')
    }
    assert.match(path, /issues\/98$/)
    if (method === 'PATCH') Object.assign(issue, data)
    return issue
  }
  prepare(board)
  assert.throws(() => sync(board, 'create', api), /connection reset/)
  const resumed = structuredClone(board)
  assert.throws(() => sync(resumed, 'update', api), /Locate/)
  move(resumed, 'claim', 'a', 'worker')
  prepare(resumed)
  sync(resumed, '98', api)
  assert.equal(resumed.tracking.number, 98)
  assert.equal(pending(resumed), false)
  assert.match(issue.body, /Implementation in progress/)
  sync(resumed, 'update', api)
  assert.deepEqual(calls, ['POST', 'GET', 'PATCH'])
  move(resumed, 'pass', 'a', 'worker', 'proof', first)
  assert.equal(pending(resumed), true)
  issue.body = 'Keep this\n' + issue.body
  assert.throws(() => sync(resumed, 'update', api), /edited externally/)
  issue.body = 'unrelated'
  assert.throws(() => sync(resumed, 'update', api), /this run/)
  assert.equal(calls.at(-1), 'GET')
})

test('a timed-out PATCH can be reconciled after more local progress without duplicating the issue', () => {
  const board = tracked()
  let issue
  const api = (method, path, data) => {
    if (method === 'POST') issue = { ...data, state: 'open', number: 50 }
    if (method === 'PATCH') {
      Object.assign(issue, data)
      if (issue.body.includes('Implementation in progress')) throw Error('timeout')
    }
    return issue
  }
  sync(board, 'create', api)
  move(board, 'claim', 'a', 'worker')
  prepare(board)
  assert.throws(() => sync(board, 'update', api), /timeout/)
  move(board, 'pass', 'a', 'worker', 'proof', first)
  prepare(board)
  sync(board, 'update', api)
  assert.equal(pending(board), false)
  assert.match(issue.body, /Review/)
})

test('the local portal follows checkpoints and assignee reports without publishing or changing ownership', async t => {
  const old = process.cwd()
  const dir = mkdtempSync(join(tmpdir(), 'rustcraft-portal-'))
  process.chdir(dir)
  t.after(() => {
    process.chdir(old)
    rmSync(dir, { recursive: true, force: true })
  })
  const script = name => fileURLToPath(new URL('../../.agents/skills/software-factory/scripts/' + name + '.mjs', import.meta.url))
  const run = (...args) => execFileSync(process.execPath, [script('factory'), 'fixture', ...args],
    { input: JSON.stringify(input), stdio: 'pipe' })
  const report = actor => execFileSync(process.execPath, [script('portal'), 'report', 'fixture', 'a', actor, 'Running replay'],
    { stdio: 'pipe' })
  const { server } = await import('../../.agents/skills/software-factory/scripts/portal.mjs')
  const portal = server()
  t.after(() => portal.close())
  await new Promise((resolve, reject) => portal.once('error', reject).listen(0, '127.0.0.1', resolve))
  const origin = 'http://127.0.0.1:' + portal.address().port
  const state = (headers = {}) => fetch(origin + '/state?run=fixture', { headers: { 'X-Factory': 'local', ...headers } })
  assert.equal((await fetch(origin + '/')).status, 200)
  assert.equal((await fetch(origin + '/state')).status, 403)
  assert.equal((await state({ Origin: 'https://example.com' })).status, 403)
  assert.equal((await fetch(origin + '/state', { method: 'POST' })).status, 403)
  assert.equal((await fetch(origin + '/board.json')).status, 404)
  assert.equal((await (await state()).json()).board, undefined)
  run('init')
  run('claim', 'a', 'worker')
  run('note', 'a', 'worker', 'Reproduced')
  const snapshot = await state()
  assert.equal((await snapshot.json()).board.cards[0].owner, 'worker')
  const etag = snapshot.headers.get('etag')
  assert.equal((await state({ 'If-None-Match': etag })).status, 304)
  assert.throws(() => report('other'), /active assignee/)
  const before = run('show', 'a')
  report('worker')
  assert.deepEqual(run('show', 'a'), before)
  const changed = await state({ 'If-None-Match': etag })
  assert.equal((await changed.json()).board.cards[0].history.at(-1).proof, 'Running replay')
  run('pause', 'Verify the replay')
  assert.throws(() => report('worker'), /active assignee/)
  writeFileSync(join(dir, '.worktrees/factory/fixture/board.json'), '{')
  assert.equal((await (await state()).json()).recovery, true)
})

test('a short request resumes before planning and keeps answered choices through worker handoffs', t => {
  const cwd = mkdtempSync(join(tmpdir(), 'rustcraft-intake-'))
  t.after(() => rmSync(cwd, { recursive: true, force: true }))
  const script = fileURLToPath(new URL('../../.agents/skills/software-factory/scripts/factory.mjs', import.meta.url))
  const run = (action, data, ...args) => execFileSync(process.execPath, [script, 'food', action, ...args], {
    cwd, encoding: 'utf8', input: JSON.stringify(data), stdio: 'pipe',
  })
  const draft = { request: 'Fix food', goal: 'Restore harvests', questions: ['Which release?'] }
  const plan = { cards: [{ ...card('drops'), covers: ['harvest'] }] }
  run('intake', draft)
  assert.deepEqual(JSON.parse(run('resume')).brief.questions, draft.questions)
  assert.throws(() => run('init', plan), /pending questions/)
  const answers = { ...draft, questions: [], decisions: ['Release selected by the user'],
    base: 'main', version: '1.5.4', delivery: 'local', tracker: false,
    constraints: ['Keep saves compatible'], requirements: { harvest: 'Check the seeded harvest' } }
  assert.throws(() => run('intake', { ...answers, request: 'Changed' }), /original request/)
  assert.throws(() => run('intake', { ...answers, version: undefined }), /release version/)
  run('intake', answers)
  assert.equal(JSON.parse(run('resume')).phase, 'planning')
  run('init', plan)
  const prompt = () => run('prompt', undefined, 'drops')
  const checkGuidance = (text, stage) => {
    assert.match(text, /start with .*deterministic check/)
    assert.match(text, /python3 scripts\/gameqa\/qa\.py check PROFILE .*catalog, food or mobs/)
    assert.match(text, /node scripts\/gameqa\/frames\.mjs compare/)
    assert.match(text, /scripts\/gameqa\/README\.md/)
    assert.match(text, stage === 'test' ? /Return uncovered behavior for rework/ : /Add or update an automated scenario/)
    assert.match(text, /once per combined gameplay change or branch before handoff/)
    assert.match(text, /^python3 scripts\/gameqa\/integration\.py --queue food drops "\$owner"$/m)
    assert.match(text, /Skip per-edit runs and keep this suite out of CI/)
    assert.match(text, /queues GPU work automatically/)
    assert.match(text, /--only NAME/)
    assert.match(text, /Skip manual playthroughs and image review for passing cases/)
    assert.match(text, /human input for intentional design choices/)
    assert.match(text, /required checks and CI/)
    assert.match(text, /run food drops "\$owner" -- COMMAND/)
  }
  const implement = prompt()
  checkGuidance(implement, 'implement')
  assert.match(implement, /Check the seeded harvest/)
  assert.match(implement, /gpu.mjs/)
  assert.match(implement, /Keep saves compatible/)
  assert.match(implement, /Release 1\.5\.4/)
  assert.doesNotMatch(implement, /Release selected by the user/)
  run('claim', undefined, 'drops', 'worker')
  run('pass', undefined, 'drops', 'worker', 'tested', first)
  const review = prompt()
  assert.match(review, /Review the exact revision read-only/)
  assert.doesNotMatch(review, /scripts\/gameqa\/|gpu\.mjs/)
  assert.match(review, new RegExp(first))
  run('claim', undefined, 'drops', 'peer')
  run('pass', undefined, 'drops', 'peer', 'reviewed', first)
  const tester = prompt()
  assert.match(tester, /Test the exact revision/)
  for (const text of [implement, review, tester]) assert.match(text, /\.agents\/guides\/README\.md/)
  checkGuidance(tester, 'test')
  assert.match(tester, /check other agents and factories/)
  run('return', undefined, 'drops', 'coordinator', 'Missing immature case')
  const rework = prompt()
  assert.match(rework, /Missing immature case/)
  checkGuidance(rework, 'implement')
  const { brief } = JSON.parse(run('resume'))
  assert.deepEqual(brief.decisions, answers.decisions)
  assert.equal(brief.request, draft.request)
  assert.equal(brief.tracker, false)
})

test('detailed specifications retain exact constraints and require complete card coverage', async () => {
  const { intake, applyBrief, handoff } = await import('../../.agents/skills/software-factory/scripts/intake.mjs')
  const request = 'Change only the site. Keep offline support. Show 25 items per page. Test search in Chromium.'
  const brief = intake({ request, goal: 'Improve search', base: 'main', version: 'none', delivery: 'stack', tracker: true,
    constraints: ['Keep offline support', 'Only site files'], requirements: {
      count: 'Exactly 25 items per page', browser: 'Test search in Chromium',
    } })
  const board = plan({ ...input, cards: [{ ...card('page'), covers: ['count'] }] })
  assert.throws(() => applyBrief(board, brief), /Uncovered requirements: browser/)
  board.cards.push({ ...card('search'), covers: ['invented'] })
  assert.throws(() => applyBrief(board, brief), /known requirements/)
  board.cards[1].covers = ['browser']
  applyBrief(board, brief)
  assert.equal(board.brief.request, request)
  const prompt = handoff(board, board.cards[0])
  assert.match(prompt, /Exactly 25 items per page/)
  assert.match(prompt, /Only site files/)
  assert.doesNotMatch(prompt, /Chromium/)
})

// Use an isolated rendezvous so these tests never delay actual gameplay QA.
function gpuFixture(t) {
  const dir = mkdtempSync(join(tmpdir(), 'rustcraft-queue-'))
  const log = join(dir, 'events')
  const script = new URL('../../.agents/skills/software-factory/scripts/gpu.mjs', import.meta.url)
  const jobs = []
  const events = () => existsSync(log) ? readFileSync(log, 'utf8').trim().split('\n') : []
  const release = run => writeFileSync(join(dir, run + '.done'), '')
  const start = (run, code = 0) => {
    const cwd = mkdtempSync(join(dir, 'worktree-'))
    const command = `
      const fs = require('node:fs')
      fs.appendFileSync(${JSON.stringify(log)}, '${run}\\n')
      const until = Date.now() + 10000
      setInterval(() => {
        if (fs.existsSync(${JSON.stringify(join(dir, run + '.done'))})) process.exit(${code})
        if (Date.now() > until) process.exit(99)
      }, 20)
    `
    const args = ['run', run, 'replay', 'tester', '--', process.execPath, '-e', command]
    const source = `import { gpu } from '${script}'
      process.exitCode = await gpu(${JSON.stringify(args)}, ${JSON.stringify(dir)})`
    const env = { ...process.env }
    delete env.RUSTCRAFT_GPU_TICKET
    const child = spawn(process.execPath, ['--input-type=module', '-e', source], { cwd, env, stdio: 'ignore' })
    // Bound a failed admission even if an orphan cannot be reaped on this host.
    const timer = setTimeout(() => child.kill('SIGKILL'), 15000)
    const job = { child, run, exit: once(child, 'exit').finally(() => clearTimeout(timer)) }
    jobs.push(job)
    return job
  }
  t.after(async () => {
    for (const job of jobs) release(job.run)
    await Promise.all(jobs.map(job => job.exit))
    rmSync(dir, { recursive: true, force: true })
  })
  async function wait(check) {
    for (let i = 0; i < 200; i++) {
      if (check()) return
      await delay(25)
    }
    assert.fail(JSON.stringify({ jobs: gpuStatus(dir), events: events() }))
  }
  return { events, start, release, wait, status: () => gpuStatus(dir) }
}

test('GPU tests across worktrees run in arrival order and preserve failing exit codes', async t => {
  const q = gpuFixture(t)
  const first = q.start('food', 7)
  await q.wait(() => q.events().length === 1 && q.status()[0]?.child)
  const second = q.start('mobs')
  await q.wait(() => q.status().length === 2)
  const third = q.start('tools')
  await q.wait(() => q.status().length === 3)
  assert.deepEqual(q.status().map(j => [j.run, Boolean(j.started)]), [['food', true], ['mobs', false], ['tools', false]])
  assert.doesNotMatch(JSON.stringify(q.status()), /appendFileSync/)
  q.release('food')
  assert.equal((await first.exit)[0], 7)
  await q.wait(() => q.events().length === 2)
  assert.deepEqual(q.events(), ['food', 'mobs'])
  q.release('mobs')
  assert.equal((await second.exit)[0], 0)
  q.release('tools')
  assert.equal((await third.exit)[0], 0)
  assert.deepEqual(q.events(), ['food', 'mobs', 'tools'])
  assert.deepEqual(q.status(), [])
})

test('dead GPU waiters clear but a surviving test keeps its reservation', async t => {
  const q = gpuFixture(t)
  const first = q.start('food')
  await q.wait(() => q.events().length === 1 && q.status()[0]?.child)
  const cancelled = q.start('cancelled')
  await q.wait(() => q.status().length === 2)
  cancelled.child.kill('SIGKILL')
  await cancelled.exit
  first.child.kill('SIGKILL')
  await first.exit
  const next = q.start('mobs')
  await q.wait(() => q.status().length === 2)
  await delay(600)
  assert.deepEqual(q.status().map(j => j.run), ['food', 'mobs'])
  assert.deepEqual(q.events(), ['food'])
  q.release('food')
  q.release('mobs')
  assert.equal((await next.exit)[0], 0)
  assert.deepEqual(q.events(), ['food', 'mobs'])
  assert.deepEqual(q.status(), [])
})

test('concurrent factories share a free port, keep duplicate run names separate and detach independently', async t => {
  const { createServer } = await import('node:http')
  const { mkdirSync } = await import('node:fs')
  const { promisify } = await import('node:util')
  const exec = promisify((await import('node:child_process')).execFile)
  const { connect } = await import('../../.agents/skills/software-factory/scripts/hub.mjs')
  const hub = new URL('../../.agents/skills/software-factory/scripts/hub.mjs', import.meta.url)
  const dir = mkdtempSync(join(tmpdir(), 'rustcraft-hub-'))
  const registry = join(dir, 'registry')
  const roots = ['one', 'two'].map(c => join(dir, c, '.worktrees', 'factory'))
  for (const root of roots) mkdirSync(root, { recursive: true })
  const busy = createServer((_, res) => res.end('occupied')).listen(0, '127.0.0.1')
  await once(busy, 'listening')
  t.after(async () => {
    busy.close()
    for (const root of roots) await connect(root, '', true, registry)
    rmSync(dir, { recursive: true, force: true })
  })
  const start = async root => {
    const script = `import { connect } from '${hub}'
      console.log(await connect(process.argv[1], 'food', false, process.argv[2]))`
    const { stdout } = await exec(process.execPath, ['--input-type=module', '-e', script, root, registry],
      { env: { ...process.env, FACTORY_PORT: String(busy.address().port) } })
    return stdout.trim()
  }
  const [url, other] = await Promise.all(roots.map(start))
  assert.equal(url, other)
  assert.notEqual(Number(new URL(url).port), busy.address().port)
  assert.equal(await (await fetch('http://127.0.0.1:' + busy.address().port)).text(), 'occupied')
  const state = async (query = '') => (await fetch(url + 'state' + query, { headers: { 'X-Factory': 'local' } })).json()
  assert.equal((await state()).factories.length, 2)
  const [a, b] = roots
  for (const root of roots) mkdirSync(join(root, 'food'), { recursive: true })
  const board = plan(input)
  move(board, 'claim', 'a', 'worker')
  move(board, 'note', 'a', 'worker', 'private evidence')
  writeFileSync(join(a, 'food', 'board.json'), JSON.stringify(board))
  writeFileSync(join(b, 'food', 'intake.json'), JSON.stringify({ goal: 'Different run', request: 'sensitive', questions: ['Version?'] }))
  const home = await state()
  assert.equal(home.board, undefined)
  assert.doesNotMatch(JSON.stringify(home), /private evidence|sensitive|Version\?|rustcraft-hub-/)
  const [first, second] = home.factories
  assert.notEqual(first.source, second.source)
  assert.equal(first.assigned, 1)
  assert.equal(second.questions, 1)
  assert.equal((await state('?run=food')).ambiguous, true)
  const detail = f => state('?run=food&source=' + f.source)
  assert.equal((await detail(first)).board.cards[0].owner, 'worker')
  assert.equal((await detail(second)).board.goal, 'Different run')
  await connect(a, '', true, registry)
  assert.equal((await detail(first)).board, undefined)
  assert.equal((await state()).factories.length, 1)
  assert.equal((await detail(second)).board.goal, 'Different run')
  assert.equal(await start(b), url)
})
