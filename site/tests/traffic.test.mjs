import assert from 'node:assert/strict'
import test from 'node:test'
import worker from '../traffic.mjs'

test('traffic counters separate tagged and referred visits and skip previews', async () => {
  const counts = []
  const env = {
    ASSETS: { fetch: () => new Response('page') },
    TRAFFIC: { prepare: () => ({ bind: (...args) => ({ run: async () => counts.push(args) }) }) }
  }
  const visit = (path, headers) => worker.fetch(
    new Request('https://rustcraft.breadsticklabs.com' + path, { headers }),
    env, { waitUntil() {} })
  await visit('/?utm_source=reddit')
  await visit('/play/', { referer: 'https://old.reddit.com/r/test' })
  await visit('/', { referer: 'https://notreddit.com' })
  await visit('/', { 'user-agent': 'redditbot' })
  await visit('/play/', { 'sec-purpose': 'prefetch' })
  await visit('/style.css')
  assert.deepEqual(counts, [['/', 'reddit'], ['/play/', 'reddit'], ['/', 'other']])
})
