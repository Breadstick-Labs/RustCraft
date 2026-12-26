// Run under the GPU queue against a locally served browser build. Screenshots
// stay in memory. Only the composited pixels can confirm what the player saw.
import { createRequire } from 'node:module'

const viewport = { width: 1280, height: 720 }
const seed = 64

// One-based slot numbers here and in the report, as on the keyboard.
export function checkFrame(rgb, expected) {
  if (rgb.length !== viewport.width * viewport.height * 3) throw Error('Expected a 1280x720 RGB frame')
  const at = (x, y) => (y * viewport.width + x) * 3
  function near(x, y, r, g, b) {
    const i = at(x, y)
    return Math.abs(rgb[i] - r) <= 4 && Math.abs(rgb[i + 1] - g) <= 4 && Math.abs(rgb[i + 2] - b) <= 4
  }

  // Find each row of 40px inventory slots from its top and bottom
  // outlines. Leave room for a hovered slot and the selected one.
  const rows = [], highlights = []
  const gold = (x, y) => near(x, y, 255, 172, 110)
  for (let y = 310; y < 570; y++) {
    let wells = 0
    for (let x = 448; x < 832; x += 43) {
      if (near(x + 20, y, 81, 103, 125) && near(x + 20, y + 39, 81, 103, 125) &&
          near(x + 20, y + 20, 12, 20, 33)) wells++
      if (!gold(x + 20, y) || !gold(x + 20, y + 39)) continue
      let edges = 0
      for (let d = 4; d < 36; d++) {
        if (gold(x + d, y) && gold(x + d, y + 39) && gold(x, y + d) && gold(x + 39, y + d)) edges++
      }
      if (edges >= 28) highlights.push([x, y])
    }
    if (wells >= 7) rows.push(y)
  }
  if (expected === 'inventory') {
    // Three rows at 3px spacing, then the belt below a 6px separator.
    const [first, second, third, belt] = rows
    if (rows.length !== 4 || second - first !== 43 || third - second !== 43 ||
        belt - third !== 52 || highlights.length !== 1 || highlights[0][0] !== 620 || highlights[0][1] !== belt ||
        !near(640, belt + 20, 40, 57, 75)) {
      throw Error('Expected inventory grid and only belt slot 5 selected: ' + JSON.stringify({ rows, highlights }))
    }
    return expected
  }
  if (rows.length || highlights.length) throw Error('Inventory still visible in play: ' + JSON.stringify({ rows, highlights }))

  // Require local contrast across the lower world on each side. A sky
  // gradient can contain many colors but has no horizontal texture.
  for (const left of [80, 800]) {
    const colors = new Set()
    let textured = 0
    for (let y = 400; y < 560; y += 8) {
      let changes = 0
      for (let x = left; x < left + 395; x += 5) {
        const i = at(x, y), j = at(x + 5, y)
        colors.add(rgb.readUIntBE(i, 3))
        if (Math.abs(rgb[i] - rgb[j]) + Math.abs(rgb[i + 1] - rgb[j + 1]) +
            Math.abs(rgb[i + 2] - rgb[j + 2]) >= 18) changes++
      }
      if (changes >= 6) textured++
    }
    if (colors.size <= 16 || textured < 8) {
      throw Error('Blank terrain at x=' + left + ', colors=' + colors.size + ', textured rows=' + textured)
    }
  }

  // At 1x scale, survival_ui/belt.rs raises the selected 56px slot
  // by a 3px rim. Require its light and shadow on all four edges.
  const slots = []
  for (let i = 0; i < 9; i++) {
    const x = 385 + i * 56
    let edges = 0
    for (let d = 8; d < 54; d++) {
      if (near(x + d, 655, 255, 248, 220) && near(x, 655 + d, 255, 248, 220) &&
          near(x + d, 717, 151, 143, 126) && near(x + 62, 655 + d, 151, 143, 126)) edges++
    }
    if (edges >= 36) slots.push(i + 1)
  }
  if (slots.length !== 1 || slots[0] !== expected) {
    const x = 385 + (expected - 1) * 56
    const samples = [[x + 28, 655], [x, 682], [x + 28, 717], [x + 62, 682]]
      .map(([x, y]) => rgb.toString('hex', at(x, y), at(x, y) + 3))
    throw Error('Expected hotbar slot ' + expected + ', found ' + JSON.stringify(slots) + ', edge colors ' + samples)
  }
  return slots[0]
}

async function savedSlot(page) {
  const { terrain, mode, slot } = await page.evaluate(async () => {
    const request = op => new Promise((resolve, reject) => {
      op.onsuccess = () => resolve(op.result)
      op.onerror = () => reject(op.error)
    })
    const db = await request(indexedDB.open('rustcraft'))
    try {
      const rows = await request(db.transaction('worlds').objectStore('worlds').getAll())
      if (rows.length !== 1) throw Error('Expected exactly one saved world')
      const { terrain, info } = JSON.parse(rows[0].data)
      return { terrain: terrain.slice(0, 32), mode: info.explorer.mode, slot: info.player.slot }
    } finally {
      db.close()
    }
  })
  // voxel/src/save.rs stores the seed after the magic, format and generator.
  const header = Buffer.from(terrain, 'base64')
  if (mode !== 'Survival' || header.readUInt16LE(8) !== 3 || header.readBigUInt64LE(12) !== BigInt(seed)) {
    throw Error('Expected a Survival world with seed ' + seed)
  }
  return slot + 1
}

