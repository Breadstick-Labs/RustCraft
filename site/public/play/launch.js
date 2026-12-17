const canvas = document.querySelector('canvas')
const panel = document.querySelector('main')
function failed(message) {
  panel.hidden = false
  panel.querySelector('h1').textContent = 'Couldn’t start the game'
  panel.querySelector('p').textContent = message
}

if (!window.isSecureContext) {
  failed('WebGPU needs a secure page. Open RustCraft over HTTPS. For a trusted LAN, get the source ZIP and RustCraft-web.tar.gz for your server version. Follow docs/server.md in the ZIP to run scripts/lan-browser.py on this computer.')
  const release = document.createElement('a')
  release.href = 'https://github.com/Breadstick-Labs/RustCraft/releases'
  release.textContent = 'Find the matching release'
  panel.querySelector('p').append(' ', release)
} else if (!navigator.gpu) {
  failed('Use a WebGPU browser with hardware acceleration over HTTPS or localhost. On iPhone or iPad, try Safari 26 or later.')
} else {
  try {
    panel.querySelector('h1').textContent = 'Loading RustCraft…'
    const { default: init, start } = await import('./engine/rustcraft.js')
    await init()
    await start(canvas)
    // Some viewports report CSS pixels in devicePixelContentBoxSize, which
    // eframe treats as physical pixels. Check after its resize observer runs
    // so high-density displays keep the menu and its tap targets aligned.
    new ResizeObserver(([{ contentRect }]) => {
      const width = Math.round(contentRect.width * devicePixelRatio)
      const height = Math.round(contentRect.height * devicePixelRatio)
      if (width && height && (Math.abs(canvas.width - width) > 1 || Math.abs(canvas.height - height) > 1)) {
        canvas.width = width
        canvas.height = height
      }
    }).observe(canvas)
    panel.hidden = true
    canvas.focus()
  } catch (error) {
    console.error(error)
    failed('Check WebGPU, hardware acceleration and permission to save site data, then reload.')
  }
}
