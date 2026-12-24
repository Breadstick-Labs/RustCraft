// Browser APIs that need a user gesture or asynchronous database transaction.
// Game state, rendering and the multiplayer protocol live in Rust.
import { installTouch, showTouch, showChat, mouseMode, mobileLayout, manualInput, setController } from './touch.js'

const canvas = document.getElementById('world')
const hint = document.getElementById('capture')
const announcements = document.getElementById('game-activity')
const title = new Audio('/copper-lake.mp3')
title.loop = true
title.volume = 0
let audio, ambient, mix, active = false, musicLevel = 0, titleLevel = 0
function unlock() {
  active = true
  if (!audio && window.AudioContext) {
    audio = new AudioContext()
    // Match audio/output.rs. Preserve the quiet part of the mix exactly
    // and bend simultaneous loud events gently below full scale. Leave
    // room for a fourfold overload before the WaveShaper input saturates.
    mix = audio.createGain()
    mix.gain.value = 0.25
    const limit = audio.createWaveShaper()
    limit.curve = Float32Array.from({ length: 4097 }, (_, i) => {
      const x = (i - 2048) / 512
      const excess = Math.abs(x) - 0.625
      return excess <= 0 ? x : Math.sign(x) * (0.625 + 0.3125 * excess / (0.3125 + excess))
    })
    mix.connect(limit)
    limit.connect(audio.destination)
    ambient = audio.createGain()
    ambient.gain.value = musicLevel
    ambient.connect(mix)
  }
  if (audio?.state === 'suspended' || audio?.state === 'interrupted') audio.resume().catch(() => {})
  if (titleLevel > 0 && title.paused) title.play().catch(() => {})
}
export function volumes(lake, music) {
  musicLevel = music
  if (ambient) ambient.gain.value = music
  // Some phones reserve media element volume for hardware controls.
  if (titleLevel === lake) return
  titleLevel = lake
  title.volume = lake
  if (!lake) title.pause()
  else if (active && title.paused) title.play().catch(() => {})
}
export function play_samples(samples, rate, music, pan) {
  if (!audio) return
  const buffer = audio.createBuffer(1, samples.length, rate)
  buffer.copyToChannel(samples, 0)
  const source = audio.createBufferSource()
  source.buffer = buffer
  if (pan && audio.createStereoPanner) {
    const node = audio.createStereoPanner()
    node.pan.value = pan
    source.connect(node)
    node.connect(mix)
  } else {
    source.connect(music ? ambient : mix)
  }
  source.start()
}

let requested = false, lost = false, clicked = false, fallback = false
export function mobile_layout() { return mobileLayout() }
export function manual_input() { return manualInput() }

// Browsers may hide devices until the first button press or deny the
// entire API (e.g. an embedded page without permission). Never guess a
// vendor-specific layout or disable touch for an unusable device.
const sample = new Float32Array(6)
const empty = new Float32Array(0)
function standardPad() {
  let pads
  try { pads = navigator.getGamepads?.() } catch { return }
  if (!pads) return
  for (const pad of pads) {
    if (!pad?.connected || pad.mapping !== 'standard' || pad.buttons.length < 16 || pad.axes.length < 4) continue
    return pad
  }
}

const down = button => button.pressed || button.value > 0.55
let controllerConnected = false, chatOpen = false, dismissed = false
function unfocusedGame() {
  return document.activeElement === document.body && !document.hidden && document.hasFocus()
}

export function take_chat_dismissal() {
  const result = dismissed
  dismissed = false
  return result
}

export function gamepad_sample() {
  const pad = standardPad()
  if (pad) {
    let buttons = 0
    for (let i = 0; i < 16; i++) {
      if (down(pad.buttons[i])) buttons |= 1 << i
    }
    sample[0] = pad.index
    sample[1] = buttons
    for (let i = 0; i < 4; i++) sample[i + 2] = pad.axes[i]
    // Recover on deliberate input after Safari drops focus to the page.
    // Never steal focus from a text field, another control or a background tab.
    if (unfocusedGame() && (buttons || pad.axes.slice(0, 4).some(axis => Math.abs(axis) > 0.5))) {
      canvas.focus({ preventScroll: true })
    }
    return sample
  }
  return empty
}

