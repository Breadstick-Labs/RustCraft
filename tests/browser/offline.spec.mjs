import { expect, test } from "@playwright/test";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const game = pathToFileURL(resolve("Faultglass.html")).href;
async function newGame(page, seed = "") {
  await page.getByRole("button", { name: "New Game", exact: true }).click();
  await page.getByLabel("World seed").fill(seed);
  await page.getByRole("button", { name: "Create World" }).click();
  await expect(page.locator("#avatar")).toBeVisible();
  await expect(page.locator("#play")).toBeHidden();
}
async function menu(page) {
  await page.locator("#menuButton").click();
  await expect(page.locator("#pauseMenu")).toBeVisible();
}
async function download(page) {
  const pending = page.waitForEvent("download");
  await page.locator("#exportSave").click();
  return readFile(await (await pending).path());
}
async function slot(page) {
  return page.evaluate(() =>
    JSON.parse(
      localStorage.getItem(
        Object.keys(localStorage).find((k) => k.startsWith("faultglass.slot.")),
      ),
    ),
  );
}
async function pose(page) {
  return page.evaluate(() => {
    const stage = document.querySelector("#stage").getBoundingClientRect(),
      view = document.querySelector("#view").getBoundingClientRect(),
      avatar = document.querySelector("#avatar").getBoundingClientRect();
    const scale = view.width / 640;
    return {
      x: (avatar.left - view.left) / scale + 0.95,
      y: (avatar.top - view.top) / scale + 0.4,
      cx: avatar.left + avatar.width / 2,
      cy: avatar.top + avatar.height / 2,
      scale,
      stageX: stage.x,
      stageWidth: stage.width,
      screenHeight: avatar.height,
    };
  });
}
async function terrainPoint(page, dx, dy) {
  const p = await pose(page);
  return { x: p.cx + dx * p.scale, y: p.cy + dy * p.scale };
}
async function upload(page, buffer) {
  await page.locator("#saveFile").setInputFiles({
    name: "world.faultglass",
    mimeType: "application/octet-stream",
    buffer,
  });
}
async function continueFile(page, file) {
  return page.evaluate(async (data) => {
    const wasm = Uint8Array.from(
      atob(document.querySelector("#wasm").textContent),
      (c) => c.charCodeAt(0),
    );
    const { instance } = await WebAssembly.instantiate(wasm);
    const s = instance.exports,
      bytes = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
    const ptr = s.transfer_buffer(bytes.length);
    new Uint8Array(s.memory.buffer, ptr, bytes.length).set(bytes);
    if (!s.restore()) throw Error("Restore failed");
    const initial = s.fingerprint() >>> 0;
    s.advance(1, 0, true);
    const next = s.fingerprint() >>> 0;
    for (let i = 0; i < 12; i++) s.advance(1, 0, false);
    const n = s.snapshot();
    return {
      initial,
      next,
      after: Array.from(new Uint8Array(s.memory.buffer, s.transfer_ptr(), n)),
    };
  }, file.toString("base64"));
}
test.beforeEach(async ({ page, context }) => {
  await context.setOffline(true);
  await page.goto(game);
  await expect(page.locator("#newGame")).toBeEnabled();
});

test("offline title, deterministic native/WASM fingerprints and independent seeds", async ({
  page,
}) => {
  await expect(
    page.getByRole("heading", { name: "Faultglass", exact: true }),
  ).toBeVisible();
  await expect(page.locator("#game")).toBeHidden();
  const prints = await page.evaluate(async () => {
    const bytes = Uint8Array.from(
      atob(document.querySelector("#wasm").textContent),
      (c) => c.charCodeAt(0),
    );
    const { instance } = await WebAssembly.instantiate(bytes);
    const sim = instance.exports;
    const results = [];
    for (const seed of ["Faultglass", "Salt 🌊 / ᚠ"]) {
      const text = new TextEncoder().encode(seed),
        ptr = sim.transfer_buffer(text.length);
      new Uint8Array(sim.memory.buffer, ptr, text.length).set(text);
      if (!sim.new_world()) throw Error("seed rejected");
      const initial = sim.fingerprint() >>> 0;
      for (let i = 0; i < 7; i++) sim.advance();
      results.push([initial, sim.fingerprint() >>> 0]);
    }
    return results;
  });
  expect(prints).toEqual([
    [0xce80effd, 0x72a07a4f],
    [0x737aa94d, 0x7a80ea73],
  ]);
});

