// Two isolated browser profiles on a fresh diagnostic server. Observe the
// real launch, placement preview, terrain publication and a fresh login.
import assert from 'node:assert/strict'
import { writeFile } from 'node:fs/promises'
import { delayMessages, observeGameplay } from './messages.mjs'

function prepare({ endpoint, look }) {
  if (location.protocol === 'about:') return
  if (!localStorage.getItem('rustcraft/preferences'))
    localStorage.setItem('rustcraft/preferences', JSON.stringify({ look }))
  localStorage.setItem('rustcraft/trace-server', endpoint)
  localStorage.setItem('rustcraft/trace-bridge', '1')
  localStorage.setItem('rustcraft/trace-physical', '1')
  Object.defineProperty(window, 'bridge', {
    get() {
      if (!window.bridgeStatus) return
      const [y, z, grounded, actual, shown, block, preview, mesh, other, sprint] =
        window.bridgeStatus
      return { y, z, grounded, actual, shown, block, preview, mesh, other, sprint }
    },
  })
  // At each real indicator draw, count a missing surface between the
  // speculative cube and the confirmed current mesh on either client.
  window.coverage = { draws: 0, missing: 0, pending: 0, published: false }
  let press
  window.addEventListener('pointerdown', (e) => {
    if (e.button === 2) press ??= e.timeStamp
  }, true)
  Object.defineProperty(window, 'bridgeDraw', {
    set(bits) {
      const cover = Boolean(bits & 1)
      const ready = (bits & 6) === 6
      const sample = window.coverage
      if (!cover && !sample.draws) return
      sample.draws++
      const age = performance.now() - press
      if (cover) sample.firstCoverMs ??= age
      if (bits & 2) sample.confirmedMs ??= age
      if (!cover && ready) sample.currentMs ??= age
      if (cover && (bits & 2) && !ready) sample.pending++
      if (!cover && !ready) sample.missing++
      if (!cover && ready) sample.published = true
    },
  })
  // Pause gameplay sends after both logins. Keep the same ordered path
  // and release each stream intact, with a deterministic winning order.
  window.suspend = () => {
    window.bridgeActive = true
    const send = WebSocket.prototype.send
    const pending = []
    WebSocket.prototype.send = function (bytes) {
      if (pending.length >= 8) throw Error('Send window overflow')
      pending.push([this, bytes.slice()])
    }
    window.resume = () => {
      WebSocket.prototype.send = send
      window.coverage.releasedMs = performance.now() - press
      const count = pending.length
      for (const [socket, bytes] of pending.splice(0)) send.call(socket, bytes)
      return count
    }
  }
}

async function join(page, url) {
  await page.goto(url)
  await page.waitForFunction(() => window.trialReady && window.bridge, null, {
    timeout: 60000,
  })
  await page.mouse.move(640, 360)
}

async function state(page) {
  return page.evaluate(() => window.bridge)
}

async function ready(page, check, arg) {
  try {
    await page.waitForFunction(check, arg, { timeout: 6000 })
  } catch (error) {
    console.error(check.toString(), await state(page))
    throw error
  }
}

async function claim(page) {
  await page.mouse.down({ button: 'right' })
  try {
    await ready(
      page,
      () => coverage.draws && bridge.preview && !bridge.block && bridge.actual === 1 && !bridge.shown,
    )
  } finally {
    await page.mouse.up({ button: 'right' })
  }
}

async function settled(page, won) {
  await ready(
    page,
    (won) =>
      bridge.block && bridge.preview && bridge.mesh &&
      bridge.actual === 1 - won && bridge.shown === bridge.actual &&
      bridge.other === won && bridge.grounded && bridge.y === 120,
    Number(won),
  )
  return state(page)
}