export function gamepad_mode(active, connected, overlay) {
  controllerConnected = connected
  // Never suppress the only available way to control a phone.
  if (setController(active, connected ? overlay : overlay === 2 ? 0 : overlay)) capture(requested, false)
}

const captureHint = hint.textContent
let lookHint = 'arrow keys'
let useButton = 2
export function control_hints(look, button) {
  lookHint = look
  useButton = button
}
const delta = [0, 0]
// KeyboardEvent.key can change when Shift is released before a punctuation
// key. Match the release to the same control egui saw on keydown.
const playKeys = new Map()
let menuKeys = false
export function menu_keys(on) { menuKeys = on }
function unavailable() {
  if (!mouseMode() || !requested || document.pointerLockElement === canvas) return
  // Automatic capture can lose its gesture while terrain loads. Allow a real
  // canvas click before falling back on browsers that decline pointer lock.
  if (clicked || !canvas.requestPointerLock) {
    fallback = true
    hint.textContent = `Look with ${lookHint} or Alt + mouse · Esc to pause`
  }
  hint.hidden = false
}
function lock() {
  if (!mouseMode() || !requested || document.pointerLockElement) return
  if (!canvas.requestPointerLock) return unavailable()
  try {
    canvas.requestPointerLock()?.catch(unavailable)
  } catch {
    unavailable()
  }
}
export function capture(on, automatic = true) {
  // A key can open a menu and be released there under a different
  // modifier. Keep its original identity until keyup or window blur.
  requested = on
  clicked = lost = fallback = false
  delta.fill(0)
  showTouch(on)
  hint.textContent = captureHint
  hint.hidden = !on || !mouseMode() || document.pointerLockElement === canvas
  if ((!on || !mouseMode()) && document.pointerLockElement === canvas) document.exitPointerLock()
  if (automatic && on && (navigator.userActivation?.isActive || !canvas.requestPointerLock)) lock()
}
export function fullscreen() {
  try {
    const change = document.fullscreenElement
      ? document.exitFullscreen?.()
      : document.documentElement.requestFullscreen?.()
    change?.catch(() => {})
  } catch { /* Unsupported or denied by the browser. */ }
}
// A background tab can stop drawing before the first focus-loss frame.
// Latch the transition until the local driver can freeze and checkpoint.
let suspended = false
document.addEventListener('visibilitychange', () => {
  if (document.hidden && ['solo', 'inventory'].includes(canvas.dataset.screen)) suspended = true
})
export function take_suspension() {
  const result = suspended
  suspended = false
  return result
}
export function escaped() {
  const result = lost
  lost = false
  return result
}
export function movement(axis) {
  const value = delta[axis]
  delta[axis] = 0
  return value
}
let unsavedCheckpoint = false
// Consume one frame of item details. Moving to a blank slot restores the
// activity and a stationary pointer only announces real stack changes.
let inspection = ''
export function inspect_item(text) { inspection = text }
export function screen(name, activity, unsaved, resting, view, debug, mounted, chatting) {
  if (canvas.dataset.view !== view) canvas.dataset.view = view
  if (canvas.hasAttribute('data-debug') !== debug) canvas.toggleAttribute('data-debug', debug)
  if (canvas.hasAttribute('data-mounted') !== mounted) canvas.toggleAttribute('data-mounted', mounted)
  chatOpen = chatting
  showChat(chatting)
  if (inspection) {
    activity = inspection
    inspection = ''
  }
  if (canvas.hasAttribute('data-resting') !== resting) canvas.toggleAttribute('data-resting', resting)
  unsavedCheckpoint = unsaved
  if (canvas.dataset.screen !== name) canvas.dataset.screen = name
  if ((canvas.getAttribute('aria-description') || '') !== activity) {
    // A canvas description change alone may be silent while focus stays
    // in the game. Only update the live region on a real change of text.
    if (announcements) announcements.textContent = activity
    if (activity) canvas.setAttribute('aria-description', activity)
    else canvas.removeAttribute('aria-description')
  }
}
// Only the loopback launcher provides a server hint. Never read invites from a URL.
export function lan_server() {
  const server = document.querySelector('meta[name="rustcraft-lan"]')?.content
  const hint = document.getElementById('local-server')
  if (server && hint) hint.textContent = 'To switch LAN servers, restart the local launcher with the new address.'
  return server
}
export function home() { location.assign('/') }
export function screenshot() {
  const a = document.createElement('a')
  a.href = canvas.toDataURL('image/png')
  a.download = 'RustCraft-' + Date.now() + '.png'
  a.click()
}