test("walk, jump, mine and build from the desktop expedition", async ({
  page,
}) => {
  await newGame(page, "Walk the ridge");
  const start = await pose(page);
  await page.keyboard.down("Space");
  await expect.poll(async () => (await pose(page)).y).toBeLessThan(start.y - 1);
  await page.keyboard.up("Space");
  await page.keyboard.down("d");
  await expect
    .poll(async () => (await pose(page)).x)
    .toBeGreaterThan(start.x + 5);
  await page.keyboard.up("d");
  const walked = await pose(page);
  expect(
    Math.abs(walked.cx - walked.stageX - walked.stageWidth / 2),
  ).toBeLessThan(12);
  await menu(page);
  await page.locator("#saveQuit").click();
  await newGame(page, "Build on the terrace");
  const stone = page.locator("#inventory button").first();
  await page.keyboard.press("f");
  await expect(stone).toHaveAttribute("aria-label", /Stone, [1-9]/);
  const mined = Number(await stone.locator("span").innerText());
  await page.keyboard.press("i");
  await page.keyboard.press("i");
  await page.keyboard.press("g");
  await expect(stone.locator("span")).toHaveText(String(mined - 1));
  await page.keyboard.press("2");
  await expect(page.locator("#itemName")).toHaveText("Clay · 0 held");
  await page.locator("#guideButton").click();
  await expect(page.locator("#guide")).toBeVisible();
  await page.locator("#close").click();
  await expect(page.locator("#play")).toBeHidden();
});
test("browser autosaves a playable pack and keeps separate same-seed slots", async ({
  page,
}) => {
  const seed = "Sea / ridge 🌊";
  await newGame(page, seed);
  await page.keyboard.press("f");
  const count = await page.locator(".slotItem span").first().innerText();
  await expect
    .poll(async () => (await slot(page)).tick, { timeout: 10000 })
    .toBeGreaterThan(0);
  await page.reload();
  const record = await slot(page);
  await page.locator("#loadGame").click();
  await expect(page.locator(".slot")).toHaveCount(1);
  await page.locator(".slot").click();
  await expect(page.locator("#play")).toBeVisible();
  await expect(page.locator("#worldSeed")).toHaveText(seed);
  await expect(page.locator(".slotItem span").first()).toHaveText(count);
  await menu(page);
  expect((await download(page)).toString("base64")).toBe(record.data);
  await page.locator("#saveQuit").click();
  await newGame(page, seed);
  await menu(page);
  await page.locator("#saveQuit").click();
  await page.locator("#loadGame").click();
  await expect(page.locator(".slot strong")).toHaveText([seed, seed]);
  expect(
    new Set(await page.locator(".slot small").allTextContents()).size,
  ).toBe(2);
});
test("v2 edited expedition imports at the exact frame and continues identically", async ({
  page,
}) => {
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await newGame(page);
  await expect(page.locator("#worldSeed")).toHaveText(/^[a-f0-9]{12}$/);
  await page.keyboard.press("f");
  await page.keyboard.press("2");
  await page.keyboard.press("Escape");
  await expect(page.locator("#pauseMenu")).toBeVisible();
  const file = await download(page);
  expect(file.readUInt32LE(4)).toBe(2);
  await page.locator("#saveQuit").click();
  await page.locator("#loadGame").click();
  await upload(page, Buffer.from("broken world"));
  await expect(page.locator("#titleError")).toContainText("damaged");
  await expect(page.locator(".slot")).toHaveCount(1);
  await upload(page, file);
  await expect(page.locator("#play")).toBeVisible();
  await expect(page.locator("#itemName")).toHaveText("Clay · 0 held");
  await menu(page);
  const restored = await download(page);
  expect(restored.equals(file)).toBe(true);
  expect(await continueFile(page, restored)).toEqual(
    await continueFile(page, file),
  );
  await page.locator("#saveQuit").click();
  await page.locator("#loadGame").click();
  await expect(page.locator(".slot")).toHaveCount(2);
  expect(errors).toEqual([]);
});
test.describe("portrait touch exploration", () => {
  test.use({
    viewport: { width: 360, height: 740 },
    isMobile: true,
    hasTouch: true,
    deviceScaleFactor: 2,
  });
  test("simultaneous movement and jump, tap mining, placement and save", async ({
    page,
    context,
  }) => {
    await page.locator("#newGame").tap();
    await page.locator("#seedInput").fill("Pocket basin");
    await page.getByRole("button", { name: "Create World" }).tap();
    const start = await pose(page);
    expect(start.screenHeight).toBeGreaterThan(35);
    const pt = await terrainPoint(page, 4, 3.8);
    await page.touchscreen.tap(Math.round(pt.x), Math.round(pt.y));
    const count = page.locator(".slotItem span").first();
    await expect
      .poll(async () => Number(await count.innerText()))
      .toBeGreaterThan(0);
    const mined = Number(await count.innerText());
    await page.locator("#place").tap();
    const dest = await terrainPoint(page, 4, 1);
    await page.touchscreen.tap(Math.round(dest.x), Math.round(dest.y));
    await expect(count).toHaveText(String(mined - 1));
    const cdp = await context.newCDPSession(page);
    const points = await Promise.all(
      ["right", "up"].map(async (id, i) => {
        const box = await page.locator("#" + id).boundingBox();
        return {
          x: box.x + box.width / 2,
          y: box.y + box.height / 2,
          id: i + 1,
        };
      }),
    );
    await cdp.send("Input.dispatchTouchEvent", {
      type: "touchStart",
      touchPoints: points,
    });
    await expect
      .poll(
        async () => {
          const p = await pose(page);
          return p.x > start.x + 0.6 && p.y < start.y - 1;
        },
        { intervals: [16, 32, 50] },
      )
      .toBe(true);
    await cdp.send("Input.dispatchTouchEvent", {
      type: "touchEnd",
      touchPoints: [],
    });
    await cdp.detach();
    await expect(page.locator("#up")).not.toHaveClass(/held/);
    expect(
      await page.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
    ).toBe(true);
    await page.locator("#menuButton").tap();
    await page.locator("#saveQuit").tap();
    await expect(page.locator("#loadGame")).toBeVisible();
  });
});
test("local quota failure preserves the active world through a confirmed export", async ({
  page,
}) => {
  await page.evaluate(() => {
    Storage.prototype.setItem = () => {
      throw new DOMException("Full", "QuotaExceededError");
    };
  });
  await newGame(page, "Portable only");
  await menu(page);
  await page.locator("#saveQuit").click();
  await expect(page.locator("#pauseMenu")).toBeVisible();
  await expect(page.locator("#pauseStatus")).toContainText("Local save failed");
  await expect(page.locator("#quitExported")).toBeHidden();
  const file = await download(page);
  expect(file.subarray(0, 4).toString()).toBe("FGLS");
  await page.locator("#quitExported").click();
  await expect(page.locator("#newGame")).toBeVisible();
});

