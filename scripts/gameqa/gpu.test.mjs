import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { once } from 'node:events'
import { setTimeout as delay } from 'node:timers/promises'
import { test } from 'node:test'
import { gpuStatus } from './gpu.mjs'

// Use an isolated rendezvous so these tests never delay actual gameplay QA.
function gpuFixture(t) {
  const dir = mkdtempSync(join(tmpdir(), 'rustcraft-queue-'))
  const log = join(dir, 'events')
  const script = new URL('./gpu.mjs', import.meta.url)
  const jobs = []
  const events = () => existsSync(log) ? readFileSync(log, 'utf8').trim().split('\n') : []
  const release = run => writeFileSync(join(dir, run + '.done'), '')
  const start = (run, code = 0) => {
    const cwd = mkdtempSync(join(dir, 'worktree-'))
    const command = `
      const fs = require('node:fs')
      const ticket = Number(process.env.RUSTCRAFT_GPU_TICKET)
      if (!Number.isSafeInteger(ticket) || ticket < 1) process.exit(98)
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

test('a nested reservation fails before joining the queue', t => {
  const dir = mkdtempSync(join(tmpdir(), 'rustcraft-nested-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  const script = new URL('./gpu.mjs', import.meta.url)
  const source = `import { gpu } from '${script}'
    process.exitCode = await gpu(['run', 'local', 'inner', 'tester', '--', process.execPath, '--version'], ${JSON.stringify(dir)})`
  const nested = spawnSync(process.execPath, ['--input-type=module', '-e', source], {
    encoding: 'utf8', env: { ...process.env, RUSTCRAFT_GPU_TICKET: '17' }, timeout: 5000,
  })
  assert.equal(nested.status, 1)
  assert.match(nested.stderr, /Already inside a GPU reservation/)
  assert.equal(existsSync(join(dir, 'queue.sqlite')), false)
})
