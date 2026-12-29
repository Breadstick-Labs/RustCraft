const canvas = document.querySelector('#parade canvas')
const ctx = canvas.getContext('2d')
const toggle = document.querySelector('#march')
const motion = matchMedia('(prefers-reduced-motion: reduce)')
const sheet = new Image()
const lanes = []
let visible = false
let paused = motion.matches
let elapsed = 0
let last = 0
let request

// Each lane wraps independently. Keep a shared pace within a lane so groups
// never overtake each other, even after hours of playback.
function arrange(roster, lane, speed, gap) {
  const first = ['Sheep', 'SheepYoung', 'Creeper', 'Pig', 'PigYoung', 'Chicken', 'ChickenYoung',
    'Fox', 'Zombie', 'Cow', 'Rabbit', 'Horse', 'Bee', 'Parrot', 'Salmon', 'Dolphin']
  const mobs = roster.filter(m => m.lane === lane)
  const rank = m => first.includes(m.name) ? first.indexOf(m.name) : first.length
  mobs.sort((a, b) => rank(a) - rank(b))
  let length = 0
  for (const [i, mob] of mobs.entries()) {
    if (mob.name.endsWith('Young')) length -= gap - 12
    mob.offset = length
    length += mob.w + gap + (i * 23 % 47)
  }
  lanes.push({ mobs, speed, length })
}

function paint() {
  ctx.clearRect(0, 0, canvas.width, canvas.height)
  for (const { mobs, speed, length } of lanes) {
    for (const { name, lane, offset, w, h, count, y } of mobs) {
      const travel = (offset + 28 + speed * elapsed + w) % length - w
      for (let x = travel; x < canvas.width; x += length) {
        const phase = elapsed * (w < 40 ? 1.45 : 1) + offset / 90
        const frame = Math.floor(phase * count) % count
        let top = 144 - h
        if (lane === 'sky') top = 40 - h / 2 + 7 * Math.sin(phase * 2)
        if (lane === 'water') top = 181 - h / 2 + 3 * Math.sin(phase * 2)
        if (name === 'Rabbit' || name === 'Frog') top -= 13 * Math.max(0, Math.sin(phase * 2 * Math.PI))
        ctx.drawImage(sheet, frame * w, y, w, h, Math.round(x), Math.round(top), w, h)
      }
    }
  }
}

function tick(now) {
  if (now - last >= 1000 / 30) {
    elapsed += (now - last) / 1000
    last = now
    paint()
  }
  request = requestAnimationFrame(tick)
}

function sync() {
  cancelAnimationFrame(request)
  toggle.setAttribute('aria-label', paused ? 'Play parade' : 'Pause parade')
  toggle.querySelector('use').setAttribute('href', '/icons.svg#' + (paused ? 'play' : 'pause'))
  if (visible && !paused && !document.hidden && lanes.length) {
    last = performance.now()
    request = requestAnimationFrame(tick)
  }
}

async function load() {
  sheet.src = '/parade.webp'
  const [roster] = await Promise.all([fetch('/mobs.json').then(r => r.json()), sheet.decode()])
  arrange(roster, 'sky', 56, 256)
  arrange(roster, 'water', 43, 181)
  arrange(roster, 'land', 48, 56)
  new ResizeObserver(() => {
    canvas.width = canvas.clientWidth
    canvas.height = 200
    paint()
    canvas.classList.add('ready')
  }).observe(canvas)
  toggle.hidden = false
  sync()
}

toggle.addEventListener('click', () => {
  paused = !paused
  sync()
})
motion.addEventListener('change', () => {
  paused = motion.matches
  sync()
})
document.addEventListener('visibilitychange', sync)
let started = false
new IntersectionObserver(([entry]) => {
  visible = entry.isIntersecting
  if (visible && !started) {
    started = true
    load().catch(() => { /* Keep the CSS still if the sheet is unavailable. */ })
  }
  sync()
}).observe(canvas)
