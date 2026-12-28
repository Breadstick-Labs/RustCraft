import { test, expect } from '@playwright/test'
import { existsSync, readFileSync } from 'node:fs'
import sharp from 'sharp'

const live = process.env.RUSTCRAFT_TEST_URL
const bundled = live || existsSync('dist/studio/engine/studio_bg.wasm')
const tiny = readFileSync('../scripts/check-studio.ps1', 'utf8').match(/film 1\r?\nfps 24\r?\nsize 320 180\r?\nstart 2[\s\S]*?at 3 break 0 0 0 Log/)[0]
test.use({ launchOptions: { args: [
  '--enable-unsafe-webgpu', '--enable-unsafe-swiftshader',
  ...(process.platform === 'linux' ? ['--use-angle=swiftshader', '--enable-features=Vulkan,SkiaGraphite',
    '--enable-skia-graphite', '--skia-graphite-backend=dawn-vulkan'] : []),
] } })
test.beforeEach(async ({ page }) => {
  test.setTimeout(180000)
  page.on('pageerror', e => console.error(e.message))
})

test('Studio is optional and isolated from the player', async ({ page }) => {
  const requests = []
  page.on('request', r => { if (new URL(r.url()).pathname.startsWith('/studio/')) requests.push(r.url()) })
  await page.goto('/')
  await expect(page.locator('#studio a[href="/studio/"]')).toHaveCount(bundled ? 1 : 0)
  if (live || existsSync('dist/play/index.html')) await page.goto('/play/')
  expect(requests).toEqual([])
  if (!live) expect(existsSync('dist/play/engine/studio')).toBe(false)
})

