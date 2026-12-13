import { readFile } from 'node:fs/promises'
import { setTimeout as delay } from 'node:timers/promises'
import { pathToFileURL } from 'node:url'

export async function verifyPage(response, expected) {
  if (response.status !== 200) throw Error('Unexpected HTTP status ' + response.status)
  const policy = response.headers.get('content-security-policy') || ''
  if (!policy.includes("frame-ancestors 'none'") ||
      !/\bconnect-src\s+[^;]*\bwss:(?=\s|;|$)/.test(policy) ||
      response.headers.get('x-content-type-options') !== 'nosniff') {
    throw Error('Missing security headers')
  }
  if (await response.text() !== expected) throw Error('Live HTML differs from the built release')
}

export async function verifyEngine(response, expected) {
  if (response.status !== 200 || response.headers.get('content-type')?.split(';')[0] !== 'application/wasm') {
    throw Error('Browser engine unavailable or served with the wrong type')
  }
  if (!expected.equals(Buffer.from(await response.arrayBuffer()))) throw Error('Live WebAssembly differs from the release')
}

async function checkDeployment(site) {
  if (!/^https:\/\/[a-z0-9-]+\.[a-z0-9-]+\.workers\.dev\/?$/.test(site)) {
    throw Error('Set RUSTCRAFT_SITE_URL to the public workers.dev origin')
  }
  const expected = await readFile('dist/index.html', 'utf8')
  const settings = await readFile('dist/server.env.example', 'utf8')
  const launch = await readFile('dist/play/index.html', 'utf8')
  const engine = await readFile('dist/play/engine/rustcraft_bg.wasm')
  const get = path => fetch(new URL(path, site), { redirect: 'error', signal: AbortSignal.timeout(20000) })
  // A nearby edge can briefly return the previous version after a deploy.
  for (let attempt = 1; ; attempt++) {
    try {
      await verifyPage(await get('/'), expected)
      await verifyPage(await get('/play/'), launch)
      const template = await get('/server.env.example')
      if (!template.ok || await template.text() !== settings) {
        throw Error('Server settings template is missing or stale')
      }
      await verifyEngine(await get('/play/engine/rustcraft_bg.wasm'), engine)
      console.log('Verified release page, server settings, browser client and security headers at ' + site)
      return
    } catch (error) {
      if (attempt === 8) throw error
      console.log(error.message + '. Retrying in five seconds.')
      await delay(5000)
    }
  }
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  await checkDeployment(process.env.RUSTCRAFT_SITE_URL)
}
