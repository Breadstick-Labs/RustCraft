import { test, expect } from '@playwright/test'
import { archives, tools, studio, server, sums, workspaceTag } from '../../scripts/release.mjs'

test('Worker serves the site, security headers, assets and custom 404', async ({ page, request }) => {
  const errors = []
  page.on('pageerror', error => errors.push(error.message))
  page.on('console', message => { if (message.type() === 'error') errors.push(message.text()) })
  const response = await page.goto('/')
  expect(response.headers()['content-security-policy']).toContain("frame-ancestors 'none'")
  expect(response.headers()['content-security-policy']).toContain("connect-src 'self' wss: ws://127.0.0.1:*")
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
  const expected = [...archives, ...tools, ...studio, sums, server]
  await expect(page.locator('.version')).toHaveText('Version ' + tag.slice(1))
  await expect(page.locator('.version')).toHaveAttribute('href', 'https://github.com/' + repo + '/releases/tag/' + tag)
  await expect(page.locator('#screenshots a[href*="/docs/"]')).toHaveCount(0)
  await expect(page.locator('#screenshots .clip:visible')).toHaveCount(0)
  await expect(page.locator('#tools a')).toHaveCount(4)
  const section = page.getByRole('region', { name: 'RustCraft Studio' })
  await page.getByRole('navigation', { name: 'Main' }).getByRole('link', { name: 'Studio' }).click()
  await expect(section).toBeInViewport()
  await expect(section).toContainText('Optional download · Version ' + tag.slice(1))
  await expect(section).toContainText('Studio runs without the game')
  const icon = section.locator('h2 img')
  await expect(icon).toHaveAttribute('src', '/studio.png')
  await expect(icon).toHaveAttribute('alt', '')
  await expect(icon).toBeVisible()
  await section.getByText('Scripts and video export').click()
  await expect(section).toContainText('Export PNG frames directly')
  await expect(section).toContainText('Actors')
  await expect(section).toContainText('.shot scripts')
  await expect(section).toContainText('--mcp')
  for (const [i, platform] of ['Windows x64', 'macOS Apple silicon', 'macOS Intel', 'Linux x64'].entries()) {
    const link = section.getByRole('link', { name: 'Download RustCraft Studio for ' + platform })
    await expect(link).toHaveAttribute('href', prefix + studio[i])
    await expect(link).toBeVisible()
  }
  const docs = 'https://github.com/' + repo + '/blob/' + tag + '/docs/'
  await expect(section.getByRole('link', { name: /Studio guide/ })).toHaveAttribute('href', docs + 'item-studio.md')
  await expect(section.getByRole('link', { name: /Write a script/ })).toHaveAttribute('href', docs + 'shot-scripting.md')
  await expect(section.getByRole('link', { name: /WebM or MP4/ })).toHaveAttribute('href', docs + 'studio-video.md')
  await expect(section.getByRole('link', { name: /built-in MCP server/ })).toHaveAttribute('href', docs + 'studio-agents.md')
  await expect(page.locator('#download .downloads a')).toHaveCount(4)
  const files = await page.locator('a[href*="/releases/download/"]').evaluateAll(links => links.map(a => a.href))
  expect(files.sort()).toEqual(expected.map(name => prefix + name).sort())
  const notices = process.env.RUSTCRAFT_PRIVATE === 'true' ? 1 : 0
  await expect(page.locator('#download .notice')).toHaveCount(notices)
  await expect(section.locator('.notice')).toHaveCount(notices)
  const image = 'ghcr.io/' + repo.split('/')[0].toLowerCase() + '/rustcraft-server:' + tag.slice(1)
  await expect(page.locator('#run-command')).toBeHidden()
  await page.locator('#dedicated > summary').click()
  await expect(page.locator('.methods details[open] summary')).toHaveText('Pull and run directly')
  await expect(page.locator('.methods details[open] .command code')).toHaveText([
    'docker pull ' + image,
    'docker run -dit --name rustcraft --stop-timeout 45 -v rustcraft-world:/data -p 127.0.0.1:45210:45210/udp -p 127.0.0.1:45211:45211/tcp ' + image,
    'docker exec rustcraft cat /data/join-code',
  ])
  await page.getByText('Use Docker Compose', { exact: true }).click()
  await expect(page.getByRole('link', { name: 'compose.yaml' })).toBeVisible()
  await expect(page.locator('.methods details[open] .command code')).toHaveText([
    'docker compose up -d --wait', 'docker compose exec server cat /data/join-code',
  ])
  await expect(page.locator('.reel a:visible')).toHaveCount(8)
  await expect(page.locator('#music')).toBeHidden()
  await expect(page.locator('a[href="#music"]')).toBeHidden()
  await page.close()
})

