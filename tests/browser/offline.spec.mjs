import { expect, test } from "@playwright/test";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const game = pathToFileURL(resolve("Faultglass.html")).href;
async function newGame(page, seed = "") {
  await page.getByRole("button", { name: "New Game", exact: true }).click();
  await page.getByLabel("World seed").fill(seed);
  await page.getByRole("button", { name: "Create World" }).click();
  await expect(page.locator("#state")).toHaveText("Running");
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

test("browser autosave and same-seed slots survive a reload", async ({
  page,
}) => {
  const seed = "Sea / ridge 🌊";
  await newGame(page, seed);
  await page.locator("#play").click();
  await expect(page.locator("#state")).toHaveText("Paused");
  const start = Number(await page.locator("#time").inputValue());
  await page.locator("#step").click();
  await expect(page.locator("#time")).toHaveValue(String(start + 1));
  await expect
    .poll(
      () =>
        page.evaluate(() => {
          const k = Object.keys(localStorage).find((k) =>
            k.startsWith("faultglass.slot."),
          );
          return JSON.parse(localStorage.getItem(k)).tick;
        }),
      { timeout: 10000 },
    )
    .toBe(start + 1);
  await page.reload();
  await page.locator("#loadGame").click();
  await expect(page.locator(".slot")).toHaveCount(1);
  await page.locator(".slot").click();
  await expect(page.locator("#state")).toHaveText("Paused");
  await expect(page.locator("#time")).toHaveValue(String(start + 1));
  await expect(page.locator("#worldSeed")).toHaveText(seed);
  await menu(page);
  await page.locator("#saveQuit").click();
  await newGame(page, seed);
  await menu(page);
  await page.locator("#saveQuit").click();
  await page.locator("#loadGame").click();
  await expect(page.locator(".slot")).toHaveCount(2);
  await expect(page.locator(".slot strong")).toHaveText([seed, seed]);
  expect(
    new Set(await page.locator(".slot small").allTextContents()).size,
  ).toBe(2);
});

test("an exported edited world imports at the exact frame and advances identically", async ({
  page,
}) => {
  const errors = [];
  page.on("pageerror", (err) => errors.push(err.message));
  await newGame(page);
  await expect(page.locator("#worldSeed")).toHaveText(/^[a-f0-9]{12}$/);
  await page.locator("#play").click();
  await page.locator("#view").focus();
  await page.keyboard.press("5");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Escape");
  await expect(page.locator("#pauseMenu")).toBeVisible();
  const file = await download(page);
  const tick = Number(await page.locator("#time").inputValue());
  await page.locator("#resumeGame").click();
  await page.locator("#step").click();
  await menu(page);
  const next = await download(page);
  await page.locator("#saveQuit").click();
  await page.locator("#loadGame").click();
  const upload = (buffer) =>
    page.locator("#saveFile").setInputFiles({
      name: "world.faultglass",
      mimeType: "application/octet-stream",
      buffer,
    });
  await upload(Buffer.from("broken world"));
  await expect(page.locator("#titleError")).toContainText("damaged");
  await expect(page.locator(".slot")).toHaveCount(1);
  await upload(file);
  await expect(page.locator("#time")).toHaveValue(String(tick));
  await expect(page.locator("#state")).toHaveText("Paused");
  await menu(page);
  expect((await download(page)).equals(file)).toBe(true);
  await page.locator("#resumeGame").click();
  await page.locator("#step").click();
  await menu(page);
  expect((await download(page)).equals(next)).toBe(true);
  await page.locator("#saveQuit").click();
  await page.locator("#loadGame").click();
  await expect(page.locator(".slot")).toHaveCount(2);
  expect(errors).toEqual([]);
});

test("portrait touch layout keeps title, palette and save controls reachable", async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 740 });
  await newGame(page, "Pocket basin");
  await page.locator("#picker").click();
  await page.getByRole("button", { name: /^Water/ }).click();
  await expect(page.locator("#brushName")).toHaveText("Water");
  await menu(page);
  await page.locator("#saveQuit").click();
  await expect(page.locator("#loadGame")).toBeVisible();
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth,
    ),
  ).toBe(true);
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

test("imports the edited PR 1 save and continues with the original checksum", async ({
  page,
}) => {
  const fixture = resolve("tests/fixtures/edited-v1.faultglass");
  const original = await readFile(fixture);
  await page.locator("#loadGame").click();
  await page.locator("#saveFile").setInputFiles(fixture);
  await expect(page.locator("#worldSeed")).toHaveText(
    "Orchestrator / review #1",
  );
  await expect(page.locator("#state")).toHaveText("Paused");
  await expect(page.locator("#time")).toHaveValue("47");
  await menu(page);
  expect((await download(page)).equals(original)).toBe(true);
  await page.locator("#resumeGame").click();
  await page.locator("#step").click();
  await expect(page.locator("#time")).toHaveValue("48");
  await menu(page);
  const next = await download(page);
  expect(next.readUInt32LE(next.length - 4)).toBe(877497113);
});
