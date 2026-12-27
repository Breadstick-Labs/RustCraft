// Playwright installs this function in the test page before opening the
// game socket. Use the same ordered message delay for both browser routes.
export function delayMessages({ delay, jitter = 0, hold = 0, rtt, gated = false, turn = 0 }) {
  const active = () => !gated || window.bridgeActive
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
            // Arm only after the earlier walking pairs. Stall one
            // already due reply, then release the due prefix in order.
            const sample = turn && window.turnHold
            if (sample && sample.end === undefined) {
              sample.start ??= now
              const wait = sample.start + turn - now
              if (wait > 0) {
                setTimeout(drain, Math.ceil(wait))
                return
              }
              sample.end = now
              sample.delivered = window.received.length
              sample.replies = views.filter(([, t]) => t + rtt / 2 <= now).length
            }
            views.shift()
            if (this.readyState !== WebSocket.OPEN || !handler.get.call(this)) continue
            window.received.push(Math.round((now - start) * 1000))
            callback.call(this, event)
          }
        }
        return handler.set.call(this, (event) => {
          if (++count <= 2 || !active()) return callback.call(this, event)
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
  const started = new WeakSet()
  let seq = 0, pause = 0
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
      if (socket.readyState === WebSocket.OPEN) send.call(socket, bytes)
      window.injected.push(Math.round((now - start) * 1000))
      queue.shift()
    }
  }
  WebSocket.prototype.send = function (payload) {
    // First send is the login proof. Never retain it or delay the handshake.
    if (!started.has(this)) {
      started.add(this)
      return send.call(this, payload)
    }
    seq++
    if (!active()) return send.call(this, payload)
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
}

export function observeGameplay(page) {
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
  return traffic
}
