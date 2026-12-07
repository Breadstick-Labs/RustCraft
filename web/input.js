/* exported createInput */
/* global BRUSHES, createCamera */
function createInput(sim, el, game) {
  const canvas = el("view"),
    cursor = el("cursor"),
    stage = el("stage");
  const width = sim.width(),
    height = sim.height();
  let selected = 0,
    radius = 4,
    drag = null,
    point = { x: 0, y: 0 };
  let mode = "draw",
    lastTouch = null;
  const camera = createCamera(sim, el, pointer);

  function pointer() {
    camera.placeCursor(cursor, point, radius);
  }
  function changeMode(next) {
    mode = next;
    el("draw").setAttribute("aria-pressed", String(mode === "draw"));
    el("pan").setAttribute("aria-pressed", String(mode === "pan"));
    canvas.classList.toggle("pan", mode === "pan");
    cursor.style.display = "none";
  }
  el("draw").onclick = () => changeMode("draw");
  el("pan").onclick = () => changeMode("pan");
  el("picker").onclick = () => {
    const picker = el("picker");
    picker.setAttribute(
      "aria-expanded",
      String(picker.getAttribute("aria-expanded") !== "true"),
    );
  };
  function select(i) {
    selected = i;
    const picker = el("picker");
    if (
      picker.contains(document.activeElement) ||
      el("materials").contains(document.activeElement)
    ) {
      if (picker.offsetWidth) picker.focus();
    }
    picker.setAttribute("aria-expanded", "false");
    el("brushName").textContent = BRUSHES[i].name;
    el("swatch").style.setProperty("--sample", BRUSHES[i].swatch);
    changeMode("draw");
    [...el("materials").children].forEach((b, j) =>
      b.setAttribute("aria-pressed", String(i === j)),
    );
    el("note").textContent = BRUSHES[i].note;
  }
  BRUSHES.forEach(({ name, swatch }, i) => {
    const b = document.createElement("button");
    b.className = "tool";
    b.title = name + " (" + (i + 1) + ")";
    const sample = document.createElement("i");
    sample.className = "sample";
    sample.style.setProperty("--sample", swatch);
    const key = document.createElement("small");
    key.textContent = i + 1;
    b.append(sample, document.createTextNode(name), key);
    b.onclick = () => select(i);
    el("materials").append(b);
  });
  function setRadius(n) {
    radius = Math.min(16, Math.max(1, n));
    el("size").value = radius;
    el("radius").textContent = radius + (radius === 1 ? " cell" : " cells");
    pointer();
  }
  function apply(a, b) {
    const dx = b.x - a.x,
      dy = b.y - a.y,
      steps = Math.max(1, Math.ceil(Math.hypot(dx, dy) / radius));
    for (let i = 1; i <= steps; i++)
      sim.paint(
        Math.round(a.x + (dx * i) / steps),
        Math.round(a.y + (dy * i) / steps),
        radius,
        BRUSHES[selected].material,
      );
    game.didPaint();
  }
  stage.onpointerdown = (e) => {
    if (e.button !== 0 || drag !== null || game.isRewinding()) return;
    const hit = camera.position(e);
    if (mode === "draw" && !hit) return;
    canvas.focus({ preventScroll: true });
    stage.setPointerCapture(e.pointerId);
    drag = e.pointerId;
    lastTouch = { x: e.clientX, y: e.clientY };
    if (mode === "draw") {
      point = hit;
      cursor.style.display = "block";
      pointer();
      apply(point, point);
    }
  };
  stage.onpointermove = (e) => {
    if (drag !== null && drag !== e.pointerId) return;
    if (mode === "pan") {
      if (drag === e.pointerId) {
        camera.panByPixels(lastTouch.x - e.clientX, lastTouch.y - e.clientY);
      }
      lastTouch = { x: e.clientX, y: e.clientY };
      return;
    }
    const hit = camera.position(e);
    if (!hit) {
      cursor.style.display = "none";
      return;
    }
    const previous = cursor.style.display === "none" ? hit : point;
    point = hit;
    cursor.style.display = "block";
    pointer();
    if (drag === e.pointerId) apply(previous, point);
  };
  stage.onlostpointercapture = (e) => {
    drag = null;
    lastTouch = null;
    if (e.pointerType === "touch") cursor.style.display = "none";
  };
  stage.onpointerleave = () => {
    if (drag === null) cursor.style.display = "none";
  };
  stage.onwheel = (e) => {
    e.preventDefault();
    setRadius(radius - Math.sign(e.deltaY));
  };
  el("size").oninput = (e) => setRadius(Number(e.target.value));
  window.addEventListener("blur", game.stopRewind);
  document.addEventListener("keydown", (e) => {
    if (
      !game.isActive() ||
      el("guide").open ||
      el("pauseMenu").open ||
      e.ctrlKey ||
      e.metaKey ||
      e.altKey
    )
      return;
    if (e.key === "Escape") {
      e.preventDefault();
      game.openMenu();
      return;
    }
    if (e.code === "Space" && e.target.tagName !== "BUTTON") {
      e.preventDefault();
      if (!e.repeat) el("play").click();
    } else if (e.key === ".") {
      e.preventDefault();
      el("step").click();
    } else if (e.key.toLowerCase() === "r" && !e.repeat) game.rewind();
    else if (/^[1-9]$/.test(e.key)) select(Number(e.key) - 1);
    else if (e.target === canvas) {
      const offsets = {
        ArrowUp: [0, -1],
        ArrowDown: [0, 1],
        ArrowLeft: [-1, 0],
        ArrowRight: [1, 0],
      };
      if (e.key in offsets && mode === "pan") {
        e.preventDefault();
        const [dx, dy] = offsets[e.key];
        camera.nudge(dx, dy);
      } else if (e.key in offsets) {
        e.preventDefault();
        const [dx, dy] = offsets[e.key];
        point = {
          x: Math.max(0, Math.min(width - 1, point.x + dx)),
          y: Math.max(0, Math.min(height - 1, point.y + dy)),
        };
        cursor.style.display = "block";
        pointer();
      }
      if (e.key === "Enter" && mode === "draw") {
        e.preventDefault();
        apply(point, point);
      }
    }
  });
  document.addEventListener("keyup", (e) => {
    if (e.key.toLowerCase() === "r") game.stopRewind();
  });

  function reset() {
    point = { x: sim.spawn_x(), y: sim.spawn_y() };
    cursor.style.display = "none";
    select(0);
    setRadius(4);
    camera.home();
  }
  return { reset, home: camera.home };
}
