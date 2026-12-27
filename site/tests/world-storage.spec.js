// Exercise real IndexedDB, independently of GPU availability. These requests
// are served inside a disposable browser context and never reach a server.
import { expect, test } from '@playwright/test'
import { readFileSync } from 'node:fs'

const storage = readFileSync(new URL('../../native/src/web/storage.js', import.meta.url), 'utf8')
const address = 'http://127.0.0.1:8793/world-storage/'
const old = {key: 'legacy', name: 'Creek', time: 3, details: 'Day 1', data: '{"owner":18446744073709551615}'}

async function open(page, first = false) {
  await page.goto(address)
  if (first) {
    await page.evaluate(async row => {
      const db = await new Promise((resolve, reject) => {
        const request = indexedDB.open('rustcraft', 1)
        request.onupgradeneeded = () => request.result.createObjectStore('worlds', { keyPath: 'key' })
        request.onsuccess = () => resolve(request.result)
        request.onerror = () => reject(request.error)
      })
      const tx = db.transaction('worlds', 'readwrite')
      tx.objectStore('worlds').put(row)
      await new Promise(resolve => { tx.oncomplete = resolve })
      db.close()
    }, old)
  }
  await page.evaluate(async () => {
    window.worlds = await import('./storage.js')
    await worlds.openDatabase()
  })
}

async function records(page, store) {
  return page.evaluate(async store => {
    const read = req => new Promise((resolve, reject) => {
      req.onsuccess = () => resolve(req.result)
      req.onerror = () => reject(req.error)
    })
    const db = await read(indexedDB.open('rustcraft'))
    try { return await read(db.transaction(store).objectStore(store).getAll()) } finally { db.close() }
  }, store)
}

async function saved(page) {
  await page.waitForFunction(() => !worlds.saving())
  return page.evaluate(() => worlds.storage_error())
}

test.beforeEach(async ({context}) => {
  await context.route(address + '**', route => route.fulfill(
    route.request().url() === address
      ? { contentType: 'text/html', body: '<title>Storage test</title>' }
      : { contentType: 'text/javascript', body: storage }
  ))
})

test('upgrade reads back both records, preserves u64 and refuses an old writer', async ({page}) => {
  await open(page, true)
  const before = await page.evaluate(() => {
    localStorage.setItem('rustcraft/legacy', 'fallen')
    worlds.upgrade_world('legacy', 'Creek', 'Day 1', 'current', 'hash', true)
    return [worlds.saving(), worlds.read_world('legacy'), worlds.recovery_list()]
  })
  expect(before).toEqual([true, old.data, '[]'])
  expect(await saved(page)).toBeUndefined()
  const [copy] = await records(page, 'recovery')
  expect(copy.original).toEqual(old)
  expect(copy.marker).toBe(true)
  for (const data of ['rotated', 'saved twice']) {
    await page.evaluate(data => worlds.commit_world('legacy', 'Creek', 'Day 2', data), data)
    expect(await saved(page)).toBeUndefined()
  }
  expect((await records(page, 'recovery'))[0].original).toEqual(old)
  await page.evaluate(() => worlds.read_recovery(JSON.parse(worlds.recovery_list())[0][0]))
  expect(await saved(page)).toBeUndefined()
  const result = await page.evaluate(() => {
    const original = JSON.parse(worlds.take_recovery())
    worlds.restore_world('Creek (recovered)', 'Day 1', original.data, original.marker, true)
    return original
  })
  expect(result).toEqual({data: old.data, marker: true, checksum: 'hash'})
  expect(await saved(page)).toBeUndefined()
  const restored = (await records(page, 'worlds')).find(row => row.key !== old.key)
  expect(restored.data).toEqual(old.data)
  expect(restored.fallen).toBe(true)
  expect(await page.evaluate(() => new Promise(resolve => {
    const v1 = indexedDB.open('rustcraft', 1)
    v1.onerror = () => resolve(v1.error.name)
    v1.onsuccess = () => resolve('opened')
  }))).toBe('VersionError')
})

