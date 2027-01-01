import { expect, test } from '@playwright/test'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import sharp from 'sharp'

test.use({ launchOptions: { args: [
  '--enable-unsafe-webgpu', '--enable-unsafe-swiftshader',
  ...(process.platform === 'linux' ? ['--use-angle=swiftshader', '--enable-features=Vulkan,SkiaGraphite',
    '--enable-skia-graphite', '--skia-graphite-backend=dawn-vulkan'] : []),
] } })

test('painted hinges, fins, tentacles, stubble and dragon wings survive WebGPU seeks and export', async ({ page }) => {
  test.skip(!process.env.RUSTCRAFT_TEST_URL && !existsSync('dist/studio/engine/studio_bg.wasm'), 'No Studio bundle')
  test.setTimeout(180000)
  page.setDefaultTimeout(15000)
  const errors = []
  page.on('pageerror', err => errors.push(err.message))
  await page.goto('/studio/')
  await expect(page.locator('#png')).toBeEnabled({ timeout: 90000 })
  await expect(page.locator('#status')).toHaveText('Ready')
  await page.getByRole('button', { name: 'Actors', exact: true }).click()
  const actors = page.locator('#actors')
  const label = name => actors.getByLabel(name, { exact: true })
  const pick = name => actors.getByRole('combobox', { name, exact: true })
  const toggle = name => actors.getByRole('checkbox', { name, exact: true })
  const save = actors.getByRole('button', { name: 'Save PNG', exact: true })
  const choose = async name => {
    await actors.getByRole('searchbox').fill('mob:' + name)
    await expect(actors.locator('[data-id=key]')).toHaveText('mob:' + name)
  }
  const pixels = async () => {
    await expect(save).toBeEnabled({ timeout: 60000 })
    const image = await actors.locator('[data-id=model]').evaluate(c => c.toDataURL())
    const rgba = await sharp(Buffer.from(image.split(',')[1], 'base64')).ensureAlpha().raw().toBuffer()
    const colors = new Uint32Array(rgba.buffer, rgba.byteOffset, rgba.length / 4)
    let covered = 0
    const palette = new Set()
    for (const pixel of colors) {
      if (pixel !== colors[0]) { covered++; palette.add(pixel) }
    }
    expect(covered).toBeGreaterThan(500)
    expect(palette.size).toBeGreaterThan(12)
    return rgba
  }
  const seek = async n => {
    await label('Animation frame').evaluate((el, frame) => {
      el.value = frame
      el.dispatchEvent(new Event('input'))
    }, n)
    return pixels()
  }
  await expect(page.locator('[data-id=look]')).toHaveCount(0)
  // The goat holds still for ten frames before lowering its skull.
  for (const [name, action, frame] of [
    ['Goat', 'ram', 31], ['Salmon', 'swim', 8], ['GlowSquid', 'swim', 13],
    ['LanternMoth', 'hover', 3], ['Dragon', '', 23],
  ]) {
    await choose(name)
    await pick('View').selectOption('side')
    await pick('Motion').selectOption(action)
    const atRest = await seek(0)
    const moving = await seek(frame)
    expect(moving.equals(atRest), name + ' moves').toBe(false)
    if (process.env.RUSTCRAFT_MOB_SCREENSHOTS) {
      await sharp(moving, { raw: { width: 640, height: 480, channels: 4 } })
        .png().toFile(test.info().outputPath('classic-' + name + '.png'))
    }
    expect((await seek(0)).equals(atRest), name + ' replays').toBe(true)
  }
  await choose('Sheep')
  await pick('View').selectOption('side')
  await pick('Motion').selectOption('walk')
  await toggle('Shorn').check()
  await expect(pick('Wool')).toBeEnabled()
  await pick('Wool').selectOption('Red')
  const red = await seek(5)
  await pick('Wool').selectOption('Blue')
  const blue = await pixels()
  expect(blue.equals(red)).toBe(false)
  await seek(9)
  expect((await seek(5)).equals(blue)).toBe(true)
  const download = page.waitForEvent('download')
  await save.click()
  const png = readFileSync(await (await download).path())
  expect((await sharp(png).ensureAlpha().raw().toBuffer()).equals(blue)).toBe(true)
  if (process.env.RUSTCRAFT_MOB_SCREENSHOTS) writeFileSync(test.info().outputPath('classic-Sheep.png'), png)
  await toggle('Young').check()
  await expect(pick('Wool')).toBeDisabled()
  await toggle('Shorn').uncheck()
  await expect(pick('Wool')).toBeEnabled()
  await toggle('Young').uncheck()
  expect(errors).toEqual([])
})

test('item pages keep their icons and preview after a side trip to a moving animal', async ({ page }) => {
  test.skip(!process.env.RUSTCRAFT_TEST_URL && !existsSync('dist/studio/engine/studio_bg.wasm'), 'No Studio bundle')
  test.setTimeout(180000)
  const errors = []
  page.on('pageerror', error => errors.push(error.message))
  await page.goto('/studio/')
  await expect(page.locator('#png')).toBeEnabled({ timeout: 90000 })
  async function inspect(panel, key, frame = 7) {
    await page.locator('[aria-controls=' + panel + ']').click()
    const view = page.locator('#' + panel)
    await view.getByRole('searchbox').fill(key)
    await expect(view.locator('[data-id=key]')).toHaveText(key)
    if (panel === 'actors') {
      await view.getByRole('combobox', { name: 'Motion', exact: true }).selectOption('walk')
      await view.getByLabel('Animation frame', { exact: true }).fill(String(frame))
    }
    await expect(view.locator('[data-id=save]')).toBeEnabled({ timeout: 60000 })
    return view.locator('canvas').evaluateAll(nodes => nodes.map(c => c.toDataURL()))
  }
  const a = await inspect('items', '1:0')
  const cow = await inspect('actors', 'mob:Cow')
  const b = await inspect('items', '3:0')
  expect(a).toHaveLength(2)
  expect(b).toHaveLength(2)
  for (const index of [0, 1]) expect(a[index] === b[index]).toBe(false)
  const stride = await inspect('actors', 'mob:Cow', 15)
  expect(stride[0] === cow[0]).toBe(false)
  expect(await inspect('items', '1:0')).toEqual(a)
  expect(await inspect('actors', 'mob:Cow')).toEqual(cow)
  expect(errors).toEqual([])
})

