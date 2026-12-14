// Optional release test with genuine old and new server binaries and their
// matching QUIC clients. Only a newly created temporary world is used.
import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { copyFileSync, mkdtempDisposableSync, readFileSync, readdirSync, realpathSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'

if (process.argv.length !== 6) {
  throw new Error('Pass the paths to the 1.1.1 server, 1.1.1 check_server, 1.2 server and 1.2 check_server')
}
const [previous, oldClient, current, newClient] = process.argv.slice(2).map(p => realpathSync(p))
const root = realpathSync(tmpdir())
const temp = mkdtempDisposableSync(join(root, 'rustcraft-upgrade-'))
const folder = realpathSync(temp.path)
assert.equal(dirname(folder), root)
const original = join(folder, 'old')
const restored = join(folder, 'upgraded')
const backup = join(folder, 'backup')
// Ignore settings, invitations and keys from the operator's own server.
const env = Object.fromEntries(Object.entries(process.env).filter(([key]) => !key.startsWith('RUSTCRAFT_')))
const options = { cwd: folder, windowsHide: true, env }

function run(file, args) {
  // Do not forward server or client output, which might contain a private code.
  const result = spawnSync(file, args, { ...options, timeout: 30000 })
  if (result.error) throw result.error
  assert.equal(result.status, 0, 'Upgrade check failed during ' + args.at(-1))
}

async function session(server, world, phase, address = '127.0.0.1:0') {
  const proc = spawn(server, [
    '--world', world, '--bind', address, '--seed', '64', '--private', '--no-lan',
  ], options)
  const done = new Promise((resolve, reject) => {
    proc.on('error', reject)
    proc.on('exit', resolve)
  })
  let output = ''
  const deadline = setTimeout(() => proc.kill('SIGKILL'), 45000)
  try {
    for await (const part of proc.stdout.iterator({ destroyOnReturn: false })) {
      output += part.toString()
      const match = /Game listening on (127\.0\.0\.1:\d+)/.exec(output)
      if (!match || !output.includes('Type help')) continue
      const host = match[1]
      if (phase === 'play') copyFileSync(join(world, 'join-code'), join(folder, 'join-code'))
      if (server === current) assert(output.includes('seed=64 (saved)'))
      run(server === previous ? oldClient : newClient, [host, folder, phase])
      return host
    }
    throw new Error('No loopback game listener')
  } finally {
    if (!proc.stdin.destroyed) proc.stdin.end('stop\n')
    const status = await done.finally(() => clearTimeout(deadline))
    assert.equal(status, 0, 'Server did not stop cleanly')
  }
}

function terrain(world) {
  return readdirSync(world).filter(name => name.endsWith('.rcvox')).map(name => {
    const data = readFileSync(join(world, name))
    return [data.readUInt16LE(8), data.readUInt16LE(10)]
  })
}

try {
  const address = await session(previous, original, 'play')
  const checkpoint = readFileSync(join(original, 'level.rcnet'))
  run(current, ['--world', original, '--backup-to', backup])
  run(current, ['--world', restored, '--restore-from', backup])
  for (const name of ['level.rcnet', 'host.key', 'join-code']) {
    assert(readFileSync(join(original, name)).equals(readFileSync(join(restored, name))), name)
  }
  await session(current, restored, 'restore', address)
  const before = terrain(original)
  const after = terrain(restored)
  for (const id of [2, 3, 4]) {
    assert(before.some(([version, generator]) => version === 1 && generator === id))
    assert(after.some(([version, generator]) => version === 2 && generator === id))
  }
  await session(current, restored, 'restore', address)
  assert(checkpoint.equals(readFileSync(join(original, 'level.rcnet'))))
  await session(previous, original, 'restore', address)
  console.log('Both profiles resumed after restore, restart and rollback. All three generators matched.')
} finally {
  temp.remove()
}
