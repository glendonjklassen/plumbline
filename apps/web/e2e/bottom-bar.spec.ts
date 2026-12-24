import { expect, test, type Page } from "@playwright/test";

const PHONE = { width: 390, height: 844 };
const DESKTOP = { width: 1200, height: 800 };

async function boot(page: Page, size: { width: number; height: number }): Promise<void> {
  await page.setViewportSize(size);
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

const screen = (page: Page) => page.evaluate(() => (window as any).__plumbline.screen as string);
const chapter = (page: Page) => page.evaluate(() => (window as any).__plumbline.panes[0].chapter as number);
const bookNavFor = (page: Page) => page.evaluate(() => (window as any).__plumbline.bookNavFor as number | null);
const choices = (page: Page) =>
  page.evaluate(() => {
    const c = (window as any).__plumbline.config;
    return [c.hideTopBar ?? null, c.canonStrip ?? null];
  });

async function openAppearance(page: Page): Promise<void> {
  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.settingsPage = "appearance";
    s.showSettings = true;
  });
  await expect(page.locator('[data-setting="hideTopBar"]')).toBeVisible();
}

test("a phone that never chose opens with the top bar hidden and the Bible map off", async ({ page }) => {
  await boot(page, PHONE);
  await expect(page.locator(".frame > header")).toHaveCount(0);
  await expect(page.locator(".bottom-nav.bar")).toBeVisible();
  await expect(page.locator(".reading .strip")).toHaveCount(0);
  expect(await choices(page)).toEqual([null, null]);
});

test("a desktop that never chose keeps the top bar and the Bible map", async ({ page }) => {
  await boot(page, DESKTOP);
  await expect(page.locator(".frame > header")).toBeVisible();
  await expect(page.locator(".bottom-nav.bar")).toHaveCount(0);
  await expect(page.locator(".reading .strip")).toBeVisible();
});

test("the bottom bar steps chapters, and a second press closes what the first opened", async ({ page }) => {
  await boot(page, PHONE);
  const bar = page.locator(".bottom-nav.bar");
  const start = await chapter(page);

  await bar.getByRole("button", { name: "Next chapter" }).click();
  await expect.poll(() => chapter(page)).toBe(start + 1);
  await bar.getByRole("button", { name: "Previous chapter" }).click();
  await expect.poll(() => chapter(page)).toBe(start);

  const passage = bar.locator(".passage");
  await passage.click();
  await expect.poll(() => bookNavFor(page)).toBe(0);
  await passage.click();
  await expect.poll(() => bookNavFor(page)).toBe(null);

  const search = bar.getByRole("button", { name: "Open search" });
  await search.click();
  await expect.poll(() => screen(page)).toBe("search");
  await expect(search).toHaveAttribute("aria-pressed", "true");
  await search.click();
  await expect.poll(() => screen(page)).toBe("read");

  for (const [name, opened] of [
    ["Study", "explore"],
    ["Pray", "prayer"],
    ["Sing", "hymnal"],
    ["Share", "share"],
  ]) {
    const icon = bar.getByRole("button", { name, exact: true });
    await icon.click();
    await expect.poll(() => screen(page)).toBe(opened);
    await icon.click();
    await expect.poll(() => screen(page)).toBe("read");
  }
});

test("every control in the bottom bar is 44px tall, an icon 36px wide and an arrow 28px", async ({ page }) => {
  await boot(page, PHONE);
  const sizes = await page.locator(".bottom-nav.bar button").evaluateAll((els) =>
    els.map((el) => {
      const r = el.getBoundingClientRect();
      return { step: el.classList.contains("step"), w: r.width, h: r.height };
    }),
  );
  expect(sizes.length).toBe(9);
  for (const b of sizes) {
    expect(b.h).toBeGreaterThanOrEqual(43.5);
    expect(b.w).toBeGreaterThanOrEqual(b.step ? 27.5 : 35.5);
  }
  const bar = await page.locator(".bottom-nav.bar").boundingBox();
  const last = await page.locator(".bottom-nav.bar button").last().boundingBox();
  expect(last!.x + last!.width).toBeLessThanOrEqual(bar!.x + bar!.width);
});

test("with the top bar hidden a screen carries a close mark and no bar of its own", async ({ page }) => {
  await boot(page, PHONE);
  await page.locator(".bottom-nav.bar").getByRole("button", { name: "Sing", exact: true }).click();
  await expect.poll(() => screen(page)).toBe("hymnal");
  const bar = page.locator(".bar.bare");
  await expect(bar).toBeVisible();
  await expect(bar.locator(".menu")).toHaveCount(0);
  await bar.locator(".shut").click();
  await expect.poll(() => screen(page)).toBe("read");
  await expect(page.locator(".bottom-nav.bar .seating")).toHaveCount(0);
});

test("a choice made on Settings, Appearance stands at any width and after a reload", async ({ page }) => {
  await boot(page, DESKTOP);
  await openAppearance(page);
  await page.locator('[data-setting="hideTopBar"]').check();
  await page.locator('[data-setting="canonStrip"]').uncheck();
  await page.keyboard.press("Escape");
  await expect(page.locator(".frame > header")).toHaveCount(0);
  await expect(page.locator(".bottom-nav.bar")).toBeVisible();
  await expect(page.locator(".reading .strip")).toHaveCount(0);
  await expect(page.locator(".pane > .nav")).toBeHidden();

  await page.locator(".bottom-nav.bar").getByRole("button", { name: "Menu" }).click();
  await page.getByRole("menu").getByRole("button", { name: "Split pane" }).click();
  await expect(page.locator(".pane")).toHaveCount(2);
  await expect(page.locator(".pane > .nav").first()).toBeVisible();

  await page.waitForTimeout(800);
  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(page.locator(".bottom-nav.bar")).toBeVisible();
  expect(await choices(page)).toEqual([true, false]);

  await page.setViewportSize(PHONE);
  await openAppearance(page);
  await page.locator('[data-setting="hideTopBar"]').uncheck();
  await page.locator('[data-setting="canonStrip"]').check();
  await page.keyboard.press("Escape");
  await expect(page.locator(".frame > header")).toBeVisible();
  await expect(page.locator(".reading .strip")).toBeVisible();
});