test.describe('Browser Studio', () => {
  test.skip(!bundled, 'No Studio bundle in a site-only build')
  const ready = page => expect(page.locator('#png')).toBeEnabled({ timeout: 90000 })
  const pixels = page => page.locator('#scripts canvas').evaluate(c => c.toDataURL())
  async function seek(page, n) {
    await page.locator('#seek').evaluate((el, frame) => {
      el.value = frame
      el.dispatchEvent(new Event('input'))
    }, n)
    await ready(page)
  }
  async function open(page, source = tiny) {
    await page.locator('#file').setInputFiles({ name: 'test.shot', mimeType: 'text/plain', buffer: Buffer.from(source) })
    await expect(page.locator('#source')).toHaveValue(source.replaceAll('\r', ''))
    await ready(page)
  }
  async function download(page, button) {
    const event = page.waitForEvent('download', { timeout: 90000 })
    await page.locator(button).click()
    const file = await event
    return readFileSync(await file.path())
  }

  test('placed passengers transfer into a seekable shot without losing a draft', async ({ page }) => {
    await page.goto('/studio/')
    await ready(page)
    const items = page.locator('#items')
    const inspect = page.locator('[aria-controls=items]')
    await inspect.click()
    const query = items.getByRole('searchbox')
    await query.fill('333:0')
    const driver = items.getByLabel('Seat 0')
    const passenger = items.getByLabel('Seat 1')
    await query.fill('328:0')
    await driver.selectOption({ label: 'Creeper' })
    await expect(items.locator('[data-id=save]')).toBeEnabled({ timeout: 60000 })
    await query.fill('333:0')
    await expect(items.getByText(/Seat unavailable/)).toBeVisible()
    await expect(driver.locator('option:checked')).toHaveText('Creeper')
    await query.fill('407:0')
    await expect(items.getByText(/Utility cart/)).toBeVisible()
    await query.fill('328:0')
    await expect(driver.locator('option:checked')).toHaveText('Creeper')
    await query.fill('333:0')
    await driver.selectOption({ label: 'Player with stick' })
    await passenger.selectOption({ label: 'Chick' })
    await items.getByLabel('Moving ride').check()
    const openRide = items.getByRole('button', { name: 'Open ride in Scripts' })
    for (const look of ['classic', 'storybook']) {
      await items.getByLabel('Look').selectOption(look)
      await expect(items.locator('[data-id=save]')).toBeEnabled({ timeout: 60000 })
      await expect(passenger.locator('option:checked')).toHaveText('Chick')
      // A missing default peer skin leaves a solid black silhouette in
      // the placed preview even when the exported script is correct.
      const unlit = await items.locator('[data-id=model]').evaluate(canvas => {
        const { width, height } = canvas
        const { data } = canvas.getContext('2d').getImageData(0, 0, width, height)
        let black = 0
        for (let i = 0; i < data.length; i += 4) {
          if (!(data[i] || data[i + 1] || data[i + 2]) && data[i + 3] === 255) black++
        }
        return black / (width * height)
      })
      expect(unlit).toBeLessThan(0.01)
    }
    await items.getByRole('button', { name: 'Swap seats' }).click()
    await expect(driver.locator('option:checked')).toHaveText('Chick')
    await query.fill('621:0')
    await expect(openRide).toBeDisabled()
    await expect(items.getByText(/Seat unavailable/)).toBeVisible()
    await query.fill('641:0')
    await expect(openRide).toBeEnabled()
    await openRide.click()
    await ready(page)
    const source = page.locator('#source')
    const text = await source.inputValue()
    expect(text).toContain('vehicle ride 641')
    expect(text).toContain('young rider0 Chicken')
    expect(text).toContain('board rider1 ride 1')
    expect(text).toContain('hold rider1 280')
    await seek(page, 31)
    const earlier = await pixels(page)
    await seek(page, 76)
    expect(await pixels(page)).not.toEqual(earlier)
    await seek(page, 31)
    expect(await pixels(page)).toEqual(earlier)
    const custom = text + '// keep these changes'
    await source.fill(custom)
    await inspect.click()
    page.once('dialog', dialog => dialog.dismiss())
    await openRide.click()
    await expect(items).toBeVisible()
    await expect(source).toHaveValue(custom)
    await page.locator('[aria-controls=scripts]').click()
    page.once('dialog', dialog => dialog.accept())
    await page.selectOption('#examples', { label: 'Passengers' })
    await ready(page)
    await expect(source).toHaveValue(/at 78 leave guard/)
  })

  test('inspect generated structures, adjust cutaways and save a view', async ({ page }) => {
    await page.goto('/studio/')
    await ready(page)
    const tab = page.locator('[aria-controls=structures]')
    await tab.click()
    const sites = page.locator('#structures')
    const rendered = () => expect(sites.locator('[data-id=save]')).toBeEnabled({ timeout: 60000 })
    const query = sites.locator('[data-id=query]')
    await rendered()
    await query.fill('stronghold')
    await expect(sites.locator('[data-id=title]')).toContainText(/stronghold/i)
    await rendered()
    await expect(sites.locator('[data-id=info]')).toContainText(/Seed [0-9]+.*XYZ .*blocks/)
    const views = new Set()
    const layers = sites.getByLabel('Layers above')
    for (const preset of ['Global', 'Outside', 'Inside', 'Special']) {
      const button = sites.getByRole('button', { name: preset, exact: true })
      await button.click()
      await rendered()
      await expect(button).toHaveAttribute('aria-pressed', 'true')
      await expect(layers).toBeVisible({ visible: ['Inside', 'Special'].includes(preset) })
      views.add(await sites.locator('canvas').evaluate(c => c.toDataURL()))
    }
    expect(views.size).toBe(4)
    await layers.selectOption('3')
    await rendered()
    const image = await download(page, '#structures [data-id=save]')
    expect(await sharp(image).metadata()).toMatchObject({ format: 'png', width: 640, height: 480 })
    await page.locator('[aria-controls=scripts]').click()
    await ready(page)
    await tab.click()
    await rendered()
    await expect(layers).toHaveValue('3')
    await query.fill('mineshaft')
    await expect(sites.locator('[data-id=info]')).toContainText('Cave Spider spawn egg')
    await rendered()
    await query.clear()
    await sites.locator('[data-id=filter]').selectOption('Nether')
    await expect(sites.locator('[data-id=key]')).toHaveText('Nether')
    await rendered()
    await sites.locator('[data-id=filter]').selectOption('Pieces')
    await query.fill('bastion/treasure/bases/lava_basin')
    await expect(sites.locator('[data-id=info]')).toContainText('Magma Cube spawn egg')
    await rendered()
    await query.fill('end_city/ship')
    await expect(sites.locator('[data-id=title]')).toHaveText('end_city/ship')
    await expect(sites.locator('[data-id=info]')).toContainText('13 × 24 × 29')
    await expect(sites.locator('[data-id=info]')).toContainText(/·\s+0 material substitutions$/)
    await rendered()
    await page.setViewportSize({ width: 375, height: 780 })
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375)
  })

  test('change the Bench camera, reset, preserve invalid drafts and retry WebGPU', async ({ page }) => {
    await page.addInitScript(() => Object.defineProperty(navigator, 'gpu', { value: undefined, configurable: true }))
    await page.goto('/studio/')
    await expect(page.locator('#status')).toContainText('WebGPU', { timeout: 30000 })
    const editor = page.locator('#source')
    const bench = await editor.inputValue()
    expect(bench).toContain('smooth 2,2,4')
    expect((await download(page, '#save')).toString()).toBe(bench)
    await page.evaluate(() => { delete navigator.gpu })
    await page.locator('#retry').click()
    await ready(page)
    await seek(page, 48)
    const original = await pixels(page)
    await editor.fill(bench.replace('smooth 2,2,4', 'smooth 4,2,4'))
    await expect(page.locator('#png')).toBeDisabled()
    await editor.press('Control+Enter')
    await ready(page)
    expect(await pixels(page) !== original).toBe(true)
    page.once('dialog', dialog => dialog.accept())
    await page.locator('#reset').click()
    await ready(page)
    expect(await pixels(page) === original).toBe(true)
    for (const line of ['bad_command', 'at 18 pack autumn instant']) {
      const draft = bench + line
      await editor.fill(draft)
      await page.locator('#apply').click()
      await expect(page.locator('#status')).toContainText(line.includes('autumn') ? /line 10.*autumn.*desktop/ : /line 10/)
      page.once('dialog', dialog => dialog.dismiss())
      await page.selectOption('#examples', { label: 'Gallery' })
      await expect(editor).toHaveValue(draft)
      expect((await download(page, '#save')).toString()).toBe(draft)
    }
    await page.setViewportSize({ width: 375, height: 780 })
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375)
    expect((await page.locator('#seek').boundingBox()).width).toBeGreaterThan(280)
  })

  test('rotate, prepare, step, loop and download a timed video matching the PNGs', async ({ page }) => {
    await page.goto('/studio/')
    await ready(page)
    await open(page)
    const references = []
    for (let i = 0; i < 6; i++) {
      await seek(page, i)
      references.push((await download(page, '#png')).toString('base64'))
    }
    await page.locator('#next').click()
    await ready(page)
    await expect(page.locator('#seek')).toHaveValue('0')
    await page.locator('#prepare').click()
    await expect(page.locator('#mode')).toHaveText('Prepared', { timeout: 90000 })
    await page.locator('#prev').click()
    await ready(page)
    await expect(page.locator('#seek')).toHaveValue('5')
    await page.locator('#play').click()
    await expect(page.locator('#seek')).not.toHaveValue('5')
    await page.locator('#play').click()
    await seek(page, 1)
    expect((await download(page, '#png')).toString('base64') === references[1]).toBe(true)
    const video = await download(page, '#video')
    const decoded = await page.evaluate(async ({ data, references }) => {
      const { Input, ALL_FORMATS, BufferSource, VideoSampleSink } = await import('/studio/mediabunny.mjs')
      const bytes = Uint8Array.from(atob(data), c => c.charCodeAt(0))
      const input = new Input({ formats: ALL_FORMATS, source: new BufferSource(bytes) })
      const track = await input.getPrimaryVideoTrack()
      const sink = new VideoSampleSink(track)
      const ctx = new OffscreenCanvas(320, 180).getContext('2d', { willReadFrequently: true })
      const pixels = () => ctx.getImageData(0, 0, 320, 180).data
      const errors = []
      for await (const sample of sink.samples()) {
        sample.draw(ctx, 0, 0)
        sample.close()
        const actual = pixels()
        const png = Uint8Array.from(atob(references[errors.length]), c => c.charCodeAt(0))
        const image = await createImageBitmap(new Blob([png], { type: 'image/png' }))
        ctx.drawImage(image, 0, 0)
        image.close()
        errors.push(pixels().reduce((sum, n, i) => sum + Math.abs(n - actual[i]), 0) / actual.length)
      }
      return { duration: await input.computeDuration(), errors }
    }, { data: video.toString('base64'), references })
    expect(decoded.duration).toBeCloseTo(.25, 2)
    expect(decoded.errors).toHaveLength(6)
    expect(Math.max(...decoded.errors)).toBeLessThan(8)
    await open(page, tiny.replace('320 180', '1920 1080'))
    await expect(page.locator('#mode')).toHaveText('On demand')
    expect((await download(page, '#save')).toString()).toContain('size 1920 1080')
    expect(await sharp(await download(page, '#png')).metadata()).toMatchObject({ width: 640, height: 360 })
    const webm = await download(page, '#video')
    expect(await page.evaluate(async data => {
      const v = document.createElement('video')
      v.src = URL.createObjectURL(new Blob([Uint8Array.from(atob(data), c => c.charCodeAt(0))], { type: 'video/webm' }))
      await new Promise((ok, fail) => { v.onloadedmetadata = ok; v.onerror = fail })
      return [v.videoWidth, v.videoHeight]
    }, webm.toString('base64'))).toEqual([640, 360])
  })

  test('jump across a rotated cut, scrub quickly and handle the cache limit', async ({ page }) => {
    await page.goto('/studio/')
    await ready(page)
    const film = tiny + `
shot Meadow 2
world 73 8 95 8 1
stage meadow 6 6
camera 0,2,4 | 0,1,0 | 60`
    await open(page, film)
    const shots = page.locator('#shots')
    await shots.selectOption({ label: 'Meadow' })
    await ready(page)
    await expect(page.locator('#seek')).toHaveValue('4')
    const meadow = await pixels(page)
    await shots.selectOption({ label: 'Timber' })
    await ready(page)
    await expect(page.locator('#seek')).toHaveValue('6')
    expect(await pixels(page) !== meadow).toBe(true)
    await page.locator('#seek').evaluate(el => {
      for (const index of [1, 0, 5, 4]) {
        el.value = index
        el.dispatchEvent(new Event('input'))
      }
    })
    await ready(page)
    expect(await pixels(page) === meadow).toBe(true)
    await page.evaluate(() => {
      const toBlob = HTMLCanvasElement.prototype.toBlob
      HTMLCanvasElement.prototype.toBlob = function (done) {
        toBlob.call(this, blob => done(Object.defineProperty(blob, 'size', { value: 70 * 1024 * 1024 })))
      }
    })
    await page.locator('#prepare').click()
    await expect(page.locator('#status')).toContainText('128 MiB', { timeout: 60000 })
    await expect(page.locator('#mode')).toHaveText('On demand')
    await expect.poll(() => page.evaluate(async () => (await indexedDB.databases())
      .some(db => db.name.startsWith('rustcraft-studio-preview-')))).toBe(false)
    await seek(page, 6)
    await expect(shots).toHaveValue('6')
    await expect(page.locator('#examples')).toHaveValue('')
    await page.locator('#file').setInputFiles({ name: 'invalid.shot', mimeType: 'text/plain', buffer: Buffer.from([255]) })
    await expect(page.locator('#status')).toContainText('Could not open script')
    await expect(page.locator('#source')).toHaveValue(film.replaceAll('\r', ''))
  })

  test('cancel and recover from storage and encoder failures without losing the draft', async ({ page }) => {
    await page.goto('/studio/')
    await ready(page)
    const bench = await page.locator('#source').inputValue()
    for (const action of ['prepare', 'video']) {
      await page.locator('#' + action).click()
      await page.locator('#cancel').click()
      await expect(page.locator('#status')).toHaveText('Cancelled')
      await ready(page)
    }
    await page.evaluate(() => {
      IDBObjectStore.prototype.add = () => { throw new DOMException('Storage full', 'QuotaExceededError') }
      VideoEncoder.prototype.configure = () => { throw Error('Encoder unavailable') }
      const toBlob = HTMLCanvasElement.prototype.toBlob
      HTMLCanvasElement.prototype.toBlob = function (done, type, quality) {
        if (type === 'image/webp') return done(null)
        toBlob.call(this, done, type, quality)
      }
    })
    await page.locator('#prepare').click()
    await expect(page.locator('#status')).toContainText('Storage full', { timeout: 60000 })
    await page.locator('#apply').click()
    await ready(page)
    await page.locator('#video').click()
    await expect(page.locator('#status')).toContainText('Encoder unavailable')
    await page.evaluate(() => { window.VideoEncoder = undefined })
    await page.locator('#apply').click()
    await ready(page)
    await expect(page.locator('#codec')).toContainText('unavailable')
    await expect(page.locator('#video')).toBeDisabled()
    expect((await download(page, '#save')).toString()).toBe(bench)
    await page.locator('#next').click()
    await ready(page)
  })

  test('two tabs keep independent prepared frames and leave game saves alone', async ({ page, context }) => {
    await page.goto('/studio/')
    await ready(page)
    await page.evaluate(async () => {
      const request = indexedDB.open('rustcraft')
      request.onupgradeneeded = () => request.result.createObjectStore('test')
      await new Promise((ok, fail) => {
        request.onsuccess = () => {
          const tx = request.result.transaction('test', 'readwrite')
          tx.objectStore('test').put('untouched', 1)
          tx.oncomplete = ok
          tx.onabort = fail
        }
      })
    })
    for (const tab of [page, await context.newPage()]) {
      if (tab !== page) await tab.goto('/studio/')
      await ready(tab)
      await open(tab)
      await tab.locator('#prepare').click()
      await expect(tab.locator('#mode')).toHaveText('Prepared', { timeout: 90000 })
    }
    const names = () => page.evaluate(async () => (await indexedDB.databases())
      .map(d => d.name).filter(n => n.startsWith('rustcraft-studio-preview-')))
    expect(await names()).toHaveLength(2)
    await page.locator('#source').fill(tiny + '\n// draft')
    await expect.poll(names).toHaveLength(1)
    await expect(page.locator('#mode')).toHaveText('On demand')
    const other = context.pages()[1]
    await seek(other, 4)
    await expect(other.locator('#mode')).toHaveText('Prepared')
    expect(await page.evaluate(() => new Promise(resolve => {
      const db = indexedDB.open('rustcraft')
      db.onsuccess = () => {
        const read = db.result.transaction('test').objectStore('test').get(1)
        read.onsuccess = () => resolve(read.result)
      }
    }))).toBe('untouched')
  })

  test('browse all stack types and placed states without touching the draft', async ({ page }) => {
    await page.goto('/studio/')
    await ready(page)
    const draft = (await page.locator('#source').inputValue()) + '// unsaved work'
    await page.locator('#source').fill(draft)
    await page.getByRole('button', { name: 'Items', exact: true }).click()
    const item = page.locator('#items')
    const search = item.getByRole('searchbox')
    const filter = item.getByLabel('Catalog filter')
    const image = item.locator('[data-id=model]')
    const preview = () => expect(item.getByRole('button', { name: 'Save PNG', exact: true })).toBeEnabled({ timeout: 60000 })
    await preview()
    await expect(item.locator('[data-id=count]')).toHaveText(/1 of \d{3,}/)
    expect(await item.locator('.results canvas').first().evaluate(c =>
      new Set(c.getContext('2d').getImageData(0, 0, 32, 32).data).size)).toBeGreaterThan(5)
    const firstRow = item.locator('.results button').first()
    await firstRow.click()
    await page.keyboard.press('ArrowDown')
    await expect(item.locator('[data-id=count]')).toHaveText(/2 of /)
    const details = item.locator('[data-id=info]')
    for (const [key, fact] of [['373:16386', 'Base duration 3600 ticks'], ['44:2', 'Fuel ticks 150'], ['5:10', 'Stack limit 64']]) {
      await search.fill(key)
      await expect(item.locator('[data-id=key]')).toHaveText(key)
      await expect(details).toContainText(fact)
    }
    await expect(details).not.toContainText('Fuel ticks')
    await expect(details).not.toContainText('Base duration')
    await search.fill('35')
    await expect(item.locator('[data-id=count]')).toHaveText('1 of 16')
    await search.fill('35:9')
    await preview()
    await expect(item.locator('[data-id=key]')).toHaveText('35:9')
    const first = await image.evaluate(c => c.toDataURL())
    await item.getByLabel('View', { exact: true }).selectOption('2')
    await preview()
    expect(await image.evaluate(c => c.toDataURL()) !== first).toBe(true)
    await item.getByLabel('Aspect').selectOption('9:16')
    await preview()
    expect(await sharp(await download(page, '#items [data-id=save]')).metadata()).toMatchObject({ width: 144, height: 256 })
    await page.locator('#dismiss').click()
    await search.fill('#301')
    await preview()
    await expect(filter).toHaveValue('States')
    await expect(item.locator('[data-id=key]')).toContainText('#301')
    await search.fill('#0')
    await preview()
    await expect(item.locator('[data-id=key]')).toContainText('#0')
    await search.fill('')
    await expect(item.locator('[data-id=count]')).toHaveText(/1 of \d{4,}/)
    await filter.selectOption('Meals')
    await preview()
    await expect(item.locator('[data-id=count]')).toHaveText('1 of 111')
    for (const [id, count] of [
      ['650', 1], ['720', 1], ['677', 5], ['682', 11], ['685', 1], ['686', 1],
      ['411', 1], ['412', 1], ['413', 1], ['423', 1], ['424', 1], ['701', 1],
    ]) {
      await search.fill(id)
      await expect(item.locator('[data-id=count]')).toHaveText(`1 of ${count}`)
      await expect(item.locator('[data-id=key]')).toHaveText(new RegExp(`^${id}:`))
    }
    for (const strength of [0, 1, 2, 3, 4]) {
      const key = `677:${strength}`
      await search.fill(key)
      await expect(item.locator('[data-id=count]')).toHaveText('1 of 1')
      await expect(item.locator('[data-id=key]')).toHaveText(key)
    }
    await search.fill('677:5')
    await expect(item.getByText('No matches')).toBeVisible()
    await search.fill('')
    await preview()
    await item.getByLabel('View', { exact: true }).selectOption('3')
    await item.getByLabel('Eat / drink').check()
    await preview()
    await search.fill('not-a-stack')
    await expect(item.getByText('No matches')).toBeVisible()
    await item.getByRole('searchbox').fill('')
    await preview()
    await page.getByRole('button', { name: 'Scripts', exact: true }).click()
    await expect(page.locator('#source')).toHaveValue(draft)
    await expect(page.locator('#png')).toBeDisabled()
  })

  test('inspect crafted pot faces and restore the plain catalog entry', async ({ page }) => {
    await page.goto('/studio/')
    await ready(page)
    await page.locator('[aria-controls=items]').click()
    const items = page.locator('#items')
    const query = items.getByRole('searchbox')
    const info = items.locator('[data-id=info]')
    const filter = items.getByLabel('Catalog filter')
    const snapshot = async key => {
      await expect(items.locator('[data-id=key]')).toHaveText(key)
      await expect(items.locator('[data-id=save]')).toBeEnabled({ timeout: 60000 })
      await expect(items.locator('[data-id=count]')).toHaveText('1 of 1')
      return items.locator('canvas').evaluateAll(nodes => nodes.map(c => c.toDataURL()))
    }
    for (const look of ['classic', 'storybook']) {
      await items.getByLabel('Look').selectOption(look)
      await query.fill('4328')
      const plain = await snapshot('4328:0')
      await query.fill('4328:6865')
      const mixed = await snapshot('4328:6865')
      await expect(info).toContainText('Outside Creative')
      await expect(info.locator('span')).toHaveText([
        'Front · Snort Pottery Sherd', 'Left · Brewer Pottery Sherd',
        'Right · Angler Pottery Sherd', 'Back · Arms Up Pottery Sherd',
      ])
      await query.fill('4328:6144')
      const shelter = await snapshot('4328:6144')
      await expect(info).toContainText('Front · Shelter Pottery Sherd')
      await query.fill('4328:1351910')
      const cold = await snapshot('4328:1351910')
      await expect(info.locator('span')).toHaveText([
        'Front · Plenty Pottery Sherd', 'Left · Explorer Pottery Sherd',
        'Right · Mourner Pottery Sherd', 'Back · Blade Pottery Sherd',
      ])
      // Both the cached 32 px icon and the placed preview must change.
      expect(plain).toHaveLength(2)
      for (const i of [0, 1]) expect(new Set([plain[i], mixed[i], shelter[i], cold[i]]).size).toBe(4)
      await info.getByRole('button', { name: 'Plain pot' }).click()
      expect(await snapshot('4328:0')).toEqual(plain)
      await expect(info).not.toContainText('Pottery Sherd')
    }
    for (const meta of ['4096', '4102', '06865', '1048576', '1048577', '1048586', '18446744073709551616']) {
      await query.fill('4328:' + meta)
      await expect(items.locator('[data-id=message]')).toHaveText('Try a different name or filter.')
      await expect(items.locator('[data-id=count]')).toHaveText('0 of 0')
      await expect(items.locator('[data-id=save]')).toBeDisabled()
    }
    await query.fill('4328:6865')
    await snapshot('4328:6865')
    await filter.selectOption('Creative')
    await expect(items.locator('[data-id=count]')).toHaveText('0 of 0')
    await filter.selectOption('Extra')
    await snapshot('4328:6865')
    await info.getByRole('button', { name: 'Placed states' }).click()
    await expect(filter).toHaveValue('States')
    await expect(query).toHaveValue('4328:0')
    await expect(items.locator('[data-id=count]')).toHaveText('1 of 16')
    await info.getByRole('button', { name: 'Stack 4328:0' }).click()
    await snapshot('4328:0')
  })

  test('preview chest sizes and lid motion without audio', async ({ page }) => {
    await page.addInitScript(() => {
      window.audioRequested = false
      window.AudioContext = class {
        constructor() { window.audioRequested = true }
      }
    })
    await page.goto('/studio/')
    await ready(page)
    await page.getByRole('button', { name: 'Items', exact: true }).click()
    const items = page.locator('#items')
    const select = async key => {
      await items.getByRole('searchbox').fill(key)
      await expect(items.locator('[data-id=key]')).toHaveText(key)
      await expect(items.locator('[data-id=save]')).toBeEnabled({ timeout: 60000 })
    }
    const snapshot = async () => {
      await expect(items.locator('[data-id=save]')).toBeEnabled({ timeout: 60000 })
      return items.locator('[data-id=model]').evaluate(c => c.toDataURL())
    }
    const angle = items.getByRole('slider', { name: 'Lid' })
    const large = items.getByLabel('Large chest')
    const play = async opening => {
      await items.getByRole('button', { name: opening ? 'Open' : 'Close', exact: true }).click()
      await expect(angle).toHaveValue(opening ? '90' : '0')
      return snapshot()
    }
    await select('54:0')
    const single = await snapshot()
    await large.check()
    const closed = await snapshot()
    await angle.fill('45')
    const half = await snapshot()
    const opened = await play(true)
    expect(new Set([single, closed, half, opened]).size).toBe(4)
    expect(await play(false) === closed).toBe(true)
    await expect(items.getByLabel('Mute')).toHaveCount(0)
    for (const key of ['240:0', '342:0', '621:0', '4353:0']) {
      await select(key)
      await expect(large).toHaveCount(0)
      const before = await snapshot()
      expect(await play(true) !== before).toBe(true)
    }
    await select('1:0')
    await expect(angle).toHaveCount(0)
    expect(await page.evaluate(() => window.audioRequested)).toBe(false)
  })

  test('seek through a scripted chest opening and closing', async ({ page }) => {
    await page.goto('/studio/')
    await ready(page)
    await open(page, `film 1
fps 30
size 320 180
shot Chest 30
world 73 8 95 8 1
stage meadow 6 6
camera 1,2,3 | 0,0.7,0 | 46
place 0 0 0 Chest
at 1 lid 0 0 0 open
at 15 lid 0 0 0 close
`)
    const closed = await pixels(page)
    await seek(page, 12)
    const opened = await pixels(page)
    expect(opened !== closed).toBe(true)
    await seek(page, 26)
    expect(await pixels(page) === closed).toBe(true)
    await seek(page, 12)
    expect(await pixels(page) === opened).toBe(true)
  })

  test('preview bee homes, harvests and the forty-tick honey drink', async ({ page }) => {
    await page.goto('/studio/')
    await ready(page)
    await page.getByRole('button', { name: 'Items', exact: true }).click()
    const items = page.locator('#items')
    const search = items.getByRole('searchbox')
    const preview = async () => {
      await expect(items.locator('[data-id=save]')).toBeEnabled({ timeout: 60000 })
      return items.locator('[data-id=model]').evaluate(c => c.toDataURL())
    }
    const frames = new Set()
    for (const key of ['236:0', '237:0', '383:127', '603:0', '222:0', '238:0', '620:0']) {
      await search.fill(key)
      await expect(items.locator('[data-id=key]')).toHaveText(key)
      frames.add(await preview())
    }
    expect(frames.size).toBe(7)
    for (const view of ['2', '3']) {
      await items.getByLabel('View', { exact: true }).selectOption(view)
      const idle = await preview()
      const drink = items.getByLabel('Eat / drink')
      await drink.check()
      await expect(items.getByLabel('Animation frame')).toHaveValue('20')
      expect(await preview() !== idle).toBe(true)
      await drink.uncheck()
      await preview()
    }
  })

  test('adult mount gear follows age and harness color in both looks', async ({ page }) => {
    await page.goto('/studio/')
    await ready(page)
    await page.getByRole('button', { name: 'Actors', exact: true }).click()
    const actors = page.locator('#actors')
    const label = name => actors.getByLabel(name, { exact: true })
    const choose = async name => {
      await actors.getByRole('searchbox').fill('mob:' + name)
      await expect(actors.locator('[data-id=key]')).toHaveText('mob:' + name)
    }
    const pixels = async () => {
      await expect(actors.getByRole('button', { name: 'Save PNG', exact: true })).toBeEnabled({ timeout: 60000 })
      return actors.locator('[data-id=model]').evaluate(c => c.toDataURL())
    }
    const chest = label('Pack chest')
    const harness = actors.getByRole('combobox', { name: 'Harness', exact: true })
    const goggles = label('Lower goggles')
    for (const look of ['classic', 'storybook']) {
      await label('Look').selectOption(look)
      for (const name of ['Donkey', 'Mule', 'Llama', 'TraderLlama']) {
        await choose(name)
        await expect(chest).toHaveCount(1)
        await expect(harness).toHaveCount(0)
        await label('View').selectOption('side')
        const bare = await pixels()
        await chest.check()
        const packed = await pixels()
        expect(packed).not.toBe(bare)
        await label('Young').check()
        await expect(chest).toBeDisabled()
        expect(await pixels()).not.toBe(packed)
        await label('Young').uncheck()
        await expect(chest).toBeChecked()
        expect(await pixels()).toBe(packed)
      }
      await choose('HappyGhast')
      await expect(chest).toHaveCount(0)
      await expect(harness.locator('option')).toHaveCount(17)
      await expect(goggles).toBeDisabled()
      await label('View').selectOption('front')
      const bare = await pixels()
      await harness.selectOption({ index: 2 })
      const raised = await pixels()
      expect(raised).not.toBe(bare)
      await goggles.check()
      const lowered = await pixels()
      expect(lowered).not.toBe(raised)
      await harness.selectOption({ index: 10 })
      const dyed = await pixels()
      expect(dyed).not.toBe(lowered)
      await label('Ghastling').check()
      await expect(harness).toBeDisabled()
      await expect(goggles).toBeDisabled()
      expect(await pixels()).not.toBe(dyed)
      await label('Ghastling').uncheck()
      expect(await pixels()).toBe(dyed)
      await harness.selectOption('')
      await expect(goggles).toBeDisabled()
      await expect(goggles).not.toBeChecked()
      expect(await pixels()).toBe(bare)
    }
  })

  test('swim, offhand shell and rearing controls follow the selected actor', async ({ page }) => {
    await page.goto('/studio/')
    await ready(page)
    await page.getByRole('button', { name: 'Actors', exact: true }).click()
    const actors = page.locator('#actors')
    const motion = actors.getByLabel('Motion')
    const choose = async name => {
      await actors.getByRole('searchbox').fill('mob:' + name)
      await expect(actors.locator('[data-id=key]')).toHaveText('mob:' + name)
    }
    const preview = () => expect(actors.getByRole('button', { name: 'Save PNG', exact: true })).toBeEnabled({ timeout: 60000 })
    await choose('PolarBear')
    await motion.selectOption('rear')
    await preview()
    await actors.getByLabel('Young').check()
    await expect(motion).toHaveValue('')
    await expect(motion.locator('[value=rear]')).toBeDisabled()
    await preview()
    await actors.getByLabel('Young').uncheck()
    await expect(motion.locator('[value=rear]')).toBeEnabled()
    const shell = actors.getByLabel('Nautilus shell')
    await expect(shell).toHaveCount(0)
    await choose('Drowned')
    await actors.getByLabel('Weapon').selectOption('Trident')
    await preview()
    const canvas = actors.locator('[data-id=model]')
    const bare = await canvas.evaluate(c => c.toDataURL())
    await shell.check()
    await preview()
    expect(await canvas.evaluate(c => c.toDataURL())).not.toBe(bare)
    await actors.getByLabel('Young').check()
    await preview()
    await expect(shell).toBeChecked()
    for (const name of ['Squid', 'GlowSquid', 'Dolphin', 'Guardian', 'ElderGuardian', 'Nautilus', 'ZombieNautilus']) {
      await choose(name)
      await expect(shell).toHaveCount(0)
      await expect(motion.locator('[value=swim]')).toHaveCount(1)
      await motion.selectOption('swim')
      await preview()
    }
  })

  test('inspect mobs, variant controls and projectiles, then resume the shot', async ({ page }) => {
    await page.setViewportSize({ width: 375, height: 780 })
    await page.goto('/studio/')
    await ready(page)
    await seek(page, 13)
    await page.getByRole('button', { name: 'Actors', exact: true }).click()
    const actors = page.locator('#actors')
    const search = actors.getByRole('searchbox')
    const filter = actors.getByLabel('Catalog filter')
    const preview = () => expect(actors.getByRole('button', { name: 'Save PNG', exact: true })).toBeEnabled({ timeout: 60000 })
    const snapshot = () => actors.locator('[data-id=model]').evaluate(c => c.toDataURL())
    await expect(actors.locator('[data-id=count]')).toHaveText('1 of 112')
    await filter.selectOption('mobs')
    await expect(actors.locator('[data-id=count]')).toHaveText('1 of 93')
    for (const [name, frames] of [['Guardian', 100], ['ElderGuardian', 80], ['Warden', 102],
      ['Evoker', 100], ['Illusioner', 80], ['Wither', 40]]) {
      await search.fill('mob:' + name)
      await expect(actors.locator('[data-id=key]')).toHaveText('mob:' + name)
      await actors.getByLabel('Motion').selectOption('cast')
      await preview()
      const scrub = actors.locator('[data-id=frame]')
      await expect(scrub).toHaveAttribute('max', String(frames - 1))
      await scrub.press('End')
      await expect(scrub).toHaveValue(String(frames - 1))
      await preview()
      await scrub.press('Home')
      await preview()
    }
    for (const [name, actions] of [['Pig', ['watch', 'tempt', 'flee']],
      ['ChargedCreeper', ['watch', 'prime', 'cancel']], ['Creeper', ['prime', 'cancel']],
      ['Slime', ['hop']], ['MagmaCube', ['hop']]]) {
      await search.fill('mob:' + name)
      await expect(actors.locator('[data-id=key]')).toHaveText('mob:' + name)
      for (const action of actions) {
        await actors.getByLabel('Motion').selectOption(action)
        await preview()
      }
    }
    await search.fill('mob:SaddledPig')
    await actors.getByLabel('Variant').selectOption('Cold')
    await actors.getByLabel('Voice').selectOption('Mini')
    await preview()
    const coldPig = await snapshot()
    await actors.getByLabel('Variant').selectOption('Warm')
    await preview()
    expect(await snapshot() !== coldPig).toBe(true)
    for (const [name, variant, item] of [['CopperGolem', 'Weathered', 'Poppy'], ['SulfurCube', null, 'Tnt']]) {
      await search.fill('mob:' + name)
      await expect(actors.locator('[data-id=key]')).toHaveText('mob:' + name)
      if (variant) await actors.getByLabel('Variant').selectOption(variant)
      await preview()
      const empty = await snapshot()
      await actors.getByLabel('Carrying').selectOption(item)
      await preview()
      expect(await snapshot() !== empty).toBe(true)
      if (variant) await expect(actors.getByLabel('Variant')).toHaveValue(variant)
      else {
        const motion = actors.getByLabel('Motion')
        await expect(motion.locator('[value=hop]')).toBeDisabled()
        await motion.selectOption('ignite')
        const frame = actors.locator('[data-id=frame]')
        await expect(frame).toHaveAttribute('max', '139')
        await frame.press('End')
        await preview()
        await actors.getByLabel('Young').check()
        await expect(actors.getByLabel('Carrying')).toBeDisabled()
        await expect(motion.locator('[value=ignite]')).toBeDisabled()
        await expect(motion).toHaveValue('')
        await motion.selectOption('hop')
        await preview()
        await actors.getByLabel('Young').uncheck()
        await expect(motion).toHaveValue('')
        await preview()
      }
    }
    await search.fill('mob:Cat')
    await actors.getByLabel('Variant').selectOption('Jellie')
    await actors.getByLabel('Bonded').check()
    await actors.getByLabel('Young').check()
    await preview()
    // Kittens can inherit a bond. The selector must preserve it across age changes.
    await expect(actors.getByLabel('Bonded')).toBeEnabled()
    await expect(actors.getByLabel('Bonded')).toBeChecked()
    await search.fill('mob:Wolf')
    const scutes = actors.getByLabel('Wolf armor')
    await expect(scutes).toBeDisabled()
    await actors.getByLabel('Bonded').check()
    await scutes.selectOption('New')
    await preview()
    const freshArmor = await snapshot()
    await scutes.selectOption('Heavy')
    await preview()
    const wornArmor = await snapshot()
    expect(wornArmor !== freshArmor).toBe(true)
    await actors.getByLabel('Dyed scutes').check()
    await preview()
    expect(await snapshot() !== wornArmor).toBe(true)
    await actors.getByLabel('Young').check()
    await expect(scutes).toBeDisabled()
    await preview()
    await actors.getByLabel('Young').uncheck()
    for (const [kind, motion] of [
      ['Cat', 'pounce'], ['Cat', 'nap'], ['Cat', 'hiss'], ['Ocelot', 'pounce'],
      ['Wolf', 'shake'], ['Wolf', 'beg'], ['Wolf', 'bite'], ['Armadillo', 'curl'], ['Allay', 'deliver'], ['Allay', 'dance'],
      ['Parrot', 'flight'], ['Parrot', 'dance'], ['Parrot', 'mimic'],
      ['IronGolem', 'lift'], ['IronGolem', 'offer'], ['PolarBear', 'rear'],
      ['Goat', 'ram'], ['Goat', 'leap'],
      ['Bat', 'roost'], ['Dolphin', 'breach'], ['Dolphin', 'ram'],
    ]) {
      await search.fill('mob:' + kind)
      await actors.getByLabel('Motion').selectOption(motion)
      const frame = actors.locator('[data-id=frame]')
      await frame.press('Home')
      await preview()
      const start = await snapshot()
      await frame.press('PageUp')
      await frame.press('PageUp')
      await preview()
      expect(await snapshot() !== start).toBe(true)
      await frame.press('Home')
      await preview()
      expect(await snapshot()).toBe(start)
      if (kind === 'Goat') {
        await actors.getByLabel('Young').check()
        await expect(actors.getByLabel('Motion')).toHaveValue(motion)
        await preview()
        expect(await snapshot() !== start).toBe(true)
        await actors.getByLabel('Young').uncheck()
      }
    }
    await search.fill('mob:Axolotl')
    await actors.getByLabel('Motion').selectOption('feign')
    await actors.getByLabel('View', { exact: true }).selectOption('side')
    const roll = actors.locator('[data-id=frame]')
    await expect(roll).toHaveAttribute('max', '219')
    for (const young of [false, true]) {
      await actors.getByLabel('Young').setChecked(young)
      await roll.press('Home')
      await preview()
      const active = await snapshot()
      await roll.press('PageUp')
      await preview()
      expect(await snapshot() !== active).toBe(true)
      await roll.press('End')
      await preview()
    }
    await search.fill('Tadpole')
    await preview()
    await expect(actors.locator('[data-id=key]')).toHaveText('mob:Frog')
    await actors.getByLabel('Motion').selectOption('walk')
    await actors.getByLabel('Tadpole').check()
    await preview()
    await expect(actors.getByLabel('Motion')).toHaveValue('swim')
    await expect(actors.getByLabel('Variant')).toBeDisabled()
    await search.fill('Ender Dragon')
    await preview()
    await expect(actors.locator('[data-id=key]')).toHaveText('mob:Dragon')
    await search.fill('mob:Shulker')
    await preview()
    await expect(actors.locator('[data-id=key]')).toHaveText('mob:Shulker')
    const attachment = actors.getByLabel('Appearance')
    const surfaces = ['floor', 'ceiling', 'north', 'south', 'west', 'east']
    await expect(attachment.locator('option')).toHaveText(['Normal', ...surfaces.flatMap(side => [side, side + ' open'])])
    await attachment.selectOption('east')
    await preview()
    const closedShell = await snapshot()
    await attachment.selectOption('east open')
    await preview()
    expect(await snapshot() !== closedShell).toBe(true)
    for (const [archer, end] of [['Skeleton', '79'], ['Stray', '79'], ['Bogged', '69'], ['Parched', '69']]) {
      await search.fill('mob:' + archer)
      await expect(actors.locator('[data-id=key]')).toHaveText('mob:' + archer)
      const motion = actors.getByLabel('Motion')
      const frame = actors.getByLabel('Animation frame')
      await motion.selectOption('shoot')
      await actors.getByLabel('View', { exact: true }).selectOption('side')
      await expect(frame).toHaveAttribute('max', end)
      const seek = async value => {
        await frame.evaluate((el, n) => {
          el.value = n
          el.dispatchEvent(new Event('input'))
        }, value)
        await preview()
        return snapshot()
      }
      const drawn = await seek(29)
      expect(await seek(30) !== drawn).toBe(true)
      expect(await seek(29) === drawn).toBe(true)
      if (archer === 'Parched') {
        await expect(actors.getByLabel('Young')).toHaveCount(0)
        continue
      }
      await actors.getByLabel('Young').check()
      await expect(motion).toHaveValue('')
      await expect(frame).toHaveAttribute('max', '79')
      await preview()
    }
    for (const [name, action, weapon, end, release] of [
      ['Drowned', 'throw', 'Trident', 39, 16], ['Frostbite', 'throw', 'IceBall', 23, 16],
      ['Husk', 'thrust', 'IronSpear', 79, 36], ['WitherSkeleton', 'melee', 'IronSword', 79, 28],
    ]) {
      await search.fill('mob:' + name)
      await expect(actors.locator('[data-id=key]')).toHaveText('mob:' + name)
      const motion = actors.getByLabel('Motion')
      const frame = actors.getByLabel('Animation frame')
      const hand = actors.getByLabel('Weapon')
      await motion.selectOption(action)
      await hand.selectOption(weapon)
      await actors.getByLabel('Helmet').selectOption('Copper')
      await actors.getByLabel('Chestplate').selectOption('Diamond')
      await expect(frame).toHaveAttribute('max', String(end))
      const seek = async value => {
        await frame.evaluate((el, n) => {
          el.value = n
          el.dispatchEvent(new Event('input'))
        }, value)
        await preview()
        return snapshot()
      }
      const right = await seek(release - 1)
      await actors.getByLabel('Left-handed').check()
      await preview()
      const left = await snapshot()
      expect(left !== right).toBe(true)
      expect(await seek(release) !== left).toBe(true)
      expect(await seek(release - 1) === left).toBe(true)
      if (action !== 'melee') {
        await motion.selectOption('melee')
        await expect(hand).toHaveValue('')
        await expect(hand.locator('option[value=' + weapon + ']')).toBeDisabled()
        await expect(frame).toHaveAttribute('max', '79')
        await preview()
      }
    }
    for (const [name, action, end, pose] of [
      ['Piglin', 'volley', 54, 39], ['Pillager', 'volley', 61, 55],
      ['Witch', 'drink', 59, 26], ['Witch', 'volley', 59, 59],
      ['Ghast', 'volley', 59, 19], ['Blaze', 'volley', 171, 71],
      ['SnowGolem', 'volley', 47, 20], ['Llama', 'volley', 87, 40],
      ['TraderLlama', 'volley', 87, 81],
      ['Shulker', 'volley', 79, 24], ['Breeze', 'volley', 35, 30],
    ]) {
      await search.fill('mob:' + name)
      await expect(actors.locator('[data-id=key]')).toHaveText('mob:' + name)
      const motion = actors.getByLabel('Motion')
      const frame = actors.getByLabel('Animation frame')
      await motion.selectOption(action)
      await expect(frame).toHaveAttribute('max', String(end))
      if (name === 'Piglin') {
        await actors.getByLabel('Left-handed').check()
        await actors.getByLabel('Chestplate').selectOption('Iron')
        await actors.getByLabel('Weapon').selectOption('Crossbow')
      }
      // The inspector preserves the playhead when switching actors.
      await frame.press('Home')
      await expect(frame).toHaveValue('0')
      await preview()
      const initial = await snapshot()
      await frame.evaluate((el, n) => {
        el.value = n
        el.dispatchEvent(new Event('input'))
      }, pose)
      await preview()
      expect(await snapshot() !== initial).toBe(true)
      if (name === 'Piglin') {
        await actors.getByLabel('Young').check()
        await expect(motion).toHaveValue('')
        for (const key of ['volley', 'melee', 'thrust']) {
          await expect(motion.locator('[value=' + key + ']')).toBeDisabled()
        }
        for (const label of ['Left-handed', 'Weapon', 'Helmet', 'Chestplate', 'Leggings', 'Boots']) {
          await expect(actors.getByLabel(label)).toBeDisabled()
        }
        await preview()
        await actors.getByLabel('Young').uncheck()
        await expect(actors.getByLabel('Weapon')).toHaveValue('Crossbow')
        await expect(actors.getByLabel('Chestplate')).toHaveValue('Iron')
        await expect(actors.getByLabel('Left-handed')).toBeChecked()
        await preview()
      }
      if (name === 'Llama' || name === 'TraderLlama') {
        const carpet = actors.getByLabel('Carpet')
        const young = actors.getByLabel('Young')
        await expect(carpet.locator('option')).toHaveCount(17)
        await expect(carpet).toHaveValue('')
        await carpet.selectOption({ label: 'Light Blue' })
        await expect(carpet).toHaveValue('Light Blue')
        await preview()
        const decorated = await snapshot()
        await young.check()
        await expect(carpet).toBeDisabled()
        await expect(motion).toHaveValue('volley')
        await preview()
        expect(await snapshot()).not.toBe(decorated)
        await young.uncheck()
        await expect(carpet).toBeEnabled()
        await expect(carpet).toHaveValue('Light Blue')
        await preview()
        expect(await snapshot()).toBe(decorated)
        await carpet.selectOption('')
        await preview()
        expect(await snapshot()).not.toBe(decorated)
      }
    }
    await search.fill('mob:Sheep')
    await preview()
    const adult = await snapshot()
    await actors.getByLabel('Young').check()
    await actors.getByLabel('Wool').selectOption('Blue')
    await actors.getByLabel('Motion').selectOption('walk')
    await actors.getByLabel('View', { exact: true }).selectOption('side')
    await preview()
    expect(await snapshot() !== adult).toBe(true)
    await actors.getByRole('button', { name: 'Play', exact: true }).click()
    await expect(actors.getByLabel('Animation frame')).not.toHaveValue('0')
    await actors.getByRole('button', { name: 'Pause' }).click()
    await preview()
    await search.fill('bee')
    await preview()
    await expect(actors.locator('[data-id=key]')).toHaveText('mob:Bee')
    const adultBee = await snapshot()
    await actors.getByLabel('Young').check()
    await preview()
    expect(await snapshot() !== adultBee).toBe(true)
    await actors.getByLabel('Appearance').selectOption('nectar angry')
    await actors.getByLabel('Motion').selectOption('hover')
    await actors.getByLabel('Look').selectOption('storybook')
    await actors.getByLabel('Night').check()
    await preview()
    expect(await sharp(await download(page, '#actors [data-id=save]')).metadata()).toMatchObject({ width: 640, height: 480 })
    await page.locator('#dismiss').click()
    await search.fill('tropical fish')
    await actors.getByLabel('Preset').selectOption('Custom')
    await actors.getByLabel('Accent').selectOption('Red')
    await preview()
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375)
    await search.fill('')
    await filter.selectOption('projectiles')
    await preview()
    await expect(actors.locator('[data-id=count]')).toHaveText('1 of 19')
    await expect(actors.locator('[data-id=key]')).toContainText('projectile:')
    for (const key of ['Trident', 'IceBall', 'DragonFireball', 'Skull', 'BlueSkull', 'Spit', 'Fangs']) {
      await search.fill('projectile:' + key)
      await preview()
      await expect(actors.locator('[data-id=key]')).toHaveText('projectile:' + key)
    }
    await expect(actors.locator('[data-id=frame]')).toHaveAttribute('max', '21')
    await search.fill('projectile:ShulkerBullet')
    await preview()
    await expect(actors.locator('[data-id=key]')).toHaveText('projectile:ShulkerBullet')
    await page.getByRole('button', { name: 'Scripts', exact: true }).click()
    await expect(page.locator('#seek')).toHaveValue('13')
    await page.locator('#next').click()
    await ready(page)
    await expect(page.locator('#seek')).toHaveValue('14')
  })

  async function invalidDraft(page) {
    const draft = (await page.locator('#source').inputValue()) + 'bad_command'
    await page.locator('#source').fill(draft)
    await page.locator('#apply').click()
    await expect(page.locator('#retry')).toBeVisible()
    return draft
  }

  test('Retry restores either inspector before a new search and preserves the draft', async ({ page }) => {
    await page.goto('/studio/')
    await ready(page)
    const choices = [['items', '35:9'], ['actors', 'mob:Sheep']]
    for (const [tab, key] of choices) {
      await page.locator('[aria-controls=' + tab + ']').click()
      const inspector = page.locator('#' + tab)
      await inspector.getByRole('searchbox').fill(key)
      await expect(inspector.locator('[data-id=key]')).toHaveText(key)
      await expect(inspector.locator('[data-id=save]')).toBeEnabled({ timeout: 60000 })
    }
    await page.locator('[aria-controls=scripts]').click()
    const draft = await invalidDraft(page)
    for (const [tab, key] of choices) {
      await page.locator('#retry').click()
      await expect(page.locator('#retry')).toBeVisible()
      await page.locator('[aria-controls=' + tab + ']').click()
      const inspector = page.locator('#' + tab)
      await expect(inspector.locator('[data-id=message]')).toBeHidden({ timeout: 60000 })
      await expect(inspector.locator('[data-id=key]')).toHaveText(key)
      await expect(inspector.locator('[data-id=save]')).toBeEnabled({ timeout: 60000 })
      await page.locator('[aria-controls=scripts]').click()
      await expect(page.locator('#source')).toHaveValue(draft)
    }
  })

  test('Retry can replace a worker during an inspector render', async ({ page }) => {
    await page.goto('/studio/')
    await ready(page)
    const original = await page.locator('#source').inputValue()
    await invalidDraft(page)
    await page.evaluate(() => {
      const post = Worker.prototype.postMessage
      Worker.prototype.postMessage = function (data, ...args) {
        post.call(this, data, ...args)
        if (!data.inspect) return
        // Switch before the render reply, regardless of how fast the GPU is.
        Worker.prototype.postMessage = post
        document.querySelector('[aria-controls=scripts]').click()
        document.getElementById('retry').click()
      }
    })
    await page.locator('[aria-controls=actors]').click()
    await expect(page.locator('#scripts')).toBeVisible()
    await expect(page.locator('#retry')).toBeVisible({ timeout: 30000 })
    await page.locator('#source').fill(original)
    await page.locator('#apply').click()
    await ready(page)
  })

  test('mobile save survives a failing encoder and delivers a timed movie on a fresh tap', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 })
    await page.addInitScript(() => {
      const match = window.matchMedia.bind(window)
      window.matchMedia = q => q === '(pointer: coarse)' ? { matches: true } : match(q)
      window.VideoEncoder = class {
        static async isConfigSupported() { return { supported: true } }
        constructor({ error }) { this.error = error }
        configure() {}
        encode() { this.error(new DOMException('Generic error', 'EncodingError')) }
        flush() { return Promise.reject(Error('Encoder closed')) }
        close() {}
      }
      navigator.canShare = () => true
      navigator.share = async ({ files }) => { window.sharedFile = files[0].name }
    })
    await page.goto('/studio/')
    await ready(page)
    await open(page)
    await page.locator('#video').click()
    await expect(page.locator('#status')).toHaveText('WebM ready', { timeout: 90000 })
    await page.locator('#share').click()
    expect(await page.evaluate(() => window.sharedFile)).toBe('test.webm')
    const video = await download(page, '#download')
    const decoded = await page.evaluate(async data => {
      const { Input, ALL_FORMATS, BufferSource, VideoSampleSink } = await import('/studio/mediabunny.mjs')
      const bytes = Uint8Array.from(atob(data), c => c.charCodeAt(0))
      const input = new Input({ formats: ALL_FORMATS, source: new BufferSource(bytes) })
      const track = await input.getPrimaryVideoTrack()
      const sink = new VideoSampleSink(track)
      let count = 0
      for await (const sample of sink.samples()) { count++; sample.close() }
      return { count, codec: track.codec, duration: await input.computeDuration() }
    }, video.toString('base64'))
    expect(decoded).toMatchObject({ count: 6, codec: 'vp8' })
    expect(decoded.duration).toBeCloseTo(.25, 2)
    await page.locator('#png').click()
    await expect(page.locator('#download')).toHaveAttribute('download', /\.png$/)
    expect(await sharp(await download(page, '#download')).metadata()).toMatchObject({ width: 320, height: 180 })
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390)
  })
})
