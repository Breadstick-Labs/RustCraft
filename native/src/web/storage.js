// World data is an opaque Rust string. Parsing it in JavaScript would round
// seeds, entity identities and compound item payloads above 2^53.
const saves = new Map()
let backups = []
let db, error, selected, pending = 0, listChanged = false

export function openDatabase() {
  return new Promise((resolve, reject) => {
    // A v1 tab must close before a v2 writer can create an incompatible save.
    // A subsequent attempt by that client to open v1 fails with VersionError.
    const request = indexedDB.open('rustcraft', 2)
    let blocked = false
    request.onblocked = () => {
      blocked = true
      reject(new Error('Close other RustCraft tabs, then reload to open your worlds.'))
    }
    request.onupgradeneeded = event => {
      if (blocked) return request.transaction.abort()
      const database = request.result
      if (event.oldVersion === 0) database.createObjectStore('worlds', { keyPath: 'key' })
      if (event.oldVersion < 2) database.createObjectStore('recovery', { keyPath: 'id' })
    }
    request.onerror = () => reject(request.error)
    request.onsuccess = () => {
      if (blocked) return request.result.close()
      db = request.result
      db.onversionchange = () => {
        db.close()
        error = 'World storage changed. Reload this tab before playing.'
      }
      const read = db.transaction(['worlds', 'recovery'])
      const records = read.objectStore('worlds').getAll()
      // Only load the names and keys. Keep cold recovery data out of memory.
      const ids = read.objectStore('recovery').getAllKeys()
      read.onabort = () => reject(read.error)
      read.oncomplete = () => {
        saves.clear()
        for (const record of records.result) saves.set(record.key, record)
        backups = ids.result
        resolve()
      }
    }
  })
}

export function worlds() {
  const time = row => Number.isFinite(row.time) ? row.time : 0
  return JSON.stringify([...saves.values()].sort((a, b) => time(b) - time(a))
    .filter(row => typeof row.key === 'string')
    .map(({key, name, details}) => {
      const format = world_format(key)
      const status = format === 1 ? 'Open to back up and upgrade'
        : format === 2 && typeof details === 'string' ? details : 'Check version or restore a copy'
      return [key, typeof name === 'string' ? name : 'Unavailable world', status]
    }))
}
export function read_world(key) {
  const value = saves.get(key)?.data
  return typeof value === 'string' ? value : undefined
}
export function world_format(key) {
  const record = saves.get(key)
  return !record || !Object.hasOwn(record, 'format') ? 1 : record.format === 2 ? 2 : 0
}
export function saving() { return pending !== 0 }
export function problem() { return Boolean(error) }
export function storage_error() {
  const result = error
  error = undefined
  return result
}
export function world_list_changed() {
  const changed = listChanged
  listChanged = false
  return changed
}

function sameRow(a, b) {
  // Missing revision was valid in the earliest store. Even then a changed
  // payload, deletion or replacement must not compare equal.
  return a === b || Boolean(a && b && a.key === b.key && a.revision === b.revision &&
    a.format === b.format && a.name === b.name && a.time === b.time && a.details === b.details &&
    a.data === b.data && a.fallen === b.fallen)
}

export function fallen(key) {
  return Boolean(saves.get(key)?.fallen) || localStorage.getItem('rustcraft/' + key) !== null
}

const unavailable = 'World storage unavailable. Check site permissions and reload.'
const conflict = 'This world changed in another tab. Reload before playing it again.'
const full = 'Could not save your world. Check free space and site storage permissions, then retry.'

