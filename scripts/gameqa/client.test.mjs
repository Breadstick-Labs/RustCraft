import assert from 'node:assert/strict'
import test from 'node:test'
import { checkFrame, checkDrink } from './client.mjs'

// Synthetic RGB strips exercise the verdicts without launching a browser.
function terrain() {
  const rgb = Buffer.alloc(1280 * 720 * 3)
  for (let x = 0; x < 1280; x += 16) rect(rgb, x, 400, 16, 160, [x / 6, 48, x % 256])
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

test('sky gradients cannot replace textured ground on either side', () => {
  for (const [x, width] of [[0, 1280], [0, 640], [640, 640]]) {
    const rgb = terrain()
    select(rgb, 5)
    for (let y = 200; y < 560; y++) rect(rgb, x, y, width, 1, [80, 120, 255 - (y - 200) / 2])
    assert.throws(() => checkFrame(rgb, 5), /terrain/)
  }
})

function inventory() {
  const rgb = terrain()
  select(rgb, 5)
  for (const y of [350, 393, 436, 488]) {
    for (let x = 448; x < 832; x += 43) {
      rect(rgb, x, y, 40, 40, [81, 103, 125])
      rect(rgb, x + 1, y + 1, 38, 38, [12, 20, 33])
    }
  }
  return rgb
}

function highlight(rgb, x, y) {
  rect(rgb, x, y, 40, 40, [255, 172, 110])
  rect(rgb, x + 2, y + 2, 36, 36, [40, 57, 75])
}

test('inventory must render the grid and selection, then clear both', () => {
  assert.throws(() => checkFrame(terrain(), 'inventory'), /inventory/)
  const rgb = inventory()
  assert.throws(() => checkFrame(rgb, 'inventory'), /inventory/)
  highlight(rgb, 620, 488)
  assert.equal(checkFrame(rgb, 'inventory'), 'inventory')
  assert.throws(() => checkFrame(rgb, 5), /Inventory still visible/)
})

test('only the fifth belt slot may be highlighted below the bag', () => {
  const missingBelt = inventory()
  rect(missingBelt, 448, 488, 384, 40, [0, 0, 0])
  highlight(missingBelt, 620, 350)
  assert.throws(() => checkFrame(missingBelt, 'inventory'), /inventory/)
  for (const [x, y] of [[620, 350], [577, 488], [792, 488]]) {
    const rgb = inventory()
    highlight(rgb, x, y)
    assert.throws(() => checkFrame(rgb, 'inventory'), /inventory/)
    highlight(rgb, 620, 488)
    assert.throws(() => checkFrame(rgb, 'inventory'), /inventory/)
    rect(rgb, x + 2, y + 2, 36, 36, [12, 20, 33])
    assert.throws(() => checkFrame(rgb, 'inventory'), /inventory/)
  }
  const partial = inventory()
  highlight(partial, 620, 488)
  rect(partial, 620, 488, 40, 2, [0, 0, 0])
  assert.throws(() => checkFrame(partial, 'inventory'), /inventory/)
})

// Strips of cream text on the two dark panels. A prompt drawn below
// the sight can leave both hearts visible while covering just the timer.
test('the Drink hint and absorption timer must both be visible', () => {
  const rgb = Buffer.alloc(320 * 240 * 3)
  const stripe = (x, y, w, color) => {
    const start = (320 * y + x) * 3
    rgb.fill(Buffer.from(color), start, start + w * 3)
  }
  const cream = [246, 237, 207]
  const black = [0, 0, 0]
  for (const y of [168, 169, 170, 171]) stripe(6, y, 23, [255, 202, 69])
  for (const y of [88, 101]) stripe(114, y, 70, cream)
  stripe(128, 155, 64, cream)
  assert.equal(checkDrink(rgb), 'absorption')
  for (const x of [8, 104]) stripe(x, 54, 52, [225, 231, 240])
  for (const y of [68, 69]) stripe(118, y, 84, [225, 231, 240])
  assert.equal(checkDrink(rgb, true), 'first drink')
  for (const y of [88, 101]) {
    stripe(114, y, 70, black)
    assert.throws(() => checkDrink(rgb, true), /hint/)
    assert.throws(() => checkDrink(rgb), /hint/)
    stripe(114, y, 70, cream)
  }
  stripe(104, 54, 52, black)
  assert.throws(() => checkDrink(rgb, true), /omen/)
  stripe(104, 54, 52, [225, 231, 240])
  for (const y of [68, 69]) stripe(118, y, 84, black)
  assert.throws(() => checkDrink(rgb, true), /achievement/)
  stripe(128, 155, 64, black)
  assert.throws(() => checkDrink(rgb), /timer/)
  stripe(128, 155, 64, cream)
  for (const y of [168, 169, 170, 171]) stripe(18, y, 11, black)
  assert.throws(() => checkDrink(rgb), /heart/)
  assert.throws(() => checkDrink(Buffer.alloc(0)), /RGB/)
})
