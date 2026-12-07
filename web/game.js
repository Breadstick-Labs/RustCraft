/* exported startGame */
/* global createInput, createRenderer, manageSessions */
function dayPart(phase) {
  if (phase < 0.06) return "Dawn";
  if (phase < 0.25) return "Morning";
  if (phase < 0.46) return "Afternoon";
  if (phase < 0.55) return "Dusk";
  if (phase < 0.86) return "Night";
  return "Predawn";
}

function startGame(sim, el) {
  const canvas = el("view");
  canvas.width = sim.width();
  canvas.height = sim.height();
  let render,
    active = false,
    beforeMenu = true,
    paused = true,
    rewinding = false;
  const tickDuration = 1000 / 30;
  let lastFrame = performance.now(),
    elapsed = 0;
  const input = createInput(sim, el, {
    isActive: () => active,
    isRewinding: () => rewinding,
    openMenu: () => sessions.openMenu(),
    didPaint() {
      sessions.changed();
      sync();
    },
    rewind,
    stopRewind,
  });
  function sync() {
    const t = sim.tick();
    const part = dayPart(sim.day_phase());
    if (el("phase").textContent !== part) el("phase").textContent = part;
    el("time").min = sim.oldest();
    el("time").max = sim.latest();
    el("time").value = t;
    el("clock").textContent = (t / 30).toFixed(1) + " s";
    el("state").textContent = rewinding
      ? "Rewinding"
      : paused
        ? "Paused"
        : "Running";
    el("state").parentElement.classList.toggle("halted", paused || rewinding);
    el("play").textContent = paused ? "▶" : "Ⅱ";
    el("play").setAttribute("aria-label", paused ? "Resume" : "Pause");
    render?.();
  }
  el("play").onclick = () => {
    paused = !paused;
    rewinding = false;
    sync();
  };
  el("step").onclick = () => {
    paused = true;
    sim.advance();
    sync();
  };
  el("time").oninput = (e) => {
    paused = true;
    rewinding = false;
    sim.seek(Number(e.target.value));
    sync();
  };
  function rewind() {
    paused = true;
    rewinding = true;
    sim.seek(Math.max(sim.oldest(), sim.tick() - 1));
    sync();
  }
  function stopRewind() {
    if (rewinding) {
      rewinding = false;
      sync();
    }
  }
  el("rew").onpointerdown = (e) => {
    el("rew").setPointerCapture(e.pointerId);
    rewind();
  };
  el("rew").onlostpointercapture = stopRewind;
  el("rew").onclick = (e) => {
    if (e.detail === 0) {
      rewind();
      stopRewind();
    }
  };
  el("reset").onclick = () => {
    sim.reset();
    sessions.changed();
    paused = false;
    rewinding = false;
    input.home();
    sync();
  };
  el("guideButton").onclick = () => {
    paused = true;
    sync();
    el("guide").showModal();
  };
  el("close").onclick = () => el("guide").close();
  const sessions = manageSessions(sim, el, {
    enter(fromSave) {
      active = true;
      paused = fromSave;
      rewinding = false;
      input.reset();
      render = createRenderer(sim, canvas);
      sync();
      lastFrame = performance.now();
      elapsed = 0;
    },
    leave() {
      active = false;
      paused = true;
      rewinding = false;
    },
    pause() {
      beforeMenu = paused;
      paused = true;
      rewinding = false;
      sync();
    },
    resume() {
      paused = beforeMenu;
      lastFrame = performance.now();
      elapsed = 0;
      sync();
    },
  });
  function frame(now) {
    elapsed += Math.min(100, now - lastFrame);
    lastFrame = now;
    if (elapsed >= tickDuration) {
      while (elapsed >= tickDuration) {
        elapsed -= tickDuration;
        if (rewinding) sim.seek(Math.max(sim.oldest(), sim.tick() - 3));
        else if (!paused) sim.advance();
      }
      if (rewinding || !paused) sync();
    }
    requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);
}
