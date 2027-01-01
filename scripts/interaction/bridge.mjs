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
      const [
        y, z, grounded, actual, shown, block, preview, mesh, other, sprint, overGap,
        localY, localZ, localOverGap, cameraY, cameraZ, cameraOverGap,
      ] = window.bridgeStatus
      return {
        y, z, grounded, actual, shown, block, preview, mesh, other, sprint, overGap,
        localY, localZ, localOverGap, cameraY, cameraZ, cameraOverGap,
      }
    },
  })
  // At each real indicator draw, count a missing surface between the
  // speculative cube and the confirmed current mesh on either client.
  window.coverage = { draws: 0, missing: 0, unsupported: 0, pending: 0, published: false }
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
      const pose = bridge
      if (!pose.grounded || pose.y !== 120 || pose.localY !== 120 || pose.cameraY !== 120)
        sample.unsupported++
      const age = performance.now() - press
      if (cover) sample.firstCoverMs ??= age
      if (cover && !pose.block && !pose.overGap) {
        if (pose.localOverGap) sample.localStepMs ??= age
        if (pose.cameraOverGap) sample.cameraStepMs ??= age
      }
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
    let lastSend
    window.idleWindow = () =>
      pending.length >= 2 && performance.now() - lastSend >= 150 ? pending.length : 0
    WebSocket.prototype.send = function (bytes) {
      if (pending.length >= 8) throw Error('Send window overflow')
      pending.push([this, bytes.slice()])
      lastSend = performance.now()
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

// A friend who wins the race can hide a misdirected click by supporting
// the builder anyway. Check the first Use on both sides of each sender.
async function placement(page) {
  await page.evaluate(() => { window.trialEnd = true })
  await ready(page, () => !!window.rustcraftTrace)
  const trace = await page.evaluate(() => window.rustcraftTrace)
  const events = trace.trim().split('\n').map(line => line.split(','))
  const use = kind => events.find(([, event, action]) => event === kind && action === '1')
  const sampled = use('sample')
  const sent = use('send')
  assert.ok(sampled && sent)
  assert.equal(sampled[3], '0')
  assert.equal(sent[3], sampled[3])
  assert.ok(Number(sent[0]) >= Number(sampled[0]))
  return { sampledUs: Number(sampled[0]), sentUs: Number(sent[0]) }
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
  // Approach at a sprint, then use the game's ledge protection. A late
  // key release cannot push the builder past the target face.
  await ready(builder, () => bridge.sprint && bridge.z <= 1.3)
  route.sprint = await state(builder)
  await builder.keyboard.down('Shift')
  await ready(builder, () => bridge.z <= -0.19 && bridge.grounded)
  await builder.keyboard.up('w')
  await builder.keyboard.up('Shift')
  await builder.waitForTimeout(350)
  route.edge = await state(builder)
  assert.ok(route.edge.grounded && route.edge.y === 120 && !route.edge.overGap, JSON.stringify(route.edge))
  // The same pitch must hit the side, never the top of the far runway.
  const faceY = route.edge.y + 1.62 - (1 + route.edge.z) * (2.12 / 0.75)
  assert.ok(faceY > 119 && faceY < 120, JSON.stringify({ edge: route.edge, faceY }))
  await Promise.all(pages.map(page => page.evaluate(() => window.suspend())))
  if (process.env.TRACE_BRIDGE_BACKLOG === '1') {
    // The adaptive window varies with RTT. Wait for three quiet ticks
    // after the ordinary requests stop, then click before moving.
    await Promise.all(pages.map(page => ready(page, () => window.idleWindow())))
    route.idleWindow = await Promise.all(pages.map(page => page.evaluate(() => window.idleWindow())))
    assert.ok(route.idleWindow.every(n => n >= 2 && n <= 8))
  }
  await Promise.all(pages.map(claim))
  route.previews = await Promise.all(pages.map(state))
  assert.ok(!route.previews[0].localOverGap && !route.previews[0].cameraOverGap)
  // Signal forward on the very next draw, before either result arrives.
  await builder.keyboard.down('w')
  await ready(
    builder,
    () => bridge.sprint && bridge.preview && !bridge.block && bridge.actual === 1 && !bridge.shown &&
      bridge.localOverGap && bridge.cameraOverGap && coverage.cameraStepMs != null,
  )
  route.step = await state(builder)
  assert.ok(!route.step.overGap && route.step.localOverGap && route.step.cameraOverGap)
  route.winnerWindow = await winner.evaluate(() => window.resume())
  await ready(winner, () => bridge.block && bridge.actual === 0)
  route.loserWindow = await loser.evaluate(() => window.resume())
  assert.ok(route.winnerWindow > 0 && route.loserWindow > 0)
  // Several requests can share a tick after the gate opens. Wait for
  // the builder to leave the runway completely before releasing forward.
  await ready(builder, () => bridge.overGap && bridge.grounded && bridge.y === 120)
  await builder.keyboard.up('w')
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
  const crossing = route.coverage[0]
  for (const when of [crossing.localStepMs, crossing.cameraStepMs])
    assert.ok(crossing.firstCoverMs <= when && when <= crossing.releasedMs, JSON.stringify(crossing))
  for (const sample of route.coverage) {
    assert.ok(sample.draws > 1 && sample.published)
    assert.equal(sample.missing, 0)
    assert.equal(sample.unsupported, 0)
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
  assert.ok(route.resolved[0].overGap)
  if (route.idleWindow) route.placement = await Promise.all(pages.map(placement))
  // Preserve the two browser identities, drop both sessions and rejoin
  // without supplying new players or changing the world.
  await Promise.all(pages.map(page => page.goto('about:blank')))
  await builder.waitForTimeout(1200)
  for (const page of pages) await join(page, url)
  route.rejoined = await states()
  assert.deepEqual(await settings(), looks)
  assert.ok(route.rejoined[0].overGap)
  assert.equal(route.rejoined[0].z, route.resolved[0].z)
  await writeFile(out, JSON.stringify(route), { flag: 'wx' })
  await Promise.all(contexts.map(context => context.close()))
}