async function exercise(page, url, sharp) {
  const settle = () => page.evaluate(() => new Promise(resolve => {
    let remaining = 8
    const frame = () => --remaining ? requestAnimationFrame(frame) : resolve()
    requestAnimationFrame(frame)
  }))
  async function screen(name) {
    await page.locator('#world[data-screen="' + name + '"]').waitFor()
    await settle()
  }
  async function rendered(stage, expected) {
    await screen(expected === 'inventory' ? 'inventory' : 'solo')
    const { data, info } = await sharp(await page.screenshot()).removeAlpha().raw().toBuffer({ resolveWithObject: true })
    if (info.width !== viewport.width || info.height !== viewport.height) throw Error('Unexpected viewport')
    try {
      return checkFrame(data, expected)
    } catch (error) {
      throw Error(stage + ': ' + error.message)
    }
  }
  async function save(expected) {
    await page.keyboard.press('Escape')
    await screen('paused')
    await page.mouse.click(640, 450)
    await screen('title')
    const slot = await savedSlot(page)
    if (slot !== expected) throw Error('Expected saved slot ' + expected + ', found ' + slot)
    return slot
  }

  const response = await page.goto(new URL('/play/', url).href)
  if (!response?.ok()) throw Error('Could not load the local game')
  await screen('title')
  await page.mouse.click(640, 306)
  await screen('new')
  await page.mouse.click(568, 346)
  await page.keyboard.type(String(seed))
  await settle()
  await page.mouse.click(750, 512)
  const initial = await rendered('initial', 1)
  await page.keyboard.press('Digit5')
  const selected = await rendered('selected', 5)
  await page.keyboard.press('e')
  const overlay = await rendered('overlay', 'inventory')
  await page.keyboard.press('e')
  const closed = await rendered('closed', 5)
  const saved = await save(5)

  await page.reload()
  await screen('title')
  await page.mouse.click(640, 356)
  await screen('load')
  await page.mouse.click(552, 354)
  const restored = await rendered('restored', 5)
  await page.mouse.wheel(0, 120)
  const scrolled = await rendered('scrolled', 6)
  const resaved = await save(6)
  return { seed, initial, selected, overlay, closed, saved, restored, scrolled, resaved }
}

async function run(args) {
  if (!/^\d+$/.test(process.env.RUSTCRAFT_GPU_TICKET)) throw Error('Client requires the software-factory GPU queue')
  if (args.length !== 1) throw Error('Usage: node scripts/gameqa/client.mjs URL')
  const url = new URL(args[0])
  if (url.protocol !== 'http:' || !['127.0.0.1', 'localhost', '[::1]'].includes(url.hostname)) {
    throw Error('Expected a local HTTP game server')
  }
  const require = createRequire(new URL('../../site/package.json', import.meta.url))
  const { chromium } = require('@playwright/test')
  const sharp = require('sharp')
  // Match site/tests/game.spec.js so WebGPU and the compositor share a backend.
  const mac = process.platform === 'darwin'
  const linux = process.platform === 'linux'
  const browser = await chromium.launch({
    ...(mac ? { channel: 'chromium' } : {}),
    args: [
      '--enable-unsafe-webgpu',
      ...(mac ? ['--use-angle=metal'] : ['--enable-unsafe-swiftshader', '--use-angle=swiftshader']),
      ...(linux ? ['--enable-features=Vulkan,SkiaGraphite', '--enable-skia-graphite', '--skia-graphite-backend=dawn-vulkan'] : []),
    ],
  })
  let timer
  try {
    const page = await browser.newPage({ viewport, deviceScaleFactor: 1 })
    page.setDefaultTimeout(30000)
    const failure = new Promise((_, reject) => {
      timer = setTimeout(() => reject(Error('Client timed out')), linux ? 300000 : 120000)
      page.on('pageerror', reject)
      page.on('console', message => {
        if (message.type() !== 'error') return
        const source = message.location().url
        // Chromium requests this even on a local build without an icon.
        if (source === url.origin + '/favicon.ico' && message.text().startsWith('Failed to load resource:') &&
            message.text().includes('404')) return
        reject(Error(message.text() + ' ' + source))
      })
    })
    return await Promise.race([failure, exercise(page, url, sharp)])
  } finally {
    clearTimeout(timer)
    await browser.close()
  }
}

if (import.meta.main) {
  try {
    const observations = await run(process.argv.slice(2))
    console.log(JSON.stringify({ case: 'client', ok: true, observations }))
  } catch (error) {
    console.log(JSON.stringify({ case: 'client', ok: false, error: String(error.message).slice(0, 320) }))
    process.exitCode = 1
  }
}
