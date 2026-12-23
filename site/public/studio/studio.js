import { cleanup, createCache } from './cache.js'
import { catalog } from './catalog.js'
import { configuration, encode, format } from './video.js'

const $ = id => document.getElementById(id)
const canvas = document.querySelector('#scripts canvas')
const tabs = document.querySelectorAll('.workspaces button')
const inspectors = new Map()
let active = 'scripts'
const progress = document.querySelector('progress')
const source = $('source')
const seek = $('seek')
let worker, film, cache, config, task, examples
let pending = Promise.resolve()
let rejectRequest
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
  for (const button of tabs) button.disabled = busy || !examples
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
      rejectRequest = reject
      worker.onmessage = ({ data }) => data.error ? reject(Error(data.error)) : resolve(data)
      worker.onerror = event => reject(Error(event.message || 'Studio failed to start.'))
      worker.postMessage(message)
    })
  })
  pending = result.catch(() => {}).finally(() => { rejectRequest = null })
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
      $('video').textContent = config ? 'Save ' + format(config[0]) : 'Save video'
      $('codec').textContent = config ? '' : 'Video encoding is unavailable for this browser or size.'
      controls()
    })
    await show(Math.min(index, info.length - 1))
  } catch (error) {
    if (!signal.aborted) fail(error)
  }
}

// An encoder can finish long after the original tap. Keep a real link and a
// fresh share gesture available even if the mobile download manager declines.
function dismiss() {
  const link = $('download')
  if (link.href) URL.revokeObjectURL(link.href)
  link.removeAttribute('href')
  link.onclick = $('share').onclick = null
  $('delivery').hidden = true
}
$('dismiss').onclick = dismiss

function download(blob, name, onSave) {
  dismiss()
  const link = $('download')
  const note = $('delivery-note')
  note.textContent = name + ' is ready.'
  link.href = URL.createObjectURL(blob)
  link.hidden = false
  link.download = name
  link.onclick = onSave || null
  $('delivery').hidden = false
  $('share').hidden = true
  try {
    const files = [new File([blob], name, { type: blob.type })]
    if (navigator.share && navigator.canShare?.({ files })) {
      $('share').hidden = false
      $('share').onclick = async () => {
        try {
          await navigator.share({ files })
          onSave?.()
        } catch (error) {
          if (error.name !== 'AbortError') note.textContent = 'Sharing failed. Use Download to save ' + name + '.'
        }
      }
    }
  } catch { /* Some browsers restrict file sharing. The link still works. */ }
  if (matchMedia('(pointer: coarse)').matches) {
    note.textContent += $('share').hidden ? ' Tap Download to save it.' : ' Tap Download or Share file.'
    $('delivery').scrollIntoView({ block: 'nearest' })
  } else link.click()
}

async function saveModel(model, name) {
  try { download(await png(model), name) }
  catch (error) {
    dismiss()
    $('delivery-note').textContent = error.message
    $('download').hidden = true
    $('delivery').hidden = false
  }
}

function png(target) {
  return new Promise((resolve, reject) => target.toBlob(
    blob => blob ? resolve(blob) : reject(Error('PNG capture failed. Close other tabs to free memory and try again.')), 'image/png'))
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
  let operation = video ? 'Encoding ' : 'Preparing '
  async function frame(i) {
    signal.throwIfAborted()
    status(operation + (i + 1) + ' of ' + count)
    await render(target, i, signal)
    signal.throwIfAborted()
    progress.value = i + 1
    return target
  }
  try {
    if (video) {
      const movie = await encode(config, count, frame, signal, codec => {
        operation = 'Retrying with ' + (codec === 'webp' ? 'VP8 frames' : codec) + ' · '
        progress.value = 0
      })
      signal.throwIfAborted()
      const type = movie.type === 'video/mp4' ? 'MP4' : 'WebM'
      download(movie, filename.slice(0, -5) + '.' + type.toLowerCase())
      status(type + ' ready')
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

function openSetup(text) {
  if (!replaceDraft()) return
  for (const tab of tabs) if (tab.getAttribute('aria-controls') === 'scripts') tab.click()
  filename = 'Passengers.shot'
  source.value = original = text
  saved = ''
  $('reset').disabled = false
  $('examples').selectedIndex = selected = -1
  apply(0)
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
  const text = source.value
  const draft = original
  download(new Blob([text], { type: 'text/plain;charset=utf-8' }), filename, () => {
    if (original === draft) saved = text
    controls()
  })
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
  // A terminated worker never replies. Unblock the queue for the replacement.
  worker?.terminate()
  rejectRequest?.(new DOMException('Studio restarted', 'AbortError'))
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
for (const button of tabs) {
  button.onclick = () => {
    const key = button.getAttribute('aria-controls')
    if (active === key) return
    if (active === 'scripts' && playing) {
      stop()
      position(shown)
      controls()
      status('Paused')
    }
    inspectors.get(active)?.pause()
    $(active).hidden = true
    $(key).hidden = false
    active = key
    for (const tab of tabs) tab.setAttribute('aria-pressed', tab === button)
    if (key === 'scripts') return
    if (!inspectors.has(key)) inspectors.set(key, catalog($(key), request, saveModel, openSetup))
    inspectors.get(key).resume()
  }
}
window.addEventListener('pagehide', () => {
  inspectors.get(active)?.pause()
  stop()
  discard()
  controls()
})
cleanup().catch(() => {}) // Private browsing can deny storage. On-demand playback still works.
apply(0)
