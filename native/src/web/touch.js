// Only gameplay uses the overlay. Menus, scrolling and text input stay on
// the canvas so egui can handle tap, long press and the system keyboard.
// Set up controls only in the page. The Worker has no document.
let pad, stick, belt, dismiss, pick, meal, log
const contacts = new Map()
const held = new Set()
const continuous = new Set(['sneak', 'jump', 'mine', 'use', 'consume'])
let events = []
let enabled = false
let overlay = 0
let controller = false
let manual = false
let sprint = false

export function manualInput() {
  const value = manual
  manual = false
  return value
}

export function setController(active, mode) {
  if (controller === active && overlay === mode) return false
  controller = active
  overlay = mode
  return true
}

export function mouseMode() { return !enabled && !controller && overlay !== 1 }
export function mobileLayout() { return enabled || overlay === 1 }

let lastJump, jumpPair
let cancelledUse = false

export function touch_cancel_use() {
  const cancelled = cancelledUse
  cancelledUse = false
  return cancelled
}

export function touch_mode() { return !controller && mobileLayout() }
export function toolbar_visible() { return !pad.hidden }
export function touch_event() { return events.shift() }
export function touch_sneak() { return held.has('sneak') }
export function touch_sprint() { return sprint }
// Undefined leaves physical keyboard timing to the desktop controls.
export function touch_jump_pair() {
  const pair = jumpPair
  jumpPair = undefined
  return pair
}

// The current stack determines which direct action is available. Keep the
// same button and pointer capture while a serving is in progress.
export function touch_meal(label) {
  if (meal.hidden !== !label) meal.hidden = !label
  if (label && meal.textContent !== label) meal.textContent = label
}

// Use the dimensions of the actual Rust-drawn hotbar, including GUI zoom.
export function touch_belt(width, height, creative) {
  const w = Math.round(width) + 'px'
  const h = Math.max(44, Math.round(height)) + 'px'
  if (belt.style.width !== w) belt.style.width = w
  if (belt.style.height !== h) belt.style.height = h
  pick.toggleAttribute('hidden', !creative)
}

function set(action, down) {
  if (held.has(action) === down) return
  if (down) held.add(action)
  else held.delete(action)
  events.push((down ? '+' : '-') + action)
}

function walk(x, y) {
  // Keep the thumb inside the ring even if the finger moves beyond it.
  const length = Math.hypot(x, y)
  const travel = 78 / Math.max(1, length)
  stick.firstElementChild.style.transform = 'translate(' + x * travel + '%, ' + y * travel + '%)'
  const threshold = Math.max(0.21, length * 0.38)
  set('left', x < -threshold)
  set('right', x > threshold)
  set('forward', y < -threshold)
  set('back', y > threshold)
  sprint = y < -0.9 && -y > threshold
  stick.classList.toggle('sprint', sprint)
}

function release(id, event) {
  const contact = contacts.get(id)
  if (!contact) return
  const { action, button } = contact
  contacts.delete(id)
  if (event?.type !== 'pointerup') {
    // Cancellation before the next render must not turn into a quick tap.
    // Still release sampled inputs so egui cannot leave a button held.
    const controls = action === 'walk' ? ['forward', 'back', 'left', 'right'] : [action]
    for (const control of controls) {
      const index = events.lastIndexOf('+' + control)
      if (index !== -1 && held.has(control)) events.splice(index, 1)
    }
    if (action === 'use' || action === 'consume') cancelledUse = true
  }
  if (action === 'jump' && event?.type !== 'pointerup') {
    lastJump = undefined
    if (jumpPair !== undefined) jumpPair = false
  }
  if (action === 'walk') walk(0, 0)
  else if (continuous.has(action)) set(action, false)
  else if (action && event?.type === 'pointerup' && document.elementFromPoint(event.clientX, event.clientY) === button) {
    // A swipe starting near Drop or Pause can be cancelled by sliding off.
    set(action, true)
    set(action, false)
    // The overlay consumes touchend. Focus eframe's text input during the
    // tap so Safari can present the keyboard before the next game frame.
    if (action === 'chat') document.querySelector('body > input[type=text]')?.focus({ preventScroll: true })
  }
  button?.classList.remove('pressed')
}

function reset() {
  // Drop unsampled presses but keep releases for controls sampled last frame.
  events = events.filter(edge => edge[0] === '-')
  for (const id of contacts.keys()) release(id)
  lastJump = jumpPair = undefined
}

export function showTouch(playing) {
  reset()
  pad.hidden = !playing || (overlay !== 1 && (!enabled || controller || overlay === 2))
}

export function showChat(open) {
  dismiss.hidden = !open || !touch_mode()
}

function consume(event) {
  if (event.cancelable) event.preventDefault()
  event.stopImmediatePropagation()
}

