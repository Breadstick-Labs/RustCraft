import { test, expect } from '@playwright/test'

// Use the real launch script on an insecure origin without exposing a
// network listener. Supply all HTTP fixture responses in this test.
test('plain HTTP explains how to find the local client before loading WebGPU', async ({ page }) => {
  const requests = []
  await page.route('http://game.invalid/**', route => {
    const path = new URL(route.request().url()).pathname
    requests.push(path)
    if (path === '/play/') return route.fulfill({ path: 'public/play/index.html', contentType: 'text/html' })
    if (path === '/play/launch.js') return route.fulfill({ path: 'public/play/launch.js', contentType: 'text/javascript' })
    return route.fulfill({ status: 204 })
  })
  await page.goto('http://game.invalid/play/')
  expect(await page.evaluate(() => window.isSecureContext)).toBe(false)
  await expect(page.getByRole('status')).toContainText('Couldn’t start')
  await expect(page.locator('main')).toContainText('HTTPS')
  await expect(page.locator('main')).toContainText('scripts/lan-browser.py')
  await expect(page.locator('main')).toContainText('RustCraft-web.tar.gz')
  await expect(page.getByRole('link', { name: 'Find the matching release' }))
    .toHaveAttribute('href', 'https://github.com/Breadstick-Labs/RustCraft/releases')
  expect(requests.some(path => path.startsWith('/play/engine/'))).toBe(false)
})
