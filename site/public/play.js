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
new ResizeObserver(() => show(index)).observe(reel)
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
const audio = document.querySelector('audio')
music.hidden = false
const hero = document.querySelector('.hero')
const activation = new AbortController()
// The reel and full-size viewer share one muted recording. Keep the
// screenshot available when motion is disabled or video playback fails.
function syncMovie() {
  const fullscreen = viewer.open && shots[index] === demo
  const parent = fullscreen ? viewer.querySelector('.viewer-media') : demo
  if (movie.parentElement !== parent) parent.append(movie)
  movie.controls = fullscreen
  if (motion.matches || audio.paused || (!fullscreen && (viewer.open || demo.hidden))) {
    movie.pause()
    if (motion.matches) movie.hidden = true
    return
  }
  movie.play().then(() => {
    if (!motion.matches) movie.hidden = false
  }).catch(() => { movie.hidden = true })
}
motion.addEventListener('change', syncMovie)

function updateMusic() {
  syncMovie()
  hero.classList.toggle('playing', !audio.paused)
  music.setAttribute('aria-pressed', String(!audio.paused))
  const icon = audio.paused ? 'play' : 'pause'
  music.querySelector('svg:last-child use').setAttribute('href', '/icons.svg#' + icon)
}
// Start in the activation event itself. Touch and pen activate on release.
async function startMusic() {
  try {
    await audio.play()
    activation.abort()
    music.removeAttribute('title')
  } catch (error) {
    // Keep the toggle usable after a browser policy or transient load failure.
    if (error.name !== 'AbortError') music.title = 'Playback blocked. Select to retry.'
    updateMusic()
  }
}
function activate(event) {
  if (!event.isTrusted || music.contains(event.target) || event.repeat ||
      event.ctrlKey || event.metaKey || event.altKey ||
      ['Control', 'Shift', 'Alt', 'Meta', 'Escape'].includes(event.key)) return
  if (event.type === 'pointerdown' && event.pointerType !== 'mouse') return
  if (event.type === 'pointerup' && event.pointerType === 'mouse') return
  if (event.type === 'pointerdown' && event.button !== 0) return
  if (audio.paused) void startMusic()
}
for (const type of ['pointerdown', 'pointerup', 'keydown', 'click']) {
  document.addEventListener(type, activate, { signal: activation.signal })
}
music.addEventListener('click', () => {
  activation.abort()
  if (audio.paused) void startMusic()
  else audio.pause()
})
audio.addEventListener('play', updateMusic)
audio.addEventListener('pause', updateMusic)

for (const row of document.querySelectorAll('.command')) {
  if (!navigator.clipboard) break
  const code = row.querySelector('code').textContent
  const button = document.createElement('button')
  const icon = '<svg aria-hidden="true"><use href="/icons.svg#copy"/></svg>'
  button.innerHTML = icon
  button.setAttribute('aria-label', 'Copy ' + code)
  button.setAttribute('aria-live', 'polite')
  button.addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(code)
      button.textContent = 'Copied'
    } catch {
      button.textContent = 'Select text'
    }
    setTimeout(() => { button.innerHTML = icon }, 1900)
  })
  row.append(button)
}
