import assert from 'node:assert/strict'
import test from 'node:test'
import { verifyPage, verifyEngine } from '../scripts/verify-deployment.mjs'

const headers = {
  'content-security-policy': "default-src 'none'; connect-src 'self' wss: ws://127.0.0.1:*; frame-ancestors 'none'",
  'x-content-type-options': 'nosniff',
}
const current = '<a href="/releases/download/current/compose.yaml">Server</a>'

test('publication requires the exact release page from the Worker', async () => {
  await verifyPage(new Response(current, { headers }), current)
  const stale = current.replace('current', 'previous')
  await assert.rejects(verifyPage(new Response(stale, { headers }), current), /differs/)
  await assert.rejects(verifyPage(new Response(current, { status: 503, headers }), current), /503/)
})

test('publication fails if a required security header is missing', async () => {
  for (const name of Object.keys(headers)) {
    const incomplete = new Headers(headers)
    incomplete.delete(name)
    await assert.rejects(verifyPage(new Response(current, { headers: incomplete }), current), /security headers/)
  }
  const blocked = new Headers(headers)
  blocked.set('content-security-policy', "default-src 'none'; connect-src 'self'; frame-ancestors 'none'")
  await assert.rejects(verifyPage(new Response(current, { headers: blocked }), current), /security headers/)
})

test('deployment verifies the actual WebAssembly binary and its content type', async () => {
  const expected = Buffer.from([0, 97, 115, 109])
  const headers = { 'content-type': 'application/wasm' }
  await verifyEngine(new Response(expected, { headers }), expected)
  await assert.rejects(verifyEngine(new Response('old', { headers }), expected), /differs/)
  await assert.rejects(verifyEngine(new Response(expected), expected), /wrong type/)
})
