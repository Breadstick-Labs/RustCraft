// Each screenshot stays a plain link when JavaScript is unavailable.
const reel = document.querySelector('.reel')
const shots = [...reel.querySelectorAll('a')]
const viewer = document.querySelector('dialog')
const picture = viewer.querySelector('img')
const demo = document.querySelector('#demo')
const movie = demo.querySelector('video')
const motion = matchMedia('(prefers-reduced-motion: reduce)')
let index = 0

function show(position) {
  index = (position + shots.length) % shots.length
  if (viewer.open) {
    const source = shots[index].querySelector('img')
    picture.src = source.src
    picture.alt = source.alt
    viewer.querySelector('#caption').textContent = shots[index].textContent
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
const hero = document.querySelector('.hero')
const activation = new AbortController()
// The reel and full-size viewer share one muted recording. Keep the
// screenshot available when motion is disabled or video playback fails.
function syncMovie() {
  const fullscreen = viewer.open && shots[index] === demo
  const parent = fullscreen ? viewer.querySelector('.viewer-media') : demo
  if (movie.parentElement !== parent) parent.append(movie)
  movie.controls = fullscreen
  if (motion.matches || audio.paused || audio.error || (!fullscreen && (viewer.open || demo.hidden))) {
    movie.pause()
    if (motion.matches) movie.hidden = true
    return
  }
  if (!movie.paused) return
  movie.play().then(() => {
    if (!motion.matches) movie.hidden = false
  }).catch(() => { movie.hidden = true })
}
motion.addEventListener('change', syncMovie)

// A manual transport action always takes priority over automatic playback.
function activate(event) {
  if (!event.isTrusted || event.target.closest?.('#music button, #music input') || event.repeat ||
      event.ctrlKey || event.metaKey || event.altKey ||
      ['Control', 'Shift', 'Alt', 'Meta', 'Escape'].includes(event.key)) return
  if (event.type === 'pointerdown' && event.pointerType !== 'mouse') return
  if (event.type === 'pointerup' && event.pointerType === 'mouse') return
  if (event.type === 'pointerdown' && event.button !== 0) return
  if (!loading && audio.paused) void start()
}
for (const type of ['pointerdown', 'pointerup', 'keydown', 'click']) {
  document.addEventListener(type, activate, { signal: activation.signal })
}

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
  hero.classList.toggle('playing', playing)
  if (playing) activation.abort()
  syncMovie()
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
  activation.abort()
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
