import assert from 'node:assert/strict'
import test from 'node:test'
import { checkFrame, checkDrink, checkJournal } from './client.mjs'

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
  for (const y of [380, 434, 488, 554]) {
    for (let x = 397; x < 883; x += 54) {
      rect(rgb, x, y, 54, 54, [55, 55, 55])
      rect(rgb, x + 3, y + 3, 51, 51, [255, 255, 255])
      rect(rgb, x + 3, y + 3, 48, 48, [139, 139, 139])
    }
  }
  return rgb
}

function highlight(rgb, x, y) {
  rect(rgb, x + 3, y + 3, 51, 51, [255, 232, 148])
  rect(rgb, x + 6, y + 6, 42, 42, [139, 139, 139])
}

test('journal filters the completed pack while preserving the controls and the next goal', () => {
  const rgb = terrain()
  const paper = [255, 248, 232]
  const green = [144, 238, 144]
  const fill = [20, 32, 48]
  assert.throws(() => checkJournal(rgb, false), /heading/)
  const white = [255, 255, 255]
  const gray = [235, 235, 235]
  rect(rgb, 405, 37, 140, 8, white)
  rect(rgb, 656, 91, 30, 6, white)
  rect(rgb, 405, 128, 148, 5, gray)
  rect(rgb, 590, 128, 110, 6, gray)
  assert.throws(() => checkJournal(rgb, false), /completed pack/)
  rect(rgb, 455, 188, 221, 4, green)
  assert.throws(() => checkJournal(rgb, false), /next journal/)
  rect(rgb, 455, 214, 105, 4, gray)
  assert.throws(() => checkJournal(rgb, false), /next journal/)
  rect(rgb, 455, 214, 105, 4, paper)
  const badge = (x, y, done) => {
    rect(rgb, x, y, 24, 24, [139, 139, 139])
    rect(rgb, x + 2, y + 2, 20, 20, done ? [54, 85, 42] : [55, 55, 55])
  }
  const icon = (x, y) => rect(rgb, x + 7, y + 7, 10, 10, [164, 114, 48])
  badge(423, 178, true)
  assert.throws(() => checkJournal(rgb, false), /pack badge/)
  icon(423, 178)
  assert.throws(() => checkJournal(rgb, false), /log badge/)
  badge(423, 205, false)
  assert.throws(() => checkJournal(rgb, false), /log badge/)
  icon(423, 205)
  assert.equal(checkJournal(rgb, false), 'completed')
  assert.throws(() => checkJournal(rgb, true), /completed pack/)
  // Paths indents the log until its completed parent is hidden.
  assert.throws(() => checkJournal(rgb, false, true), /log badge/)
  rect(rgb, 423, 205, 155, 24, fill)
  badge(443, 205, false)
  icon(443, 205)
  rect(rgb, 475, 214, 105, 4, paper)
  assert.throws(() => checkJournal(rgb, false, true), /journal path/)
  const line = [110, 110, 110]
  rect(rgb, 434, 202, 2, 16, line)
  assert.throws(() => checkJournal(rgb, false, true), /journal path/)
  rect(rgb, 435, 216, 8, 2, line)
  assert.equal(checkJournal(rgb, false, true), 'completed')
  rect(rgb, 420, 176, 280, 54, fill)
  assert.throws(() => checkJournal(rgb, true), /next journal/)
  rect(rgb, 455, 188, 105, 4, paper)
  assert.throws(() => checkJournal(rgb, true), /log badge/)
  badge(423, 178, false)
  icon(423, 178)
  assert.equal(checkJournal(rgb, true), 'unfinished')
  assert.equal(checkJournal(rgb, true, true), 'unfinished')
  rect(rgb, 590, 128, 110, 6, fill)
  assert.throws(() => checkJournal(rgb, true), /controls/)
  rect(rgb, 590, 128, 110, 6, paper)
  assert.throws(() => checkJournal(rgb, true), /controls/)
})

test('inventory must render the grid and selection, then clear both', () => {
  assert.throws(() => checkFrame(terrain(), 'inventory'), /inventory/)
  const rgb = inventory()
  assert.throws(() => checkFrame(rgb, 'inventory'), /inventory/)
  highlight(rgb, 613, 554)
  assert.equal(checkFrame(rgb, 'inventory'), 'inventory')
  assert.throws(() => checkFrame(rgb, 5), /Inventory still visible/)
})

test('only the fifth belt slot may be highlighted below the bag', () => {
  const missingBelt = inventory()
  rect(missingBelt, 397, 554, 486, 54, [0, 0, 0])
  highlight(missingBelt, 613, 380)
  assert.throws(() => checkFrame(missingBelt, 'inventory'), /inventory/)
  for (const [x, y] of [[613, 380], [559, 554], [829, 554]]) {
    const rgb = inventory()
    highlight(rgb, x, y)
    assert.throws(() => checkFrame(rgb, 'inventory'), /inventory/)
    highlight(rgb, 613, 554)
    assert.throws(() => checkFrame(rgb, 'inventory'), /inventory/)
    rect(rgb, x + 6, y + 6, 42, 42, [139, 139, 139])
    assert.throws(() => checkFrame(rgb, 'inventory'), /inventory/)
  }
  const partial = inventory()
  highlight(partial, 613, 554)
  rect(partial, 616, 557, 48, 3, [0, 0, 0])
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
  // The small Classic hearts have fewer than 25 bright pixels apiece.
  // A half heart still has enough gold in total, all on the left.
  for (const x of [6, 18]) {
    for (let y = 168; y < 172; y++) {
      stripe(x, y, 6, [255, 183, 36])
      stripe(x + 6, y, 5, black)
    }
    stripe(x + 1, 172, 4, [214, 134, 22])
    assert.throws(() => checkDrink(rgb), /heart/)
    for (let y = 168; y < 172; y++) stripe(x + 6, y, 4, [214, 134, 22])
    assert.equal(checkDrink(rgb), 'absorption')
  }
  for (const x of [8, 104]) stripe(x, 54, 52, [225, 231, 240])
  assert.equal(checkDrink(rgb, 'quiet'), 'quiet')
  assert.throws(() => checkDrink(rgb, 'pack'), /achievement/)
  for (const y of [68, 69]) stripe(118, y, 84, [225, 231, 240])
  assert.throws(() => checkDrink(rgb, 'quiet'), /first drink banner/)
  assert.equal(checkDrink(rgb, 'pack'), 'pack')
  for (const y of [88, 101]) {
    stripe(114, y, 70, black)
    assert.throws(() => checkDrink(rgb, 'pack'), /hint/)
    assert.throws(() => checkDrink(rgb), /hint/)
    stripe(114, y, 70, cream)
  }
  stripe(104, 54, 52, black)
  assert.throws(() => checkDrink(rgb, 'pack'), /omen/)
  stripe(104, 54, 52, [225, 231, 240])
  for (const y of [68, 69]) stripe(118, y, 84, black)
  assert.throws(() => checkDrink(rgb, 'pack'), /achievement/)
  stripe(128, 155, 64, black)
  assert.throws(() => checkDrink(rgb), /timer/)
  stripe(128, 155, 64, cream)
  for (const y of [168, 169, 170, 171]) stripe(18, y, 11, black)
  assert.throws(() => checkDrink(rgb), /heart/)
  assert.throws(() => checkDrink(Buffer.alloc(0)), /RGB/)
})
