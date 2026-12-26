// All local checkouts for one OS user share a FIFO. Never persist commands or arguments.
import { spawn } from 'node:child_process'
import { lstatSync, mkdirSync } from 'node:fs'
import { constants, homedir } from 'node:os'
import { join } from 'node:path'
import { createInterface } from 'node:readline/promises'
import { DatabaseSync } from 'node:sqlite'
import { setTimeout as sleep } from 'node:timers/promises'
import { fileURLToPath } from 'node:url'

const posix = process.platform !== 'win32'
// Worktrees sometimes override TMPDIR for builds. Keep the rendezvous independent of it.
const shared = posix ? '/tmp/rustcraft-gpu-' + process.getuid() : join(homedir(), '.rustcraft-gpu')

function live(pid) {
  if (!pid) return false
  try {
    process.kill(pid, 0)
    return true
  } catch (error) {
    if (error.code === 'ESRCH') return false
    if (error.code === 'EPERM') return true
    throw error
  }
}

function active(db) {
  return db.prepare('SELECT * FROM jobs ORDER BY id').all().filter(job =>
    live(job.pid) || live(posix ? -job.child : job.child))
}

function database(dir, readOnly) {
  if (!readOnly) mkdirSync(dir, { recursive: true, mode: 0o700 })
  const info = lstatSync(dir)
  if (!info.isDirectory() || (posix && (info.uid !== process.getuid() || info.mode & 0o077))) {
    throw Error('GPU queue requires a private, user-owned directory')
  }
  const path = join(dir, 'queue.sqlite')
  if (readOnly) lstatSync(path)
  return new DatabaseSync(path, { readOnly, timeout: 3000 })
}

export function gpuStatus(dir = shared) {
  let db
  try {
    db = database(dir, true)
    return active(db)
  } catch (error) {
    if (error.code === 'ENOENT') return []
    throw error
  } finally { db?.close() }
}

export async function gpu([action, run, card, owner, separator, ...command], dir = shared) {
  if (action === 'status') {
    console.log(JSON.stringify(gpuStatus(dir), null, 2))
    return 0
  }
  if (!['run', 'hold'].includes(action) ||
      ![run, card, owner].every(s => s && /^[a-z0-9_@./:-]{1,120}$/i.test(s)) ||
      (action === 'run' ? separator !== '--' || !command.length : separator || !process.stdin.isTTY)) {
    throw Error('Use status, run RUN CARD OWNER -- COMMAND [ARGS...], or hold RUN CARD OWNER in a terminal')
  }
  if (process.env.RUSTCRAFT_GPU_TICKET) throw Error('Already inside a GPU reservation. Wrap the outer command only.')
  const db = database(dir, false)
  let ticket, child, interrupt
  const stop = signal => {
    interrupt = signal
    if (child?.pid) {
      try { process.kill(posix ? -child.pid : child.pid, signal) }
      catch (error) { if (error.code !== 'ESRCH') throw error }
    }
  }
  const signals = ['SIGINT', 'SIGTERM', 'SIGHUP']
  for (const name of signals) process.on(name, stop)
  try {
    db.exec('CREATE TABLE IF NOT EXISTS jobs (id INTEGER PRIMARY KEY AUTOINCREMENT, run TEXT, card TEXT, owner TEXT, pid INTEGER, child INTEGER, queued INTEGER, started INTEGER)')
    ticket = db.prepare('INSERT INTO jobs(run,card,owner,pid,queued) VALUES (?,?,?,?,?)')
      .run(run, card, owner, process.pid, Date.now()).lastInsertRowid
    let position
    while (!interrupt) {
      // Serialize cleanup and admission. An older job cannot be overtaken by a faster poller.
      db.exec('BEGIN IMMEDIATE')
      const jobs = active(db)
      const index = jobs.findIndex(j => j.id === ticket)
      if (index < 0) throw Error('Lost GPU queue entry')
      if (index === 0) {
        db.prepare('DELETE FROM jobs WHERE id < ?').run(ticket)
        db.prepare('UPDATE jobs SET started=? WHERE id=?').run(Date.now(), ticket)
      }
      db.exec('COMMIT')
      if (index === 0) break
      if (index !== position) {
        const first = jobs[0]
        console.error('GPU waiting #' + index + ' behind ' + first.run + '/' + first.card + ' (' + first.owner + ')')
        position = index
      }
      await sleep(500)
    }
    if (interrupt) return 128 + constants.signals[interrupt]
    console.error('GPU acquired by ' + run + '/' + card + ' (' + owner + ')')
    if (action === 'hold') {
      const terminal = createInterface({ input: process.stdin, output: process.stderr })
      terminal.on('SIGINT', () => terminal.close())
      for (const name of signals) process.once(name, () => terminal.close())
      console.error('Press Enter after closing the test clients to release the GPU.')
      terminal.once('line', () => terminal.close())
      await new Promise(resolve => terminal.once('close', resolve))
      return 0
    }
    child = spawn(command[0], command.slice(1), { stdio: 'inherit', detached: posix,
      env: { ...process.env, RUSTCRAFT_GPU_TICKET: String(ticket) } })
    const result = new Promise((resolve, reject) => {
      child.once('error', reject)
      child.once('exit', (code, signal) => resolve(code ?? 128 + constants.signals[signal]))
    })
    // Keep blocking on the process group if the wrapper dies before its test finishes.
    if (child.pid) db.prepare('UPDATE jobs SET child=? WHERE id=?').run(child.pid, ticket)
    return await result
  } finally {
    for (const name of signals) process.off(name, stop)
    if (db.isTransaction) db.exec('ROLLBACK')
    if (ticket && !live(posix ? -child?.pid : child?.pid)) db.prepare('DELETE FROM jobs WHERE id=?').run(ticket)
    db.close()
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) gpu(process.argv.slice(2)).then(code => {
  process.exitCode = code
}).catch(error => {
  console.error(error.message)
  process.exitCode = 1
})
