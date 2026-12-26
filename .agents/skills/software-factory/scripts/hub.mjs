// One local listener per OS account. Only the CLI registers coordinator roots.
import { spawn } from 'node:child_process'
import { randomUUID } from 'node:crypto'
import { once } from 'node:events'
import { lstatSync, mkdirSync } from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join } from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { setTimeout as sleep } from 'node:timers/promises'
import { fileURLToPath } from 'node:url'

export const host = '127.0.0.1'
const shared = process.platform === 'win32' ? join(homedir(), '.rustcraft-portal') : '/tmp/rustcraft-portal-' + process.getuid()
const script = fileURLToPath(new URL('portal.mjs', import.meta.url))
const url = port => 'http://' + host + ':' + port + '/'

function registry(dir) {
  mkdirSync(dir, { recursive: true, mode: 0o700 })
  const stat = lstatSync(dir)
  if (!stat.isDirectory() || (process.getuid && (stat.uid !== process.getuid() || stat.mode & 0o077))) {
    throw Error('Dashboard requires a private, user-owned directory')
  }
  return new DatabaseSync(join(dir, 'hub.sqlite'), { timeout: 8000 })
}

async function online(endpoint) {
  if (!endpoint) return false
  try {
    const response = await fetch(url(endpoint.port) + 'health', { signal: AbortSignal.timeout(1200), redirect: 'error' })
    return await response.text() === endpoint.id
  } catch { return false }
}

export async function serve(server, dir, id, preferred) {
  if (!process.send) throw Error('Use start to launch the dashboard')
  const db = registry(dir)
  const portal = server(() => db.prepare('SELECT root, run FROM sources ORDER BY root, run').all(), id)
  try {
    await once(portal.listen(Number(preferred), host), 'listening')
  } catch (error) {
    if (error.code !== 'EADDRINUSE') throw error
    await once(portal.listen(0, host), 'listening')
  }
  process.send(portal.address().port)
  // Closing a checkout never signals another process. Retire only this listener.
  setInterval(() => {
    if (!db.prepare('SELECT 1 FROM endpoint WHERE id=?').get(id)) process.exit(0)
  }, 500)
}

export async function connect(root, run, stop, dir = shared) {
  const preferred = Number(process.env.FACTORY_PORT || 4377)
  if (!Number.isInteger(preferred) || preferred < 1024 || preferred > 65535) throw Error('Invalid FACTORY_PORT')
  const db = registry(dir)
  let shutdown = false
  try {
    // Keep simultaneous starts serialized until the new listener has its actual port.
    db.exec(`BEGIN IMMEDIATE;
      CREATE TABLE IF NOT EXISTS sources(root TEXT, run TEXT, PRIMARY KEY(root,run));
      CREATE TABLE IF NOT EXISTS endpoint(id TEXT, port INTEGER)`)
    for (const source of db.prepare('SELECT DISTINCT root FROM sources').all()) {
      if (!lstatSync(dirname(dirname(source.root)), { throwIfNoEntry: false })) {
        db.prepare('DELETE FROM sources WHERE root=?').run(source.root)
      }
    }
    if (stop) {
      db.prepare('DELETE FROM sources WHERE root=?').run(root)
      if (!db.prepare('SELECT 1 FROM sources').get()) {
        db.exec('DELETE FROM endpoint')
        shutdown = true
      }
    } else {
      db.prepare('INSERT OR IGNORE INTO sources VALUES(?,?)').run(root, run || '')
      let endpoint = db.prepare('SELECT * FROM endpoint').get()
      if (!await online(endpoint)) {
        const id = randomUUID()
        const child = spawn(process.execPath, [script, 'serve', dir, id, String(preferred)],
          { detached: true, stdio: ['ignore', 'ignore', 'ignore', 'ipc'] })
        try {
          const [port] = await Promise.race([
            once(child, 'message', { signal: AbortSignal.timeout(4500) }),
            once(child, 'exit').then(() => { throw Error('Dashboard exited before it could listen') }),
          ])
          endpoint = { id, port }
          db.exec('DELETE FROM endpoint')
          db.prepare('INSERT INTO endpoint VALUES(?,?)').run(id, port)
        } finally {
          if (child.connected) child.disconnect()
          child.unref()
        }
      }
      db.exec('COMMIT')
      return url(endpoint.port)
    }
    db.exec('COMMIT')
  } finally { db.close() }
  if (shutdown) await sleep(600)
}
