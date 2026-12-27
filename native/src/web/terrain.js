// One dedicated module worker per live stream. Clone the already compiled
// module, never the game's live Wasm memory or its WebGPU objects.
const timeout = 5000
let engine

if (typeof document === 'undefined') {
  self.onmessage = async ({ data }) => {
    try {
      if (data.module) {
        // wasm-bindgen puts this snippet at snippets/<crate>/src/web/.
        engine = import('../../../../rustcraft.js').then(({ initSync, terrain_job }) => {
          const { memory } = initSync({ module: data.module })
          return { memory, terrain_job }
        })
        await engine
      } else {
        const { memory, terrain_job } = await engine
        const result = terrain_job(data)
        self.postMessage({ result, bytes: memory.buffer.byteLength }, [result.buffer])
      }
    } catch {
      self.postMessage(null)
      self.close()
    }
  }
}

export function terrain_start(module) {
  const worker = new Worker(import.meta.url, { type: 'module', name: 'RustCraft terrain' })
  const state = { worker, ready: [], outstanding: 0, failed: false, resumed: 0, peak: 0 }
  const failed = () => { state.failed = true }
  worker.onmessageerror = failed
  worker.onerror = event => {
    event.preventDefault()
    failed()
  }
  worker.onmessage = ({ data }) => {
    if (!(data?.result instanceof Uint8Array) || !data.result.length || state.ready.length >= state.outstanding) {
      failed()
      return
    }
    state.peak = Math.max(state.peak, data.bytes)
    state.ready.push(data.result)
  }
  state.visible = () => { state.resumed = performance.now() }
  document.addEventListener('visibilitychange', state.visible)
  try {
    worker.postMessage({ module })
    return state
  } catch (error) {
    terrain_stop(state)
    throw error
  }
}

export function terrain_stop(state) {
  document.removeEventListener('visibilitychange', state.visible)
  state.worker.terminate()
  state.ready.length = 0
}

export function terrain_send(state, bytes) {
  // wasm-bindgen gives a view into live Wasm memory. Copy before transfer.
  const packet = bytes.slice()
  state.worker.postMessage(packet, [packet.buffer])
  if (state.outstanding++ === 0) state.resumed = performance.now()
}

export function terrain_receive(state) {
  if (state.failed || (!document.hidden && !state.ready.length && performance.now() - state.resumed > timeout)) {
    return null
  }
  if (!state.ready.length) return undefined
  --state.outstanding
  state.resumed = performance.now()
  return state.ready.shift()
}

export function terrain_memory(state) {
  return state.peak
}
