import { expect, test, type Page } from "@playwright/test";

const FOLD_OPEN = { width: 841, height: 763 };
const FOLD_SHUT = { width: 390, height: 763 };

async function boot(page: Page, vp: { width: number; height: number }): Promise<void> {
  await page.setViewportSize(vp);
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

async function openStudy(page: Page): Promise<void> {
  await page.evaluate(() => {
    (window as any).__plumbline.panel = { kind: "notesBrowser" };
  });
  await expect(page.locator('[data-surface="study panel"]')).toBeVisible();
}

test("unfolded: study sits beside the text, not over it", async ({ page }) => {
  await boot(page, FOLD_OPEN);
  await openStudy(page);

  const panel = await page.locator('[data-surface="study panel"]').boundingBox();
  const reader = await page.locator(".pane").first().boundingBox();
  expect(panel).not.toBeNull();
  expect(reader).not.toBeNull();

  expect(panel!.x).toBeGreaterThanOrEqual(reader!.x + reader!.width - 1);
  expect(reader!.width).toBeGreaterThan(FOLD_OPEN.width * 0.5);
  expect(panel!.width).toBeLessThanOrEqual(FOLD_OPEN.width * 0.4 + 1);

  expect(panel!.height).toBeGreaterThan(FOLD_OPEN.height * 0.7);
});

test("folded: the same panel is still a bottom sheet", async ({ page }) => {
  await boot(page, FOLD_SHUT);
  await openStudy(page);

  const panel = await page.locator('[data-surface="study panel"]').boundingBox();
  expect(panel!.x).toBeLessThanOrEqual(1);
  expect(panel!.width).toBeGreaterThan(FOLD_SHUT.width - 2);
  expect(panel!.y).toBeGreaterThan(FOLD_SHUT.height * 0.2);
});

test("unfolded: two panes fit, three do not", async ({ page }) => {
  await boot(page, FOLD_OPEN);

  await page.locator('.pane button[title="Split pane"]').first().click();
  await expect(page.locator(".pane")).toHaveCount(2);

  await expect(page.locator('.pane button[title="Split pane"]')).toHaveCount(0);
  await page.evaluate(() => (window as any).__plumbline.addPane(0));
  await expect(page.locator(".pane")).toHaveCount(2);
});

test("a desktop's three-pane config reopens folded on what was being read", async ({ page }) => {
  await boot(page, FOLD_OPEN);
  await page.locator('.pane button[title="Split pane"]').first().click();
  await expect(page.locator(".pane")).toHaveCount(2);
  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.activePane = 1;
    s.navigate(1, "Rom", 8);
  });
  await expect(page.locator(".pane")).toHaveCount(2);
  await page.waitForTimeout(1200);

  await page.setViewportSize(FOLD_SHUT);
  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(page.locator(".pane")).toHaveCount(1);
  await expect(page.locator('.pane button[title="Go to… (book · chapter · verse)"]').first()).toContainText("Romans 8");
});

test("folding a running app collapses to one pane and hands back its language", async ({ page }) => {
  await boot(page, FOLD_OPEN);
  await page.locator('.pane button[title="Split pane"]').first().click();
  await expect(page.locator(".pane")).toHaveCount(2);

  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.activePane = 1;
    s.navigate(1, "Rom", 8);
    s.panes[1].lang = "de";
  });
  await expect(page.locator(".pane")).toHaveCount(2);

  await page.setViewportSize(FOLD_SHUT);

  await expect(page.locator(".pane")).toHaveCount(1, { timeout: 30_000 });
  const state = await page.evaluate(() => {
    const s = (window as any).__plumbline;
    return { panes: s.panes.length, active: s.activePane, lang: s.panes[0].lang ?? null, book: s.panes[0].book };
  });
  expect(state).toEqual({ panes: 1, active: 0, lang: null, book: "Rom" });
});
