import assert from 'node:assert/strict'
import test from 'node:test'
import worker, { authorized } from './index.mjs'

const repository = 'Breadstick-Labs/RustCraft'
const ref = 'refs/heads/main'
const claims = {
  repository, ref, repository_id: '1486582722', ref_type: 'branch',
  workflow_ref: repository + '/.github/workflows/ci.yml@' + ref, event_name: 'workflow_dispatch',
}

test('only the manual repository workflow can trigger a refresh', () => {
  assert.ok(authorized(claims))
  for (const change of [
    { repository: 'fork/RustCraft' }, { repository_id: '1' }, { event_name: 'pull_request' },
    { event_name: 'push' }, { ref_type: 'tag' }, { workflow_ref: 'another workflow' },
    { ref: 'refs/heads/other' },
  ]) assert.equal(authorized({ ...claims, ...change }), false)
})

test('no anonymous or invalid requests reach the hook', async () => {
  const origin = 'https://example.com/'
  assert.equal((await worker.fetch(new Request(origin), {})).status, 404)
  for (const headers of [{}, { Authorization: 'Bearer invalid' }]) {
    const request = new Request(origin, { method: 'POST', headers })
    assert.equal((await worker.fetch(request, {})).status, 401)
  }
})
