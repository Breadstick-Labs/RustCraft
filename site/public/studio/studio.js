import { cleanup, createCache } from './cache.js'
import { configuration, encode } from './video.js'

const $ = id => document.getElementById(id)
const canvas = document.querySelector('canvas')
const progress = document.querySelector('progress')
const source = $('source')
const seek = $('seek')
let worker, film, cache, config, task, examples
let pending = Promise.resolve()
let saved = ''
let filename = 'Bench.shot'
let original = ''
let selected = 0
let playing = false
let shown = -1

function status(text, error = false) {
  $('status').textContent = text
  $('status').classList.toggle('error', error)
}

function controls() {
  const busy = !progress.hidden
  for (const id of ['prev', 'next', 'play', 'shots', 'seek']) $(id).disabled = !film || busy
  $('play').disabled ||= shown < 0
  $('play').textContent = playing ? 'Pause' : 'Play'
  const ready = film && shown === seek.valueAsNumber && !busy && !playing
  $('png').disabled = !ready
  $('video').disabled = !ready || !config
  $('prepare').disabled = !ready || !!cache
  $('prepare').hidden = busy
  $('cancel').hidden = !busy
  $('mode').textContent = cache ? 'Prepared' : 'On demand'
  $('name').textContent = filename + (source.value !== saved ? ' *' : '')
}

// Discard superseded seeks before posting them. Only one call may borrow the Wasm reader.
function request(message, signal) {
  const result = pending.then(() => {
    signal.throwIfAborted()
    return new Promise((resolve, reject) => {
      worker.onmessage = ({ data }) => data.error ? reject(Error(data.error)) : resolve(data)
      worker.onerror = event => reject(Error(event.message || 'Studio failed to start.'))
      worker.postMessage(message)
    })
  })
  pending = result.catch(() => {})
  return result
}

function stop() {
  task?.abort()
  playing = false
  progress.hidden = true
}

function discard() {
  cache?.close()
  cache = null
}

function invalidate() {
  stop()
  discard()
  film = config = null
  shown = -1
  canvas.hidden = true
  $('empty').hidden = false
  $('empty').textContent = 'Apply the script to preview it.'
  $('retry').hidden = true
  $('codec').textContent = $('spec').textContent = $('position').textContent = ''
  $('shots').replaceChildren()
  status('Unapplied changes')
  controls()
}

function fail(error) {
  invalidate()
  $('empty').textContent = 'Preview unavailable'
  $('retry').hidden = false
  status(error.message, true)
}

async function render(target, index, signal) {
  const ctx = target.getContext('2d')
  if (cache) {
    try {
      const image = await createImageBitmap(await cache.get(index))
      try {
        signal.throwIfAborted()
        ctx.drawImage(image, 0, 0)
      } finally {
        image.close()
      }
      return
    } catch {
      signal.throwIfAborted()
      discard()
      status('Prepared frames unavailable. Rendering on demand.', true)
    }
  }
  const pixels = await request({ frame: index }, signal)
  signal.throwIfAborted()
  ctx.putImageData(new ImageData(new Uint8ClampedArray(pixels.buffer), target.width, target.height), 0, 0)
}

function position(index) {
  seek.value = index
  const local = (index + film.start) % film.length
  const shot = film.shots.findLastIndex(s => s.begin <= local)
  $('shots').selectedIndex = shot
  $('position').textContent = 'Frame ' + index + ' / ' + (film.length - 1) + ' · ' + (index / film.fps).toFixed(2) + ' s'
}

async function show(index, play = false) {
  stop()
  task = new AbortController()
  const { signal } = task
  playing = play
  try {
    do {
      const start = performance.now()
      position(index)
      controls()
      if (!playing) status('Rendering frame ' + index + '…')
      await render(canvas, index, signal)
      signal.throwIfAborted()
      shown = index
      canvas.hidden = false
      $('empty').hidden = true
      status(playing ? 'Playing every frame' : 'Ready')
      controls()
      if (!playing) return
      index = (index + 1) % film.length
      await new Promise(resolve => setTimeout(resolve, Math.max(0, 1000 / film.fps - (performance.now() - start))))
    } while (!signal.aborted)
  } catch (error) {
    if (!signal.aborted) fail(error)
  }
}

async function apply(index = seek.valueAsNumber) {
  invalidate()
  task = new AbortController()
  const { signal } = task
  status('Reading script…')
  $('empty').textContent = 'Building the scene…'
  try {
    if (!worker) {
      worker = new Worker('./renderer.js', { type: 'module' })
      const list = await request({ init: true }, signal)
      examples = list
      $('examples').replaceChildren(...list.map(([title], i) => new Option(title, i)))
      $('examples').selectedIndex = selected
      $('examples').disabled = false
      if (!source.value && !original && !signal.aborted) loadExample(0)
    }
    signal.throwIfAborted()
    const info = await request({ source: source.value }, signal)
    signal.throwIfAborted()
    if (!navigator.gpu) throw Error('WebGPU is unavailable. Try a browser with hardware acceleration.')
    film = info
    canvas.width = info.size[0]
    canvas.height = info.size[1]
    $('spec').textContent = info.size.join(' × ') + ' · ' + info.fps + ' fps'
    seek.max = info.length - 1
    $('shots').replaceChildren(...info.shots.map(s => new Option(s.name, s.frame)))
    configuration(info).then(result => {
      if (film !== info) return
      config = result
      $('codec').textContent = config ? '' : 'WebM encoding is unavailable for this browser or size.'
      controls()
    })
    await show(Math.min(index, info.length - 1))
  } catch (error) {
    if (!signal.aborted) fail(error)
  }
}

