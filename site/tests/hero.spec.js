import { expect, test } from '@playwright/test'

const film = '.scenery video'
const poster = '.scenery img'
const toggle = '#film-toggle'

async function expectPlaying(page) {
  const clip = page.locator(film)
  await expect(clip).toHaveCSS('opacity', '1')
  await expect(clip).toHaveJSProperty('paused', false)
  await expect.poll(() => clip.evaluate(v => v.currentTime)).toBeGreaterThan(0)
  await expect(page.locator(toggle)).toHaveAccessibleName('Pause background video')
}

async function expectPoster(page) {
  const image = page.locator(poster)
  await expect(image).toHaveJSProperty('complete', true)
  expect(await image.evaluate(img => img.naturalHeight)).toBeGreaterThan(0)
  await expect(image).toBeInViewport()
  await expect(page.locator(film)).toHaveCSS('opacity', '0')
}

for (const [width, height] of [[390, 540], [1024, 720], [1440, 1080]]) {
  test('Before Nightfall at ' + width + ' paints frame zero before autoplay', async ({ page }) => {
    const prefix = '/hero/before-nightfall-v3-' + height
    const requests = new Set()
    page.on('request', request => {
      const { pathname } = new URL(request.url())
      if (pathname.startsWith('/hero/')) requests.add(pathname)
    })
    const pending = Promise.withResolvers()
    // Native H.264 playback can bypass Playwright's request interception.
    // Hold that player at play() and stall the actual response for WebM.
    await page.exposeFunction('holdMP4', () => pending.promise)
    await page.addInitScript(() => {
      const play = HTMLVideoElement.prototype.play
      HTMLVideoElement.prototype.play = async function () {
        if (this.src.endsWith('.mp4')) await window.holdMP4()
        return play.call(this)
      }
    })
    await page.route('**/hero/*.webm', async route => {
      await pending.promise
      await route.continue()
    })
    await page.setViewportSize({ width, height: 900 })
    await page.goto('/', { waitUntil: 'domcontentloaded' })
    const clip = page.locator(film)
    const image = page.locator(poster)
    await expect(clip).toHaveAttribute('src', /\.(webm|mp4)$/)
    await expectPoster(page)
    await expect(image).toHaveJSProperty('naturalHeight', height)
    await expect(page.locator(toggle)).toBeHidden()
    const before = await page.locator('.hero-copy').boundingBox()
    pending.resolve()
    await expectPlaying(page)
    const src = await clip.evaluate(v => new URL(v.currentSrc).pathname)
    if (src.endsWith('.mp4')) {
      expect(src).toBe('/hero/before-nightfall-v3-720.mp4')
      expect([...requests].filter(path => path !== src)).toEqual([prefix + '.webp'])
    } else {
      expect([...requests]).toEqual([prefix + '.webp', prefix + '.webm'])
      await expect(clip).toHaveJSProperty('videoHeight', height)
    }
    expect(await page.locator('.hero-copy').boundingBox()).toEqual(before)
    expect(await clip.boundingBox()).toEqual(await image.boundingBox())
    await expect(clip).toHaveJSProperty('duration', 24)
    await expect(clip).toHaveJSProperty('muted', true)
    await expect(clip).toHaveAttribute('playsinline', '')
    await expect(clip).toHaveJSProperty('loop', true)
    await expect(page.locator('audio')).toHaveJSProperty('paused', true)
    // Native H.264 players can report zero while displaying a later frame.
    // The encoder checks that file directly against all three posters.
    if (src.endsWith('.mp4')) return
    // Compare actual decoded pixels, not just filenames. A later still or
    // different color matrix causes a jump when the player becomes visible.
    await page.locator(toggle).click()
    const difference = await clip.evaluate(async video => {
      const image = document.querySelector('.scenery img')
      const canvas = document.createElement('canvas')
      canvas.width = 160
      canvas.height = 90
      const ctx = canvas.getContext('2d', { willReadFrequently: true })
      const sample = element => {
        ctx.drawImage(element, 0, 0, canvas.width, canvas.height)
        return ctx.getImageData(0, 0, canvas.width, canvas.height).data
      }
      if (video.currentTime !== 0) {
        await new Promise(resolve => {
          video.addEventListener('seeked', resolve, { once: true })
          video.currentTime = 0
        })
      }
      const first = sample(video)
      const still = sample(image)
      return first.reduce((sum, value, i) => sum + Math.abs(value - still[i]), 0) / (first.length * .75)
    })
    expect(difference).toBeLessThan(4)
  })
}

test('a slow poster has priority and a resize keeps the same stream', async ({ page }) => {
  const pending = Promise.withResolvers()
  await page.route('**/hero/*.webp', async route => {
    await pending.promise
    await route.continue()
  })
  await page.setViewportSize({ width: 390, height: 844 })
  await page.goto('/', { waitUntil: 'domcontentloaded' })
  const image = page.locator(poster)
  const clip = page.locator(film)
  await expect(image).toHaveJSProperty('complete', false)
  await expect(clip).not.toHaveAttribute('src')
  pending.resolve()
  await expectPlaying(page)
  const original = await clip.evaluate(v => v.currentSrc)
  await page.setViewportSize({ width: 1440, height: 900 })
  await expect(image).toHaveJSProperty('naturalHeight', 1080)
  await expect(clip).toHaveJSProperty('currentSrc', original)
  await expectPlaying(page)
})

