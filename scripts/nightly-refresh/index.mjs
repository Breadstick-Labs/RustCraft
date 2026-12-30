import { createRemoteJWKSet, jwtVerify } from 'jose'

const issuer = 'https://token.actions.githubusercontent.com'
const audience = 'https://rustcraft-nightly-refresh.baileymiller.workers.dev'
const keys = createRemoteJWKSet(new URL(issuer + '/.well-known/jwks'))
const repo = 'Breadstick-Labs/RustCraft'

// No caller-selected branch, deployment target, archive or URL.
export function authorized(claims) {
  return claims.repository_id === '1486582722' && claims.repository === repo &&
    claims.event_name === 'workflow_dispatch' && claims.ref_type === 'branch' &&
    claims.workflow_ref === repo + '/.github/workflows/ci.yml@' + claims.ref
}

export default {
  async fetch(request, env) {
    if (request.method !== 'POST' || new URL(request.url).pathname !== '/') {
      return new Response(null, { status: 404 })
    }
    const token = request.headers.get('Authorization')?.match(/^Bearer (.+)$/)?.[1]
    if (!token) return new Response(null, { status: 401 })
    try {
      const { payload } = await jwtVerify(token, keys, {
        issuer, audience, algorithms: ['RS256'], requiredClaims: ['exp', 'iat', 'ref'],
        maxTokenAge: '5m',
      })
      if (!authorized(payload)) return new Response(null, { status: 403 })
    } catch {
      return new Response(null, { status: 401 })
    }
    try {
      const build = await fetch(env.PAGES_DEPLOY_HOOK, { method: 'POST', redirect: 'error' })
      if (build.ok) return new Response(null, { status: 202 })
    } catch {
      // Never return a hook URL or a provider response to the caller.
    }
    return new Response(null, { status: 502 })
  },
}
