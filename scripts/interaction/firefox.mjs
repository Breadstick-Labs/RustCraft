// Run the real WebGPU player from loopback with a fresh browser profile.
import { chromium, firefox } from '../../site/node_modules/playwright/index.mjs'
import { createServer } from 'node:http'
import { readFile, writeFile } from 'node:fs/promises'
import { resolve, extname } from 'node:path'

const [address, out] = process.argv.slice(2)
function setting(name, fallback, min, max) {
  const v = Number(process.env[name] ?? fallback)
  if (!Number.isInteger(v) || v < min || v > max)
    throw Error(`${name} must be an integer between ${min} and ${max}`)
  return v
}
const count = process.env.TRACE_VERIFY ? 1 : setting('TRACE_COUNT', 12, 1, 12)
const halfway = Math.floor(count / 2)
const rtt = setting('TRACE_RTT_MS', 0, 0, 500)
if (rtt && process.env.TRACE_DELAY_MS)
  throw Error('Choose simulated round trip or outbound delay, not both')
const delay = rtt ? rtt / 2 : setting('TRACE_DELAY_MS', 0, 0, 500)
const jitter = setting('TRACE_JITTER_MS', 0, 0, 500)
const hold = setting('TRACE_HOLD_MS', process.env.TRACE_JITTER ? 105 : 0, 0, 200)
if ((delay || jitter || hold) && !process.env.TRACE_PHYSICAL)
  throw Error('Use TRACE_PHYSICAL=1 for controlled network trials')
if (hold && (!halfway || hold < 100))
  throw Error('Hold 100–200 ms between at least two iterations')
if (hold && (delay || jitter))
  throw Error('Measure the isolated hold separately from continuous delays')
if (!/^wss:\/\/[a-z0-9.-]+$|^ws:\/\/127\.0\.0\.1:\d+$/.test(address) || !out)
  throw Error('Expected a test endpoint and trace output')
