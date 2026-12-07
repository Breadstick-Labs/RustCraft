/* exported createInput */
/* global ITEMS */
function createInput(sim, el, camera, game) {
  const stage = el("stage"),
    keys = new Set(),
    touches = new Map();
  const moveKeys = {
    KeyA: "left",
    ArrowLeft: "left",
    KeyD: "right",
    ArrowRight: "right",
    KeyW: "up",
    ArrowUp: "up",
    Space: "up",
    KeyS: "down",
    ArrowDown: "down",
  };
  const counts = [];
  let placing = false,
    jump = false,
    pointer = null,
    heldTool = null,
    keyboardAim = null;
  let repeatAt = 0;
  function ready() {
    return game.active() && !el("guide").open && !el("pauseMenu").open;
  }
  function held(direction) {
    return (
      [...keys].some((code) => moveKeys[code] === direction) ||
      [...touches.values()].includes(direction)
    );
  }
  function release() {
    keys.clear();
    touches.clear();
    jump = false;
    heldTool = null;
    pointer = null;
    for (const id of ["left", "right", "up", "down"])
      el(id).classList.remove("held");
  }
  function aim() {
    if (pointer) return camera.hit(pointer.x, pointer.y);
    const offset = keyboardAim || { x: sim.facing() * 4, y: 3 };
    return {
      x: Math.floor(sim.player_x() + 1.5) + offset.x,
      y: Math.floor(sim.player_y() + 3) + offset.y,
    };
  }
  function setMode(mode) {
    placing = mode;
    el("mine").setAttribute("aria-pressed", String(!mode));
    el("place").setAttribute("aria-pressed", String(mode));
    camera.target(aim(), mode);
  }
  el("mine").onclick = () => setMode(false);
  el("place").onclick = () => setMode(true);
  function select(i) {
    sim.select_item(i);
    syncInventory();
    game.changed();
  }
  for (const [i, [name, color]] of ITEMS.entries()) {
    const b = document.createElement("button"),
      sample = document.createElement("i"),
      count = document.createElement("span"),
      key = document.createElement("small");
    b.className = "slotItem";
    sample.style.setProperty("--sample", color);
    key.textContent = i + 1;
    b.title = name + " (" + (i + 1) + ")";
    b.append(sample, count, key);
    b.onclick = () => select(i);
    el("inventory").append(b);
    counts.push({ b, count, last: -1 });
  }
  function syncInventory() {
    const selected = sim.selected();
    counts.forEach(({ b, count, last }, i) => {
      const n = sim.inventory(i);
      if (last !== n) {
        count.textContent = n;
        b.setAttribute("aria-label", ITEMS[i][0] + ", " + n + " held");
        counts[i].last = n;
      }
      const pressed = String(i === selected);
      if (b.getAttribute("aria-pressed") !== pressed)
        b.setAttribute("aria-pressed", pressed);
    });
    const label =
      ITEMS[selected][0] + " · " + sim.inventory(selected) + " held";
    if (el("itemName").textContent !== label)
      el("itemName").textContent = label;
  }
  function act(place, feedback) {
    if (!ready()) return;
    const { x, y } = aim();
    const ok = place ? sim.place(x, y) : sim.mine(x, y);
    if (ok) {
      game.changed();
      syncInventory();
    } else if (feedback) {
      game.message(
        !sim.in_reach(x, y)
          ? "Move closer"
          : place
            ? sim.inventory(sim.selected())
              ? "Choose an empty cell outside your body"
              : "Mine some " + ITEMS[sim.selected()][0].toLowerCase() + " first"
            : "Aim at rock, ice or loose ground",
      );
    }
    camera.target({ x, y }, place);
  }
  stage.oncontextmenu = (e) => e.preventDefault();
  stage.onpointerdown = (e) => {
    if (
      !ready() ||
      e.target === el("play") ||
      heldTool ||
      ![0, 2].includes(e.button)
    )
      return;
    e.preventDefault();
    el("view").focus({ preventScroll: true });
    stage.setPointerCapture(e.pointerId);
    pointer = { x: e.clientX, y: e.clientY };
    heldTool = { id: e.pointerId, place: e.button === 2 || placing };
    act(heldTool.place, true);
    repeatAt = sim.tick() + 5;
  };
  stage.onpointermove = (e) => {
    if (!ready() || (heldTool && e.pointerId !== heldTool.id)) return;
    pointer = { x: e.clientX, y: e.clientY };
    camera.target(aim(), heldTool?.place ?? placing);
  };
  stage.onlostpointercapture = (e) => {
    if (heldTool?.id === e.pointerId) heldTool = null;
    if (e.pointerType === "touch") {
      pointer = null;
      keyboardAim = null;
    }
  };
  stage.onpointerleave = () => {
    if (!heldTool) pointer = null;
  };
  for (const id of ["left", "right", "up", "down"]) {
    const b = el(id);
    b.onpointerdown = (e) => {
      if (!ready()) return;
      e.preventDefault();
      b.setPointerCapture(e.pointerId);
      touches.set(e.pointerId, id);
      b.classList.add("held");
      if (id === "up") jump = true;
    };
    b.onlostpointercapture = (e) => {
      touches.delete(e.pointerId);
      if (!held(id)) b.classList.remove("held");
    };
  }
  document.addEventListener("keydown", (e) => {
    if (
      !game.inWorld() ||
      el("guide").open ||
      el("pauseMenu").open ||
      e.altKey ||
      e.metaKey ||
      e.ctrlKey
    )
      return;
    if (e.key === "Escape") {
      e.preventDefault();
      game.menu();
      return;
    }
    if (!ready()) return;
    if (e.code === "Space" && e.target.closest("button")) return;
    if (e.code in moveKeys) {
      e.preventDefault();
      keys.add(e.code);
      if (moveKeys[e.code] === "up" && !e.repeat) jump = true;
      return;
    }
    if (/^[1-7]$/.test(e.key)) {
      select(Number(e.key) - 1);
      return;
    }
    const offsets = {
      KeyI: [0, -1],
      KeyJ: [-1, 0],
      KeyK: [0, 1],
      KeyL: [1, 0],
    };
    if (e.code in offsets) {
      e.preventDefault();
      pointer = null;
      keyboardAim ??= { x: sim.facing() * 4, y: 3 };
      const [dx, dy] = offsets[e.code];
      keyboardAim.x = Math.max(-10, Math.min(10, keyboardAim.x + dx));
      keyboardAim.y = Math.max(-10, Math.min(10, keyboardAim.y + dy));
      camera.target(aim(), placing);
    }
    if (["KeyF", "KeyG"].includes(e.code)) {
      e.preventDefault();
      if (!pointer) keyboardAim ??= { x: sim.facing() * 4, y: 3 };
      act(e.code === "KeyG", true);
    }
  });
  document.addEventListener("keyup", (e) => keys.delete(e.code));
  window.addEventListener("blur", release);
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) release();
  });
  return {
    release,
    syncInventory,
    reset() {
      release();
      keyboardAim = null;
      setMode(false);
      syncInventory();
    },
    draw() {
      camera.target(
        pointer || keyboardAim ? aim() : null,
        heldTool?.place ?? placing,
      );
    },
    step() {
      const walk = Number(held("right")) - Number(held("left"));
      sim.advance(walk, Number(held("down")) - Number(held("up")), jump);
      jump = false;
      if (heldTool && sim.tick() >= repeatAt) {
        act(heldTool.place, false);
        repeatAt = sim.tick() + 5;
      }
    },
  };
}