test('a native loop that pauses at frame zero resumes unless the viewer paused it', async ({ page }) => {
  await page.goto('/')
  const clip = page.locator(film)
  await expectPlaying(page)
  const rewind = () => clip.evaluate(video => new Promise(resolve => {
    video.pause()
    video.addEventListener('seeked', () => resolve(), { once: true })
    video.currentTime = 0
  }))
  await rewind()
  await expectPlaying(page)
  await page.locator(toggle).click()
  await rewind()
  await expect(clip).toHaveJSProperty('paused', true)
})

test('the background pauses offscreen and remembers manual pause independently of music', async ({ page }) => {
  await page.goto('/')
  const clip = page.locator(film)
  const button = page.locator(toggle)
  await expectPlaying(page)
  await page.locator('footer').evaluate(el => el.scrollIntoView({ behavior: 'instant' }))
  await expect(clip).toHaveJSProperty('paused', true)
  await page.locator('.hero').evaluate(el => el.scrollIntoView({ behavior: 'instant' }))
  await expectPlaying(page)
  await button.click()
  await expect(button).toHaveAccessibleName('Play background video')
  await expect(clip).toHaveJSProperty('paused', true)
  await expect(clip).toHaveCSS('opacity', '1')
  await expect(page.locator('audio')).toHaveJSProperty('paused', true)
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await expectPoster(page)
  await expect(button).toBeHidden()
  await page.emulateMedia({ reducedMotion: 'no-preference' })
  await expect(button).toBeVisible()
  await expect(clip).toHaveJSProperty('paused', true)
  await button.press('Space')
  await expectPlaying(page)
  await expect(page.locator('audio')).toHaveJSProperty('paused', true)
})

test('blocked autoplay keeps the poster and allows an explicit play gesture', async ({ page }) => {
  await page.addInitScript(() => {
    const play = HTMLVideoElement.prototype.play
    HTMLVideoElement.prototype.play = function () {
      HTMLVideoElement.prototype.play = play
      return Promise.reject(new DOMException('Autoplay blocked', 'NotAllowedError'))
    }
  })
  await page.goto('/')
  await expectPoster(page)
  await page.getByRole('button', { name: 'Play background video' }).click()
  await expectPlaying(page)
  await expect(page.locator('audio')).toHaveJSProperty('paused', true)
})

test('a missing movie leaves the first frame and download action available', async ({ page }) => {
  await page.addInitScript(() => {
    const play = HTMLVideoElement.prototype.play
    HTMLVideoElement.prototype.play = function () {
      this.src = this.src.replace('before-nightfall', 'missing')
      window.requestedMissingMovie = true
      return play.call(this)
    }
  })
  await page.goto('/')
  await page.waitForFunction(() => window.requestedMissingMovie)
  await expect(page.locator(film)).not.toHaveAttribute('src')
  await expectPoster(page)
  await expect(page.locator(toggle)).toBeHidden()
  await expect(page.getByRole('link', { name: 'Download game' })).toBeVisible()
})

test.describe('without JavaScript', () => {
  test.use({ javaScriptEnabled: false })
  test('the static page displays the poster and never requests a WebM', async ({ page }) => {
    const assets = []
    page.on('response', res => {
      if (res.url().includes('/hero/')) assets.push([res.status(), res.headers()['content-type']])
    })
    await page.goto('/')
    await expect(page.locator(poster)).toBeVisible()
    await expect(page.locator(toggle)).toBeHidden()
    await expect(page.locator(film)).not.toHaveAttribute('src')
    expect(assets).toEqual([[200, 'image/webp']])
  })
})

test('a browser without VP9 decoding selects just the silent MP4', async ({ page }) => {
  const h264 = await page.evaluate(() => document.createElement('video').canPlayType('video/mp4; codecs="avc1.4D401F"'))
  test.skip(!h264, 'This browser has no H.264 decoder')
  await page.addInitScript(() => Object.defineProperty(navigator, 'mediaCapabilities', { value: undefined }))
  const webms = []
  page.on('request', req => { if (req.url().endsWith('.webm')) webms.push(req.url()) })
  await page.goto('/')
  const clip = page.locator(film)
  await expectPlaying(page)
  const file = new URL('/hero/before-nightfall-v3-720.mp4', page.url()).href
  await expect(clip).toHaveJSProperty('currentSrc', file)
  await expect(clip).toHaveJSProperty('muted', true)
  await expect(clip).toHaveJSProperty('loop', true)
  expect(webms).toEqual([])
})

for (const preference of ['reduced motion', 'save data', 'no compatible codec']) {
  test(preference + ' keeps the poster without requesting video', async ({ browser }) => {
    const page = await browser.newPage({
      reducedMotion: preference === 'reduced motion' ? 'reduce' : 'no-preference',
    })
    const videos = []
    page.on('request', req => { if (/\.(webm|mp4)$/.test(req.url())) videos.push(req.url()) })
    if (preference === 'save data') {
      await page.addInitScript(() => Object.defineProperty(navigator, 'connection', { value: { saveData: true } }))
    }
    if (preference === 'no compatible codec') {
      await page.addInitScript(() => { HTMLVideoElement.prototype.canPlayType = () => '' })
    }
    await page.goto('/')
    await expectPoster(page)
    await expect(page.locator(toggle)).toBeHidden()
    await expect(page.locator(film)).not.toHaveAttribute('src')
    await expect(page.locator(film)).toHaveJSProperty('paused', true)
    expect(videos).toEqual([])
    if (preference === 'reduced motion') {
      await page.emulateMedia({ reducedMotion: 'no-preference' })
      await expectPlaying(page)
      await expect(page.locator(film)).toHaveAttribute('src', /\.(webm|mp4)$/)
    }
    await page.close()
  })
}
