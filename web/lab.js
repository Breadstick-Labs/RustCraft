/* global drawTitle, startGame */
const el = (id) => document.getElementById(id);

async function start() {
  const bytes = Uint8Array.from(atob(el("wasm").textContent.trim()), (c) =>
    c.charCodeAt(0),
  );
  const { instance } = await WebAssembly.instantiate(bytes);
  startGame(instance.exports, el);
}

drawTitle(el);
start().catch((error) => {
  el("titleError").textContent =
    "Could not start the simulation. " + error.message;
  console.error(error);
});
