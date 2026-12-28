// Optional release test with genuine old and new server binaries and their
// matching QUIC clients. Only a newly created temporary world is used.
import assert from 'node:assert/strict'
import { spawn, spawnSync } from 'node:child_process'
import { copyFileSync, mkdtempDisposableSync, readFileSync, readdirSync, realpathSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'

// The optional fifth argument selects the expected format and Overworld generator.
// Preserve the 1.1.1 default used in the 1.2 release instructions.
const releases = new Map([['1.1', [1, 2]], ['1.2', [2, 6]], ['1.3', [2, 7]], ['1.4', [2, 9]]])
// The 1.5 family switched to tall regional dimensions. Fields replaced
// Watersheds for newly created worlds in 1.5.3, never for existing ones.
for (let patch = 0; patch <= 5; patch++) {
  releases.set(`1.5.${patch}`, [3, patch < 3 ? 47 : 54])
}
const from = process.argv[6] ?? '1.1'
if (![6, 7].includes(process.argv.length) || !releases.has(from)) {
  throw new Error('Pass old server, old check_server, new server, new check_server and optionally 1.1, 1.2, 1.3, 1.4 or an exact 1.5.0–1.5.5 patch')
}
const [format, overworld] = releases.get(from)
const [previous, oldClient, current, newClient] = process.argv.slice(2, 6).map(p => realpathSync(p))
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

// Compare the animals before either player rejoins. A live tick can move,
// age or hurt them, and a successful login alone cannot catch lost health.
function residents(bytes) {
  const index = JSON.parse(bytes.subarray(1).toString(), (key, value, context) =>
    key === 'id' && typeof value === 'number' ? context.source : value)
  const layers = { Overworld: index.life, ...index.other_life }
  return Object.fromEntries(Object.entries(layers).map(([name, life]) => [
    name, life.entities.map(({ id, age, at, health }) => ({ id, age, at, health })),
  ]))
}

try {
  const address = await session(previous, original, 'play')
  const checkpoint = readFileSync(join(original, 'level.rcnet'))
  for (const mode of ['inspect', 'dry-run', 'verify']) {
    run(current, ['--world', original, '--world-action', mode])
    assert.deepEqual(readFileSync(join(original, 'level.rcnet')), checkpoint)
  }
  run(current, ['--world', original, '--backup-to', backup])
  if (checkpoint[0] === 3) {
    const offline = join(folder, 'offline')
    run(current, ['--world', offline, '--restore-from', backup])
    run(current, ['--world', offline, '--world-action', 'upgrade'])
    const upgraded = readFileSync(join(offline, 'level.rcnet'))
    assert.equal(upgraded[0], 4)
    assert.deepEqual(residents(upgraded), residents(checkpoint))
    run(current, ['--world', offline, '--world-action', 'verify'])
    assert.deepEqual(readFileSync(join(offline, 'level.rcnet')), upgraded)
  }
  run(current, ['--world', restored, '--restore-from', backup])
  for (const name of ['level.rcnet', 'host.key', 'join-code']) {
    assert(readFileSync(join(original, name)).equals(readFileSync(join(restored, name))), name)
  }
  await session(current, restored, 'restore', address)
  const generators = (format === 3 ? [overworld, 50, 52] : [overworld, 3, 4]).sort((a, b) => a - b)
  const upgradedFormat = Math.max(format, 2)
  let step = 0
  const verify = (world, expected) => {
    // The stopped server may retain a previous generation. Export only the
    // generation named by the active checkpoint before verifying all three files.
    const snapshot = join(folder, 'verified-' + step++)
    run(current, ['--world', world, '--backup-to', snapshot])
    const rows = terrain(snapshot).sort((a, b) => a[1] - b[1])
    assert.deepEqual(rows, generators.map(id => [expected, id]))
  }
  verify(original, format)
  verify(restored, upgradedFormat)
  await session(current, restored, 'restore', address)
  verify(restored, upgradedFormat)
  const currentIndex = readFileSync(join(restored, 'level.rcnet'))
  assert.equal(currentIndex[0], 4)
  run(current, ['--world', restored, '--world-action', 'upgrade'])
  assert.deepEqual(readFileSync(join(restored, 'level.rcnet')), currentIndex)

  // An actual older binary must reject the new envelope before it can tick.
  const rejected = spawnSync(previous, ['--world', restored, '--bind', '127.0.0.1:0', '--no-lan'],
    { ...options, timeout: 15000 })
  if (rejected.error) throw rejected.error
  assert.notEqual(rejected.status, 0)
  assert.match(String(rejected.stderr), /checkpoint|unsupported|world format/i)
  assert.deepEqual(readFileSync(join(restored, 'level.rcnet')), currentIndex)
  const recoveries = readdirSync(restored).filter(name => name.startsWith('before-upgrade-'))
  assert.equal(recoveries.length, 1)
  const recovered = join(folder, 'recovered')
  run(current, ['--world', recovered, '--restore-from', join(restored, recoveries[0])])
  assert.deepEqual(readFileSync(join(recovered, 'level.rcnet')), checkpoint)
  assert.deepEqual(readFileSync(join(original, 'level.rcnet')), checkpoint)
  await session(previous, recovered, 'restore', address)
  verify(recovered, format)
  console.log('Both profiles resumed after restore, restart and rollback from ' + from + '. All three generators matched.')
} finally {
  temp.remove()
}