test("imports the original edited v1 world undisturbed and advances with its original checksum", async ({
  page,
}) => {
  const fixture = resolve("tests/fixtures/edited-v1.faultglass"),
    original = await readFile(fixture);
  await page.locator("#loadGame").click();
  await page.locator("#saveFile").setInputFiles(fixture);
  await expect(page.locator("#worldSeed")).toHaveText(
    "Orchestrator / review #1",
  );
  await expect(page.locator("#play")).toBeVisible();
  await expect(page.locator("#hp")).toHaveText("100%");
  await expect(page.locator(".slotItem span")).toHaveText(Array(7).fill("0"));
  await menu(page);
  const file = await download(page);
  expect(file.readUInt32LE(4)).toBe(2);
  expect(file.readUInt32LE(20)).toBe(47);
  const migrated = await continueFile(page, file);
  expect(migrated.initial).toBe(original.readUInt32LE(original.length - 4));
  expect(migrated.next).toBe(877497113);
  expect(await continueFile(page, original)).toEqual(migrated);
  await page.locator("#resumeGame").click();
  await page.locator("#play").click();
  await page.keyboard.down("a");
  const start = await pose(page);
  await expect.poll(async () => (await pose(page)).x).toBeLessThan(start.x);
  await page.keyboard.up("a");
});
test("packaged offline game sustains the 30 Hz clock during exploration", async ({
  page,
}) => {
  await newGame(page, "Benchmark island");
  await menu(page);
  const startTick = (await slot(page)).tick;
  const start = await page.evaluate(() => {
    document.querySelector("#resumeGame").click();
    return performance.now();
  });
  await page.keyboard.down("d");
  const elapsed = await page.evaluate(async (since) => {
    await new Promise((resolve) => setTimeout(resolve, 4000));
    const duration = performance.now() - since;
    document.querySelector("#menuButton").click();
    return duration;
  }, start);
  await page.keyboard.up("d");
  const rate = (((await slot(page)).tick - startTick) * 1000) / elapsed;
  console.log(
    "Offline rendered expedition: " + rate.toFixed(2) + " ticks/s (target 30)",
  );
  expect(rate).toBeGreaterThanOrEqual(28.5);
  expect(rate).toBeLessThan(31);
});
