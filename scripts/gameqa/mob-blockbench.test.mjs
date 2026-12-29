import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { convert, rustSource } from './mob-blockbench.mjs'

const fixture = () => JSON.parse(readFileSync(new URL('../../native/assets/mobs/models/Goat.bbmodel', import.meta.url)))
const apply = (matrix, point) => matrix.map(row =>
  point.reduce((sum, n, i) => sum + n * row[i], row[3]))

test('the Classic example converts twice to the definition used by the game', () => {
  const a = convert(fixture())
  const saved = fixture()
  saved.elements[1].faces.up.tint = -1
  const b = convert(saved)
  const baked = readFileSync(new URL('../../native/src/avatars/rig/imported/goat.rs', import.meta.url), 'utf8')
  assert.deepEqual(a, b)
  assert.equal(rustSource(a), baked)
  const decimals = [...baked.matchAll(/-?\d+\.\d+/g)].map(([value]) => Math.fround(Number(value)))
  assert.deepEqual(decimals, a.parts.flatMap(part => part.matrix.flat().map(Math.fround)))
  assert.deepEqual(a.pivot, [0, 28, -12])
  const [ruff, tip] = a.parts
  assert.equal(ruff.slot.joint, 217)
  assert.deepEqual(ruff.faces[4], [3, 3, 7, 7])
  assert.deepEqual(tip.faces[4], [2, 2, 4, 4])
  assert.deepEqual(apply(ruff.matrix, ruff.slot.center), [0, 22, -22])
  assert.deepEqual(apply(tip.matrix, tip.slot.center), [0, 18, -22])
})

test('nested rotations, translation and a mirrored face follow their named pivots', () => {
  const model = fixture()
  const beard = model.outliner[0].children[0]
  beard.rotation = [5, 0, -6]
  beard.children[1].origin = [0.5, 20, -22]
  beard.children[1].rotation = [0, 8, 0]
  const cube = model.elements[1]
  cube.from[0] += 0.5
  cube.to[0] += 0.5
  cube.origin = [0.5, 20, -22]
  cube.rotation = [0, 0, 12]
  cube.mirror_uv = true
  const a = convert(model)
  const [ruff, tip] = a.parts
  assert.deepEqual(tip.faces[4], [4, 2, 2, 4])
  // A negative Z is forward and a negative rotation about Z moves
  // the hanging beard west. The tip offsets east of that line.
  const center = apply(ruff.matrix, ruff.slot.center)
  assert.ok(center[0] < -0.4 && center[2] < -22.3)
  const lower = apply(tip.matrix, tip.slot.center)
  assert.ok(lower[0] > center[0] && lower[1] < center[1] && lower[2] < center[2])
  for (const part of a.parts) {
    const [x, y, z] = part.matrix
    const det = x[0] * (y[1] * z[2] - y[2] * z[1]) - x[1] * (y[0] * z[2] - y[2] * z[0]) +
      x[2] * (y[0] * z[1] - y[1] * z[0])
    assert.ok(Math.abs(det - 1) < 1e-6, 'right-handed rigid transform')
    for (const axis of [x, y, z]) assert.ok(Math.abs(Math.hypot(...axis.slice(0, 3)) - 1) < 1e-6)
  }
})

for (const [label, mutate, expected] of [
  ['future versions', p => { p.meta.format_version = '5.0' }, /Blockbench/],
  ['unresolved textures', p => { p.textures[0].name = 'Cow.png' }, /unresolved/],
  ['tinted faces', p => { p.elements[1].faces.up.tint = 0 }, /tinted/],
  ['dangling face', p => { p.elements[1].faces.up.texture = 1 }, /BeardTip.up/],
  ['missing children', p => { p.outliner[0].children.push('missing') }, /unresolved child/],
  ['cyclic parents', p => { p.outliner[0].children.push(p.outliner[0].uuid) }, /cyclic/],
  ['multiple parents', p => { p.outliner[0].children.push(p.elements[0].uuid) }, /multiple/],
  ['ambiguous names', p => { p.elements[1].name = 'throatruff' }, /ambiguous/],
  ['nonfinite values', p => { p.elements[0].from[2] = Infinity }, /finite/],
  ['fractional UVs', p => { p.elements[1].faces.up.uv[0] = 1.5 }, /integer/],
  ['wrong sheet', p => { p.resolution.width++ }, /resolution/],
  ['out of bounds', p => { p.elements[1].faces.up.uv[0] = 250 }, /outside/],
  ['wrong box', p => { p.elements[0].uv_offset[1]++ }, /slot/],
  ['empty cubes', p => { p.elements[0].to[1] = p.elements[0].from[1] }, /dimensions/],
  ['animations', p => { p.animations = [{}] }, /animations/],
  ['mesh elements', p => { p.elements[0].type = 'mesh' }, /mesh/],
  ['too many objects', p => { p.elements = Array(257).fill({}) }, /256/],
]) {
  test('rejects ' + label, () => {
    const project = fixture()
    mutate(project)
    assert.throws(() => convert(project), expected)
  })
}
