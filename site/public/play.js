// Each screenshot stays a plain link when JavaScript is unavailable.
const reel = document.querySelector('.reel')
const shots = [...reel.querySelectorAll('a')]
const viewer = document.querySelector('dialog')
const picture = viewer.querySelector('img')
const media = viewer.querySelector('.viewer-media')
const canPlayClip = document.createElement('video').canPlayType('video/webm; codecs="vp9"')
if (canPlayClip && viewer.showModal) {
  for (const badge of reel.querySelectorAll('.clip')) badge.hidden = false
}
const motion = matchMedia('(prefers-reduced-motion: reduce)')
let index = 0

function show(position) {
  index = (position + shots.length) % shots.length
  if (viewer.open) {
    const source = shots[index].querySelector('img')
    picture.src = source.src
    picture.alt = source.alt
    viewer.querySelector('#caption').textContent = shots[index].querySelector('h3').textContent
    syncMovie()
    return
  }
  const columns = getComputedStyle(reel).gridTemplateColumns.split(' ').length
  for (let offset = 0; offset < shots.length; offset++) {
    const item = shots[(index + offset) % shots.length]
    item.hidden = offset >= columns
    if (!item.hidden) reel.append(item)
  }
  syncMovie()
  const format = n => String(n).padStart(2, '0')
  document.querySelector('#current').textContent = format(index + 1) + ' / ' + format(shots.length)
}

document.querySelector('.controls').hidden = false
// Apply responsive layout changes outside the observer callback. Hiding
// unused cards can change the reel height and trigger another resize.
let reelWidth
new ResizeObserver(([entry]) => {
  const width = entry.contentRect.width
  if (width === reelWidth) return
  reelWidth = width
  requestAnimationFrame(() => { if (!viewer.open) show(index) })
}).observe(reel)
shots.forEach((item, i) => item.addEventListener('click', event => {
  if (!viewer.showModal || event.metaKey || event.ctrlKey || event.shiftKey) return
  event.preventDefault()
  viewer.showModal()
  show(i)
}))
for (const button of document.querySelectorAll('[data-step]')) {
  button.addEventListener('click', () => show(index + Number(button.dataset.step)))
}
viewer.addEventListener('keydown', event => {
  if (event.target.tagName === 'VIDEO') return
  if (event.key === 'ArrowLeft') show(index - 1)
  if (event.key === 'ArrowRight') show(index + 1)
})
viewer.addEventListener('click', event => {
  if (event.target === viewer) viewer.close()
})
viewer.addEventListener('close', () => {
  show(index)
  shots[index].focus({ preventScroll: true })
})

// The thumbnail is also the fallback for missing clips and unsupported codecs.
// Only the open dialog owns a decoder. Leaving a slide cancels its request.
function syncMovie() {
  const previous = media.querySelector('video')
  if (previous) {
    previous.remove()
    previous.removeAttribute('src')
    previous.load()
  }
  const { clip } = shots[index].dataset
  if (!viewer.open || !clip || !canPlayClip) return
  const movie = document.createElement('video')
  movie.setAttribute('aria-label', picture.alt)
  movie.controls = movie.playsInline = movie.muted = true
  movie.loop = !motion.matches
  movie.preload = 'none'
  movie.poster = picture.src
  movie.addEventListener('error', () => movie.remove(), { once: true })
  movie.src = clip
  media.append(movie)
  if (!motion.matches && !navigator.connection?.saveData) movie.play().catch(() => {})
}
motion.addEventListener('change', syncMovie)

const music = document.querySelector('#music')
const audio = music.querySelector('audio')
const play = music.querySelector('#play')
const mute = music.querySelector('#mute')
const volume = music.querySelector('#volume')
const seek = music.querySelector('#seek')
const sides = music.querySelectorAll('.sides button')
const status = music.querySelector('[role=status]')
const record = music.querySelector('.record')
let selected = sides[0]
let loading

function time(seconds) {
  return Math.floor(seconds / 60) + ':' + String(Math.floor(seconds % 60)).padStart(2, '0')
}

function updateTimeline() {
  const ready = Number.isFinite(audio.duration) && !audio.error
  seek.disabled = !ready
  seek.max = ready ? audio.duration : selected.dataset.duration
  seek.value = ready ? audio.currentTime : 0
  const elapsed = time(Number(seek.value))
  seek.setAttribute('aria-valuetext', elapsed)
  seek.style.setProperty('--fill', 100 * seek.value / seek.max + '%')
  music.querySelector('#elapsed').textContent = elapsed
  music.querySelector('#duration').textContent = time(Number(seek.max))
}

function updatePlayback() {
  const active = loading || (!audio.paused && !audio.error)
  const playing = !audio.paused && !audio.error && audio.readyState >= audio.HAVE_FUTURE_DATA
  music.classList.toggle('playing', playing)
  play.querySelector('span').textContent = loading ? 'Cancel' : active ? 'Pause' : 'Play'
  play.querySelector('use').setAttribute('href', active ? '/icons.svg#pause' : '/icons.svg#play')
}

