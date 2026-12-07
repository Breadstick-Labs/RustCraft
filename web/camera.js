/* exported createCamera */
// The canvas and explorer share one transform. Pointer hits use its exact inverse.
function createCamera(sim, el) {
  const stage = el("stage"),
    canvas = el("view"),
    avatar = el("avatar"),
    cursor = el("cursor");
  const width = sim.width(),
    height = sim.height();
  const ctx = avatar.getContext("2d");
  const colors = {
    o: "#26323b",
    h: "#df8b38",
    g: "#ffca60",
    l: "#fff3be",
    s: "#eeb38a",
    b: "#834e46",
    j: "#338487",
    a: "#87d1bc",
    p: "#374759",
    k: "#614637",
    c: "#c3d7d2",
  };
  const sprite = [
    "    oooo    ",
    "   ohgggo   ",
    "  ohhgllgo  ",
    "  ogggggggo ",
    "   obssoso  ",
    "   ossssso  ",
    "   oobboo   ",
    "  okjaajoo c",
    "  okjajjsoc ",
    "  okjjjjsoc ",
    "  oojjjoo o ",
    "   obppoo   ",
    "   opppoo   ",
    "   opoopo   ",
    "   oko oko  ",
    "   ooo ooo  ",
  ];
  let lastPose = "",
    scale = 1,
    left = 0,
    top = 0;
  function drawSprite(moving) {
    const stride = moving && Math.floor(sim.tick() / 4) % 2;
    const pose = String(!!stride) + sim.facing();
    if (pose === lastPose) return;
    lastPose = pose;
    ctx.clearRect(0, 0, 12, 16);
    ctx.save();
    if (sim.facing() < 0) {
      ctx.translate(12, 0);
      ctx.scale(-1, 1);
    }
    sprite.forEach((row, y) => {
      for (let x = 0; x < row.length; x++) {
        if (colors[row[x]]) {
          ctx.fillStyle = colors[row[x]];
          const shift = stride && y >= 13 ? (x < 6 ? -1 : 1) : 0;
          ctx.fillRect(x + shift, y, 1, 1);
        }
      }
    });
    ctx.restore();
  }
  function position(node, x, y, w, h) {
    node.style.transform =
      "translate(" +
      Math.round((x - left) * scale) +
      "px," +
      Math.round((y - top) * scale) +
      "px)";
    node.style.width = w * scale + "px";
    node.style.height = h * scale + "px";
  }
  function follow(moving) {
    const w = stage.clientWidth,
      h = stage.clientHeight;
    scale = Math.max(5, Math.min(10, Math.round(w / (w < 650 ? 52 : 132))));
    const px = sim.player_x(),
      py = sim.player_y(),
      vw = w / scale,
      vh = h / scale;
    left = Math.max(0, Math.min(width - vw, px + 1.5 - vw / 2));
    top = Math.max(
      Math.min(0, py - 6),
      Math.min(height - vh, py + 3 - vh * 0.47),
    );
    position(canvas, 0, 0, width, height);
    position(avatar, px - 0.95, py - 0.4, 4.9, 6.4);
    drawSprite(moving);
    const rope = el("rope");
    rope.hidden = !sim.rescue_rope();
    if (!rope.hidden) position(rope, sim.spawn_x() - 3, -8, 7, 0.5);
    return {
      left: Math.max(0, Math.floor(left) - 1),
      top: Math.max(0, Math.floor(top) - 1),
      right: Math.min(width, Math.ceil(left + vw) + 1),
      bottom: Math.min(height, Math.ceil(top + vh) + 1),
    };
  }
  function target(point, placing) {
    cursor.hidden = !point;
    if (!point) return;
    const size = placing ? 1 : 3;
    position(
      cursor,
      point.x - (size - 1) / 2,
      point.y - (size - 1) / 2,
      size,
      size,
    );
    cursor.classList.toggle("distant", !sim.in_reach(point.x, point.y));
  }
  function hit(clientX, clientY) {
    const rect = canvas.getBoundingClientRect();
    return {
      x: Math.floor((clientX - rect.left) / scale),
      y: Math.floor((clientY - rect.top) / scale),
    };
  }
  return { follow, target, hit };
}
