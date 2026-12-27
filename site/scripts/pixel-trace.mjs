// Opt-in trace of the scripted seam edit. Timings for the traced run are
// deliberately separate from the normal benchmark. Sampling disturbs it.
import sharp from 'sharp'
import assert from 'node:assert/strict'

export async function installTrace(page) {
  await page.addInitScript(() => {
    const mark = performance.mark.bind(performance)
    let active = false, waiting = false
    let updated = new WeakSet()
    const passes = new WeakMap()
    const encoders = new WeakSet()
    const submissions = new WeakSet()
    performance.mark = function (name, options) {
      if (name === 'rustcraft-placed' || name === 'rustcraft-removed') {
        active = true
        updated = new WeakSet()
      }
      if (name === 'rustcraft-published') waiting = true
      return mark(name, options)
    }
    const WorkerClass = window.Worker
    window.Worker = class extends WorkerClass {
      constructor(url, options) {
        super(url, options)
        this.terrain = options?.name === 'RustCraft terrain'
        if (this.terrain) this.addEventListener('message', () => {
          if (active) mark('rustcraft-received')
        })
      }
      postMessage(...args) {
        if (this.terrain && active) mark('rustcraft-sent')
        return super.postMessage(...args)
      }
    }
    const write = GPUQueue.prototype.writeBuffer
    GPUQueue.prototype.writeBuffer = function (buffer, ...args) {
      if (active && buffer.label === 'Chunk mesh') {
        updated.add(buffer)
        mark('rustcraft-write')
      }
      return write.call(this, buffer, ...args)
    }
    // Follow the exact command buffer that draws a changed mesh. The
    // frame can contain other work and more than one queue submission.
    const begin = GPUCommandEncoder.prototype.beginRenderPass
    GPUCommandEncoder.prototype.beginRenderPass = function (...args) {
      const pass = begin.apply(this, args)
      if (waiting) passes.set(pass, this)
      return pass
    }
    const bind = GPURenderPassEncoder.prototype.setVertexBuffer
    const bound = new WeakSet()
    GPURenderPassEncoder.prototype.setVertexBuffer = function (slot, buffer, ...args) {
      if (waiting && slot === 0) {
        if (updated.has(buffer)) bound.add(this)
        else bound.delete(this)
      }
      return bind.call(this, slot, buffer, ...args)
    }
    const draw = GPURenderPassEncoder.prototype.drawIndexed
    GPURenderPassEncoder.prototype.drawIndexed = function (...args) {
      const result = draw.apply(this, args)
      if (waiting && bound.has(this) && passes.has(this)) {
        encoders.add(passes.get(this))
        waiting = false
        mark('rustcraft-drawn')
      }
      return result
    }
    const finish = GPUCommandEncoder.prototype.finish
    GPUCommandEncoder.prototype.finish = function (...args) {
      const result = finish.apply(this, args)
      if (encoders.has(this)) submissions.add(result)
      return result
    }
    const submit = GPUQueue.prototype.submit
    GPUQueue.prototype.submit = function (commands) {
      const list = Array.from(commands)
      const result = submit.call(this, list)
      if (list.some(command => submissions.has(command))) {
        mark('rustcraft-submitted')
        this.onSubmittedWorkDone().then(() => mark('rustcraft-completed'))
      }
      return result
    }
  })
}

export async function tracePixels(page) {
  await page.waitForFunction(() => performance.getEntriesByName('rustcraft-placed').length > 0, null, { timeout: 180000 })
  // The stone is eleven blocks ahead and just above the reticle. The
  // fixed pixel bounds apply only to this 1920 × 1080, 100% fixture.
  const clip = { x: 840, y: 335, width: 240, height: 180 }
  const samples = []
  const time = () => page.evaluate(() => performance.now())
  const start = await time()
  while (await time() - start < 3600) {
    const from = await time()
    const png = await page.screenshot({ clip })
    const to = await time()
    samples.push({ from, to, png })
  }
  const events = await page.evaluate(() => performance.getEntriesByType('mark')
    .filter(m => m.name.startsWith('rustcraft-')).map(m => [m.name.slice(10), m.startTime]))
  let last = -1
  for (const step of ['placed', 'sent', 'received', 'write', 'published', 'drawn', 'submitted', 'completed']) {
    last = events.findIndex(([name], i) => i > last && name === step)
    assert(last >= 0, 'missing trace step: ' + step)
  }
  for (const s of samples) s.rgb = await sharp(s.png).removeAlpha().raw().toBuffer()
  const distance = (a, b) => {
    let total = 0
    for (let i = 0; i < a.rgb.length; i++) total += Math.abs(a.rgb[i] - b.rgb[i])
    return total / a.rgb.length
  }
  const a = samples[0]
  const b = samples.reduce((best, s) => distance(a, s) > distance(a, best) ? s : best)
  const spread = distance(a, b)
  assert(spread > 0.5, 'missing visible change in edit region')
  const frames = samples.map(s => ({ from: s.from, to: s.to, a: distance(a, s), b: distance(b, s) }))
  return { clip, spread, events, frames }
}
