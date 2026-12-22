// WebCodecs supplies the encoder. Load the container writer only for a video export.
export async function configuration({ size: [width, height], fps }) {
  if (!window.VideoEncoder || !window.VideoFrame) return
  for (const codec of ['vp09.00.31.08', 'vp8']) {
    const config = { codec, width, height, framerate: fps, bitrate: 3_000_000, latencyMode: 'realtime' }
    try {
      if ((await VideoEncoder.isConfigSupported(config)).supported) return config
    } catch { /* Try the next codec. */ }
  }
}

export async function encode(config, count, render, signal) {
  const { Output, WebMOutputFormat, BufferTarget, EncodedVideoPacketSource, EncodedPacket } =
    await import('./mediabunny.mjs')
  const output = new Output({ format: new WebMOutputFormat(), target: new BufferTarget() })
  const source = new EncodedVideoPacketSource(config.codec === 'vp8' ? 'vp8' : 'vp9')
  const fps = config.framerate
  output.addVideoTrack(source, { frameRate: fps })
  let written = 0
  let bytes = 0
  let failure
  let writes = Promise.resolve()
  const encoder = new VideoEncoder({
    error(error) { failure = error },
    output(chunk, metadata) {
      bytes += chunk.byteLength
      if (bytes > 128 * 1024 * 1024) {
        failure = Error('Video exceeds the 128 MiB export limit.')
        return
      }
      writes = writes.then(async () => {
        if (failure || signal.aborted) return
        await source.add(EncodedPacket.fromEncodedChunk(chunk), metadata)
        written++
      }).catch(error => { failure = error })
    },
  })
  const time = n => Math.round(n * 1_000_000 / fps)
  try {
    encoder.configure(config)
    await output.start()
    for (let index = 0; index < count; index++) {
      signal.throwIfAborted()
      const canvas = await render(index)
      signal.throwIfAborted()
      if (failure) throw failure
      const frame = new VideoFrame(canvas, { timestamp: time(index), duration: time(index + 1) - time(index) })
      try {
        encoder.encode(frame, { keyFrame: index % (2 * fps) === 0 })
      } finally {
        frame.close()
      }
      // Bound the number of surfaces and compressed packets retained by the encoder.
      if (encoder.encodeQueueSize >= 4) await encoder.flush()
      await writes
    }
    await encoder.flush()
    await writes
    signal.throwIfAborted()
    if (failure) throw failure
    if (written !== count) throw Error('Encoder dropped frames. Try desktop Studio.')
    await output.finalize()
    return new Blob([output.target.buffer], { type: 'video/webm' })
  } finally {
    if (encoder.state !== 'closed') encoder.close()
    if (output.state === 'started') await output.cancel()
  }
}