function download(blob, name) {
  const a = document.createElement('a')
  a.href = URL.createObjectURL(blob)
  a.download = name
  a.click()
  setTimeout(() => URL.revokeObjectURL(a.href), 60000)
}

function png(target) {
  return new Promise((resolve, reject) => target.toBlob(
    blob => blob ? resolve(blob) : reject(Error('PNG capture failed.')), 'image/png'))
}

async function run(video) {
  stop()
  task = new AbortController()
  const { signal } = task
  const count = film.length
  progress.hidden = false
  progress.max = count
  progress.value = 0
  controls()
  const target = document.createElement('canvas')
  target.width = canvas.width
  target.height = canvas.height
  let partial
  async function frame(i) {
    signal.throwIfAborted()
    status((video ? 'Encoding ' : 'Preparing ') + (i + 1) + ' of ' + count)
    await render(target, i, signal)
    signal.throwIfAborted()
    progress.value = i + 1
    return target
  }
  try {
    if (video) {
      const movie = await encode(config, count, frame, signal)
      signal.throwIfAborted()
      download(movie, filename.slice(0, -5) + '.webm')
      status('WebM ready')
    } else {
      partial = await createCache()
      for (let i = 0; i < count; i++) {
        const blob = await png(await frame(i))
        signal.throwIfAborted()
        await partial.put(i, blob)
      }
      signal.throwIfAborted()
      cache = partial
      partial = null
      status('All frames prepared')
    }
  } catch (error) {
    if (!signal.aborted) status((video ? 'Video export failed. ' : 'Using on-demand playback. ') + error.message, true)
  } finally {
    partial?.close()
    if (!signal.aborted) {
      progress.hidden = true
      controls()
    }
  }
}

function replaceDraft() {
  return source.value === saved || confirm('Discard unsaved edits? Download the script first to keep them.')
}

function loadExample(i) {
  selected = i
  const [title, text] = examples[i]
  filename = title + '.shot'
  source.value = text
  saved = original = source.value
  $('examples').value = i
  $('reset').disabled = false
}

$('examples').onchange = event => {
  if (!replaceDraft()) {
    $('examples').selectedIndex = selected
    return
  }
  loadExample(event.target.selectedIndex)
  apply(0)
}
$('reset').onclick = () => {
  if (!replaceDraft()) return
  source.value = original
  apply()
}
$('open').onclick = () => $('file').click()
$('file').onchange = async event => {
  const [file] = event.target.files
  event.target.value = ''
  if (!file) return
  try {
    if (!/\.shot$/i.test(file.name)) throw Error('Choose a .shot script.')
    const text = new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer())
    if (!replaceDraft()) return
    filename = file.name
    source.value = text
    saved = original = source.value
    $('reset').disabled = false
    $('examples').selectedIndex = selected = -1
    apply(0)
  } catch (error) {
    status('Could not open script. ' + error.message, true)
  }
}
$('save').onclick = () => {
  download(new Blob([source.value], { type: 'text/plain;charset=utf-8' }), filename)
  saved = source.value
  controls()
}
$('png').onclick = async () => {
  const index = shown
  const current = task
  try {
    const blob = await png(canvas)
    if (!current.signal.aborted) download(blob, filename.slice(0, -5) + '-' + index + '.png')
  } catch (error) { status(error.message, true) }
}
$('prepare').onclick = () => run(false)
$('video').onclick = () => run(true)
$('cancel').onclick = () => {
  stop()
  status('Cancelled')
  controls()
}
$('apply').onclick = () => apply()
$('retry').onclick = () => {
  worker?.terminate()
  worker = null
  apply()
}
source.oninput = invalidate
source.onkeydown = event => {
  if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) {
    event.preventDefault()
    apply()
  }
}
seek.oninput = () => show(seek.valueAsNumber)
$('shots').onchange = event => show(Number(event.target.value))
$('prev').onclick = () => show((seek.valueAsNumber + film.length - 1) % film.length)
$('next').onclick = () => show((seek.valueAsNumber + 1) % film.length)
$('play').onclick = () => {
  if (!playing) return show((shown + 1) % film.length, true)
  stop()
  position(shown)
  controls()
  status('Paused')
}
window.addEventListener('beforeunload', event => {
  if (source.value !== saved) {
    event.preventDefault()
    event.returnValue = true
  }
})
window.addEventListener('pagehide', () => { stop(); discard(); controls() })
cleanup().catch(() => {}) // Private browsing can deny storage. On-demand playback still works.
apply(0)
