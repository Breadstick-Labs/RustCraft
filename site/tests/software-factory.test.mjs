import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import { fileURLToPath } from 'node:url'
import { bind, move, plan, poll } from '../../.agents/skills/software-factory/scripts/factory.mjs'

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
  run('claim', 'a', 'tester')
  assert.throws(() => run('init'), /EEXIST/)
  assert.equal(JSON.parse(run('status')).cards[0].owner, 'tester')
  run('return', 'a', 'tester', 'failed replay')
  assert.equal(JSON.parse(run('show', 'a')).stage, 'implement')
})
