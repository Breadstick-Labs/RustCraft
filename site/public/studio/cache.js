// An exclusive lock identifies the owner even if another tab is preparing the same film.
// Crashes release locks automatically. Reclaim orphan databases on the next visit.
const prefix = 'rustcraft-studio-preview-'
const limit = 128 * 1024 * 1024

export async function cleanup() {
  if (!navigator.locks || !indexedDB.databases) return
  for (const { name } of await indexedDB.databases()) {
    if (name?.startsWith(prefix)) {
      await navigator.locks.request(name, { ifAvailable: true }, lock => {
        if (lock) indexedDB.deleteDatabase(name)
      })
    }
  }
}

export function createCache() {
  if (!navigator.locks || !window.indexedDB || !indexedDB.databases) {
    throw Error('Preparing frames needs IndexedDB and Web Locks.')
  }
  const name = prefix + crypto.randomUUID()
  return new Promise((resolve, reject) => {
    navigator.locks.request(name, async () => {
      const db = await new Promise((ok, fail) => {
        const request = indexedDB.open(name, 1)
        request.onupgradeneeded = () => request.result.createObjectStore('frames')
        request.onerror = () => fail(request.error)
        request.onsuccess = () => ok(request.result)
      })
      let bytes = 0
      function access(mode, callback) {
        return new Promise((ok, fail) => {
          const tx = db.transaction('frames', mode)
          const request = callback(tx.objectStore('frames'))
          tx.oncomplete = () => ok(request.result)
          tx.onabort = () => fail(tx.error)
        })
      }
      await new Promise(release => resolve({
        async put(index, png) {
          bytes += png.size + 256
          if (bytes > limit) throw Error('Prepared frames exceed 128 MiB.')
          await access('readwrite', store => store.add(png, index))
        },
        get: index => access('readonly', store => store.get(index)),
        close() {
          db.close()
          indexedDB.deleteDatabase(name)
          release()
        },
      }))
    }).catch(reject)
  })
}
