/* exported manageSessions */
// Each local slot is one atomic storage entry. The portable file is the Rust
// snapshot itself, so a downloaded world can open in another browser offline.
function manageSessions(sim, el, game) {
  const prefix = "faultglass.slot.";
  const encoder = new TextEncoder();
  const decoder = new TextDecoder("utf-8", { ignoreBOM: true });
  let slot = null,
    lastRecord = null,
    dirty = false;
  let lastTick = -1;
  let localSaveFailed = false,
    exportedWhilePaused = false;
  function id() {
    const bytes = crypto.getRandomValues(new Uint8Array(12));
    return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
  }
  function read(length) {
    return new Uint8Array(
      sim.memory.buffer,
      sim.transfer_ptr(),
      length,
    ).slice();
  }
  function write(bytes) {
    const ptr = sim.transfer_buffer(bytes.length);
    if (!ptr) throw Error("This file is empty or too large.");
    new Uint8Array(sim.memory.buffer, ptr, bytes.length).set(bytes);
  }
  function base64(bytes) {
    let s = "";
    for (let i = 0; i < bytes.length; i += 0x4000)
      s += String.fromCharCode(...bytes.subarray(i, i + 0x4000));
    return btoa(s);
  }
  function setNotice(message) {
    el("saveStatus").textContent = message;
    el("pauseStatus").textContent = message;
  }
  function save(force = false) {
    if (!slot) return true;
    const tick = sim.tick() >>> 0;
    if (!force && !dirty && lastTick === tick) return true;
    try {
      // Two tabs that resumed the same slot keep both versions on divergence.
      if (
        lastRecord !== null &&
        localStorage.getItem(prefix + slot) !== lastRecord
      )
        slot = id();
      const record = JSON.stringify({
        seed: el("worldSeed").textContent,
        tick,
        updated: Date.now(),
        data: base64(read(sim.snapshot())),
      });
      localStorage.setItem(prefix + slot, record);
      lastRecord = record;
      lastTick = tick;
      dirty = false;
      localSaveFailed = false;
      el("quitExported").hidden = true;
      setNotice("Saved locally");
      return true;
    } catch {
      localSaveFailed = true;
      dirty = true;
      el("quitExported").hidden = !exportedWhilePaused;
      setNotice(
        exportedWhilePaused
          ? "Check your downloaded file before quitting."
          : "Local save failed. Export a copy from the game menu.",
      );
      return false;
    }
  }
  function screen(name) {
    for (const id of ["titleActions", "createScreen", "loadScreen"])
      el(id).hidden = id !== name;
    el("titleError").textContent = "";
    if (name === "createScreen") el("seedInput").focus();
    else if (name === "loadScreen") el("importButton").focus();
    else el("newGame").focus();
  }
  function enter(key, previous, fromSave) {
    slot = key;
    localSaveFailed = false;
    exportedWhilePaused = false;
    lastRecord = previous;
    lastTick = sim.tick() >>> 0;
    dirty = false;
    const seed = decoder.decode(read(sim.seed_text()));
    el("worldSeed").textContent = seed;
    el("pauseSeed").textContent = seed;
    el("titleScreen").hidden = true;
    el("gameHeader").hidden = false;
    el("game").hidden = false;
    game.enter(fromSave);
    if (previous === null) save(true);
    else setNotice("Saved locally");
    el("view").focus({ preventScroll: true });
  }
  function load(bytes, key, previous) {
    write(bytes);
    if (!sim.restore())
      throw Error(
        "This save is damaged or uses an unsupported format or generator version.",
      );
    enter(key, previous, true);
  }
  function showSlots() {
    screen("loadScreen");
    const list = el("slots");
    list.replaceChildren();
    let entries = [];
    try {
      for (let i = 0; i < localStorage.length; i++) {
        const key = localStorage.key(i);
        if (!key?.startsWith(prefix)) continue;
        const value = localStorage.getItem(key);
        try {
          const data = JSON.parse(value);
          if (
            typeof data.seed !== "string" ||
            !Number.isFinite(data.updated) ||
            typeof data.data !== "string"
          )
            throw Error();
          entries.push({
            key,
            seed: data.seed,
            tick: data.tick,
            updated: data.updated,
          });
        } catch {
          entries.push({ key, seed: "Damaged save", tick: 0, updated: 0 });
        }
      }
    } catch {
      el("titleError").textContent =
        "Browser storage is unavailable. You can import an exported world.";
    }
    entries.sort((a, b) => b.updated - a.updated || a.key.localeCompare(b.key));
    if (!entries.length) list.textContent = "No worlds saved in this browser.";
    for (const entry of entries) {
      const button = document.createElement("button"),
        seed = document.createElement("strong"),
        detail = document.createElement("small");
      button.className = "slot";
      seed.textContent = entry.seed;
      detail.textContent =
        entry.key.slice(-6) +
        " · " +
        (entry.updated
          ? new Date(entry.updated).toLocaleString() + " · Tick " + entry.tick
          : "Unreadable");
      button.append(seed, detail);
      list.append(button);
      button.onclick = () => {
        try {
          const record = localStorage.getItem(entry.key),
            data = JSON.parse(record);
          load(
            Uint8Array.from(atob(data.data), (c) => c.charCodeAt(0)),
            entry.key.slice(prefix.length),
            record,
          );
        } catch (error) {
          el("titleError").textContent =
            "Could not load this world. " + error.message;
        }
      };
    }
  }
  el("newGame").onclick = () => {
    el("seedInput").value = "";
    screen("createScreen");
  };
  el("loadGame").onclick = showSlots;
  for (const button of document.querySelectorAll(".backToTitle"))
    button.onclick = () => screen("titleActions");
  el("createScreen").onsubmit = (e) => {
    e.preventDefault();
    try {
      let seed = el("seedInput").value;
      if (!seed) seed = id().slice(0, 12);
      write(encoder.encode(seed));
      if (!sim.new_world())
        throw Error("Use a seed of 1 to 16,384 UTF-8 bytes.");
      enter(id(), null, false);
    } catch (error) {
      el("titleError").textContent = error.message;
    }
  };
  el("importButton").onclick = () => el("saveFile").click();
  el("saveFile").onchange = async (e) => {
    const file = e.target.files[0];
    if (!file) return;
    try {
      if (file.size > 1400000) throw Error("This file is too large.");
      load(new Uint8Array(await file.arrayBuffer()), id(), null);
    } catch (error) {
      el("titleError").textContent = error.message;
    } finally {
      e.target.value = "";
    }
  };
  function closeMenu() {
    el("pauseMenu").close();
    game.resume();
  }
  function openMenu() {
    if (!slot || el("pauseMenu").open) return;
    game.pause();
    exportedWhilePaused = false;
    el("quitExported").hidden = true;
    save();
    el("pauseMenu").showModal();
    el("resumeGame").focus();
  }
  el("menuButton").onclick = openMenu;
  el("resumeGame").onclick = closeMenu;
  el("pauseMenu").oncancel = (e) => {
    e.preventDefault();
    closeMenu();
  };
  el("exportSave").onclick = () => {
    const blob = new Blob([read(sim.snapshot())], {
      type: "application/octet-stream",
    });
    const url = URL.createObjectURL(blob),
      a = document.createElement("a");
    a.href = url;
    a.download = "Faultglass-" + slot.slice(-6) + ".faultglass";
    a.click();
    exportedWhilePaused = true;
    if (localSaveFailed) {
      el("quitExported").hidden = false;
      setNotice("Check your downloaded file before quitting.");
    }
    setTimeout(() => URL.revokeObjectURL(url), 30000);
  };
  function quit() {
    el("pauseMenu").close();
    slot = null;
    lastRecord = null;
    game.leave();
    el("gameHeader").hidden = true;
    el("game").hidden = true;
    el("titleScreen").hidden = false;
    screen("titleActions");
  }
  el("saveQuit").onclick = () => {
    if (save(true)) quit();
  };
  el("quitExported").onclick = quit;
  setInterval(() => save(), 5000);
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) save();
  });
  window.addEventListener("pagehide", () => save());
  el("newGame").disabled = false;
  el("loadGame").disabled = false;
  return {
    openMenu,
    changed() {
      dirty = true;
    },
  };
}