test('the standalone tools link reveals the platform downloads without starting music', async ({ page }) => {
  await page.goto('/')
  await page.getByRole('link', { name: 'Server and agent tools ↓' }).click()
  await expect(page.locator('#tools a:visible')).toHaveCount(4)
  await expect(page.locator('audio')).toHaveJSProperty('paused', true)
  await page.reload()
  await expect(page.locator('#tools a:visible')).toHaveCount(4)
  await page.locator('#tools summary').click()
  await page.getByRole('link', { name: 'Server and agent tools ↓' }).click()
  await expect(page.locator('#tools a:visible')).toHaveCount(4)
})

test('server settings download provides safe defaults and the WSS options', async ({ page, request }) => {
  await page.goto('/#server')
  await page.locator('#dedicated > summary').click()
  const template = page.getByRole('link', { name: /Settings template/ })
  await expect(template).toHaveAttribute('download', 'server.env')
  const settings = await request.get(await template.getAttribute('href'))
  expect(settings.ok()).toBeTruthy()
  const text = await settings.text()
  expect(text.match(/^RUSTCRAFT_.*$/gm)).toEqual(['RUSTCRAFT_NAME=My world', 'RUSTCRAFT_CAPACITY=8'])
  expect(text).toContain('# RUSTCRAFT_WEB_TLS_CERT=/config/fullchain.pem')
  expect(text).toContain('# RUSTCRAFT_WEB_TLS_KEY=/config/privkey.pem')
  expect(text).toContain('# RUSTCRAFT_JOIN_CODE_FILE=/config/invite')
  await expect(page.locator('#server .join')).toContainText('ws://127.0.0.1:45211')
})

for (const [width, columns] of [[320, 1], [390, 1], [768, 2], [1024, 3], [1440, 3]]) {
  test('gallery, navigation and clipboard at ' + width, async ({ page, context }) => {
    await context.grantPermissions(['clipboard-read', 'clipboard-write'])
    await page.setViewportSize({ width, height: 900 })
    await page.emulateMedia({ reducedMotion: 'reduce' })
    await page.goto('/')
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width)
    await page.locator('#sound').click()
    await page.locator('#music').scrollIntoViewIfNeeded()
    await expect(page.locator('#music')).toBeInViewport()
    await expect(page.locator('#play')).toBeInViewport()
    await expect(page.locator('#march')).toHaveAccessibleName('Play parade')
    await page.locator('#play').press('Escape')
    await expect(page.locator('#sound')).toBeFocused()
    const visible = page.locator('.reel a:visible')
    await expect(visible).toHaveCount(columns)
    for (const card of await visible.all()) {
      await expect(card.getByRole('heading')).toBeVisible()
      await expect(card.locator('p')).toBeVisible()
      expect(await card.evaluate(el => {
        const img = el.querySelector('img')
        const box = img.getBoundingClientRect()
        return Math.abs(box.height - box.width * 9 / 16) < 1 &&
          [el, ...el.children].every(node => node.scrollWidth <= node.clientWidth + 1)
      })).toBe(true)
    }
    await expect(page.locator('audio')).toHaveJSProperty('paused', true)
    await expect(page.locator('.reel video')).toHaveCount(0)
    await page.getByLabel('Next screenshot').click()
    await expect(visible.first()).toContainText('Somewhere to call home')
    await visible.first().click()
    await expect(page.getByRole('dialog')).toBeVisible()
    await expect(page.locator('dialog video')).toHaveJSProperty('paused', true)
    await page.keyboard.press('ArrowRight')
    await expect(page.locator('#caption')).toHaveText('Something glitters below')
    await page.keyboard.press('Escape')
    await expect(page.getByRole('dialog')).toBeHidden()
    await expect(visible.first()).toBeFocused()
    await page.getByRole('link', { name: 'Download game' }).click()
    await expect(page.locator('#windows')).toBeInViewport()
    await page.getByRole('link', { name: 'RustCraft Studio ↓' }).click()
    await expect(page.locator('#studio-title')).toBeInViewport()
    await expect(page.getByRole('link', { name: /Download RustCraft Studio for Windows/ })).toBeInViewport()
    await expect(page.locator('audio')).toHaveJSProperty('paused', true)
    await page.getByRole('link', { name: 'Play with friends' }).click()
    await expect(page.locator('#run-command')).toBeHidden()
    await page.locator('summary').filter({ hasText: 'Join friends' }).click()
    await expect(page.getByText('Find LAN games')).toBeVisible()
    await page.locator('summary').filter({ hasText: 'Host a game' }).click()
    await expect(page.getByText('Host game', { exact: true })).toBeVisible()
    await page.locator('#dedicated > summary').click()
    const run = page.getByRole('button', { name: /Copy docker run/ })
    const settings = page.getByRole('checkbox', { name: /Load settings from server.env/ })
    await settings.check()
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width)
    await expect(run).toHaveAccessibleName(/--env-file server.env ghcr.io/)
    await run.click()
    await expect(run).toHaveText('Copied')
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(await page.locator('.command code').nth(1).textContent())
    await settings.uncheck()
    await expect(page.locator('#run-command code')).not.toContainText('--env-file')
    await page.getByText('Use Docker Compose', { exact: true }).press('Enter')
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width)
    const button = page.getByRole('button', { name: /Copy docker compose up/ })
    await button.click()
    await expect(button).toHaveText('Copied')
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('docker compose up -d --wait')
  })
}