let db, pending = 0, error
const saves = new Map()
let selectedWorld, listChanged = false

export function download_world(bytes) {
  // Blob takes a copy before wasm-bindgen releases the borrowed buffer.
  const url = URL.createObjectURL(new Blob([bytes], { type: 'application/octet-stream' }))
  try {
    const link = document.createElement('a')
    link.href = url
    link.download = 'World-' + Date.now() + '.rcworld'
    link.click()
  } finally {
    setTimeout(() => URL.revokeObjectURL(url), 30000)
  }
}

export function choose_world(limit) {
  const picker = document.createElement('input')
  picker.type = 'file'
  picker.accept = '.rcworld'
  picker.onchange = async () => {
    const file = picker.files[0]
    if (!file) return
    if (file.size > limit) {
      error = 'World transfers are limited to 64 MiB.'
      return
    }
    try {
      selectedWorld = new Uint8Array(await file.arrayBuffer())
    } catch {
      error = 'Could not read the world file. Choose a local copy and try again.'
    }
  }
  picker.click()
}

export function take_world_file() {
  const file = selectedWorld
  selectedWorld = undefined
  return file
}

export function world_list_changed() {
  const changed = listChanged
  listChanged = false
  return changed
}

function openDatabase() {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open('rustcraft', 1)
    request.onupgradeneeded = () => request.result.createObjectStore('worlds', { keyPath: 'key' })
    request.onerror = () => reject(request.error)
    request.onsuccess = () => {
      db = request.result
      db.onversionchange = () => db.close()
      const records = db.transaction('worlds').objectStore('worlds').getAll()
      records.onerror = () => reject(records.error)
      records.onsuccess = () => {
        for (const record of records.result) saves.set(record.key, record)
        resolve()
      }
    }
  })
}
export function worlds() {
  return JSON.stringify([...saves.values()].sort((a, b) => b.time - a.time)
    .map(({key, name, details}) => [key, name, details]))
}
export function read_world(key) { return saves.get(key)?.data }
export function saving() { return pending !== 0 }
export function storage_error() {
  const result = error
  error = undefined
  return result
}
function commit(key, next) {
  let transaction
  try {
    transaction = db.transaction('worlds', 'readwrite')
  } catch {
    error = 'World storage unavailable. Check your browser settings.'
    return
  }
  ++pending
  const store = transaction.objectStore('worlds')
  const previous = store.get(key)
  let conflict = false
  previous.onsuccess = () => {
    // Compare and replace inside a single transaction, even across tabs.
    if (previous.result?.revision !== saves.get(key)?.revision) {
      conflict = true
      transaction.abort()
    } else if (next) store.put(next)
    else store.delete(key)
  }
  transaction.oncomplete = () => {
    listChanged = true
    if (next) saves.set(key, next)
    else {
      saves.delete(key)
      try { localStorage.removeItem('rustcraft/' + key) } catch { /* Site storage was disabled. */ }
    }
    --pending
  }
  transaction.onabort = () => {
    --pending
    error = conflict ? 'This world changed in another tab. Reload before playing it again.'
      : 'Could not save your world. Check free space and site storage permissions, then retry.'
  }
}
export function commit_world(key, name, details, data) {
  commit(key, {key, name, details, data, time: Date.now(), revision: crypto.randomUUID()})
}
export function delete_world(key) { commit(key, null) }