test('a blocked database change requires a fresh open and keeps the v1 data', async ({page}) => {
  await page.goto(address)
  const reason = await page.evaluate(async row => {
    const oldTab = await new Promise((resolve, reject) => {
      const create = indexedDB.open('rustcraft', 1)
      create.onupgradeneeded = () => create.result.createObjectStore('worlds', { keyPath: 'key' })
      create.onsuccess = () => resolve(create.result)
      create.onerror = () => reject(create.error)
    })
    const write = oldTab.transaction('worlds', 'readwrite')
    write.objectStore('worlds').put(row)
    await new Promise(resolve => { write.oncomplete = resolve })
    window.worlds = await import('./storage.js')
    try {
      await worlds.openDatabase()
      return 'Unexpectedly opened the incompatible store'
    } catch (e) {
      return e.message
    } finally {
      oldTab.close()
    }
  }, old)
  expect(reason).toContain('Close other RustCraft tabs')
  await page.evaluate(() => worlds.openDatabase())
  expect(await records(page, 'worlds')).toEqual([old])
  expect(await records(page, 'recovery')).toHaveLength(0)
  expect(await page.evaluate(() => JSON.parse(worlds.worlds())[0][2])).toContain('upgrade')
})

test('a newer marker remains visible for diagnosis and is never treated as a legacy row', async ({page}) => {
  await open(page, true)
  const future = { ...old, format: 87, details: 'future world' }
  await page.evaluate(row => new Promise((resolve, reject) => {
    const request = indexedDB.open('rustcraft')
    request.onsuccess = () => {
      const tx = request.result.transaction('worlds', 'readwrite')
      tx.objectStore('worlds').put(row)
      tx.oncomplete = () => { request.result.close(); resolve() }
      tx.onabort = () => reject(tx.error)
    }
  }), future)
  await open(page)
  expect(await page.evaluate(() => worlds.world_format('legacy'))).toBe(0)
  expect(await page.evaluate(() => worlds.worlds())).toContain('Check version')
  expect(await records(page, 'worlds')).toEqual([future])
})

test('two tabs cannot replace each other even if neither record has a revision', async ({page, context}) => {
  await open(page, true)
  const other = await context.newPage()
  await open(other)
  await other.evaluate(row => new Promise(resolve => {
    const db = indexedDB.open('rustcraft')
    db.onsuccess = () => {
      const tx = db.result.transaction('worlds', 'readwrite')
      tx.objectStore('worlds').put({...row, data: 'older reader changed the payload'})
      tx.oncomplete = () => {db.result.close(); resolve()}
    }
  }), old)
  await page.evaluate(() => worlds.upgrade_world('legacy', 'Creek', 'Day 1', 'current', 'hash', false))
  expect(await saved(page)).toContain('another tab')
  expect(await records(page, 'recovery')).toHaveLength(0)
  expect((await records(page, 'worlds'))[0].data).toBe('older reader changed the payload')
  expect(await page.evaluate(() => worlds.read_world('legacy'))).toBe(old.data)
})

for (const operation of ['add', 'put']) {
  test('aborted upgrade during ' + operation + ' preserves the original and can retry', async ({page}) => {
    await open(page, true)
    await page.evaluate(operation => {
      const original = IDBObjectStore.prototype[operation]
      IDBObjectStore.prototype[operation] = function (...args) {
        IDBObjectStore.prototype[operation] = original
        const request = original.apply(this, args)
        request.addEventListener('success', () => this.transaction.abort())
        return request
      }
      worlds.upgrade_world('legacy', 'Creek', 'Day 1', 'current', 'hash', false)
    }, operation)
    expect(await saved(page)).toContain('free space')
    expect(await records(page, 'recovery')).toHaveLength(0)
    expect(await records(page, 'worlds')).toEqual([old])
    expect(await page.evaluate(() => worlds.read_world('legacy'))).toBe(old.data)
    await page.evaluate(() => worlds.upgrade_world('legacy', 'Creek', 'Day 1', 'current', 'hash', false))
    expect(await saved(page)).toBeUndefined()
    expect(await records(page, 'recovery')).toHaveLength(1)
  })
}

