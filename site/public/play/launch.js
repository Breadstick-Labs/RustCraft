const canvas = document.querySelector('canvas')
const panel = document.querySelector('main')
function failed(message) {
  panel.hidden = false
  panel.querySelector('h1').textContent = 'Couldn’t start the game'
  panel.querySelector('p').textContent = message
}

if (!navigator.gpu || !window.isSecureContext) {
  failed('Use a WebGPU browser with hardware acceleration over HTTPS or localhost.')
} else {
  try {
    const { default: init, start } = await import('./engine/rustcraft.js')
    await init()
    await start(canvas)
    panel.hidden = true
    canvas.focus()
  } catch (error) {
    console.error(error)
    failed('Check WebGPU, hardware acceleration and permission to save site data, then reload.')
  }
}