test('the offline face map finds the same named panels by pixel or keyboard', async ({ context, page }) => {
  const source = path => fileURLToPath(new URL('../../native/assets/mobs/' + path, import.meta.url))
  const traffic = [], errors = []
  page.on('request', req => { if (/^https?:/.test(req.url())) traffic.push(req.url()) })
  page.on('pageerror', error => errors.push(error.message))
  await context.setOffline(true)
  await page.goto(new URL('../../docs/mob-face-map.html', import.meta.url).href)

  const parts = page.getByLabel('1 · Part list'), skin = page.getByLabel('2 · Paint sheet')
  const part = page.getByRole('combobox', { name: 'Part', exact: true })
  const coords = page.locator('#coords')
  await parts.setInputFiles(source('classic/parts.csv'))
  await skin.setInputFiles(source('classic/Cow.png'))
  await expect(page.locator('#title')).toHaveText('Cow.png')
  await page.getByLabel('Zoom').selectOption('1')
  await page.locator('#sheet').click({ position: { x: 37, y: 78 } })
  await expect(part).toHaveValue('CowEyes_02')
  await expect(coords).toHaveText('Front · (36, 75) to (43, 82) inclusive')
  await page.getByLabel('Find a part').fill('AdultColdCoat')
  await page.getByRole('button', { name: 'West' }).press('Enter')
  await expect(coords).toHaveText('West · (84, 43) to (99, 52) inclusive')
  await skin.setInputFiles(source('examples/bluebell/Cow.mask.png'))
  await expect(page.locator('#title')).toHaveText('Cow.mask.png')
  await expect(part).toHaveValue('AdultColdCoat')
  await expect(coords).toHaveText('West · (84, 43) to (99, 52) inclusive')

  const wrong = readFileSync(source('classic/parts.csv'), 'utf8')
    .replace(/^(Cow,Fringe_02,.*,)(58,69,9,4,3,fixed)/m, (_, prefix) => prefix + '65535,69,9,4,3,fixed')
  await parts.setInputFiles({ name: 'parts.csv', mimeType: 'text/csv', buffer: Buffer.from(wrong) })
  await expect(page.locator('#status')).toContainText('Part bounds')
  await expect(part).toBeDisabled()
  await parts.setInputFiles(source('classic/parts.csv'))
  await skin.setInputFiles(source('classic/Cow.png'))
  await expect(part).toBeEnabled()
  await page.getByLabel('Find a part').clear()
  await part.selectOption('Fringe_02')
  await page.getByRole('button', { name: 'Front' }).click()
  await expect(coords).toHaveText('Front · (61, 72) to (69, 75) inclusive')
  await page.getByLabel('Zoom').selectOption('16')
  await expect(page.locator('#highlight')).toHaveCSS('width', '144px')
  await expect(page.locator('#highlight')).toHaveCSS('height', '64px')

  await skin.setInputFiles(source('classic/Skeleton.png'))
  await expect(page.locator('#title')).toHaveText('Skeleton.png')
  await page.getByLabel('Zoom').selectOption('1')
  await page.locator('#sheet').click({ position: { x: 3, y: 89 } })
  await expect(part).toHaveValue('AdultBowWestHand')
  await expect(coords).toHaveText('Front · (2, 88) to (3, 89) inclusive')
  await part.selectOption('AdultMeleeWestHand')
  await expect(coords).toHaveText('Front · (10, 88) to (11, 89) inclusive')
  await part.selectOption('YoungBowWestHand')
  await expect(coords).toHaveText('Front · (1, 101) to (1, 101) inclusive')

  await skin.setInputFiles(source('classic/Dragon.png'))
  await expect(page.locator('#title')).toHaveText('Dragon.png')
  await page.getByLabel('Zoom').selectOption('1')
  await page.locator('#sheet').click({ position: { x: 135, y: 3 } })
  await expect(page.locator('#pointer')).toHaveText('Outside the sail')
  await page.locator('#sheet').click({ position: { x: 113, y: 18 } })
  await expect(part).toHaveValue('WingWestMembrane_01')
  await expect(coords).toHaveText('Front · (111, 1) to (138, 21) inclusive · lower-left triangle')
  await expect(page.locator('#highlight')).toHaveClass('sail')
  await expect(page.locator('#faces button')).toHaveCount(1)

  await skin.setInputFiles({ name: 'Cow.png', mimeType: 'image/png', buffer: Buffer.from('incomplete') })
  await expect(page.locator('#status')).toContainText('PNG header')
  await expect(page.locator('#highlight')).toBeHidden()
  expect(traffic).toEqual([])
  expect(errors).toEqual([])
})