export async function bridge(browser, url, address, out, first, rtt) {
  assert.match(address, /^ws:\/\/127\.0\.0\.1:\d+$/)
  assert.ok(['builder', 'friend'].includes(first))
  const contexts = []
  const pages = []
  const traffic = []
  const looks = ['classic', 'storybook']
  for (const look of looks) {
    const context = await browser.newContext({ viewport: { width: 1280, height: 720 } })
    contexts.push(context)
    const page = await context.newPage()
    traffic.push(observeGameplay(page))
    page.on('pageerror', (e) => console.error(e.message.slice(0, 160)))
    if (rtt) await page.addInitScript(delayMessages, { delay: rtt / 2, rtt, gated: true })
    await page.addInitScript(prepare, { endpoint: address, look })
    await join(page, url)
    pages.push(page)
  }
  const [builder, friend] = pages
  const winner = first === 'builder' ? builder : friend
  const loser = first === 'builder' ? friend : builder
  for (const page of pages)
    await ready(page, () => bridge.actual === 1 && bridge.other === 1 && !bridge.block && bridge.mesh)

  const settings = () =>
    Promise.all(pages.map(page =>
      page.evaluate(() => JSON.parse(localStorage.getItem('rustcraft/preferences')).look),
    ))
  const route = { first, rtt, looks: await settings() }
  assert.deepEqual(route.looks, looks)
  // Both players are ready. Count the common interval only, excluding
  // each profile's initial world download and the later reconnection.
  for (const { requests, views } of traffic) requests.length = views.length = 0
  const start = performance.now()
  await builder.keyboard.down('r')
  await builder.keyboard.down('w')
  // Leave two sprint strides for a release that arrives after the draw.
  // All three stops (z ≈ 0.66, 0.38, 0.10) face the same exposed stone.
  await ready(builder, () => bridge.sprint && bridge.z <= 0.7)
  await builder.keyboard.up('w')
  await builder.waitForTimeout(350)
  route.edge = await state(builder)
  assert.ok(route.edge.grounded && route.edge.y === 120, JSON.stringify(route.edge))
  // The fixture looks down 2.12 blocks per 1.4 forward. Past the edge
  // that ray can hit the top of the far runway instead of its side.
  const faceY = route.edge.y + 1.62 - (1 + route.edge.z) * (2.12 / 1.4)
  assert.ok(faceY > 119 && faceY < 120, JSON.stringify({ edge: route.edge, faceY }))
  await Promise.all(pages.map(page => page.evaluate(() => window.suspend())))
  await Promise.all(pages.map(claim))
  route.previews = await Promise.all(pages.map(state))
  // Signal forward on the very next draw, before either result arrives.
  await builder.keyboard.down('w')
  await ready(
    builder,
    () => bridge.sprint && bridge.preview && !bridge.block && bridge.actual === 1 && !bridge.shown,
  )
  route.step = await state(builder)
  const release = async (page) => {
    const count = await page.evaluate(() => window.resume())
    // On a delayed link the authoritative feet trail the key by a round
    // trip. End the sprint on the client clock before waiting for them.
    if (rtt && page === builder) {
      // Add one tick per extra stride to land on the contested cell.
      const extra = route.edge.z > 0.6 ? 2 : route.edge.z > 0.3 ? 1 : 0
      route.sprintMs = 125 + 50 * extra
      await builder.waitForTimeout(route.sprintMs)
      await builder.keyboard.up('w')
    }
    return count
  }
  route.winnerWindow = await release(winner)
  await ready(winner, () => bridge.block && bridge.actual === 0)
  route.loserWindow = await release(loser)
  assert.ok(route.winnerWindow > 0 && route.loserWindow > 0)
  await ready(builder, () => bridge.z < 0 && bridge.grounded && bridge.y === 120)
  if (!rtt) await builder.keyboard.up('w')
  await builder.keyboard.up('r')
  await builder.waitForTimeout(600)
  const states = () => Promise.all(pages.map(page => settled(page, page === winner)))
  route.resolved = await states()
  for (const page of pages) await ready(page, () => coverage.published)
  route.durationMs = performance.now() - start
  route.traffic = traffic.map(({ requests, views }) => {
    function totals(lengths) {
      assert.ok(lengths.length)
      return { n: lengths.length, bytes: lengths.reduce((sum, size) => sum + size, 0) }
    }
    return { requests: totals(requests), views: totals(views) }
  })
  route.coverage = await Promise.all(pages.map(page => page.evaluate(() => window.coverage)))
  for (const sample of route.coverage) {
    assert.ok(sample.draws > 1 && sample.published)
    assert.equal(sample.missing, 0)
    assert.ok(sample.firstCoverMs >= 0 && sample.firstCoverMs <= sample.releasedMs)
    assert.ok(sample.releasedMs <= sample.confirmedMs && sample.confirmedMs <= sample.currentMs)
  }
  if (rtt) {
    route.delays = await Promise.all(pages.map(page => page.evaluate(() => {
      function summarize(values) {
        const sorted = values.toSorted((a, b) => a - b)
        return { n: sorted.length, minUs: sorted[0], medianUs: sorted[Math.floor(sorted.length / 2)] }
      }
      return { send: summarize(window.injected), receive: summarize(window.received) }
    })))
    for (const { send, receive } of route.delays)
      for (const { n, minUs } of [send, receive])
        assert.ok(n && minUs >= rtt * 500)
  }
  assert.ok(route.resolved[0].z < 0 && route.resolved[0].z > -1)
  // Preserve the two browser identities, drop both sessions and rejoin
  // without supplying new players or changing the world.
  await Promise.all(pages.map(page => page.goto('about:blank')))
  await builder.waitForTimeout(1200)
  for (const page of pages) await join(page, url)
  route.rejoined = await states()
  assert.deepEqual(await settings(), looks)
  assert.equal(route.rejoined[0].z, route.resolved[0].z)
  await writeFile(out, JSON.stringify(route), { flag: 'wx' })
  await Promise.all(contexts.map(context => context.close()))
}