test('an actual browser quota failure keeps the old checkpoint and clears the busy state', async ({page, context}) => {
  await page.goto(address)
  const client = await context.newCDPSession(page)
  const origin = new URL(address).origin
  await client.send('Storage.overrideQuotaForOrigin', { origin, quotaSize: 128 * 1024 })
  await open(page, true)
  const quota = await client.send('Storage.getUsageAndQuota', {origin})
  expect(quota.overrideActive).toBe(true)
  expect(quota.quota).toBe(128 * 1024)
  try {
    await page.evaluate(() => {
      const payload = Array.from({length: 50000}, () => crypto.randomUUID()).join('')
      worlds.upgrade_world('legacy', 'Creek', 'Day 1', payload, 'hash', false)
    })
    const error = await saved(page)
    expect(error).toContain('free space')
    expect(await records(page, 'worlds')).toEqual([old])
    expect(await records(page, 'recovery')).toHaveLength(0)
    expect(await page.evaluate(() => worlds.read_world('legacy'))).toBe(old.data)
  } finally {
    await client.send('Storage.overrideQuotaForOrigin', { origin })
    await client.detach()
  }
})

test('a competing Hardcore marker change aborts both stores without clearing the marker', async ({page}) => {
  await open(page, true)
  await page.evaluate(() => {
    worlds.upgrade_world('legacy', 'Creek', 'Day 1', 'current', 'hash', false)
    localStorage.setItem('rustcraft/legacy', 'fallen')
  })
  expect(await saved(page)).toContain('another tab')
  expect(await records(page, 'recovery')).toHaveLength(0)
  expect(await records(page, 'worlds')).toEqual([old])
  expect(await page.evaluate(() => worlds.fallen('legacy'))).toBe(true)
})

test('a marker changed while hashing cannot publish an unverifiable backup', async ({page}) => {
  await open(page, true)
  await page.evaluate(() => {
    localStorage.setItem('rustcraft/legacy', 'fallen')
    worlds.upgrade_world('legacy', 'Creek', 'Day 1', 'current', 'hash', false)
  })
  expect(await saved(page)).toContain('another tab')
  expect(await records(page, 'worlds')).toEqual([old])
  expect(await records(page, 'recovery')).toEqual([])
})

test('an unreadable recovery row cannot restore a stale selection or break the world list', async ({page}) => {
  await open(page, true)
  await page.evaluate(() => worlds.upgrade_world('legacy', 'Creek', 'Day 1', 'current', 'hash', false))
  expect(await saved(page)).toBeUndefined()
  const id = await page.evaluate(() => JSON.parse(worlds.recovery_list())[0][0])
  await page.evaluate(id => worlds.read_recovery(id), id)
  expect(await saved(page)).toBeUndefined()
  await page.evaluate(id => new Promise((resolve, reject) => {
    const db = indexedDB.open('rustcraft')
    db.onsuccess = () => {
      const tx = db.result.transaction('recovery', 'readwrite')
      tx.objectStore('recovery').put({ id: JSON.parse(id) })
      tx.onabort = () => reject(tx.error)
      tx.oncomplete = () => { db.result.close(); resolve() }
    }
    db.onerror = () => reject(db.error)
  }), id)
  await page.evaluate(id => worlds.read_recovery(id), id)
  expect(await saved(page)).toContain('unavailable')
  expect(await page.evaluate(() => worlds.take_recovery())).toBeUndefined()
  expect((await records(page, 'worlds')).map(row => row.data)).toEqual(['current'])
})
