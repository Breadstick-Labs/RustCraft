export function source(request) {
  if (new URL(request.url).searchParams.get('utm_source') === 'reddit') return 'reddit'
  const ref = request.headers.get('referer')
  if (!ref) return 'direct'
  try {
    const host = new URL(ref).hostname
    if (/(^|\.)reddit\.com$|^redd\.it$/.test(host)) return 'reddit'
    if (host === 'rustcraft.breadsticklabs.com') return 'internal'
  } catch {
    return 'direct'
  }
  return 'other'
}

export default {
  async fetch(request, env, ctx) {
    const response = await env.ASSETS.fetch(request)
    const page = new URL(request.url).pathname
    if (request.method === 'GET' && ['/', '/play/'].includes(page) &&
        [200, 304].includes(response.status) &&
        !/bot|crawler|spider|preview|curl|wget/i.test(request.headers.get('user-agent') || '') &&
        !request.headers.get('sec-purpose')?.includes('prefetch')) {
      ctx.waitUntil(env.TRAFFIC.prepare(`
        INSERT INTO traffic (day, page, source, views) VALUES (date('now'), ?, ?, 1)
        ON CONFLICT(day, page, source) DO UPDATE SET views = views + 1
      `).bind(page, source(request)).run().catch(() => console.error('Traffic counter failed')))
    }
    return response
  }
}
