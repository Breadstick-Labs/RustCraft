import { readFile } from 'node:fs/promises'
import { setTimeout as delay } from 'node:timers/promises'
import { pathToFileURL } from 'node:url'

export async function verifyPage(response, expected) {
  if (response.status !== 200) throw Error('Unexpected HTTP status ' + response.status)
  if (!response.headers.get('content-security-policy')?.includes("frame-ancestors 'none'") ||
      response.headers.get('x-content-type-options') !== 'nosniff') {
    throw Error('Missing security headers')
  }
  if (await response.text() !== expected) throw Error('Live HTML differs from the built release')
}

async function checkDeployment(site) {
  if (!/^https:\/\/[a-z0-9-]+\.[a-z0-9-]+\.workers\.dev\/?$/.test(site)) {
    throw Error('Set RUSTCRAFT_SITE_URL to the public workers.dev origin')
  }
  const expected = await readFile('dist/index.html', 'utf8')
  // A nearby edge can briefly return the previous version after a deploy.
  for (let attempt = 1; ; attempt++) {
    try {
      const response = await fetch(site, { redirect: 'error', signal: AbortSignal.timeout(8000) })
      await verifyPage(response, expected)
      console.log('Verified the published release and security headers at ' + site)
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
