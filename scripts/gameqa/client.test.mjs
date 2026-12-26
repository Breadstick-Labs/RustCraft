import assert from 'node:assert/strict'
import test from 'node:test'
import { checkFrame } from './client.mjs'

// Synthetic RGB strips exercise the verdicts without launching a browser.
function terrain() {
  const rgb = Buffer.alloc(1280 * 720 * 3)
  for (let y = 200; y < 560; y++) rgb.fill(y % 256, y * 3840, (y + 1) * 3840)
  return rgb
}

function rect(rgb, x, y, w, h, color) {
  const fill = Buffer.from(color)
  for (let row = y; row < y + h; row++) {
    const start = (row * 1280 + x) * 3
    rgb.fill(fill, start, start + w * 3)
  }
}

function select(rgb, slot) {
  const x = 385 + (slot - 1) * 56
  rect(rgb, x, 654, 62, 3, [255, 248, 220])
  rect(rgb, x - 1, 655, 3, 62, [255, 248, 220])
  rect(rgb, x, 716, 62, 3, [151, 143, 126])
  rect(rgb, x + 61, 655, 3, 62, [151, 143, 126])
}

test('hotbar detects absent, frozen, partial and duplicate selections', () => {
  const rgb = terrain()
  assert.throws(() => checkFrame(rgb, 1), /hotbar/)
  select(rgb, 1)
  assert.equal(checkFrame(rgb, 1), 1)
  assert.throws(() => checkFrame(rgb, 5), /hotbar/)
  select(rgb, 5)
  assert.throws(() => checkFrame(rgb, 5), /hotbar/)
  rect(rgb, 380, 710, 70, 10, [0, 0, 0])
  assert.equal(checkFrame(rgb, 5), 5)
  rect(rgb, 600, 710, 80, 10, [0, 0, 0])
  assert.throws(() => checkFrame(rgb, 5), /hotbar/)
})

test('correct selection cannot mask blank terrain', () => {
  const rgb = Buffer.alloc(1280 * 720 * 3)
  select(rgb, 6)
  assert.throws(() => checkFrame(rgb, 6), /Blank terrain/)
  assert.throws(() => checkFrame(rgb.subarray(1), 6), /1280x720/)
})

test('inventory must render the grid and selection, then clear both', () => {
  const rgb = terrain()
  select(rgb, 5)
  assert.throws(() => checkFrame(rgb, 'inventory'), /Missing inventory/)
  for (let y = 350; y < 470; y += 43) {
    for (let x = 448; x < 832; x += 43) {
      rect(rgb, x, y, 40, 40, [81, 103, 125])
      rect(rgb, x + 1, y + 1, 38, 38, [12, 20, 33])
    }
  }
  assert.throws(() => checkFrame(rgb, 'inventory'), /Missing inventory/)
  rect(rgb, 620, 490, 40, 40, [255, 172, 110])
  rect(rgb, 622, 492, 36, 36, [40, 57, 75])
  assert.equal(checkFrame(rgb, 'inventory'), 'inventory')
  assert.throws(() => checkFrame(rgb, 5), /Inventory still visible/)
})
