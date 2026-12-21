import { expect, test } from "@playwright/test";
import { settleBackground } from "./settle";

test.setTimeout(240_000);

test("the hymn list stays drawn while the engine finishes loading", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await page.evaluate(() => ((window as any).__plumbline.screen = "hymnal"));
  await expect(page.locator(".row").first()).toBeVisible({ timeout: 60_000 });

  await page.evaluate(() => {
    const host = document.querySelector('section[aria-label="Hymnal"]')!;
    (window as any).__emptied = 0;
    new MutationObserver(() => {
      if (host.querySelectorAll(".row").length === 0) (window as any).__emptied++;
    }).observe(host, { childList: true, subtree: true });
  });
  await settleBackground(page);
  expect(await page.evaluate(() => (window as any).__emptied)).toBe(0);
  expect(await page.locator(".row").count()).toBeGreaterThan(5);
});
