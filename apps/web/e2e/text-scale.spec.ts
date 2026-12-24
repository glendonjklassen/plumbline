import { expect, test, type Page } from "@playwright/test";
import { topBar } from "./chrome-helpers";

const DESKTOP = { width: 1100, height: 800 };

async function boot(page: Page, vp = DESKTOP): Promise<void> {
  await page.setViewportSize(vp);
  await page.goto("/");
  await topBar(page);
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

async function scale(page: Page): Promise<number> {
  return await page.evaluate(() =>
    Number(getComputedStyle(document.documentElement).getPropertyValue("--uiScale").trim()),
  );
}

async function fontPx(page: Page, sel: string): Promise<number> {
  return await page.locator(sel).first().evaluate((el) => parseFloat(getComputedStyle(el).fontSize));
}

const CHROME_DRAWN_AT = 18;

async function defaultScale(page: Page): Promise<number> {
  const size = await page.evaluate(() => Number((window as any).__plumbline.config.bodySize));
  return size / CHROME_DRAWN_AT;
}

test("the reader's text size is published on :root", async ({ page }) => {
  await boot(page);
  expect(await scale(page)).toBeCloseTo(await defaultScale(page), 3);

  await page.evaluate(() => (window as any).__plumbline.setZoom(36));
  await expect.poll(() => scale(page), { timeout: 5_000 }).toBeCloseTo(2, 3);

  await page.evaluate(() => (window as any).__plumbline.setZoom(9));
  await expect.poll(() => scale(page), { timeout: 5_000 }).toBeCloseTo(12 / 18, 2);
});

const CHROME: { name: string; open?: string; sel: string; drawnAt: number }[] = [
  { name: "the passage in the header", open: `s.addPane(0)`, sel: "header .subtitle", drawnAt: 16 },
  { name: "the header's menu button", sel: "header .menu-btn", drawnAt: 20 },
  { name: "a destination in the top bar", sel: "header .browse button", drawnAt: 16 },
  { name: "the settings dialog's heading", open: `s.showSettings = true`, sel: '[data-surface="settings"] h2', drawnAt: 17 },
  { name: "a settings label", open: `s.showSettings = true; s.settingsPage = "appearance"`, sel: '[data-surface="settings"] .label', drawnAt: 12 },
  { name: "the tag sheet's heading", open: `s.tagPickFor = "John 3:16"`, sel: '[data-surface="tag picker"] h2', drawnAt: 15 },
  { name: "the verse context menu", open: `s.contextMenu = { x: 40, y: 120, refKey: "John 3:16" }`, sel: ".menu > button", drawnAt: 14.5 },
  { name: "the study panel", open: `s.panel = { kind: "guide" }`, sel: '[data-surface="study panel"]', drawnAt: 16 },
];

test("the whole chrome follows the reader's text size", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => (window as any).__plumbline.setZoom(36));
  await expect.poll(() => scale(page), { timeout: 5_000 }).toBeCloseTo(2, 3);

  const stuck: string[] = [];
  for (const c of CHROME) {
    await page.evaluate(() => (window as any).__plumbline.dismissTransient());
    if (c.open) await page.evaluate(`(() => { const s = window.__plumbline; ${c.open}; })()`);
    const el = page.locator(c.sel).first();
    await expect(el, `${c.name} should be on screen`).toBeVisible({ timeout: 20_000 });
    const got = await fontPx(page, c.sel);
    if (Math.abs(got - c.drawnAt * 2) > 0.5) {
      stuck.push(`${c.name} — drawn at ${c.drawnAt}px, ${got}px at a scale of 2`);
    }
  }
  await page.evaluate(() => (window as any).__plumbline.dismissTransient());

  expect(stuck, `these parts of the chrome ignore the reader's text size:\n  ${stuck.join("\n  ")}`).toEqual(
    [],
  );
});

