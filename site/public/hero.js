// The picture is the first paint and the permanent fallback. Never expose an
// empty player, even if autoplay is denied or a WebM fails halfway through.
const poster = document.querySelector('.scenery img')
const film = document.querySelector('.scenery video')
const toggle = document.querySelector('#film-toggle')
const reduced = matchMedia('(prefers-reduced-motion: reduce)')
let inView = false
let source
let userPaused = false
let failed = false

async function selectFilm() {
  const vp9 = 'video/webm; codecs="vp9"'
  const mp4 = film.canPlayType('video/mp4; codecs="avc1.4D401F"') && '/hero/before-nightfall-v2-720.mp4'
  if (!film.canPlayType(vp9)) return mp4
  // Some players report VP9 support but never produce a frame. If both
  // containers are available, confirm file decoding before requesting one.
  if (mp4) {
    const { naturalWidth: width, naturalHeight: height } = poster
    const profile = { 540: [30, 945000], 720: [31, 1640000], 1080: [40, 3000000] }[height]
    if (!profile) return mp4
    const [level, bitrate] = profile
    // Media Capabilities needs the full codec profile, level and bit depth.
    const contentType = `video/webm; codecs="vp09.00.${level}.08"`
    const info = await navigator.mediaCapabilities?.decodingInfo?.({
      type: 'file', video: { contentType, width, height, bitrate, framerate: 30 },
    }).catch(() => null)
    if (!info?.supported) return mp4
  }
  return (poster.currentSrc || poster.src).replace(/\.webp$/, '.webm')
}

function setPaused(paused) {
  userPaused = paused
  toggle.setAttribute('aria-label', paused ? 'Play background video' : 'Pause background video')
  toggle.querySelector('use').setAttribute('href', paused ? '/icons.svg#play' : '/icons.svg#pause')
}

function still() {
  film.classList.remove('showing')
  toggle.hidden = true
  if (film.hasAttribute('src')) {
    film.pause()
    film.removeAttribute('src')
    film.load()
  }
}

async function sync() {
  if (failed || reduced.matches || navigator.connection?.saveData) return still()
  if (userPaused) toggle.hidden = false
  if (!source || !inView || document.hidden || userPaused) {
    film.pause()
    return
  }
  if (!film.paused) return
  if (!film.hasAttribute('src')) film.src = source
  try {
    await film.play()
  } catch (error) {
    if (error.name === 'AbortError') return
    if (error.name === 'NotAllowedError') {
      setPaused(true)
      toggle.hidden = false
    } else {
      failed = true
      still()
    }
  }
}

function reveal() {
  if (film.paused || film.error || film.readyState < film.HAVE_CURRENT_DATA) return
  film.removeEventListener('timeupdate', reveal)
  film.classList.add('showing')
  toggle.hidden = false
}

async function prepare() {
  // Give the first frame a paint. A missing still should not block playback.
  await poster.decode().catch(() => {})
  await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))
  // Keep the initial stream through resizes to avoid a second video download.
  source = await selectFilm()
  if (!source) return
  film.addEventListener('playing', () => {
    if (film.classList.contains('showing')) return
    // Some native players implement the callback without firing it.
    film.addEventListener('timeupdate', reveal)
    if (film.requestVideoFrameCallback) film.requestVideoFrameCallback(reveal)
    else requestAnimationFrame(reveal)
  })
  // Some native players seek to the first frame but stay paused at the loop
  // boundary. Recheck visibility and the user's pause preference before playing.
  film.addEventListener('seeked', () => {
    if (film.loop && film.paused && film.currentTime < 0.1 && film.classList.contains('showing')) sync()
  })
  film.addEventListener('error', () => {
    failed = true
    still()
  })
  toggle.addEventListener('click', () => {
    setPaused(!userPaused)
    sync()
  })
  reduced.addEventListener('change', sync)
  document.addEventListener('visibilitychange', sync)
  new IntersectionObserver(([entry]) => {
    inView = entry.isIntersecting
    sync()
  }).observe(poster)
}

prepare()