export function installTouch(canvas, delta, onPointer) {
  pad = document.getElementById('touch')
  stick = document.getElementById('stick')
  belt = document.getElementById('touch-belt')
  dismiss = document.getElementById('dismiss-chat')
  pick = pad.querySelector('[data-action="pick"]')
  meal = pad.querySelector('[data-action="consume"]')
  enabled = matchMedia('(pointer: coarse)').matches
  // Match the canvas log's audience, bounded history and session lifetime.
  // Never interpret a player's name or message as markup.
  log = document.createElement('div')
  log.id = 'chat-log'
  log.setAttribute('role', 'log')
  log.setAttribute('aria-live', 'polite')
  log.setAttribute('aria-label', 'Chat')
  document.body.append(log)
  for (let i = 1; i <= 9; ++i) {
    const button = document.createElement('button')
    button.dataset.action = String(i)
    button.setAttribute('aria-label', 'Hotbar slot ' + i)
    belt.append(button)
  }
  // Keyboard and assistive activations can arrive as a click with no
  // pointer sequence. A touch or pen was already handled on its own edges.
  pad.querySelector('[data-action="use"]').addEventListener('click', event => {
    if (!enabled || pad.hidden || event.detail || event.pointerType || event.sourceCapabilities?.firesTouchEvents) return
    consume(event)
    if (held.has('use') || events.includes('+use')) return
    canvas.focus({ preventScroll: true })
    set('use', true)
    set('use', false)
  })
  // Every finger retains its initial role until lifted. In particular, moving
  // a camera drag across a button must never start mining or place a block.
  document.addEventListener('pointerdown', event => {
    const target = event.target
    if (target !== canvas && target !== dismiss && !pad.contains(target)) return
    const touch = event.pointerType === 'touch' || event.pointerType === 'pen'
    // Consume the tap that wakes a hidden overlay. It must not reach
    // either egui or a touch action under the newly visible button.
    const wake = controller && touch && pad.hidden
    const changed = enabled !== touch || controller
    manual = true
    controller = false
    enabled = touch
    const playing = onPointer(event, changed)
    if (touch && playing && (wake || pad.hidden)) {
      consume(event)
      return
    }
    if (!touch || (pad.hidden && target !== dismiss)) return
    consume(event)
    if (target === dismiss) {
      set('pause', true)
      set('pause', false)
      return
    }
    if (document.activeElement !== canvas) canvas.focus({ preventScroll: true })
    const button = target.closest('[data-action]')
    const action = button?.dataset.action
    if ([...contacts.values()].some(c => c.action === action)) return
    const x = event.clientX
    const y = event.clientY
    const contact = { action, button, x, y }
    contacts.set(event.pointerId, contact)
    pad.setPointerCapture(event.pointerId)
    button?.classList.add('pressed')
    if (action === 'walk') {
      const rect = stick.getBoundingClientRect()
      contact.radius = rect.width / 2
      contact.x = rect.left + contact.radius
      contact.y = rect.top + contact.radius
      walk((x - contact.x) / contact.radius, (y - contact.y) / contact.radius)
    } else if (continuous.has(action)) {
      if (action === 'jump') {
        // Both taps can arrive before a single WebGPU frame. Measure them
        // when they happened, even if the browser delivers them in a batch.
        const elapsed = event.timeStamp - lastJump
        const pair = elapsed >= 0 && elapsed < 320
        jumpPair = jumpPair || pair
        lastJump = pair ? undefined : event.timeStamp
      }
      set(action, true)
    }
  }, true)
  document.addEventListener('pointermove', event => {
    const c = contacts.get(event.pointerId)
    if (!c) return
    consume(event)
    const dx = event.clientX - c.x
    const dy = event.clientY - c.y
    if (c.action === 'walk') {
      walk(dx / c.radius, dy / c.radius)
    } else if (!c.action || c.action === 'mine' || c.action === 'use') {
      // A sweep across the short side turns about 120° at default sensitivity.
      const speed = 990 / Math.min(innerWidth, innerHeight)
      delta[0] += dx * speed
      delta[1] += dy * speed
      c.x = event.clientX
      c.y = event.clientY
    }
  }, true)
  for (const type of ['pointerup', 'pointercancel', 'lostpointercapture']) {
    document.addEventListener(type, event => {
      if (!contacts.has(event.pointerId)) return
      consume(event)
      release(event.pointerId, event)
    }, true)
  }
  // eframe listens for legacy touch events on document as well as pointer
  // events. Preserve the matching touchend for a menu tap (such as Resume)
  // even if the overlay becomes visible before that finger lifts.
  let canvasGesture = false
  for (const type of ['touchstart', 'touchmove', 'touchend', 'touchcancel', 'contextmenu']) {
    document.addEventListener(type, event => {
      if (type === 'touchstart' && event.target === canvas) canvasGesture = !pad.hidden || (overlay === 2 && ['solo', 'online'].includes(canvas.dataset.screen))
      if (pad.contains(event.target) || event.target === dismiss || (event.target === canvas && canvasGesture)) {
        consume(event)
      }
    }, { capture: true, passive: false })
  }
  const interrupt = () => {
    delta.fill(0)
    reset()
  }
  window.addEventListener('blur', interrupt)
  window.addEventListener('resize', interrupt)
  document.addEventListener('visibilitychange', interrupt)
}

export function chat_line(line) {
  const row = document.createElement('div')
  row.textContent = line
  if (log.childElementCount >= 100) log.firstElementChild.remove()
  log.append(row)
}

export function clear_chat() {
  log.replaceChildren()
}

// Some mobile keyboards shrink only the visual viewport, leaving the
// canvas and the layout viewport full height.
export function keyboard_inset() {
  const view = window.visualViewport
  return view ? Math.max(0, window.innerHeight - view.height - view.offsetTop) : 0
}