test("the chrome's text scale does not touch the reader", async ({ page }) => {
  await boot(page);
  const measure = () =>
    page.locator(".pane canvas").first().evaluate((el) => ({
      w: Math.round(el.getBoundingClientRect().width),
      font: getComputedStyle(el).fontSize,
    }));
  const before = await measure();
  expect(before.w).toBeGreaterThan(100);

  await page.evaluate(() => document.documentElement.style.setProperty("--uiScale", "3"));
  await expect.poll(() => fontPx(page, "header .menu-btn"), { timeout: 5_000 }).toBeCloseTo(60, 0);

  expect(await measure(), "the chrome's text scale reached the reading pane").toEqual(before);
  await expect(page.locator(".pane .mirror p")).toHaveCount(36);
});

test("the chrome follows the browser's own text size", async ({ page }) => {
  await boot(page);
  const base = await defaultScale(page);
  expect(await scale(page)).toBeCloseTo(base, 3);
  const drawnAt = await fontPx(page, "header .menu-btn");
  expect(drawnAt).toBeCloseTo(20 * base, 0);

  await page.evaluate(() => (document.documentElement.style.fontSize = "24px"));
  await expect
    .poll(() => scale(page), { timeout: 5_000 })
    .toBeCloseTo(base * 1.5, 3);
  expect(
    await fontPx(page, "header .menu-btn"),
    "the chrome ignores the browser's own text size",
  ).toBeCloseTo(20 * base * 1.5, 0);

  await page.evaluate(() => (window as any).__plumbline.setZoom(27));
  await expect.poll(() => scale(page), { timeout: 5_000 }).toBeCloseTo(2.25, 3);
});

test("a longer passage name shrinks rather than wrapping the top bar", async ({ page }) => {
  await boot(page, { width: 840, height: 700 });
  const share = page.locator("header .menu-btn");
  await expect(share).toBeVisible();
  const before = await share.evaluate((el) => Math.round(el.getBoundingClientRect().top));

  await page.evaluate(() => (window as any).__plumbline.navigate(0, "1Cor", 13, null));
  await expect(page.locator("header .subtitle")).toContainText("Corinthians");
  expect(
    await share.evaluate((el) => Math.round(el.getBoundingClientRect().top)),
    "the header wrapped — the row after “1 Corinthians 13” is taller than before",
  ).toBe(before);
});

test("a long book name ellipsizes instead of wrapping the phone bar", async ({ page }) => {
  await boot(page, { width: 393, height: 800 });
  await page.evaluate(() => (window as any).__plumbline.setZoom(30));
  await expect.poll(() => scale(page), { timeout: 5_000 }).toBeCloseTo(30 / 18, 2);

  await page.evaluate(() => (window as any).__plumbline.navigate(0, "1Cor", 13, null));
  const chap = page.locator("header .chapter-nav .pchap");
  await expect(chap).toHaveText("13 ▾");

  const menu = await page.locator("header .menu-btn").boundingBox();
  const passage = await page.locator("header .chapter-nav .passage").boundingBox();
  const chapBox = await chap.boundingBox();
  expect(menu!.y, "the header wrapped — the ≡ dropped below the passage").toBeLessThan(
    passage!.y + passage!.height,
  );
  expect(chapBox!.width).toBeGreaterThan(5);
  expect(chapBox!.x + chapBox!.width).toBeLessThanOrEqual(394);
});

test("the menu stays on screen on a narrow phone at a large text size", async ({ page }) => {
  await boot(page, { width: 320, height: 700 });
  await page.evaluate(() => (window as any).__plumbline.setZoom(40));
  await expect.poll(() => scale(page), { timeout: 5_000 }).toBeCloseTo(40 / 18, 2);

  const menu = page.locator('header [aria-label="Menu"]');
  await expect(menu).toBeVisible();
  const right = await menu.evaluate((el) => el.getBoundingClientRect().right);
  expect(Math.round(right), "the ≡ menu has been pushed off the side of the screen").toBeLessThanOrEqual(
    321,
  );

  await menu.click();
  await expect(page.getByRole("button", { name: "Settings" })).toBeVisible();
});
