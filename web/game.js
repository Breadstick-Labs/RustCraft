/* exported startGame */
/* global createCamera,createInput,createRenderer,manageSessions */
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
  const camera = createCamera(sim, el);
  let render,
    active = false,
    paused = true,
    beforeMenu = true;
  let lastFrame = 0,
    elapsed = 0,
    lastX = 0,
    deaths = 0,
    messageUntil = 0;
  const tickDuration = 1000 / 30;
  function message(text) {
    el("message").textContent = text;
    messageUntil = performance.now() + 2200;
  }
  const input = createInput(sim, el, camera, {
    active: () => active && !paused,
    inWorld: () => active,
    menu: () => sessions.openMenu(),
    changed: () => sessions.changed(),
    message,
  });
  function sync() {
    if (!active) return;
    const x = sim.player_x();
    const viewport = camera.follow(x !== lastX);
    lastX = x;
    render(viewport);
    input.draw();
    input.syncInventory();
    const phase = dayPart(sim.day_phase());
    if (el("phase").textContent !== phase) el("phase").textContent = phase;
    const health = sim.health(),
      breath = sim.breath();
    if (el("health").value !== health) {
      if (health < el("health").value && !el("message").textContent)
        message(
          breath === 0 ? "Out of air · swim up" : "Heat damage · move away",
        );
      el("health").value = health;
      el("hp").textContent = Math.ceil(health / 3) + "%";
    }
    el("airHud").hidden = breath === 240;
    if (el("air").value !== breath) {
      el("air").value = breath;
      el("airTime").textContent = Math.ceil(breath / 30) + "s";
    }
    if (sim.deaths() !== deaths) {
      deaths = sim.deaths();
      message("Back on safe ground · inventory retained");
    }
    if (el("message").textContent && performance.now() > messageUntil)
      el("message").textContent = "";
    el("play").hidden = !paused || el("guide").open || el("pauseMenu").open;
  }
  function restartClock() {
    lastFrame = performance.now();
    elapsed = 0;
  }
  function resume() {
    paused = false;
    restartClock();
    el("view").focus({ preventScroll: true });
    sync();
  }
  el("play").onclick = resume;
  el("guideButton").onclick = () => {
    beforeMenu = paused;
    paused = true;
    input.release();
    el("guide").showModal();
    sync();
  };
  el("close").onclick = () => el("guide").close();
  el("guide").onclose = () => {
    paused = beforeMenu;
    restartClock();
    sync();
  };
  const sessions = manageSessions(sim, el, {
    enter(fromSave) {
      active = true;
      paused = fromSave;
      deaths = sim.deaths();
      lastX = sim.player_x();
      el("message").textContent = "";
      render = createRenderer(sim, canvas);
      input.reset();
      restartClock();
      sync();
    },
    leave() {
      active = false;
      paused = true;
      input.release();
    },
    pause() {
      beforeMenu = paused;
      paused = true;
      input.release();
      sync();
    },
    resume() {
      paused = beforeMenu;
      restartClock();
      sync();
    },
  });
  new ResizeObserver(() => {
    if (active) sync();
  }).observe(el("stage"));
  function frame(now) {
    elapsed += Math.min(100, now - lastFrame);
    lastFrame = now;
    if (active && !paused && elapsed >= tickDuration) {
      while (elapsed >= tickDuration) {
        input.step();
        elapsed -= tickDuration;
      }
      sync();
    } else if (!active || paused) elapsed = 0;
    requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);
}
