import { expect, test } from "@playwright/test";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

test("the offline game loads its embedded Rust simulation and advances", async ({ page, context }) => {
  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await context.setOffline(true);
  await page.goto(pathToFileURL(resolve("Faultglass.html")).href);
  await expect(page.locator("#state")).toHaveText("Running");
  await page.locator("#play").click();
  await expect(page.locator("#state")).toHaveText("Paused");
  const tick = Number(await page.locator("#time").inputValue());
  await page.locator("#step").click();
  await expect(page.locator("#time")).toHaveValue(String(tick + 1));
  expect(errors).toEqual([]);
});
