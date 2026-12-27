// Read bounded Blockbench 4.x cuboid projects offline. Only numeric rest
// transforms and atlas addresses cross the generated Rust boundary.
import { lstatSync, readFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const assets = resolve(here, '../../native/assets/mobs')
const labels = ['west', 'east', 'down', 'up', 'north', 'south']
const unit = [[1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0]]
function check(ok, message) {
  if (!ok) throw Error(message)
}

function vector(input, reason, length = 3, limit = 256) {
  check(Array.isArray(input) && input.length === length &&
    input.every(n => Number.isFinite(n) && Math.abs(n) <= limit),
  reason + ': expected ' + length + ' finite coordinates within ±' + limit)
  return input
}

function integer(input, reason, length = 3, limit = 1024) {
  const values = vector(input, reason, length, limit)
  check(values.every(Number.isInteger), reason + ': expected integer texel edges or pivot')
  return values
}

function product(a, b) {
  return a.map(row => row.map((v, j) =>
    row[0] * b[0][j] + row[1] * b[1][j] + row[2] * b[2][j] + (j === 3 ? v : 0)))
}

function translation(x, y, z) {
  return [[1, 0, 0, x], [0, 1, 0, y], [0, 0, 1, z]]
}

// Blockbench free models and RustCraft share an upward Y and a -Z front.
// Apply local X then Y then Z around the declared rest-space pivot.
function pose(part, parent) {
  const pivot = vector(part.origin, part.name + '.origin')
  const angles = vector(part.rotation ?? [0, 0, 0], part.name + '.rotation', 3, 360)
  let local = translation(...pivot.map(n => -n))
  for (let i = 0; i < 3; i++) {
    const radians = angles[i] * Math.PI / 180
    const c = Math.cos(radians)
    const s = Math.sin(radians)
    const rotation = unit.map(row => row.slice())
    const j = (i + 1) % 3
    const k = (i + 2) % 3
    rotation[j][j] = rotation[k][k] = c
    rotation[j][k] = -s
    rotation[k][j] = s
    local = product(rotation, local)
  }
  return product(parent, product(translation(...pivot), local))
}

function text(path, limit) {
  const stat = lstatSync(path)
  check(stat.isFile() && stat.size <= limit, path + ': expected a regular file within ' + limit + ' bytes')
  return readFileSync(path, 'utf8')
}

function slots(look, skin, resolution) {
  check(look === 'classic' || look === 'storybook', 'choose classic or storybook')
  check(/^[A-Za-z][A-Za-z0-9_]{0,63}$/.test(skin), 'invalid skin name')
  const path = join(assets, look, skin + '.png')
  check(lstatSync(path).isFile() && lstatSync(path).size <= 4 << 20, skin + '.png: invalid source')
  const png = readFileSync(path)
  check(resolution?.width === png.readUInt32BE(16) && resolution.height === png.readUInt32BE(20),
    skin + ': resolution must match ' + skin + '.png')
  const rows = text(join(assets, look, 'parts.csv'), 4 << 20).trim().split(/\r?\n/)
  const out = new Map()
  for (const row of rows.slice(1)) {
    const [key, part, joint, x, y, z, a, b, c, marks, u, v, w, h, d, mode] = row.split(',')
    if (key !== skin) continue
    check(!out.has(part), 'ambiguous part ' + part)
    const nums = [joint, x, y, z, a, b, c, u, v, w, h, d].map(Number)
    integer(nums, part, nums.length, 32767)
    out.set(part, { joint: +joint, center: nums.slice(1, 4), extent: nums.slice(4, 7),
      origin: [+u, +v], net: [+w, +h, +d], marks, mode })
  }
  return out
}

function faces(cube, project, slot) {
  const { name, mirror_uv: mirror = false } = cube
  const box = cube.box_uv ?? project.meta.box_uv
  const [u, v] = slot.origin
  const [w, h, d] = slot.net
  check(typeof box === 'boolean' && typeof mirror === 'boolean', name + ': expected boolean box_uv and mirror_uv')
  if (box) {
    const offset = integer(cube.uv_offset, name + '.uv_offset', 2)
    check(offset[0] === u && offset[1] === v, name + ': box UV does not start at the named slot')
  } else {
    check(cube.faces && Object.keys(cube.faces).length === 6, name + ': expected six explicit faces')
  }
  const canonical = [
    [d + w, d, d + w + d, d + h], [0, d, d, d + h],
    [d + w, 0, d + 2 * w, d], [d, 0, d + w, d],
    [d, d, d + w, d + h], [d + w + d, d, 2 * (d + w), d + h],
  ]
  return labels.map((side, i) => {
    const face = cube.faces?.[side]
    const reason = name + '.' + side
    if (!box || face) {
      check(face?.texture === 0 || face?.texture === '0', reason + ': unresolved texture reference')
      check(!face.rotation && (face.tint === undefined || face.tint === -1), reason + ': rotated or tinted UV faces are unsupported')
    }
    const rect = box ? canonical[i] : integer(face.uv, reason, 4).map((n, j) => n - [u, v][j % 2])
    const [x0, y0, x1, y1] = rect
    const [left, top, right, bottom] = canonical[i]
    check(x0 !== x1 && y0 !== y1 && Math.min(x0, x1) >= left && Math.max(x0, x1) <= right &&
      Math.min(y0, y1) >= top && Math.max(y0, y1) <= bottom, reason + ': UV outside the named face or empty')
    return mirror ? [x1, y0, x0, y1] : rect
  })
}

export function convert(project, look = 'storybook') {
  check(project && /^4\.(?:8|9|10|11|12)$/.test(project.meta?.format_version) &&
    project.meta.model_format === 'free', 'expected a Blockbench 4.8–4.12 free project')
  for (const key of ['animations', 'animation_controllers', 'groups', 'meshes', 'locators']) {
    const entries = project[key]
    check(entries === undefined || Array.isArray(entries) && !entries.length, 'unsupported ' + key)
  }
  const skin = project.name
  check(typeof skin === 'string' && /^[A-Za-z][A-Za-z0-9_]{0,63}$/.test(skin), 'invalid skin name')
  const material = project.textures?.[0]
  check(Array.isArray(project.textures) && project.textures.length === 1 &&
    (material?.id === '0' || material?.id === 0) && material.name === skin + '.png',
  'unresolved texture reference, bind only ' + skin + '.png as texture zero')
  // Texture paths and embedded data are never opened, copied or decoded.
  const table = slots(look, skin, project.resolution)
  check(Array.isArray(project.elements) && project.elements.length > 0 &&
    project.elements.length <= 256, 'expected 1..256 cubes')
  check(Array.isArray(project.outliner) && project.outliner.length === 1, 'expected one root group')
  const nodes = new Map()
  const names = new Set()
  let count = 0
  function register(part) {
    check(++count <= 512, 'expected at most 512 nodes')
    const name = part?.name
    check(typeof name === 'string' && /^[a-z][a-z0-9_]{0,63}$/i.test(name) &&
      !names.has(name.toLowerCase()), 'invalid or ambiguous part name ' + name)
    names.add(name.toLowerCase())
    check(typeof part.uuid === 'string' && /^[a-z0-9-]{1,64}$/i.test(part.uuid) &&
      !nodes.has(part.uuid), name + ': invalid or duplicate UUID')
    check(part.export !== false && part.visibility !== false && !part.inflate && !part.rescale &&
      !part.mesh && !part.keyframes, name + ': unsupported hidden, animated, inflated or mesh part')
    nodes.set(part.uuid, part)
  }
  for (const cube of project.elements) {
    check(cube?.type === 'cube' && !cube.children, 'unsupported mesh or non-cuboid element')
    register(cube)
  }
  function groups(group, depth = 0) {
    check(depth <= 16, 'group depth exceeds 16')
    check(Array.isArray(group?.children) && group.children.length > 0 &&
      group.children.length <= 512, 'expected a group with 1..512 children')
    register(group)
    for (const child of group.children) if (typeof child !== 'string') groups(child, depth + 1)
  }
  const root = project.outliner[0]
  groups(root)
  const pivot = integer(root.origin, root.name, 3, 127)
  const used = new Set()
  const visiting = new Set()
  const parts = []
  function visit(id, parent, depth) {
    const part = nodes.get(id)
    check(part, 'unresolved child ' + id)
    check(depth <= 16 && !visiting.has(id), part.name + ': cyclic parents or depth over 16')
    check(!used.has(id), part.name + ': multiple parents')
    visiting.add(id)
    used.add(id)
    const transform = pose(part, parent)
    if (part.children) {
      for (const child of part.children) visit(typeof child === 'string' ? child : child.uuid, transform, depth + 1)
    } else {
      const slot = table.get(part.name)
      check(slot && slot.marks === '000000000000' && slot.mode === 'fixed',
        part.name + ': expected a named fixed cuboid in parts.csv')
      const from = vector(part.from, part.name + '.from')
      const to = vector(part.to, part.name + '.to')
      const extent = to.map((n, i) => n - from[i])
      check(extent.every((n, i) => n > 0 && Math.abs(n - slot.extent[i]) < 1e-6),
        part.name + ': positive dimensions must match the named slot in 1/32-block units')
      const offset = translation(...from.map((n, i) => n + extent[i] / 2 - slot.center[i]))
      const matrix = product(transform, offset).map(row => row.map(n => +n.toFixed(7)))
      parts.push({ name: part.name, slot, matrix, faces: faces(part, project, slot) })
    }
    visiting.delete(id)
  }
  visit(root.uuid, unit, 0)
  check(used.size === nodes.size, 'unparented cuboids in the outliner')
  check(parts.every(p => p.slot.joint === parts[0].slot.joint), 'one attachment joint is required per project')
  return { skin, look, pivot, parts }
}

// Use the shortest fixed decimal that preserves the normalized transform
// at the renderer's f32 precision. Keep a decimal point for Rust literals.
function scalar(value) {
  for (let digits = 1; digits < 7; digits++) {
    const text = value.toFixed(digits)
    if (Math.fround(Number(text)) === Math.fround(value)) return text
  }
  return value.toFixed(7)
}

export function rustSource({ skin, look, pivot, parts }) {
  const row = values => '[' + values.map(v => Array.isArray(v) ? row(v) : String(v)).join(', ') + ']'
  const lines = [
    '// Generated by scripts/gameqa/mob-blockbench.mjs from ' + look + ' ' + skin + '.',
    'use super::{BoxKey, Imported};',
    '',
    '#[rustfmt::skip]',
    'pub(crate) const PARTS: &[Imported] = &[',
  ]
  for (const { name, slot, matrix, faces } of parts) {
    lines.push('    Imported {',
      '        name: "' + name + '", pivot: ' + row(pivot) + ',',
      '        key: BoxKey { center: ' + row(slot.center) + ', extent: ' + row(slot.extent) +
        ', joint: ' + slot.joint + ', faces: [0; 6] },',
      '        rest: [' + matrix.map(r => '[' + r.map(scalar).join(', ') + ']').join(', ') + '],',
      '        faces: ' + row(faces) + ',',
      '    },')
  }
  return [...lines, '];', ''].join('\n')
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    const [input, look = 'storybook', extra] = process.argv.slice(2)
    check(input && !extra, 'usage: node scripts/gameqa/mob-blockbench.mjs FILE.bbmodel [classic|storybook]')
    const data = JSON.parse(text(input, 1024 * 1024))
    process.stdout.write(rustSource(convert(data, look)))
  } catch (error) {
    console.error('Mob import failed: ' + error.message)
    process.exitCode = 1
  }
}
