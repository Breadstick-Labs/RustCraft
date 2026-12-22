// A single caller serializes requests. Keep world generation and WebGPU off the UI thread.
import init, { Studio, examples, chest_sound } from './engine/studio.js'

let studio
self.onmessage = async ({ data }) => {
  try {
    if (data.init) {
      await init()
      const list = JSON.parse(examples())
      studio = new Studio(list[0][1])
      self.postMessage(list)
    } else if ('filter' in data) {
      self.postMessage(JSON.parse(studio.search(data.filter, data.query)))
    } else if ('detail' in data) {
      const detail = JSON.parse(studio.detail(data.states, data.detail))
      if (detail.chest) {
        const { id } = detail.chest
        detail.chest.open = chest_sound(id, true)
        detail.chest.close = chest_sound(id, false)
      }
      self.postMessage(detail)
    } else if ('source' in data) {
      studio.apply(data.source)
      self.postMessage(JSON.parse(studio.info()))
    } else {
      if (!navigator.gpu) throw Error('WebGPU is unavailable. Try a WebGPU browser with hardware acceleration.')
      let pixels
      if (data.icons) pixels = await studio.icons(data.states, Uint32Array.from(data.icons), data.storybook)
      else if (data.inspect) pixels = await studio.inspect(JSON.stringify(data.inspect))
      else pixels = await studio.frame(data.frame)
      self.postMessage(pixels, [pixels.buffer])
    }
  } catch (error) {
    self.postMessage({ error: String(error) })
  }
}
