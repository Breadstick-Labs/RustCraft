// The native camera fixture also runs in a browser. Keep reports local.
// The application does not open, create or save a slot on this route.
let interrupted = false
export function benchmark_route() {
  const route = new URLSearchParams(location.search).get('benchmark')
  if (route) {
    interrupted = document.hidden
    document.addEventListener('visibilitychange', () => { interrupted = true }, { once: true })
  }
  return route || undefined
}

export function benchmark_scale() {
  const scale = Number(new URLSearchParams(location.search).get('scale'))
  return [50, 75, 100].includes(scale) ? scale : 100
}

export function benchmark_thermal() {
  return new URLSearchParams(location.search).get('thermal') === '1'
}

export function benchmark_report(json) {
  const result = JSON.parse(json)
  const panel = document.querySelector('main')
  panel.hidden = false
  panel.querySelector('h1').textContent = result.error ? 'Benchmark stopped' : 'Benchmark finished'
  const invalid = interrupted || result.stages?.some(stage => stage.frames_outside_target)
  panel.querySelector('p').textContent = result.error || (invalid
    ? 'The page was hidden or resized. Repeat the trial without switching tabs or rotating.'
    : 'The report contains application frame intervals and terrain counters. It stays on this device.')
  const data = JSON.stringify({ ...result, interrupted, device_pixel_ratio: devicePixelRatio }, null, 2)
  const link = panel.querySelector('a')
  link.download = 'rustcraft-frames.json'
  link.textContent = 'Save frame report'
  link.href = URL.createObjectURL(new Blob([data], { type: 'application/json' }))
  link.id = 'frame-report'
}
