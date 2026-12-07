/* exported createRenderer */
/* global MATERIAL */
function createRenderer(sim, canvas) {
  const width = sim.width(),
    height = sim.height();
  const cellCount = width * height;
  const pack = (r, g, b) =>
    (255 << 24) |
    (Math.min(255, Math.max(0, b)) << 16) |
    (Math.min(255, Math.max(0, g)) << 8) |
    Math.min(255, Math.max(0, r));
  const rgb = (c, light = 0) => pack(c[0] + light, c[1] + light, c[2] + light);
  const mix = (a, b, t) =>
    a.map((v, k) => v + (b[k] - v) * Math.min(1, Math.max(0, t)));
  function noise(x, y) {
    let v = Math.imul(x + 371, 1597334677) ^ Math.imul(y + 73, 3812015801);
    v = Math.imul(v ^ (v >>> 16), 2246822507);
    return ((v ^ (v >>> 13)) >>> 0) / 4294967296;
  }
  const background = new Uint32Array(cellCount),
    rock = new Uint32Array(cellCount),
    grain = new Float32Array(cellCount);
  const flow = new Float32Array(cellCount),
    backdrop = new Uint8Array(cellCount);
  const strata = [
    [87, 103, 89],
    [95, 102, 89],
    [72, 83, 76],
    [123, 106, 91],
    [102, 84, 79],
    [112, 83, 78],
    [69, 66, 72],
    [90, 75, 81],
    [109, 83, 77],
    [69, 63, 69],
    [74, 63, 69],
    [87, 68, 68],
    [58, 55, 62],
  ];
  function ridge(x, period, base, height, seed) {
    const col = Math.floor(x / period),
      f = x / period - col;
    return (
      base + height * (noise(col, seed) * (1 - f) + noise(col + 1, seed) * f)
    );
  }
  for (let x = 0; x < width; x++) {
    const ground = sim.ground(x);
    const far = ridge(x, 22, 26, 21, 14) + ridge(x, 8, 0, 4, 5);
    const near = ridge(x, 31, 35, 27, 43) + ridge(x, 7, 0, 6, 13);
    for (let y = 0; y < height; y++) {
      const i = y * width + x,
        n = noise(x, y),
        fine = (n - 0.5) * 8;
      const depth = y - ground;
      // Only the open-sky layer shows celestial bodies. Both distant ridges
      // share the sky palette but occlude the sun and moon.
      backdrop[i] = depth >= 0 ? 0 : y >= near ? 3 : y >= far ? 2 : 1;
      background[i] = rgb(
        mix([49, 48, 54], [34, 31, 39], Math.max(0, depth) / 150),
        fine * 0.4,
      );
      // Folded sediment beds cross the excavated face independently of the skyline.
      const fold =
        y +
        7 * Math.sin(x * 0.028) +
        3 * Math.sin(x * 0.046 + y * 0.039) +
        0.11 * (x - 160) +
        2 * Math.sin(x * 0.12 + y * 0.07);
      const bed = Math.floor(fold / 5.4),
        seam = fold / 5.4 - bed;
      let layer =
        strata[((bed % strata.length) + strata.length) % strata.length];
      if (depth >= 0 && depth < 2) layer = [151, 158, 116];
      else if (depth >= 2 && depth < 5) layer = [106, 114, 89];
      const grit = fine + (noise(x >> 2, y >> 1) - 0.5) * 6;
      const vein = seam < 0.13 ? 10 : seam > 0.84 ? -9 : 0;
      rock[i] = rgb(layer, grit + vein - Math.max(0, y - 80) * 0.16);
      grain[i] = n;
      flow[i] =
        Math.sin(x * 0.19 + y * 0.29) * 2.6 + Math.cos(y * 0.33 - x * 0.06) * 2;
    }
  }
  const ctx = canvas.getContext("2d", { alpha: false });
  const frame = ctx.createImageData(width, height),
    pixels = new Uint32Array(frame.data.buffer);
  // Sky gradients and terrain lighting vary with time, but are shared by
  // every pixel in each row. Terrain and star positions stay fixed throughout the day.
  const skyRows = Array.from({ length: 4 }, () => new Uint32Array(height));
  const red = new Uint32Array(256),
    green = new Uint32Array(256),
    blue = new Uint32Array(256);
  function skyLighting(phase) {
    const altitude = Math.sin(phase * Math.PI * 2);
    const daylight = Math.min(1, Math.max(0, altitude * 3.5));
    const darkness = Math.min(1, Math.max(0, -altitude * 3.5));
    const palette = (twilight, day, night) =>
      mix(mix(twilight, day, daylight), night, darkness);
    const zenith = palette([83, 83, 115], [64, 132, 169], [12, 21, 45]);
    const horizon = palette([250, 163, 111], [205, 222, 206], [47, 60, 88]);
    const distant = palette([152, 119, 132], [137, 166, 167], [44, 54, 78]);
    const ridge = palette([101, 95, 112], [101, 133, 133], [32, 45, 64]);
    for (let y = 0; y < height; y++) {
      skyRows[1][y] = rgb(mix(zenith, horizon, y / 58));
      skyRows[2][y] = rgb(distant, (y - 40) * 0.16);
      skyRows[3][y] = rgb(ridge, (y - 44) * 0.13);
    }
    const tint = palette(
      [1.05, 0.89, 0.83],
      [1.1, 1.08, 1],
      [0.53, 0.65, 0.86],
    );
    for (let c = 0; c < 256; c++) {
      red[c] = Math.min(255, c * tint[0]);
      green[c] = Math.min(255, c * tint[1]) << 8;
      blue[c] = Math.min(255, c * tint[2]) << 16;
    }
    const moon = phase >= 0.5;
    const transit = (phase % 0.5) * 2;
    return {
      x: width * (0.04 + 0.92 * transit),
      y: 45 - 34 * Math.sin(Math.PI * transit),
      moon,
      stars: 1 - daylight,
    };
  }
  function skyPixel(x, y, n, sky) {
    const dx = x - sky.x,
      dy = y - sky.y,
      distance = dx * dx + dy * dy;
    if (sky.moon && distance < 44) {
      const crater =
        (dx + 2) ** 2 + (dy - 1) ** 2 < 4 || (dx - 2) ** 2 + (dy + 2) ** 2 < 2;
      return crater ? pack(168, 184, 202) : pack(214, 222, 224);
    }
    if (!sky.moon && distance < 67)
      return pack(255, 224 - dy * 0.65, 159 - dy * 0.85);
    const base = skyRows[1][y],
      r = base & 255,
      g = (base >>> 8) & 255,
      b = (base >>> 16) & 255;
    if (distance < 420) {
      const glow = (1 - distance / 420) ** 2;
      return pack(r + glow * 41, g + glow * 27, b + glow * 9);
    }
    if (n > 0.991 && sky.stars > 0) {
      const light =
        sky.stars *
        (1 - Math.min(1, y / 52)) *
        (65 + (110 * (n - 0.991)) / 0.009);
      return pack(r + light, g + light, b + light);
    }
    return base;
  }
  const structuralMask =
    (1 << MATERIAL.ROCK) |
    (1 << MATERIAL.BASALT) |
    (1 << MATERIAL.CLAY) |
    (1 << MATERIAL.ICE) |
    (1 << MATERIAL.GLASS);
  return function render({ left, top: firstRow, right, bottom }) {
    const sky = skyLighting(sim.day_phase());
    const ptr = sim.cells(),
      cells = new Uint8Array(sim.memory.buffer, ptr, cellCount),
      t = sim.tick();
    const bonds = new Uint8Array(sim.memory.buffer, sim.bonds(), cellCount);
    const heat = new Uint8Array(sim.memory.buffer, sim.heat(), cellCount);
    for (let row = firstRow; row < bottom; row++) {
      for (let i = row * width + left; i < row * width + right; i++) {
        const material = cells[i],
          noiseValue = grain[i],
          top = i < width || cells[i - width] !== material;
        switch (material) {
          case MATERIAL.EMPTY: {
            const layer = backdrop[i],
              y = Math.floor(i / width);
            pixels[i] =
              layer === 1
                ? skyPixel(i % width, y, noiseValue, sky)
                : layer === 0
                  ? background[i]
                  : skyRows[layer][y];
            break;
          }
          case MATERIAL.ROCK:
            pixels[i] = rock[i];
            break;
          case MATERIAL.WATER: {
            const shimmer = Math.sin(flow[i] + t * 0.07) * 3 + noiseValue * 5;
            pixels[i] = top
              ? pack(158, 222, 202)
              : pack(48 + shimmer, 139 + shimmer, 149 + shimmer);
            break;
          }
          case MATERIAL.SAND:
            pixels[i] = pack(
              192 + noiseValue * 39,
              151 + noiseValue * 33,
              91 + noiseValue * 24,
            );
            break;
          case MATERIAL.LAVA: {
            const f =
              0.5 +
              0.5 * Math.sin(flow[i] + Math.floor(i / width) * 0.45 + t * 0.09);
            pixels[i] = top
              ? pack(255, 201, 91)
              : pack(220 + 34 * f, 67 + 87 * f, 36 + 20 * f);
            break;
          }
          case MATERIAL.STEAM:
            pixels[i] = pack(
              187 + noiseValue * 35,
              195 + noiseValue * 35,
              189 + noiseValue * 35,
            );
            break;
          case MATERIAL.GRAVEL:
            pixels[i] = pack(
              123 + noiseValue * 60,
              116 + noiseValue * 57,
              106 + noiseValue * 47,
            );
            break;
          case MATERIAL.CLAY:
            pixels[i] = pack(
              166 + flow[i] * 3 + noiseValue * 9,
              92 + flow[i] * 2,
              73 + flow[i] * 2,
            );
            break;
          case MATERIAL.ICE: {
            const glint =
              ((i % width) + 2 * Math.floor(i / width)) % 17 < 2 ? 20 : 0;
            const warmth = heat[i] / 65;
            pixels[i] = top
              ? pack(223, 243, 243)
              : pack(
                  146 + glint + noiseValue * 11 - 35 * warmth,
                  196 + glint - 15 * warmth,
                  215 + glint,
                );
            break;
          }
          case MATERIAL.GLASS: {
            const line = ((i % width) + Math.floor(i / width)) % 11 < 2;
            pixels[i] =
              top || line
                ? pack(175, 217, 192)
                : pack(93 + noiseValue * 8, 151, 141);
            break;
          }
          case MATERIAL.BASALT:
            pixels[i] = top
              ? pack(95, 86, 82)
              : pack(
                  47 + noiseValue * 13,
                  47 + noiseValue * 12,
                  54 + noiseValue * 12,
                );
            break;
        }
        if (
          material !== MATERIAL.LAVA &&
          (material !== MATERIAL.EMPTY || backdrop[i] === 0)
        ) {
          const c = pixels[i];
          pixels[i] =
            0xff000000 |
            red[c & 255] |
            green[(c >>> 8) & 255] |
            blue[(c >>> 16) & 255];
        }
        // Darken one edge of fresh fractures that are still pressed together.
        if (
          structuralMask & (1 << material) &&
          ((i % width &&
            !(bonds[i] & 1) &&
            structuralMask & (1 << cells[i - 1])) ||
            (i >= width &&
              !(bonds[i] & 4) &&
              structuralMask & (1 << cells[i - width])))
        ) {
          const color = pixels[i];
          pixels[i] = 0xff000000 | ((color >>> 1) & 0x007f7f7f);
        }
      }
    }
    ctx.putImageData(
      frame,
      0,
      0,
      left,
      firstRow,
      right - left,
      bottom - firstRow,
    );
  };
}