const server = createServer(async (req, res) => {
  try {
    const path = new URL(req.url, 'http://localhost').pathname
    if (path === '/fonts/space-grotesk.woff2') {
      const font = await readFile(
        'site/node_modules/@fontsource-variable/space-grotesk/files/space-grotesk-latin-wght-normal.woff2',
      )
      res.writeHead(200, { 'Content-Type': 'font/woff2' })
      return res.end(font)
    }
    const remote = path.startsWith('/play/engine/')
    if (
      !remote &&
      !['/play/index.html', '/play/game.css', '/play/launch.js'].includes(path)
    )
      throw Error()
    const base = resolve(remote ? 'target/trace-page' : 'site/public/play')
    const file = resolve(base, path.slice(remote ? 13 : 6))
    if (!file.startsWith(base + '/') && !file.startsWith(base + '\\'))
      throw Error()
    const data = await readFile(file)
    res.writeHead(200, {
      'Content-Type': {
        '.css': 'text/css',
        '.js': 'text/javascript',
        '.wasm': 'application/wasm',
        '.html': 'text/html',
      }[extname(file)],
    })
    res.end(
      path.endsWith('.html')
        ? data.toString().replace('{{metadata}}', '')
        : data,
    )
  } catch {
    res.writeHead(404)
    res.end()
  }
})
await new Promise((r) => server.listen(0, '127.0.0.1', r))
let browser
try {
  browser = process.env.TRACE_CHROMIUM
    ? await chromium.launch({
        ...(process.platform === 'darwin' ? { channel: 'chromium' } : {}),
        args: [
          '--enable-unsafe-webgpu',
          ...(process.platform === 'darwin' ? ['--use-angle=metal'] : []),
        ],
      })
    : await firefox.launch({
        headless: false,
        firefoxUserPrefs: { 'dom.webgpu.enabled': true },
      })
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } })
  const traffic = { requests: [], views: [] }
  page.on('websocket', (socket) => {
    // Count application payload bytes only. Exclude the proof, challenge
    // and welcome. No message bodies or endpoint identifiers are recorded.
    let sends = 0, receives = 0
    socket.on('framesent', ({ payload }) => {
      if (++sends > 1) traffic.requests.push(payload.length)
    })
    socket.on('framereceived', ({ payload }) => {
      if (++receives > 2) traffic.views.push(payload.length)
    })
  })
  page.on('pageerror', (e) => console.error(e.message.slice(0, 300)))
  page.on('console', (e) => {
    if (e.type() === 'error') console.error(e.text().slice(0, 300))
  })
  await page.addInitScript(
    (addr) => localStorage.setItem('rustcraft/trace-server', addr),
    address,
  )
  if (process.env.TRACE_ACTIVATION)
    await page.addInitScript(() => {
      window.activation = {}
      for (const [object, name] of [
        [window, 'AudioContext'],
        [Element.prototype, 'requestPointerLock'],
      ]) {
        if (!object[name]) continue
        const before = (action) => {
          const at = performance.now()
          try {
            return action()
          } finally {
            window.activation[name] ??= performance.now() - at
          }
        }
        object[name] = new Proxy(object[name], {
          construct: (...args) => {
            const context = before(() => Reflect.construct(...args))
            const states = (window.activation.states = [context.state])
            context.addEventListener('statechange', () => {
              if (states.length < 8) states.push(context.state)
            })
            return context
          },
          apply: (...args) => before(() => Reflect.apply(...args)),
        })
      }
    })
  if (process.env.TRACE_PHYSICAL)
    await page.addInitScript(() => {
      localStorage.setItem('rustcraft/trace-physical', '1')
      let last = 0
      for (const kind of ['pointerdown', 'keydown'])
        window.addEventListener(
          kind,
          (e) => {
            last = e.timeStamp
          },
          true,
        )
      Object.defineProperty(window, 'inputAge', {
        get: () => Math.max(0, performance.now() - last),
      })
    })
  if (delay || jitter || hold)
    await page.addInitScript(({ delay, jitter, hold, rtt }) => {
      // The game installs one onmessage listener. Leave both login messages
      // untouched. Hold gameplay views in order, even through a late wakeup.
      window.received = []
      if (rtt) {
        const handler = Object.getOwnPropertyDescriptor(WebSocket.prototype, 'onmessage')
        Object.defineProperty(WebSocket.prototype, 'onmessage', {
          ...handler,
          set(callback) {
            if (!callback) return handler.set.call(this, callback)
            let count = 0
            const views = []
            const drain = () => {
              while (views.length) {
                const [event, start] = views[0]
                const now = performance.now()
                const left = start + rtt / 2 - now
                if (left > 0) {
                  setTimeout(drain, Math.ceil(left))
                  return
                }
                views.shift()
                if (this.readyState !== WebSocket.OPEN || !handler.get.call(this)) continue
                window.received.push(Math.round((now - start) * 1000))
                callback.call(this, event)
              }
            }
            return handler.set.call(this, (event) => {
              if (++count <= 2) return callback.call(this, event)
              if (views.length >= 64) throw Error('Reply probe overrun')
              views.push([event, performance.now()])
              if (views.length === 1) drain()
            })
          },
        })
      }
      // Outbound delay. Preserve message order even when a later delay is shorter.
      const send = WebSocket.prototype.send
      const queue = []
      let seq = -1, pause = 0
      window.injected = []
      window.holdOnce = () => {
        window.holdTimes = [performance.now()]
      }
      function drain() {
        while (queue.length) {
          const [socket, bytes, start, due] = queue[0]
          const now = performance.now()
          if (due > now) {
            setTimeout(drain, Math.ceil(due - now))
            return
          }
          if (pause) {
            window.holdTimes.push(now, queue.length)
            pause = 0
          }
          send.call(socket, bytes)
          window.injected.push(Math.round((now - start) * 1000))
          queue.shift()
        }
      }
      WebSocket.prototype.send = function (payload) {
        // First send is the login proof. Never retain it or delay the handshake.
        if (++seq === 0) return send.call(this, payload)
        const now = performance.now()
        if (window.holdTimes?.length === 1) {
          window.holdTimes.push(now)
          pause = now + hold
        }
        if (!delay && !jitter && !pause && !queue.length) {
          window.injected.push(0)
          return send.call(this, payload)
        }
        if (queue.length >= 64) throw Error('Delay probe overrun')
        const extra = jitter * ((seq * 47 + 17) % 101) / 100
        // Rust can reuse the wasm buffer as soon as this function returns.
        queue.push([this, payload.slice(), now, Math.max(pause, now + delay + extra)])
        if (queue.length === 1) drain()
      }
    }, { delay, jitter, hold, rtt })
  await page.goto(
    'http://127.0.0.1:' + server.address().port + '/play/index.html',
  )
  console.log(
    browser.browserType().name(),
    browser.version(),
    await page.evaluate(async () => {
      const a = await navigator.gpu?.requestAdapter()
      return [a?.info?.description, !!a]
    }),
  )
  await page.waitForFunction(
    () => document.querySelector('main').hidden,
    null,
    { timeout: 35000 },
  )

  if (process.env.TRACE_PHYSICAL) {
    await page.waitForFunction(() => window.trialReady, null, {
      timeout: 25000,
    })
    await page.waitForTimeout(3500)
    await page.mouse.move(640, 360)
    const verify = !!process.env.TRACE_VERIFY
    // Separate optical check. Reading pixels may stall the GPU, so never
    // enable this in the main latency runs. Sample only the game canvas.
    if (process.env.TRACE_PIXELS)
      await page.evaluate(() => {
        const game = document.querySelector('canvas')
        const probe = document.createElement('canvas')
        probe.width = probe.height = 128
        const ctx = probe.getContext('2d', { willReadFrequently: true })
        let start = performance.now(),
          index = -1
        window.pixelTrace = ['index,begin_ms,end_ms,brown,dark,blue,stone']
        const history = []
        const press = (e) => {
          if (e.type === 'keydown' && (e.code !== 'KeyE' || e.repeat)) return
          index++
          start = e.timeStamp
          // Prediction may already be visible in the first post-event sample.
          // A readback may finish during event dispatch. Only a frame
          // fully sampled before the event can establish its baseline.
          const previous = history.findLast((frame) => frame[1] < start)
          if (previous) {
            const [begin, end, ...colors] = previous
            window.pixelTrace.push([index, begin - start, end - start, ...colors].join(','))
          }
        }
        window.addEventListener('pointerdown', press, true)
        window.addEventListener('keydown', press, true)
        const sample = () => {
          if (window.trialEnd) return
          const begin = performance.now()
          ctx.drawImage(
            game,
            game.width / 2 - 64,
            game.height / 2 - 88,
            128,
            128,
            0,
            0,
            128,
            128,
          )
          const pixels = ctx.getImageData(0, 0, 128, 128).data
          let brown = 0,
            dark = 0,
            blue = 0,
            stone = 0
          for (let i = 0; i < pixels.length; i += 4) {
            const r = pixels[i],
              g = pixels[i + 1],
              b = pixels[i + 2]
            if (r > b + 25) brown++
            if (r < 64 && g < 50 && b < 42) dark++
            if (b > r + 10) blue++
            if (
              r > 75 &&
              r < 160 &&
              Math.abs(r - b) < 12 &&
              Math.abs(r - g) < 14
            )
              stone++
          }
          const end = performance.now()
          history.push([begin, end, brown, dark, blue, stone])
          if (history.length > 8) history.shift()
          window.pixelTrace.push(
            [
              index,
              begin - start,
              end - start,
              brown,
              dark,
              blue,
              stone,
            ].join(','),
          )
          requestAnimationFrame(sample)
        }
        requestAnimationFrame(sample)
      })
    if (process.env.TRACE_PIXELS)
      await page.waitForFunction(() => window.pixelTrace.length >= 4)
    const capture = async (key) => {
      if (verify) await page.screenshot({ path: out + '.' + key + '.png' })
    }
    await capture('before')
    for (let i = 0; i < count; i++) {
      if (hold && i === halfway) {
        await page.evaluate(() => window.holdOnce())
        await page.waitForTimeout(1500)
        const times = await page.evaluate(() => window.holdTimes)
        if (times.length !== 4) throw Error('Incomplete delay control')
        await writeFile(
          out + '.hold.json',
          JSON.stringify({ delay_ms: times[2] - times[1], messages: times[3] }),
          { flag: 'wx' },
        )
      }
      if (process.env.TRACE_STEP && i === halfway) {
        for (let step = 0; step < 2; step++) {
          await page.keyboard.down('w')
          await page.waitForTimeout(79)
          await page.keyboard.up('w')
          await page.waitForTimeout(85)
        }
        await page.waitForTimeout(1000)
      }
      await page.mouse.down({ button: 'right' })
      await page.waitForTimeout(45)
      await page.mouse.up({ button: 'right' })
      await page.waitForTimeout(645 + i * 7)
      await capture('placed')
      await page.mouse.down()
      if (verify) {
        await page.waitForTimeout(420)
        await capture('crack')
        await page.waitForTimeout(570)
      } else await page.waitForTimeout(1020 + i * 4)
      await page.mouse.up()
      await page.waitForTimeout(615 + i * 6)
    }
    await capture('removed')
    for (let i = 0; i < count; i++) {
      if (process.env.TRACE_REVERSE && i === halfway) {
        // Exercise fresh starts, immediate reversals, short taps and releases
        // after every aimed edit. Keep the fixture facing north throughout.
        for (const ms of [205, 156, 34]) {
          for (const key of ['w', 's']) {
            await page.keyboard.down(key)
            await page.waitForTimeout(ms)
            await page.keyboard.up(key)
          }
          await page.waitForTimeout(770)
        }
      }
      if (process.env.TRACE_WALK && i === halfway) {
        // A short walk on the fixture after all aimed edits. Compare E before and after.
        for (let step = 0; step < 3; step++) {
          await page.keyboard.down('w')
          await page.waitForTimeout(82)
          await page.keyboard.up('w')
          await page.waitForTimeout(87)
        }
        await page.waitForTimeout(1000)
      }
      await page.keyboard.press('e', { delay: 43 })
      await page.waitForTimeout(582 + i * 9)
      await capture('inventory')
      await page.keyboard.press('e', { delay: 43 })
      await page.waitForTimeout(595 + i * 9)
    }
    await page.evaluate(() => (window.trialEnd = true))
    if (delay || jitter || hold)
      await writeFile(
        out + '.path.json',
        JSON.stringify({
          simulated_rtt_ms: rtt,
          inbound_us: await page.evaluate(() => window.received),
          delay_ms: delay,
          jitter_ms: jitter,
          hold_ms: hold,
          injected_us: await page.evaluate(() => window.injected),
        }),
        { flag: 'wx' },
      )
    if (process.env.TRACE_PIXELS)
      await writeFile(
        out + '.pixels.csv',
        await page.evaluate(() => window.pixelTrace.join('\n')),
        { flag: 'wx' },
      )
  }
  if (process.env.TRACE_CHECK) {
    await page.waitForTimeout(9500)
    await page.screenshot({ path: out + '.png' })
    console.log(await page.locator('canvas').getAttribute('data-screen'))
  } else
    await page.waitForFunction(() => !!window.rustcraftTrace, null, {
      timeout: process.env.TRACE_PHYSICAL ? 4000 : 100000,
    })
  if (!process.env.TRACE_CHECK) {
    await writeFile(out, await page.evaluate(() => window.rustcraftTrace), {
      flag: 'wx',
    })
    if (process.env.TRACE_ACTIVATION)
      await writeFile(out + '.activation.json',
        JSON.stringify(await page.evaluate(() => window.activation)), { flag: 'wx' })
    await writeFile(out + '.traffic.json', JSON.stringify(traffic), { flag: 'wx' })
  }
} finally {
  await browser?.close()
  server.close()
}