function commit(key, next, checksum, expectedMarker) {
  let tx
  const original = saves.get(key)
  const upgrade = checksum !== undefined
  let marker = false
  try {
    if (upgrade) {
      marker = fallen(key)
      // Rust hashed this exact marker with the original bytes. A change
      // during hashing would otherwise produce an unusable recovery copy.
      if (marker !== expectedMarker) {
        error = conflict
        return
      }
    }
    if (next && (original?.fallen || marker)) next.fallen = true
    tx = upgrade
      ? db.transaction(['worlds', 'recovery'], 'readwrite', { durability: 'strict' })
      : db.transaction('worlds', 'readwrite')
  } catch {
    error = unavailable
    return
  }
  ++pending
  const store = tx.objectStore('worlds')
  let reason = full
  let copy
  function abort(message) {
    reason = message
    tx.abort()
  }
  function publish() {
    if (!next) return store.delete(key)
    store.put(next)
    if (upgrade) {
      const readback = store.get(key)
      readback.onsuccess = () => {
        if (!sameRow(readback.result, next) || marker !== fallen(key)) abort(conflict)
      }
    }
  }
  const previous = store.get(key)
  previous.onsuccess = () => {
    // All writers compare against the same committed cache. No cache changes
    // until oncomplete, even if every individual request succeeded.
    if (!sameRow(previous.result, original)) return abort(conflict)
    if (!upgrade) return publish()
    if (!original || marker !== fallen(key)) return abort(conflict)
    const recovery = tx.objectStore('recovery')
    const id = [Date.now(), next.name, crypto.randomUUID()]
    copy = {id, original: previous.result, marker, checksum}
    recovery.add(copy)
    const verify = recovery.get(id)
    verify.onsuccess = () => {
      const saved = verify.result
      if (!saved || !sameRow(saved.original, original) || saved.marker !== marker ||
        saved.checksum !== checksum) return abort('Recovery verification failed. Keep the original world.')
      publish()
    }
  }
  tx.oncomplete = () => {
    listChanged = true
    if (copy) backups.push(copy.id)
    if (next) saves.set(key, next)
    else {
      saves.delete(key)
      try { localStorage.removeItem('rustcraft/' + key) } catch { /* Site storage was disabled. */ }
    }
    --pending
  }
  tx.onabort = () => {
    --pending
    error = reason
  }
}

function row(key, name, details, data) {
  return {key, name, details, data, format: 2, time: Date.now(), revision: crypto.randomUUID()}
}

export function commit_world(key, name, details, data) {
  commit(key, row(key, name, details, data))
}
export function rename_world(key, name, data) {
  commit(key, {...saves.get(key), name, data, time: Date.now(), revision: crypto.randomUUID()})
}
export function upgrade_world(key, name, details, data, checksum, marker) {
  commit(key, row(key, name, details, data), checksum, marker)
}
export function delete_world(key) { commit(key, null) }

export function recovery_list() {
  return JSON.stringify(backups.map(id => {
    if (!Array.isArray(id) || id.length !== 3 || !Number.isSafeInteger(id[0]) ||
        typeof id[1] !== 'string' || typeof id[2] !== 'string') {
      return ['', 'Unrecognized recovery copy', 'Check site storage']
    }
    return [JSON.stringify(id), id[1], new Date(id[0]).toLocaleString()]
  }))
}

// Fetch on demand. Rust verifies the original digest and runs the historical
// reader before a fresh, isolated record can be published.
export function read_recovery(id) {
  selected = undefined
  let tx
  let request
  try {
    const key = JSON.parse(id)
    tx = db.transaction('recovery')
    request = tx.objectStore('recovery').get(key)
  } catch {
    error = unavailable
    return
  }
  ++pending
  tx.oncomplete = () => {
    --pending
    const row = request.result
    if (typeof row?.original?.data === 'string' && typeof row.checksum === 'string' &&
        typeof row.marker === 'boolean') selected = row
    else error = 'Recovery copy unavailable. Reload and check site storage.'
  }
  tx.onabort = () => { --pending; error = unavailable }
}
export function take_recovery() {
  if (!selected) return
  const copy = selected
  selected = undefined
  return JSON.stringify({ data: copy.original.data, checksum: copy.checksum, marker: copy.marker })
}
export function restore_world(name, details, data, marker, legacy) {
  const key = crypto.randomUUID()
  // Store the recovered marker with its new key in one transaction. The
  // separate original localStorage marker remains untouched.
  const recovered = { ...row(key, name, details, data), fallen: marker }
  if (legacy) delete recovered.format
  commit(key, recovered)
}