function flipRecord(resume) {
  const label = record.querySelector('.label')
  const showSide = () => label.setAttribute('href', '/turntable.svg#' + selected.dataset.label)
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return showSide()

  // Lift the needle before turning the record. Only the artwork waits for the flip.
  const delay = resume ? 220 : 0
  if (resume) {
    music.querySelector('.arm').animate([
      { transform: 'rotate(36deg)' }, { transform: 'rotate(0)' },
      { transform: 'rotate(0)' }, { transform: 'rotate(36deg)' },
    ], { duration: 800, easing: 'ease-in-out' })
  }
  record.animate([{ transform: 'scaleX(1)' }, { transform: 'scaleX(.04)' }, { transform: 'scaleX(1)' }],
    { delay, duration: 360, easing: 'ease-in-out' })
  setTimeout(showSide, delay + 180)
}

function unavailable() {
  status.textContent = 'Music unavailable. Press Play to retry or choose the other side.'
  updatePlayback()
  updateTimeline()
}

function resetTrack() {
  loading?.abort()
  loading = null
  if (audio.src.startsWith('blob:')) URL.revokeObjectURL(audio.src)
  audio.removeAttribute('src')
  audio.load()
  status.textContent = ''
  updateTimeline()
  updatePlayback()
}

async function start() {
  if (audio.error) resetTrack()
  status.textContent = ''
  try {
    // Workers Static Assets returns whole files even for range requests.
    // A local blob makes these short tracks seekable without a streaming server.
    if (!audio.src) {
      loading = new AbortController()
      const { signal } = loading
      updatePlayback()
      const response = await fetch(selected.dataset.src, { signal })
      if (!response.ok) throw Error('Track unavailable')
      const track = await response.blob()
      signal.throwIfAborted()
      loading = null
      audio.src = URL.createObjectURL(track)
    }
    const source = audio.src
    try {
      await audio.play()
    } catch (error) {
      // Some WebKit builds can seek the original MP3 but reject blob playback.
      if (error.name !== 'NotSupportedError' || !source.startsWith('blob:') || audio.src !== source) throw error
      URL.revokeObjectURL(source)
      audio.src = selected.dataset.src
      status.textContent = ''
      await audio.play()
    }
  } catch (error) {
    // Pausing or changing sides can interrupt a pending play request.
    if (error.name === 'AbortError') return
    loading = null
    unavailable()
  }
}

play.addEventListener('click', () => {
  if (loading) resetTrack()
  else if (audio.paused || audio.error) start()
  else audio.pause()
})
audio.addEventListener('error', unavailable)
for (const event of ['play', 'playing', 'waiting', 'pause']) audio.addEventListener(event, updatePlayback)
for (const event of ['durationchange', 'timeupdate']) audio.addEventListener(event, updateTimeline)
seek.addEventListener('input', () => {
  audio.currentTime = Number(seek.value)
  updateTimeline()
})

for (const side of sides) {
  side.addEventListener('click', () => {
    if (side === selected) return
    const resume = Boolean(loading) || (!audio.paused && !audio.error)
    selected.setAttribute('aria-pressed', 'false')
    selected = side
    selected.setAttribute('aria-pressed', 'true')
    resetTrack()
    flipRecord(resume)
    if (resume) start()
  })
}

function updateVolume() {
  const silent = audio.muted || audio.volume === 0
  mute.setAttribute('aria-label', silent ? 'Unmute' : 'Mute')
  mute.querySelector('use').setAttribute('href', silent ? '/icons.svg#muted' : '/icons.svg#speaker')
  volume.value = Math.round(audio.volume * 100)
  volume.style.setProperty('--fill', volume.value + '%')
}

mute.addEventListener('click', () => {
  if (!audio.volume) {
    audio.volume = 1
    audio.muted = false
  } else {
    audio.muted = !audio.muted
  }
})
volume.addEventListener('input', () => {
  audio.volume = Number(volume.value) / 100
  audio.muted = false
})
audio.addEventListener('volumechange', updateVolume)
updateVolume()
updateTimeline()
music.hidden = false
document.querySelector('a[href="#music"]').hidden = false

const tools = document.querySelector('#tools')
document.querySelector('a[href="#tools"]').addEventListener('click', () => { tools.open = true })
function revealTools() {
  if (location.hash === '#tools') tools.open = true
}
window.addEventListener('hashchange', revealTools)
revealTools()

const copyIcon = '<svg aria-hidden="true"><use href="/icons.svg#copy"/></svg>'
for (const row of document.querySelectorAll('.command')) {
  if (!navigator.clipboard) break
  const code = row.querySelector('code')
  const button = document.createElement('button')
  button.innerHTML = copyIcon
  button.setAttribute('aria-label', 'Copy ' + code.textContent)
  button.setAttribute('aria-live', 'polite')
  button.addEventListener('click', async () => {
    const selection = code.textContent
    try {
      await navigator.clipboard.writeText(selection)
      if (selection === code.textContent) button.textContent = 'Copied'
    } catch {
      button.textContent = 'Select text'
    }
    setTimeout(() => { button.innerHTML = copyIcon }, 1900)
  })
  row.append(button)
}

// Keep the visible command and clipboard in sync without reading any user files.
const useSettings = document.querySelector('#use-settings input')
const runCommand = document.querySelector('#run-command')
function updateRunCommand() {
  document.querySelector('#env-option').textContent = useSettings.checked ? '--env-file server.env ' : ''
  const command = runCommand.querySelector('code').textContent
  const copy = runCommand.querySelector('button')
  if (copy) {
    copy.innerHTML = copyIcon
    copy.setAttribute('aria-label', 'Copy ' + command)
  }
}
useSettings.addEventListener('change', updateRunCommand)
updateRunCommand()
useSettings.parentElement.hidden = false
