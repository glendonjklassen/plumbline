import { expect, test, type Page } from "@playwright/test";
import { topBar } from "./chrome-helpers";

async function boot(page: Page): Promise<void> {
  await page.setViewportSize({ width: 640, height: 800 });
  await page.goto("/");
  await topBar(page);
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

const scrollY = (page: Page): Promise<number> =>
  page.evaluate(() => (window as any).__plumbline.panes[0].scrollY);

test("gutter taps page the text — right ahead, left back, and only in the mode", async ({ page }) => {
  await boot(page);
  const canvas = page.locator(".pane canvas").first();
  const box = (await canvas.boundingBox())!;

  await page.mouse.click(box.x + box.width - 8, box.y + box.height / 2);
  expect(await scrollY(page)).toBe(0);

  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.config.pageTurn = true;
    s.saveConfig();
  });

  await page.mouse.click(box.x + box.width - 8, box.y + box.height / 2);
  await expect.poll(() => scrollY(page)).toBeGreaterThan(0);
  const forward = await scrollY(page);

  await page.mouse.click(box.x + 8, box.y + box.height / 2);
  await expect.poll(() => scrollY(page)).toBeLessThan(forward);

  await page.mouse.click(box.x + 8, box.y + box.height / 2);
  await page.mouse.click(box.x + 8, box.y + box.height / 2);
  expect(await scrollY(page)).toBe(0);
});

test("the mode guarantees the gutters exist even at the narrowest margin", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.config.sideMargin = 16;
    s.config.pageTurn = true;
    s.saveConfig();
  });
  const canvas = page.locator(".pane canvas").first();
  const box = (await canvas.boundingBox())!;
  await page.mouse.click(box.x + box.width - 30, box.y + box.height / 2);
  await expect.poll(() => scrollY(page)).toBeGreaterThan(0);
});
