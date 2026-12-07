/* exported createCamera */
function createCamera(sim, el, onChange) {
  const canvas = el("view"),
    stage = el("stage");
  const width = sim.width(),
    height = sim.height();
  const camera = { x: 0, y: 0, scale: 1, fit: false };
  const clamp = (n, lo, hi) => Math.min(hi, Math.max(lo, n));
  const minimumScale = () =>
    Math.min(stage.clientWidth / width, stage.clientHeight / height);
  function updateCamera() {
    if (camera.fit) {
      camera.scale = minimumScale();
      camera.x = width / 2;
      camera.y = height / 2;
    }
    const { scale, x, y } = camera;
    canvas.style.width = width * scale + "px";
    canvas.style.height = height * scale + "px";
    canvas.style.left = stage.clientWidth / 2 - x * scale + "px";
    canvas.style.top = stage.clientHeight / 2 - y * scale + "px";
    onChange();
  }
  function home() {
    camera.fit = false;
    camera.x = sim.spawn_x() + 34;
    camera.y = sim.spawn_y() + 17;
    const narrow = stage.clientWidth < 490;
    camera.scale = Math.min(
      stage.clientWidth / (narrow ? 132 : 282),
      stage.clientHeight / 155,
    );
    updateCamera();
  }
  function zoom(factor) {
    camera.fit = false;
    camera.scale = clamp(
      camera.scale * factor,
      minimumScale(),
      Math.max(12, minimumScale() * 6),
    );
    updateCamera();
  }
  el("fit").onclick = () => {
    camera.fit = true;
    updateCamera();
  };
  el("basin").onclick = home;
  el("zoomIn").onclick = () => zoom(1.5);
  el("zoomOut").onclick = () => zoom(1 / 1.5);
  new ResizeObserver(updateCamera).observe(stage);
  function position(e) {
    const r = canvas.getBoundingClientRect();
    const x = Math.floor(((e.clientX - r.left) / r.width) * width),
      y = Math.floor(((e.clientY - r.top) / r.height) * height);
    return x >= 0 && x < width && y >= 0 && y < height ? { x, y } : null;
  }
  function panByPixels(dx, dy) {
    if (camera.fit) return;
    const halfX = Math.min(width / 2, stage.clientWidth / (2 * camera.scale));
    const halfY = Math.min(height / 2, stage.clientHeight / (2 * camera.scale));
    camera.x = clamp(camera.x + dx / camera.scale, halfX, width - halfX);
    camera.y = clamp(camera.y + dy / camera.scale, halfY, height - halfY);
    updateCamera();
  }
  function nudge(dx, dy) {
    camera.fit = false;
    camera.x = clamp(camera.x + dx * 8, 0, width);
    camera.y = clamp(camera.y + dy * 8, 0, height);
    updateCamera();
  }
  function placeCursor(cursor, point, radius) {
    const { scale, x, y } = camera;
    cursor.style.left =
      stage.clientWidth / 2 + (point.x + 0.5 - x) * scale + "px";
    cursor.style.top =
      stage.clientHeight / 2 + (point.y + 0.5 - y) * scale + "px";
    cursor.style.width = cursor.style.height = (radius * 2 + 1) * scale + "px";
  }
  return { home, position, panByPixels, nudge, placeCursor };
}
