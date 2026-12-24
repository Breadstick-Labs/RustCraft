import { test, expect } from '@playwright/test'
import { existsSync } from 'node:fs'
import { workspaceTag } from '../../scripts/release.mjs'

const origin = new URL(process.env.RUSTCRAFT_SITE_URL || 'https://rustcraft.breadsticklabs.com').origin
const paths = ['/']
if (process.env.RUSTCRAFT_TEST_URL || existsSync('dist/play/engine/rustcraft_bg.wasm')) paths.push('/play/')

// Preview clients need the metadata before any scripts or the game engine run.
test.use({ javaScriptEnabled: false })

for (const path of paths) {
  test('share metadata and image are available without JavaScript on ' + path, async ({ page, request }) => {
    const response = await page.goto(path)
    expect(response.status()).toBe(200)
    expect(await response.text()).not.toMatch(/{{\w+}}/)
    const url = origin + path
    const tags = await page.locator('head meta').evaluateAll(nodes =>
      Object.fromEntries(nodes.map(node => [node.name || node.getAttribute('property'), node.content])))
    await expect(page.locator('link[rel=canonical]')).toHaveAttribute('href', url)
    await expect(page.locator('link[rel=apple-touch-icon]')).toHaveAttribute('href', '/icon.png')
    expect(tags.robots).toContain('max-image-preview:large')
    expect(tags['og:url']).toBe(url)
    expect(tags['og:site_name']).toBe('RustCraft')
    expect(tags['og:title']).toContain(path === '/' ? 'RustCraft' : 'Play RustCraft')
    if (path === '/play/') {
      await expect(page.locator('h1')).toHaveText(tags['og:title'])
      await expect(page.getByText(/Enable JavaScript/)).toBeVisible()
    }
    expect(tags['og:description']).toBe(tags.description)
    expect(tags.description.length).toBeGreaterThan(100)
    expect(tags['twitter:card']).toBe('summary_large_image')
    for (const key of ['title', 'description', 'image', 'image:alt']) {
      expect(tags['twitter:' + key]).toBe(tags['og:' + key])
    }

    const file = path === '/' ? '/share/rustcraft-ridge-150-v3.jpg' : '/share/rustcraft-porch-150-v3.jpg'
    expect(tags['og:image']).toBe(origin + file)
    expect(tags['og:image:secure_url']).toBe(tags['og:image'])
    expect(tags['og:image:alt']).toMatch(/RustCraft/)
    const card = await request.get(file, { maxRedirects: 0 })
    expect(card.status()).toBe(200)
    expect(card.headers()['content-type']).toBe('image/jpeg')
    expect(tags['og:image:type']).toBe('image/jpeg')
    const json = JSON.parse(await page.locator('script[type="application/ld+json"]').textContent())
    expect(json).toMatchObject({
      '@context': 'https://schema.org', '@type': 'WebPage', url,
      primaryImageOfPage: { url: origin + file },
      mainEntity: { '@type': 'VideoGame', name: 'RustCraft', softwareVersion: workspaceTag().slice(1) },
    })
    if (paths.includes('/play/')) expect(json.mainEntity.potentialAction.target).toBe(origin + '/play/')
    else expect(json.mainEntity.potentialAction).toBeUndefined()

    await page.goto(file)
    const size = await page.locator('img').evaluate(img => [img.naturalWidth, img.naturalHeight])
    expect(size).toEqual([1200, 630])
    expect(size).toEqual([Number(tags['og:image:width']), Number(tags['og:image:height'])])
  })
}

test('robots advertises only published pages through the sitemap and errors stay out of search', async ({ page, request }) => {
  const robots = await request.get('/robots.txt')
  expect(robots.status()).toBe(200)
  expect(await robots.text()).toContain('Sitemap: ' + origin + '/sitemap.xml')
  const map = await request.get('/sitemap.xml')
  expect(map.status()).toBe(200)
  expect(map.headers()['content-type']).toContain('xml')
  const locations = await page.evaluate(xml => {
    const doc = new DOMParser().parseFromString(xml, 'application/xml')
    return Array.from(doc.querySelectorAll('urlset > url > loc'), loc => loc.textContent)
  }, await map.text())
  expect(locations).toEqual(paths.map(path => origin + path))
  const missing = await page.goto('/missing-page')
  expect(missing.status()).toBe(404)
  await expect(page.locator('meta[name=robots]')).toHaveAttribute('content', 'noindex')
})