test('the viewer loads all eight screenshots, including offscreen ones, and wraps', async ({ page }) => {
  await page.goto('/')
  const labels = [
    { src: '/gallery/chicks-v3.webp', caption: 'A growing family' },
    { src: '/gallery/homestead-v3.webp', caption: 'Somewhere to call home' },
    { src: '/gallery/ore-v3.webp', caption: 'Something glitters below' },
    { src: '/gallery/supper-v3.webp', caption: 'Dinner by the fire' },
    { src: '/gallery/rest.webp', caption: 'A quiet night' },
    { src: '/gallery/ravine.webp', caption: 'The long way across' },
    { src: '/gallery/wheat.webp', caption: 'Fields of gold' },
    { src: '/gallery/portal.webp', caption: 'Into the unknown' },
  ]
  await expect(page.locator('#current')).toHaveText('01 / 08')
  await page.locator('.reel a:visible').first().click()
  await expect(page.locator('dialog video')).toBeVisible()
  await expect(page.locator('dialog video')).toHaveJSProperty('controls', true)
  const picture = page.getByRole('dialog').getByRole('img')
  for (const shot of labels) {
    await expect(page.locator('#caption')).toHaveText(shot.caption)
    const movie = page.locator('dialog video')
    if (labels.indexOf(shot) < 4) {
      await expect(movie).toHaveJSProperty('muted', true)
      await expect(movie).toHaveAttribute('src', shot.src.replace('.webp', '.webm'))
      await expect.poll(() => movie.evaluate(video => video.currentTime)).toBeGreaterThan(0)
    } else await expect(movie).toHaveCount(0)
    await expect(page.locator('audio')).toHaveJSProperty('paused', true)
    await expect(picture).toHaveJSProperty('src', new URL(shot.src, page.url()).href)
    await picture.evaluate(image => image.decode())
    const thumbnail = page.locator('.reel img[src="' + shot.src + '"]')
    const [width, height] = await thumbnail.evaluate(img => [
      Number(img.getAttribute('width')), Number(img.getAttribute('height')),
    ])
    await expect(picture).toHaveJSProperty('naturalWidth', width)
    await expect(picture).toHaveJSProperty('naturalHeight', height)
    const alt = await thumbnail.getAttribute('alt')
    expect(alt.length).toBeGreaterThan(30)
    await expect(picture).toHaveAttribute('alt', alt)
    await expect(thumbnail).toHaveAttribute('loading', 'lazy')
    await page.getByRole('button', { name: 'Next image' }).click()
  }
  await expect(page.locator('#caption')).toHaveText(labels[0].caption)
})

