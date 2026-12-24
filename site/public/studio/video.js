// WebCodecs support checks don't guarantee that the device can actually start
// an encoder. Keep alternatives in order, and never retry rendering errors.
export async function configuration({ size: [width, height], fps }) {
  const choices = []
  if (window.VideoEncoder && window.VideoFrame) {
    for (const codec of ['vp09.00.31.08', 'vp8', 'avc1.42001f']) {
      const config = { codec, width, height, framerate: fps, bitrate: 3_000_000, latencyMode: 'realtime' }
      try {
        if ((await VideoEncoder.isConfigSupported(config)).supported) choices.push(config)
      } catch { /* Try the next codec. */ }
    }
  }
  // Lossy canvas WebP contains a single VP8 keyframe. Test the actual bytes,
  // since unsupported canvas encodings can silently return a PNG.
  try {
    const canvas = document.createElement('canvas')
    canvas.width = canvas.height = 2
    canvas.getContext('2d', { alpha: false }).fillRect(0, 0, 2, 2)
    await keyframe(canvas)
    choices.push({ codec: 'webp', width, height, framerate: fps })
  } catch { /* Only offer working formats. */ }
  return choices.length ? choices : null
}

async function keyframe(canvas) {
  const blob = await new Promise(resolve => canvas.toBlob(resolve, 'image/webp', .92))
  if (blob?.type !== 'image/webp') throw Error('This browser cannot encode WebP frames.')
  const data = new DataView(await blob.arrayBuffer())
  const tag = offset => data.getUint32(offset)
  if (data.byteLength >= 20 && tag(0) === 0x52494646 && tag(8) === 0x57454250) { // RIFF WEBP
    for (let i = 12; i + 8 <= data.byteLength;) {
      const length = data.getUint32(i + 4, true)
      if (i + 8 + length > data.byteLength) break
      if (tag(i) === 0x56503820 && length >= 10 && !(data.getUint8(i + 8) & 1)) { // VP8
        return new Uint8Array(data.buffer, i + 8, length)
      }
      i += 8 + length + (length % 2)
    }
  }
  throw Error('The browser did not produce a VP8 keyframe.')
}

const description = error => error?.message || String(error)
export const format = config => config.codec.startsWith('avc') ? 'MP4' : 'WebM'

export async function encode(choices, count, render, signal, retry) {
  const failures = []
  for (const config of choices) {
    signal.throwIfAborted()
    if (failures.length) retry(config.codec)
    try {
      return await attempt(config, count, render, signal)
    } catch (error) {
      signal.throwIfAborted()
      if (!(error instanceof EncoderFailure)) throw error
      failures.push(config.codec + ' — ' + error.message)
    }
  }
  throw Error('No encoder finished the film. ' + failures.join(' · ') +
    '. Close other video apps and try again, or save the script for desktop Studio.')
}

class EncoderFailure extends Error {}

async function attempt(config, count, render, signal) {
  const { Output, WebMOutputFormat, Mp4OutputFormat, BufferTarget, EncodedVideoPacketSource, EncodedPacket } =
    await import('./mediabunny.mjs').catch(() => { throw Error('Could not load the video writer. Check your connection and reload Studio.') })
  const mp4 = format(config) === 'MP4'
  const output = new Output({ format: mp4 ? new Mp4OutputFormat() : new WebMOutputFormat(), target: new BufferTarget() })
  const source = new EncodedVideoPacketSource(mp4 ? 'avc' : config.codec === 'vp09.00.31.08' ? 'vp9' : 'vp8')
  const fps = config.framerate
  output.addVideoTrack(source, { frameRate: fps })
  let written = 0
  let bytes = 0
  let failure, encoder
  let writes = Promise.resolve()
  function write(packet, metadata) {
    bytes += packet.byteLength
    if (bytes > 128 * 1024 * 1024) {
      failure = Error('Video exceeds the 128 MiB export limit. Shorten the film or use desktop Studio.')
      return
    }
    writes = writes.then(async () => {
      if (failure || signal.aborted) return
      await source.add(packet, metadata)
      written++
    }).catch(error => { failure = error })
  }
  const time = n => Math.round(n * 1_000_000 / fps)
  let stage = 'opening the video writer'
  try {
    await output.start()
    if (config.codec !== 'webp') {
      stage = 'starting the encoder'
      encoder = new VideoEncoder({
        error(error) { failure ??= new EncoderFailure(description(error)) },
        output(chunk, metadata) {
          try { write(EncodedPacket.fromEncodedChunk(chunk), metadata) }
          catch (error) { failure ??= error }
        },
      })
      encoder.configure(config)
    }
    for (let index = 0; index < count; index++) {
      signal.throwIfAborted()
      if (failure) throw failure
      stage = 'rendering frame ' + (index + 1)
      const canvas = await render(index)
      signal.throwIfAborted()
      if (failure) throw failure
      stage = 'encoding frame ' + (index + 1)
      if (encoder) {
        const frame = new VideoFrame(canvas, { timestamp: time(index), duration: time(index + 1) - time(index) })
        try {
          encoder.encode(frame, { keyFrame: index % (2 * fps) === 0 })
        } finally {
          frame.close()
        }
        if (encoder.encodeQueueSize >= 4) await encoder.flush()
      } else {
        const packet = new EncodedPacket(await keyframe(canvas), 'key', index / fps, 1 / fps)
        write(packet, { decoderConfig: { codec: 'vp8', codedWidth: config.width, codedHeight: config.height } })
      }
      await writes
    }
    stage = 'flushing the encoder'
    await encoder?.flush()
    await writes
    signal.throwIfAborted()
    if (failure) throw failure
    if (written !== count) throw new EncoderFailure('Encoder dropped frames')
    stage = 'finishing the file'
    await output.finalize()
    return new Blob([output.target.buffer], { type: mp4 ? 'video/mp4' : 'video/webm' })
  } catch (error) {
    if (failure) throw failure
    if (stage.includes('encoder') || stage.startsWith('encoding')) {
      throw new EncoderFailure(stage + ' — ' + description(error))
    }
    throw Error(stage + ' — ' + description(error))
  } finally {
    if (encoder && encoder.state !== 'closed') encoder.close()
    await writes
    if (output.state === 'started') await output.cancel().catch(() => {})
  }
}
