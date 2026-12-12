import { test, expect } from '@playwright/test'
import { archives, server, sums, workspaceTag } from '../../scripts/release.mjs'

test('Worker serves the site, security headers, assets and custom 404', async ({ page, request }) => {
  const errors = []
  page.on('pageerror', error => errors.push(error.message))
  page.on('console', message => { if (message.type() === 'error') errors.push(message.text()) })
  const response = await page.goto('/')
  expect(response.headers()['content-security-policy']).toContain("frame-ancestors 'none'")
  expect(response.headers()['x-content-type-options']).toBe('nosniff')
  const missing = await request.get('/no-such-trail')
  expect(missing.status()).toBe(404)
  expect(await missing.text()).toContain('Return to RustCraft')
  expect((await request.get('/.env')).status()).toBe(404)
  // Hidden, lazy thumbnails may remain unloaded until the player scrolls the reel.
  // Decode each asset independently of the gallery's current layout.
  await page.locator('img[src]').evaluateAll(images => Promise.all(images.map(img => {
    const asset = new Image()
    asset.src = img.src
    return asset.decode()
  })))
  await page.evaluate(() => document.fonts.ready)
  expect(errors).toEqual([])
})

test('all downloads are from one native release even without scripts', async ({ browser }) => {
  const page = await browser.newPage({ javaScriptEnabled: false })
  await page.goto('/')
  const tag = process.env.RUSTCRAFT_TAG || workspaceTag()
  const repo = process.env.GITHUB_REPOSITORY ?? 'Breadstick-Labs/RustCraft'
  const prefix = 'https://github.com/' + repo + '/releases/download/' + tag + '/'
  const expected = [...archives, sums, server]
  await expect(page.locator('.version')).toHaveText('Version ' + tag.slice(1))
  await expect(page.locator('.version')).toHaveAttribute('href', 'https://github.com/' + repo + '/releases/tag/' + tag)
  const files = await page.locator('a[href*="/releases/download/"]').evaluateAll(links => links.map(a => a.href))
  expect(files.sort()).toEqual(expected.map(name => prefix + name).sort())
  await expect(page.locator('.notice')).toHaveCount(process.env.RUSTCRAFT_PRIVATE === 'true' ? 1 : 0)
  await expect(page.locator('.reel a:visible')).toHaveCount(5)
  await expect(page.locator('#music')).toBeHidden()
  await page.close()
})

for (const [width, columns] of [[320, 1], [390, 1], [768, 2], [1024, 3], [1440, 3]]) {
  test('gallery, navigation and clipboard at ' + width, async ({ page, context }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write'])
    await page.setViewportSize({ width, height: 900 })
    await page.emulateMedia({ reducedMotion: 'reduce' })
    await page.goto('/')
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width)
    const visible = page.locator('.reel a:visible')
    await expect(visible).toHaveCount(columns)
    await page.locator('h1').click()
    await expect(page.locator('#music')).toHaveAttribute('aria-pressed', 'true')
    await expect(page.locator('video')).toBeHidden()
    await expect(page.locator('video')).toHaveJSProperty('paused', true)
    await page.getByLabel('Next screenshot').click()
    await expect(visible.first()).toContainText('Build a shelter')
    await visible.first().click()
    await expect(page.getByRole('dialog')).toBeVisible()
    await page.keyboard.press('ArrowRight')
    await expect(page.locator('#caption')).toHaveText('Meet the wildlife')
    await page.keyboard.press('Escape')
    await expect(page.getByRole('dialog')).toBeHidden()
    await expect(visible.first()).toBeFocused()
    await page.getByRole('link', { name: 'Download game' }).click()
    await expect(page.locator('#windows')).toBeInViewport()
    await page.getByRole('link', { name: 'Host a server' }).click()
    const button = page.getByRole('button', { name: /Copy docker compose up/ })
    await button.click()
    await expect(button).toHaveText('Copied')
    const command = await page.locator('.command code').first().textContent()
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(command)
  })
}

test('the viewer loads all five screenshots, including offscreen ones, and wraps', async ({ page }) => {
  await page.goto('/')
  const labels = [
    { src: '/builder.webp', caption: 'Explore the Overworld' },
    { src: '/cabin.webp', caption: 'Build a shelter' },
    { src: '/meadow.webp', caption: 'Meet the wildlife' },
    { src: '/interior.webp', caption: 'Smelt your first ore' },
    { src: '/outfit.webp', caption: 'Gear up for nightfall' },
  ]
  await page.locator('.reel a:visible').first().click()
  await expect(page.locator('dialog video')).toBeVisible()
  await expect(page.locator('dialog video')).toHaveJSProperty('controls', true)
  const picture = page.getByRole('dialog').getByRole('img')
  for (const shot of labels) {
    await expect(page.locator('#caption')).toHaveText(shot.caption)
    await expect(picture).toHaveJSProperty('src', new URL(shot.src, page.url()).href)
    await picture.evaluate(image => image.decode())
    await page.getByRole('button', { name: 'Next image' }).click()
  }
  await expect(page.locator('#caption')).toHaveText(labels[0].caption)
})

test('the music toggle works as the first gesture and pauses again', async ({ page }) => {
  await page.goto('/')
  const toggle = page.getByRole('button', { name: 'Copper Lake title music' })
  await expect(toggle).toHaveAttribute('aria-pressed', 'false')
  await toggle.click()
  await expect.poll(() => page.locator('audio').evaluate(audio => audio.currentTime)).toBeGreaterThan(0)
  await toggle.click()
  await expect(toggle).toHaveAttribute('aria-pressed', 'false')
})

for (const gesture of ['mouse', 'key', 'touch']) {
  test('first ' + gesture + ' gesture starts Copper Lake and respects a later pause', async ({ browser }) => {
    const page = await browser.newPage({ hasTouch: true })
    await page.goto('/')
    const toggle = page.locator('#music')
    await expect(toggle).toHaveAttribute('aria-pressed', 'false')
    if (gesture === 'key') await page.keyboard.press('Tab')
    else if (gesture === 'touch') await page.locator('h1').tap()
    else await page.locator('h1').click()
    await expect.poll(() => page.locator('audio').evaluate(audio => audio.currentTime)).toBeGreaterThan(0)
    await expect(toggle).toHaveAttribute('aria-pressed', 'true')
    await expect(page.locator('.hero')).toHaveClass(/playing/)
    const movie = page.locator('#demo video')
    await expect(movie).toBeVisible()
    await expect.poll(() => movie.evaluate(media => media.currentTime)).toBeGreaterThan(0)
    await toggle.click()
    await expect(toggle).toHaveAttribute('aria-pressed', 'false')
    await page.locator('h1').click()
    await expect(toggle).toHaveAttribute('aria-pressed', 'false')
    await expect(page.locator('.hero')).not.toHaveClass(/playing/)
    await expect(movie).toHaveJSProperty('paused', true)
    await page.close()
  })
}
