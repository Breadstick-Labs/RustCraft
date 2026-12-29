import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempDisposableSync, readFileSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { crc32 } from 'node:zlib'
import { runFrames } from './frames.mjs'

const script = fileURLToPath(new URL('frames.mjs', import.meta.url))
const sharp = createRequire(new URL('../../site/package.json', import.meta.url))('sharp')
const pixels = Buffer.from([
  1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255,
  9, 8, 7, 255, 6, 5, 4, 255, 3, 2, 1, 255,
])
const png = (data = pixels, compressionLevel = 6) =>
  sharp(data, { raw: { width: 3, height: 2, channels: 4 } }).png({ compressionLevel }).toBuffer()
const json = file => JSON.parse(readFileSync(file))
const frame = { case: 'mob:Wolf iso', file: 'wolf.png', width: 3, height: 2 }
const manifest = { format: 1, look: 'classic', host: { platform: 'linux', arch: 'x64', backend: null }, frames: [frame] }

function scratch(t) {
  const dir = mkdtempDisposableSync(join(tmpdir(), 'rustcraft-frames-'))
  t.after(() => dir.remove())
  return dir.path
}

function cli(...args) {
  const result = spawnSync(process.execPath, [script, ...args], {
    encoding: 'utf8', env: { ...process.env, RUSTCRAFT_GPU_TICKET: '' },
  })
  const summary = JSON.parse(result.stdout)
  assert.equal(result.status, summary.exitCode)
  assert.equal(summary.ok, result.status === 0)
  return summary
}

async function pair(t) {
  const root = scratch(t)
  const base = join(root, 'baseline'), next = join(root, 'candidate')
  const set = data => writeFileSync(join(next, 'frames.json'), JSON.stringify(data))
  for (const dir of [base, next]) {
    mkdirSync(dir)
    writeFileSync(join(dir, 'frames.json'), JSON.stringify(manifest))
  }
  writeFileSync(join(base, frame.file), await png())
  const compare = (name = 'out') => ['compare', '--baseline', base, '--candidate', next, '--out', join(root, name)]
  return { base, next, file: join(next, frame.file), compare, set }
}

test('capture requires the GPU queue, passes explicit poses and never reuses an output directory', async t => {
  const root = scratch(t)
  const args = ['capture', '--studio', 'fake studio', '--out', join(root, 'shots')]
  assert.match(cli(...args).error, /GPU queue/)
  assert.equal(existsSync(args.at(-1)), false)

  // A CPU-only Studio stand-in writes the exact PNG the renderer would return.
  const old = process.env.RUSTCRAFT_GPU_TICKET
  t.after(() => {
    if (old === undefined) delete process.env.RUSTCRAFT_GPU_TICKET
    else process.env.RUSTCRAFT_GPU_TICKET = old
  })
  process.env.RUSTCRAFT_GPU_TICKET = '1'
  const bytes = await png()
  const calls = []
  function studio(binary, [flag, look, action, key, file, ...pose]) {
    assert.equal(binary, 'fake studio')
    assert.equal(flag, '--look')
    assert.equal(action, 'preview')
    calls.push([look, key, ...pose])
    writeFileSync(file, bytes, { flag: 'wx' })
    return { status: 0 }
  }
  assert.deepEqual((await runFrames(args, studio)).counts, { captured: 3 })
  assert.deepEqual(calls, [
    ['classic', '260:0', '9:16', 'meal'],
    ['classic', '#286', 'underside'],
    ['classic', 'mob:Sheep', 'young', 'dye', '3', 'walk', 'side', 'frame', '7'],
  ])
  await assert.rejects(runFrames(args, studio), /EEXIST/)
  const repeat = join(root, 'repeat')
  await runFrames([...args.slice(0, -1), repeat, '--case', 'block', '--case', 'actor', '--case', 'item'], studio)
  const comparison = cli('compare', '--baseline', args.at(-1), '--candidate', repeat, '--out', join(root, 'check'))
  assert.deepEqual(comparison.counts, { equal: 3 })
  assert.equal(json(comparison.report).frames[0].candidate, '003.png')
  const selected = join(root, 'custom')
  await runFrames([...args.slice(0, -1), selected, '--look', 'classic', '--case', 'actor',
    '--case', '373:0 9:16 meal at #312'], studio)
  assert.deepEqual(calls.at(-1), ['classic', '373:0', '9:16', 'meal', 'at', '#312'])
  const shots = json(join(selected, 'frames.json'))
  assert.equal(shots.frames.length, 2)
  assert.equal(shots.look, 'classic')
  const failed = join(root, 'failed')
  await assert.rejects(runFrames([...args.slice(0, -1), failed], () => ({ status: 1, stderr: 'bad pose' })), /bad pose/)
  assert.equal(existsSync(join(failed, 'frames.json')), false)
  const incomplete = join(root, 'incomplete')
  const missing = await runFrames([...args.slice(0, -1), incomplete, '--case', 'item'], () => ({ status: 0 }))
  assert.deepEqual(missing.counts, { missing: 1 })
  assert.equal(existsSync(join(incomplete, 'frames.json')), false)
})

test('offline CLI compares decoded RGBA, independent of PNG compression, and preserves prior evidence', async t => {
  const { base, file, compare } = await pair(t)
  writeFileSync(file, await png(pixels, 0))
  assert.notDeepEqual(readFileSync(join(base, frame.file)), readFileSync(file))
  const result = cli(...compare())
  assert.deepEqual(result.counts, { equal: 1 })
  assert.match(cli(...compare()).error, /EEXIST/)
  assert.equal(json(result.report).ok, true)
})

