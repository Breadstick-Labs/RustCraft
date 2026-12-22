// A single caller serializes requests. Keep world generation and WebGPU off the UI thread.
import init, { Studio, examples } from './engine/studio.js'

let studio
self.onmessage = async ({ data }) => {
  try {
    if (data.init) {
      await init()
      self.postMessage(JSON.parse(examples()))
    } else if ('source' in data) {
      if (studio) studio.apply(data.source)
      else studio = new Studio(data.source)
      self.postMessage(JSON.parse(studio.info()))
    } else {
      if (!navigator.gpu) throw Error('WebGPU is unavailable. Try a WebGPU browser with hardware acceleration.')
      const pixels = await studio.frame(data.frame)
      self.postMessage(pixels, [pixels.buffer])
    }
  } catch (error) {
    self.postMessage({ error: String(error) })
  }
}
