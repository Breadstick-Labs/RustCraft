import assert from 'node:assert/strict'
import test from 'node:test'
import { metadata } from '../scripts/metadata.mjs'

const details = {
  github: 'https://github.com/Breadstick-Labs/RustCraft',
  version: '1.2.1',
  site: 'https://game.example.org/',
}

test('a build without the engine only advertises the desktop downloads', () => {
  const { home, play, sitemap, robots } = metadata({ ...details, playable: false })
  assert.equal(play, null)
  assert.doesNotMatch(home, /browser|PlayAction|\/play\//i)
  assert.match(home, /Windows, macOS and Linux/)
  assert.deepEqual(Array.from(sitemap.matchAll(/<loc>([^<]+)<\/loc>/g), m => m[1]), [details.site])
  assert.ok(robots.includes('Sitemap: ' + details.site + 'sitemap.xml'))
})

test('a custom HTTPS origin applies to every page, image, play action and discovery file', () => {
  const result = metadata({ ...details, playable: true })
  assert.deepEqual(metadata({ ...details, playable: true, site: details.site.slice(0, -1) }), result)
  assert.doesNotMatch(JSON.stringify(result), /workers\.dev|localhost/)
  for (const [head, path] of [[result.home, ''], [result.play, 'play/']]) {
    assert.ok(head.includes('rel="canonical" href="' + details.site + path + '"'))
    assert.ok(head.includes('property="og:image" content="' + details.site + 'share/'))
    assert.ok(head.includes('"target":"' + details.site + 'play/"'))
    assert.ok(result.sitemap.includes('<loc>' + details.site + path + '</loc>'))
  }
})

test('rejects insecure and non-origin site URLs before writing the HTML', () => {
  for (const site of ['http://example.org', 'https://user@example.org', 'https://example.org/path',
    'https://example.org?x=1', 'https://example.org#fragment']) {
    assert.throws(() => metadata({ ...details, site }), /RUSTCRAFT_SITE_URL/)
  }
})