test('one alpha step fails with exact zero-based bounds and a white-on-black mask', async t => {
  const { next, file, compare } = await pair(t)
  const changed = Buffer.from(pixels)
  changed[19]--
  writeFileSync(file, await png(changed))
  const result = cli(...compare())
  assert.equal(result.exitCode, 1)
  const [row] = result.failures
  assert.equal(row.changedPixels, 1)
  assert.equal(row.maxDelta, 1)
  assert.deepEqual(row.bounds, { x: 1, y: 1, width: 1, height: 1 })
  const diff = await sharp(join(next, '..', 'out', row.diff)).greyscale().raw().toBuffer()
  assert.deepEqual([...diff], [0, 0, 0, 0, 255, 0])
})

test('a multi-pixel RGB change reports the enclosing rectangle and largest channel difference', async t => {
  const { file, compare } = await pair(t)
  const changed = Buffer.from(pixels)
  changed[2] += 4
  changed[20] += 10
  writeFileSync(file, await png(changed))
  const result = await runFrames(compare())
  const [row] = result.failures
  assert.equal(row.changedPixels, 2)
  assert.equal(row.maxDelta, 10)
  assert.deepEqual(row.bounds, { x: 0, y: 0, width: 3, height: 2 })
})

test('missing, damaged, uniform and transparent images fail on either side', async t => {
  const { base, file, compare } = await pair(t)
  assert.equal((await runFrames(compare('missing'))).failures[0].status, 'missing')
  const damaged = await png()
  writeFileSync(file, damaged.subarray(0, -3))
  assert.equal((await runFrames(compare('corrupt'))).failures[0].status, 'corrupt')
  writeFileSync(file, await png(Buffer.alloc(pixels.length, 255)))
  const blank = await runFrames(compare('uniform'))
  assert.equal(blank.exitCode, 1)
  assert.equal(blank.failures[0].status, 'blank')
  const clear = pixels.map((v, i) => i % 4 === 3 ? 0 : v)
  writeFileSync(join(base, frame.file), await png(clear))
  const invisible = await runFrames(compare('transparent'))
  assert.equal(invisible.failures[0].side, 'baseline')
  assert.equal(invisible.failures[0].status, 'blank')
})

function chunk(type, data) {
  const bytes = Buffer.alloc(12 + data.length)
  bytes.writeUInt32BE(data.length)
  bytes.write(type, 4)
  data.copy(bytes, 8)
  bytes.writeUInt32BE(crc32(bytes.subarray(4, -4)), bytes.length - 4)
  return bytes
}

test('a matching first image cannot hide damaged PNG chunks, trailing data or animation', async t => {
  const { file, compare } = await pair(t)
  const bytes = await png()
  const end = bytes.subarray(-12)
  const body = bytes.subarray(0, -12)
  const badMetadata = Buffer.from(bytes)
  const phys = badMetadata.indexOf('pHYs')
  assert.ok(phys > 0)
  badMetadata[phys + 5] ^= 1

  // Build a two-frame APNG with an unchanged first frame and a transparent second frame.
  const second = await png(Buffer.alloc(pixels.length))
  const idat = bytes.indexOf('IDAT') - 4
  const control = n => chunk('fcTL', Buffer.from([
    0, 0, 0, n, 0, 0, 0, 3, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 10, 0, 0,
  ]))
  const animation = Buffer.concat([
    bytes.subarray(0, idat), chunk('acTL', Buffer.from([0, 0, 0, 2, 0, 0, 0, 0])), control(0),
    body.subarray(idat), control(1),
    chunk('fdAT', Buffer.concat([Buffer.from([0, 0, 0, 2]), second.subarray(second.indexOf('IDAT') + 4, -16)])),
    end,
  ])
  for (const [name, image] of Object.entries({
    badMetadata,
    duplicateEnd: Buffer.concat([bytes, end]),
    junk: Buffer.concat([body, Buffer.from('junk'), end]),
    invalidEnd: Buffer.concat([body, chunk('IEND', Buffer.from([1]))]),
    animation,
  })) {
    writeFileSync(file, image)
    const result = await runFrames(compare(name))
    assert.equal(result.exitCode, 2, name)
    assert.equal(result.failures[0].status, 'corrupt', name)
    if (name === 'animation') assert.match(result.failures[0].reason, /Animated PNG/)
  }
})

test('case identity, pose, look, host and dimensions must agree, even for identical pixels', async t => {
  const { file, compare, set } = await pair(t)
  writeFileSync(file, await png())
  for (const [name, change] of Object.entries({
    key: { frames: [{ ...frame, case: 'mob:Sheep iso' }] },
    pose: { frames: [{ ...frame, case: 'mob:Wolf front' }] },
    host: { host: { ...manifest.host, backend: 'vulkan' } },
    dimensions: { frames: [{ ...frame, height: 3 }] },
  })) {
    set({ ...manifest, ...change })
    const result = await runFrames(compare(name))
    assert.equal(result.exitCode, 2)
    assert.equal(result.failures[0].status, 'incompatible')
  }
  set({ ...manifest, look: 'unsupported' })
  await assert.rejects(runFrames(compare('look')), /format 1/)
  set({ ...manifest, frames: [{ ...frame, file: '../wolf.png' }] })
  await assert.rejects(runFrames(compare('unsafe')), /unsafe/)
  set({ ...manifest, frames: [frame, frame] })
  await assert.rejects(runFrames(compare('duplicate')), /duplicate/)
  set(manifest)
  writeFileSync(file, await sharp(await png()).resize(2, 2).png().toBuffer())
  const result = await runFrames(compare('wrong-size'))
  assert.equal(result.failures[0].status, 'incompatible')
  assert.equal(result.failures[0].side, 'candidate')
})
