// A small pixel landscape, drawn locally without image or font requests.
const canvas = document.querySelector('#landscape')
const ctx = canvas.getContext('2d')
const motion = document.querySelector('#motion')
const reduced = matchMedia('(prefers-reduced-motion: reduce)')
let paused = reduced.matches
let tick = 0

function box(x, y, w, h, fill) {
  ctx.fillStyle = fill
  ctx.fillRect(Math.round(x), Math.round(y), w, h)
}

function landscape(t) {
  let seed = 736
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647
  const sky = ctx.createLinearGradient(0, 0, 0, 115)
  sky.addColorStop(0, '#102434')
  sky.addColorStop(.62, '#236065')
  sky.addColorStop(1, '#76ad8d')
  box(0, 0, 460, 140, sky)
  for (let i = 0; i < 78; i++) {
    box(random() * 460, random() * 70, 1, 1, Math.sin(t / 8 + i) > .3 ? '#a3d3cb' : '#4b7979')
  }
  for (let i = -11; i <= 11; i++) {
    const width = Math.round(Math.sqrt(130 - i * i))
    box(379 - width, 29 + i, width * 2, 1, '#fff0be')
  }
  for (let i = 0; i < 13; i++) {
    const x = (random() * 520 + Math.floor(t / 10)) % 520 - 60
    const y = 24 + random() * 47
    box(x, y, 47, 2, '#77abab38')
    box(x + 12, y - 2, 16, 2, '#77abab38')
  }
  for (let layer = 0; layer < 3; layer++) {
    for (let x = 0; x < 460; x += 3) {
      const y = 63 + 14 * layer + Math.sin(x / 22 + layer) * 10 + Math.cos(x / 11 + 3 * layer) * 5 + random() * 4
      box(x, y, 3, 90, ['#2a5960', '#22454e', '#18383e'][layer])
    }
  }
  function tree(x, y, h, color) {
    box(x - 1, y - h, 3, h, color)
    for (let i = 0; i < h - 5; i += 3) {
      const w = Math.floor(i / 5) + (i % 12) / 3
      box(x - w, y - h + i, 2 * w + 1, 3, color)
    }
  }
  for (let x = 0; x < 465; x += 7) tree(x, 117, 20 + random() * 26, '#112d35')
  box(0, 112, 460, 28, '#10222c')
  // Lit windows, stepped brickwork, roof ridges and vents.
  function workshop(x, y, w, face, roof) {
    box(x, y, w, 114 - y, face)
    for (let i = 0; i < 7; i++) box(x + i * 2, y - i, w - i * 4, 1, roof)
    box(x - 2, y, w + 4, 3, '#101e27')
    box(x, y + 3, w, 1, '#446567')
    for (let j = y + 8; j < 108; j += 14) {
      for (let i = x + 5; i < x + w - 6; i += 10) {
        box(i, j, 7, 9, '#0c2028')
        box(i + 1, j + 1, 5, 6, random() > .22 ? '#ffb752' : '#475f5d')
        box(i + 1, j + 1, 5, 2, '#ffdf8666')
        box(i + 3, j, 1, 7, face)
        box(i, j + 4, 7, 1, face)
      }
    }
  }
  for (const [x, y] of [[268, 30], [291, 42], [342, 52]]) {
    for (let i = 0; i < 8; i++) {
      const age = (t / 2 + i * 6) % 48
      const r = 3 + Math.floor(age / 6)
      const left = x + 4 - r - age * .86 + Math.sin(age / 5) * 2
      ctx.globalAlpha = .42 * (1 - age / 48)
      box(left, y - age - r, r * 2, r + 2, '#b4e0db')
      box(left + 2, y - age - r - 2, r * 2 - 3, 2, '#b4e0db')
    }
    ctx.globalAlpha = 1
    box(x, y, 10, 50, '#713e37')
    box(x, y, 3, 50, '#bd6850')
    for (const dy of [4, 14]) box(x, y + dy, 10, 4, '#d4b38a')
    box(x - 1, y - 2, 12, 3, '#132432')
    box(x, y - 3, 10, 1, '#82ad9c')
  }
  workshop(234, 69, 76, '#364352', '#41606a')
  workshop(305, 79, 66, '#263840', '#3e6b6d')
  workshop(190, 90, 70, '#29404b', '#487175')
  workshop(267, 86, 55, '#583f3c', '#925945')
  box(281, 97, 26, 18, '#16212a')
  box(284, 99, 20, 15, '#f9853b')
  box(286, 102, 16, 12, '#ffcd69')
  for (let i = 0; i < 8; i++) {
    box(171 + i * 34, 119, 4, 17, '#24363b')
    box(172 + i * 34, 122, 1, 14, '#af7949')
  }
  box(166, 114, 254, 7, '#071521')
  box(166, 114, 254, 1, '#758981')
  for (let i = 167; i < 416; i += 7) box(i + t % 7, 116, 3, 2, '#375355')
  for (let i = 0; i < 5; i++) {
    const x = 167 + (t + i * 49) % 245
    box(x, 102, 12, 12, '#633c26')
    box(x, 102, 11, 2, '#ffcc78')
    box(x, 104, 10, 9, '#cf803b')
    box(x + 2, 105, 6, 7, '#96512d')
    box(x + 4, 102, 2, 11, '#ffb456')
  }
  for (const x of [90, 116, 135, 164, 422, 442, 456]) tree(x, 140, 44 + random() * 45, '#0a1b23')
  for (let x = 0; x < 460; x += 4) box(x, 132 + random() * 6, 4, 12, '#0c1921')
}

function displayMotion() {
  document.body.classList.toggle('still', paused)
  motion.textContent = paused ? '▶' : 'Ⅱ'
  motion.title = paused ? 'Play animation' : 'Pause animation'
  motion.setAttribute('aria-label', motion.title)
}
motion.onclick = () => { paused = !paused; displayMotion() }
reduced.onchange = () => { paused = reduced.matches; displayMotion() }
displayMotion()
landscape(0)
setInterval(() => {
  if (!paused && !document.hidden) landscape(++tick)
}, 125)