test('the soundtrack loads on demand and keeps playing while browsing and changing sides', async ({ page }) => {
  const requests = []
  page.on('request', request => {
    if (request.url().endsWith('.mp3')) requests.push(request.url())
  })
  await page.goto('/')
  await page.locator('#sound').click()
  const audio = page.locator('audio')
  const sideA = page.getByRole('button', { name: /Side A Copper Lake/i })
  const sideB = page.getByRole('button', { name: /Side B Gameplay Theme/i })
  await expect(sideA).toHaveAttribute('aria-pressed', 'true')
  await expect(audio).toHaveJSProperty('paused', true)
  expect(requests).toEqual([])
  await page.getByRole('button', { name: 'Play', exact: true }).click()
  await expect.poll(() => audio.evaluate(a => a.currentTime)).toBeGreaterThan(0)
  expect(requests[0]).toMatch(/\/copper-lake\.mp3$/)
  await expect(page.locator('#duration')).toHaveText('0:51')
  await page.locator('#server').scrollIntoViewIfNeeded()
  await expect(audio).toHaveJSProperty('paused', false)
  await sideB.click()
  await expect(sideA).toHaveAttribute('aria-pressed', 'false')
  await expect(sideB).toHaveAttribute('aria-pressed', 'true')
  await expect(page.locator('#duration')).toHaveText('0:12')
  await expect(page.locator('#music')).toHaveClass('playing')
  expect(requests[1]).toMatch(/\/gameplay\.mp3$/)
  await expect(page.locator('#sound')).toHaveClass(/playing/)
  expect(await audio.evaluate(a => {
    a.currentTime = a.duration - 0.25
    return a.currentTime
  })).toBeGreaterThan(11)
  await expect.poll(() => audio.evaluate(a => a.currentTime)).toBeLessThan(2)
  await page.getByRole('button', { name: 'Pause', exact: true }).click()
  await expect(audio).toHaveJSProperty('paused', true)
  await sideA.click()
  await expect(audio).toHaveJSProperty('currentTime', 0)
  await expect(audio).toHaveJSProperty('paused', true)
  await expect(page.locator('#duration')).toHaveText('0:51')
})

test('keyboard controls seek, adjust volume and mute with reduced motion', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.goto('/')
  await page.locator('#sound').click()
  const audio = page.locator('audio')
  await page.getByRole('button', { name: /Gameplay Theme/ }).press('Enter')
  await page.locator('#play').press('Space')
  await expect(page.locator('#music')).toHaveClass('playing')
  await expect(page.locator('#march')).toHaveAccessibleName('Play parade')
  const seek = page.getByRole('slider', { name: 'Seek' })
  // Home only fires input if the slider has moved off zero. Otherwise
  // the final timeupdate from pausing can move it before PageUp.
  await expect(seek).not.toHaveValue('0')
  await page.locator('#play').press('Space')
  await expect(audio).toHaveJSProperty('paused', true)
  await seek.press('Home')
  await expect(audio).toHaveJSProperty('currentTime', 0)
  await seek.press('PageUp')
  await expect(seek).toHaveAttribute('aria-valuetext', '0:01')
  expect(await audio.evaluate(a => a.currentTime)).toBeCloseTo(1.2, 1)
  await page.getByRole('slider', { name: 'Volume' }).press('ArrowLeft')
  await expect(audio).toHaveJSProperty('volume', 0.99)
  await page.getByRole('button', { name: 'Mute', exact: true }).press('Space')
  await expect(audio).toHaveJSProperty('muted', true)
  await page.getByRole('button', { name: 'Unmute' }).press('Space')
  await expect(audio).toHaveJSProperty('muted', false)
  await expect(audio).toHaveJSProperty('volume', 0.99)
})

test('a failed audio request leaves playback retryable', async ({ page }) => {
  await page.route('**/copper-lake.mp3', route => route.abort(), { times: 1 })
  await page.goto('/')
  await page.locator('#sound').click()
  await page.locator('#play').click()
  await expect(page.getByRole('status')).toContainText('Music unavailable')
  await expect(page.locator('#play')).toHaveText('Play')
  await page.locator('#play').click()
  await expect(page.locator('#music')).toHaveClass('playing')
  await expect(page.getByRole('status')).toBeEmpty()
})