export async function prepare() {
  await openDatabase()
  document.addEventListener('pointerlockerror', unavailable)
  document.addEventListener('pointerlockchange', () => {
    fallback = false
    lost = requested && mouseMode() && !document.pointerLockElement
    hint.hidden = !lost
  })
  document.addEventListener('mousemove', event => {
    if (mouseMode() && (document.pointerLockElement === canvas || (fallback && event.altKey))) {
      delta[0] += event.movementX
      delta[1] += event.movementY
    }
  })
  // A finger or pen grants media activation on release. Listen before the
  // gameplay overlay consumes the pointer event.
  document.addEventListener('pointerup', event => {
    if (event.pointerType !== 'mouse') unlock()
  }, true)
  document.addEventListener('focusout', event => {
    if (!controllerConnected || !chatOpen || !event.target.matches('body > input[type=text]')) return
    // eframe briefly blurs and refocuses its editor during normal IME input.
    queueMicrotask(() => {
      if (!chatOpen || !unfocusedGame()) return
      canvas.focus({ preventScroll: true })
      dismissed = true
    })
  })
  // A controller mapped as a pointer can emit a second primary click for
  // RT. Intercept it before touch/mouse handoff, even before the next poll.
  let triggerClick = false
  function filterTrigger(event) {
    if (event.button !== 0 || (event.pointerType && event.pointerType !== 'mouse')) return
    if (event.type === 'pointerdown' || event.type === 'mousedown') {
      const pad = requested && event.target === canvas && standardPad()
      triggerClick = !!pad && down(pad.buttons[7])
    }
    if (!triggerClick || event.target !== canvas) return
    event.preventDefault()
    event.stopImmediatePropagation()
    if (event.type === 'click') triggerClick = false
  }
  for (const type of ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click']) {
    document.addEventListener(type, filterTrigger, true)
  }
  installTouch(canvas, delta, (event, changed) => {
    if (mouseMode()) unlock()
    if (changed) capture(requested, false)
    if (mouseMode() && requested && !fallback && !document.pointerLockElement) {
      clicked = true
      // A primary click grabs the mouse without digging. Preserve the first
      // Use press even when capture is delayed or the browser declines it.
      if (event.button !== useButton) event.stopImmediatePropagation()
      lock()
    }
    return requested
  })
  // Pointer Events use pointermove for every mouse button transition
  // between the first press and last release. eframe listens only to
  // pointerdown/up. Forward just these missing edges while playing.
  canvas.addEventListener('pointermove', event => {
    if (!requested || event.pointerType !== 'mouse' || event.button < 0 || !mouseMode()) return
    const mask = [1, 4, 2, 8, 16][event.button]
    if (mask && (event.buttons & ~mask)) {
      const type = event.buttons & mask ? 'pointerdown' : 'pointerup'
      canvas.dispatchEvent(new PointerEvent(type, event))
    }
  })
  window.addEventListener('blur', () => playKeys.clear())
  window.addEventListener('keyup', event => {
    const key = playKeys.get(event.code)
    playKeys.delete(event.code)
    if (key && key !== event.key) {
      // A newly focused text field still gets its own unmodified event.
      if (event.target === canvas) event.stopImmediatePropagation()
      canvas.dispatchEvent(new KeyboardEvent('keyup', { code: event.code, key, bubbles: true,
        shiftKey: event.shiftKey, ctrlKey: event.ctrlKey, metaKey: event.metaKey, altKey: event.altKey }))
    }
  }, true)
  window.addEventListener('keydown', event => {
    unlock()
    // Keep browser commands available, including on non-US layouts.
    // Let egui handle cursor navigation when its text inputs are active.
    const command = event.ctrlKey || event.metaKey
    if (!event.repeat) playKeys.delete(event.code)
    if ((requested || menuKeys) && event.target === canvas && event.code && !command && !event.altKey) {
      // eframe web receives the logical symbol only. Keep the
      // hotbar row available while sneaking and across keyboard layouts.
      // Preserve a logical slash (e.g. German Shift+7). Pin the initial
      // symbol through OS repeats even when Shift changes mid-press.
      const key = playKeys.get(event.code) ?? (
        event.key === '/' ? '/' : /^Digit[0-9]$/.test(event.code) ? event.code.slice(-1)
          : event.code === 'Slash' && event.key === '?' ? '/' : event.key
      )
      if (!event.repeat) playKeys.set(event.code, key)
      if (event.key !== key) {
        event.stopImmediatePropagation()
        canvas.dispatchEvent(new KeyboardEvent('keydown', { code: event.code, key,
          bubbles: true, repeat: event.repeat, shiftKey: event.shiftKey }))
        return
      }
    }
    const appMenu = command && ['o', 'p', 's'].includes(event.key.toLowerCase())
    const navigation = requested && (command || event.altKey) &&
      ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Tab', 'Backspace'].includes(event.key)
    if (appMenu || navigation) {
      event.stopPropagation()
    }
  }, true)
  window.addEventListener('beforeunload', event => {
    if (pending || unsavedCheckpoint || error) {
      event.preventDefault()
      event.returnValue = true
    }
  })
}
