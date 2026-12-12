// Browser APIs that need a user gesture or asynchronous database transaction.
// Game state, rendering and the multiplayer protocol live in Rust.
const canvas = document.getElementById('world')
const hint = document.getElementById('capture')
const title = new Audio('/copper-lake.mp3')
title.loop = true
title.volume = 0
let audio, ambient, active = false, musicLevel = 0
function unlock() {
  active = true
  if (!audio && window.AudioContext) {
    audio = new AudioContext()
    ambient = audio.createGain()
    ambient.gain.value = musicLevel
    ambient.connect(audio.destination)
  }
  if (audio?.state === 'suspended') audio.resume().catch(() => {})
  if (title.volume > 0 && title.paused) title.play().catch(() => {})
}
export function volumes(lake, music) {
  musicLevel = music
  if (ambient) ambient.gain.value = music
  if (title.volume === lake) return
  title.volume = lake
  if (!lake) title.pause()
  else if (active && title.paused) title.play().catch(() => {})
}
export function play_samples(samples, rate, music) {
  if (!audio) return
  const buffer = audio.createBuffer(1, samples.length, rate)
  buffer.copyToChannel(samples, 0)
  const source = audio.createBufferSource()
  source.buffer = buffer
  source.connect(music ? ambient : audio.destination)
  source.start()
}

let requested = false, lost = false, clicked = false, fallback = false
const captureHint = hint.textContent
const delta = [0, 0]
function unavailable() {
  if (!requested || document.pointerLockElement === canvas) return
  // Automatic capture can lose its gesture while terrain loads. Allow a real
  // canvas click before falling back on browsers that decline pointer lock.
  if (clicked || !canvas.requestPointerLock) {
    fallback = true
    hint.textContent = 'Look with arrow keys or Alt + mouse · Esc to pause'
  }
  hint.hidden = false
}
function lock() {
  if (!requested || document.pointerLockElement) return
  if (!canvas.requestPointerLock) return unavailable()
  try {
    canvas.requestPointerLock()?.catch(unavailable)
  } catch {
    unavailable()
  }
}
export function capture(on) {
  requested = on
  clicked = lost = fallback = false
  delta.fill(0)
  hint.textContent = captureHint
  hint.hidden = !on || document.pointerLockElement === canvas
  if (!on && document.pointerLockElement) document.exitPointerLock()
  if (on && (navigator.userActivation?.isActive || !canvas.requestPointerLock)) lock()
}
export function unlocked_look() { return fallback }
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
export function screen(name) {
  if (canvas.dataset.screen !== name) canvas.dataset.screen = name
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
    lost = requested && !document.pointerLockElement
    hint.hidden = !lost
  })
  document.addEventListener('mousemove', event => {
    if (document.pointerLockElement === canvas || (fallback && event.altKey)) {
      delta[0] += event.movementX
      delta[1] += event.movementY
    }
  })
  canvas.addEventListener('pointerdown', event => {
    unlock()
    if (requested && !fallback && !document.pointerLockElement) {
      clicked = true
      event.stopImmediatePropagation()
      lock()
    }
  }, true)
  window.addEventListener('keydown', event => {
    unlock()
    if (['F1', 'F2', 'F3', 'F5'].includes(event.key)) event.preventDefault()
  })
  window.addEventListener('beforeunload', event => {
    if (pending) {
      event.preventDefault()
      event.returnValue = true
    }
  })
}