test('switching sides while a track loads cancels the old request', async ({ page }) => {
  const pending = Promise.withResolvers()
  await page.route('**/copper-lake.mp3', async route => {
    await pending.promise
    await route.abort()
  })
  await page.goto('/')
  await page.locator('#sound').click()
  const started = page.waitForRequest('**/copper-lake.mp3')
  await page.locator('#play').click()
  await started
  await expect(page.locator('#play')).toHaveText('Cancel')
  await page.getByRole('button', { name: /Gameplay Theme/ }).click()
  pending.resolve()
  await expect(page.locator('#music')).toHaveClass('playing')
  await expect(page.locator('#duration')).toHaveText('0:12')
  await expect(page.getByRole('status')).toBeEmpty()
})

for (const gesture of ['mouse', 'key', 'touch']) {
  test('music stays silent after ' + gesture + ' gestures until Play', async ({ browser }) => {
    const page = await browser.newPage({ hasTouch: true })
    const tracks = []
    page.on('request', req => { if (req.url().endsWith('.mp3')) tracks.push(req.url()) })
    await page.goto('/')
    if (gesture === 'key') {
      await page.keyboard.press('Tab')
      await page.keyboard.press('Space')
    } else if (gesture === 'touch') await page.locator('.brand').tap()
    else await page.locator('h1').click()
    await page.locator('#sound').click()
    await page.locator('.reel a:visible').first().click()
    await page.keyboard.press('Escape')
    await page.getByRole('button', { name: /Gameplay Theme/ }).click()
    await page.getByLabel('Volume').press('ArrowLeft')
    const toggle = page.locator('#play')
    const audio = page.locator('audio')
    await expect(toggle).toHaveText('Play')
    await expect(audio).toHaveJSProperty('paused', true)
    expect(tracks).toEqual([])
    await toggle.click()
    await expect.poll(() => audio.evaluate(el => el.currentTime)).toBeGreaterThan(0)
    expect(tracks[0]).toMatch(/gameplay[.]mp3$/)
    await toggle.click()
    await page.locator('h1').click()
    await expect(toggle).toHaveText('Play')
    await expect(audio).toHaveJSProperty('paused', true)
    await page.close()
  })
}

test('failed gallery playback leaves the still and closes cleanly', async ({ page }) => {
  await page.route('**/gallery/chicks-v3.webm', route => route.abort())
  await page.goto('/')
  await page.locator('.reel a:visible').first().click()
  await expect(page.locator('dialog img')).toBeVisible()
  await expect(page.locator('dialog video')).toHaveCount(0)
  await page.keyboard.press('Escape')
  await expect(page.locator('dialog')).toBeHidden()
})

test('the parade moves, pauses independently and honors motion changes', async ({ page }) => {
  await page.goto('/')
  const canvas = page.locator('#parade canvas')
  await canvas.scrollIntoViewIfNeeded()
  await expect(canvas).toHaveClass('ready')
  const frames = () => page.evaluate(async () => {
    for (let i = 0; i < 5; i++) await new Promise(requestAnimationFrame)
  })
  const snapshot = () => canvas.evaluate(c => c.toDataURL())
  const start = await snapshot()
  await expect.poll(async () => (await snapshot()) !== start).toBe(true)
  await page.locator('footer').scrollIntoViewIfNeeded()
  await expect(canvas).not.toBeInViewport()
  await frames()
  const offscreen = await snapshot()
  await frames()
  expect((await snapshot()) === offscreen).toBe(true)
  await canvas.scrollIntoViewIfNeeded()
  await expect.poll(async () => (await snapshot()) !== offscreen).toBe(true)
  await page.getByRole('button', { name: 'Pause parade' }).click()
  const paused = await snapshot()
  await page.locator('#sound').click()
  await expect(page.locator('audio')).toHaveJSProperty('paused', true)
  expect(await snapshot()).toEqual(paused)
  await page.getByRole('button', { name: 'Play parade' }).click()
  await expect.poll(async () => (await snapshot()) !== paused).toBe(true)
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await expect(page.locator('#march')).toHaveAccessibleName('Play parade')
})

test('a missing sprite sheet leaves the still and soundtrack available', async ({ page }) => {
  await page.route('**/parade.webp', route => route.abort())
  await page.goto('/')
  await page.locator('#sound').click()
  await expect(page.locator('#play')).toBeVisible()
  await expect(page.locator('#march')).toBeHidden()
  await expect(page.locator('#parade canvas')).toHaveCSS('background-image', /parade-still/)
})
