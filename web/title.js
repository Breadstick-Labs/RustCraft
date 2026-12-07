/* exported drawTitle */
// Original low-resolution title panorama, drawn once directly into the offline page.
function drawTitle(el) {
  const canvas = el("panorama"),
    ctx = canvas.getContext("2d");
  const w = 480,
    h = 270;
  canvas.width = w;
  canvas.height = h;
  const rect = (x, y, width, height, fill) => {
    ctx.fillStyle = fill;
    ctx.fillRect(x, y, width, height);
  };
  let state = 38591;
  const random = () => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return state / 4294967296;
  };
  const sky = [
    "#283850",
    "#485577",
    "#786a86",
    "#ac8290",
    "#dc9b8c",
    "#efb494",
    "#f4cb9e",
  ];
  sky.forEach((color, i) => rect(0, i * 20, w, h, color));
  for (let y = -18; y <= 18; y++) {
    const dx = Math.floor(Math.sqrt(18 * 18 - y * y));
    rect(340 - dx, 67 + y, 2 * dx + 1, 1, y < 6 ? "#ffdeb0" : "#ffd3a2");
  }
  for (let i = 0; i < 46; i++) {
    const x = Math.floor(random() * w),
      y = Math.floor(random() * 84);
    rect(
      x,
      y,
      Math.floor(random() * 28) + 6,
      1 + Math.floor(random() * 2),
      y < 36 ? "#5c6881" : "#d59996",
    );
  }
  function height(points, x) {
    let i = 1;
    while (points[i][0] < x) i++;
    const [a, ay] = points[i - 1],
      [b, by] = points[i];
    return Math.round((ay + ((by - ay) * (x - a)) / (b - a)) / 2) * 2;
  }
  function mountains(points, face, light, snow) {
    for (let x = 0; x < w; x += 2) {
      const y = height(points, x);
      rect(x, y, 2, h - y, face);
      if (height(points, Math.min(w, x + 4)) >= y)
        rect(x, y, 2, 7 + (x % 14), light);
      if (snow && y < 87) rect(x, y, 2, Math.min(8, 87 - y), snow);
    }
  }
  mountains(
    [
      [0, 110],
      [23, 85],
      [42, 103],
      [76, 70],
      [105, 107],
      [139, 78],
      [171, 111],
      [210, 84],
      [255, 107],
      [285, 73],
      [308, 91],
      [338, 66],
      [378, 103],
      [414, 73],
      [452, 105],
      [480, 82],
    ],
    "#947f91",
    "#b2919c",
    "#e9c3b2",
  );
  mountains(
    [
      [0, 99],
      [38, 123],
      [77, 107],
      [108, 132],
      [156, 106],
      [205, 145],
      [239, 117],
      [280, 137],
      [330, 105],
      [363, 126],
      [405, 99],
      [449, 122],
      [480, 102],
    ],
    "#657482",
    "#77838a",
  );
  mountains(
    [
      [0, 132],
      [46, 121],
      [103, 144],
      [144, 137],
      [193, 153],
      [245, 141],
      [294, 152],
      [347, 125],
      [380, 137],
      [436, 117],
      [480, 124],
    ],
    "#48636c",
    "#57747a",
  );
  rect(0, 158, w, 112, "#527d82");
  for (let i = 0; i < 530; i++) {
    const x = Math.floor(random() * w),
      y = 158 + Math.floor(random() * 112);
    rect(
      x,
      y,
      Math.floor(random() * 13) + 1,
      1,
      Math.abs(x - 340) < (y - 125) / 2
        ? "#d3a792"
        : random() < 0.5
          ? "#678d8b"
          : "#486f79",
    );
  }
  function fir(x, y, size, leaves, bark) {
    rect(x - 1, y - size, 2, size, bark);
    for (let j = 0; j < 3; j++) {
      const tip = y - size + j * size * 0.18,
        depth = size * (0.48 + j * 0.02);
      for (let k = 0; k < depth; k += 2) {
        const wing = Math.floor(((k / depth) * (3 + j * 2) * size) / 27);
        rect(x - wing, Math.floor(tip + k), wing * 2 + 1, 2, leaves);
      }
    }
  }
  function cliff(points, colors, treeColor) {
    for (let x = 0; x < w; x += 3) {
      const y = height(points, x);
      if (y >= h) continue;
      rect(x, y, 3, h - y, colors[1]);
      rect(x, y, 3, 3, colors[0]);
      for (let yy = y + 7; yy < h; yy += 8 + Math.floor(random() * 8)) {
        rect(
          x,
          yy,
          3,
          1 + Math.floor(random() * 7),
          colors[random() < 0.5 ? 2 : 3],
        );
      }
      if (x % 12 === 0 && y < 215)
        fir(x, y, 10 + Math.floor(random() * 23), treeColor, colors[3]);
    }
  }
  cliff(
    [
      [0, 109],
      [41, 110],
      [44, 125],
      [69, 125],
      [71, 141],
      [91, 143],
      [93, 166],
      [119, 166],
      [121, 188],
      [145, 190],
      [147, 223],
      [165, 225],
      [169, 272],
      [302, 272],
      [308, 230],
      [331, 228],
      [334, 205],
      [361, 204],
      [363, 177],
      [384, 174],
      [388, 145],
      [415, 144],
      [419, 126],
      [459, 126],
      [464, 111],
      [480, 111],
    ],
    ["#80978a", "#495967", "#535e6b", "#394d59"],
    "#374f55",
  );
  cliff(
    [
      [0, 145],
      [29, 144],
      [32, 166],
      [47, 167],
      [50, 194],
      [71, 195],
      [74, 218],
      [97, 219],
      [99, 243],
      [126, 244],
      [129, 271],
      [354, 271],
      [357, 248],
      [378, 246],
      [381, 227],
      [407, 224],
      [410, 202],
      [428, 201],
      [431, 169],
      [446, 169],
      [449, 144],
      [480, 143],
    ],
    ["#789073", "#393f4a", "#4a4750", "#2a323d"],
    "#253e41",
  );
  for (let i = 0; i < 13; i++) {
    const x = 3 + Math.floor(random() * 24),
      y = 179 + Math.floor(random() * 60);
    rect(x, y, 3, 2, "#a48371");
  }
  // A block-letter wordmark with a cut-stone face, lit from the upper left.
  const glyphs = {
    F: ["11111", "11000", "11000", "11110", "11000", "11000", "11000"],
    A: ["01110", "11011", "11011", "11111", "11011", "11011", "11011"],
    U: ["11011", "11011", "11011", "11011", "11011", "11011", "01110"],
    L: ["11000", "11000", "11000", "11000", "11000", "11000", "11111"],
    T: ["11111", "11111", "00100", "00100", "00100", "00100", "00100"],
    G: ["01111", "11000", "11000", "11011", "11001", "11011", "01110"],
    S: ["01111", "11000", "11000", "01110", "00011", "00011", "11110"],
  };
  const logo = el("titleLogo"),
    pen = logo.getContext("2d");
  const word = "FAULTGLASS";
  logo.width = (word.length * 6 - 1) * 4 + 6;
  logo.height = 36;
  for (const [dx, dy, shade] of [
    [3, 6, "#1c2830"],
    [2, 4, "#344346"],
    [1, 2, "#59605c"],
    [0, 0, null],
  ]) {
    [...word].forEach((letter, i) =>
      glyphs[letter].forEach((line, y) =>
        [...line].forEach((bit, x) => {
          if (bit === "0") return;
          const px = 1 + dx + (i * 6 + x) * 4,
            py = 1 + dy + y * 4;
          pen.fillStyle =
            shade ||
            [
              "#ffefd0",
              "#f9e8ca",
              "#f0ddbd",
              "#e5d2b6",
              "#ddc8b0",
              "#cdb8a5",
              "#baa699",
            ][y];
          pen.fillRect(px, py, 4, 4);
          if (!shade && (x + y + i) % 5 === 0) {
            pen.fillStyle = "#b6a596";
            pen.fillRect(px + 2, py + 2, 2, 1);
          }
        }),
      ),
    );
  }
}
