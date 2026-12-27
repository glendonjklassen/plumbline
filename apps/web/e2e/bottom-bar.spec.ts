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

async function bootBottomBar(page: Page): Promise<void> {
  await boot(page, PHONE);
  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.config.hideTopBar = true;
    s.config.serviceDetectionOff = true;
    s.slot = "other";
    s.flushConfig();
  });
  await expect(page.locator(".bottom-nav.bar")).toBeVisible();
}

async function openFromMenu(page: Page, name: string): Promise<void> {
  await page.locator(".bottom-nav.bar").getByRole("button", { name: "Menu" }).click();
  await page.getByRole("menu").getByRole("button", { name, exact: true }).click();
}

async function openAppearance(page: Page): Promise<void> {
  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.settingsPage = "appearance";
    s.showSettings = true;
  });
  await expect(page.locator('[data-setting="hideTopBar"]')).toBeVisible();
}

test("a phone that never chose opens with the top bar and the Bible map", async ({ page }) => {
  await boot(page, PHONE);
  await expect(page.locator(".frame > header")).toBeVisible();
  await expect(page.locator(".bottom-nav.bar")).toHaveCount(0);
  await expect(page.locator(".reading .strip")).toBeVisible();
  expect(await choices(page)).toEqual([null, null]);
});

test("a desktop that never chose keeps the top bar and the Bible map", async ({ page }) => {
  await boot(page, DESKTOP);
  await expect(page.locator(".frame > header")).toBeVisible();
  await expect(page.locator(".bottom-nav.bar")).toHaveCount(0);
  await expect(page.locator(".reading .strip")).toBeVisible();
});

test("the bottom bar steps chapters, and a second press closes what the first opened", async ({ page }) => {
  await bootBottomBar(page);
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

  const menu = bar.getByRole("button", { name: "Menu" });
  await menu.click();
  await expect(page.getByRole("menu")).toBeVisible();
  await menu.click({ force: true });
  await expect(page.getByRole("menu")).toHaveCount(0);
});

test("the destinations are in the menu, and the bar holds the chapter name whole", async ({ page }) => {
  await bootBottomBar(page);
  const bar = page.locator(".bottom-nav.bar");
  for (const name of ["Study", "Pray", "Sing", "Share"]) {
    await expect(bar.getByRole("button", { name, exact: true })).toHaveCount(0);
  }
  for (const [name, opened] of [
    ["Study", "explore"],
    ["Pray", "prayer"],
    ["Sing", "hymnal"],
    ["Share", "share"],
    ["Read", "read"],
  ]) {
    await openFromMenu(page, name);
    await expect.poll(() => screen(page)).toBe(opened);
    await expect(page.getByRole("menu")).toHaveCount(0);
    await bar.getByRole("button", { name: "Menu" }).click();
    await expect(page.getByRole("menu").locator('[aria-current="page"]')).toHaveText(name);
    await expect(page.getByRole("menu").getByRole("button", { name: "Settings" })).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("menu")).toHaveCount(0);
  }

  await page.evaluate(() => (window as any).__plumbline.navigate(0, "1Thess", 1));
  const book = bar.locator(".passage .pbook");
  await expect(book).toHaveText("1 Thessalonians");
  const cut = await book.evaluate((el) => el.scrollWidth - el.clientWidth);
  expect(cut, "the book name is cut short").toBeLessThanOrEqual(0);
});

test("the service mark is on the bottom bar while reading in a service", async ({ page }) => {
  await bootBottomBar(page);
  const mark = page.locator(".bottom-nav.bar .seating");
  await expect(mark).toHaveCount(0);
  await page.evaluate(() => ((window as any).__plumbline.slot = "sunday-morning"));
  await expect(mark).toBeVisible();
  const box = (await mark.boundingBox())!;
  expect(box.height).toBeGreaterThanOrEqual(43.5);
  expect(box.width).toBeGreaterThanOrEqual(35.5);
  await openFromMenu(page, "Sing");
  await expect.poll(() => screen(page)).toBe("hymnal");
  await expect(mark).toBeHidden();
});

test("every control in the bottom bar is 44px tall, an icon 36px wide and an arrow 28px", async ({ page }) => {
  await bootBottomBar(page);
  const sizes = await page.locator(".bottom-nav.bar button").evaluateAll((els) =>
    els.map((el) => {
      const r = el.getBoundingClientRect();
      return { step: el.classList.contains("step"), w: r.width, h: r.height };
    }),
  );
  expect(sizes.length).toBe(5);
  for (const b of sizes) {
    expect(b.h).toBeGreaterThanOrEqual(43.5);
    expect(b.w).toBeGreaterThanOrEqual(b.step ? 27.5 : 35.5);
  }
  const bar = await page.locator(".bottom-nav.bar").boundingBox();
  const last = await page.locator(".bottom-nav.bar button").last().boundingBox();
  expect(last!.x + last!.width).toBeLessThanOrEqual(bar!.x + bar!.width);
});

test("the bottom bar's icons are the size of a chip's height and grow with the text size", async ({ page }) => {
  await bootBottomBar(page);
  const measure = () =>
    page.evaluate(() => {
      const scale = Number(getComputedStyle(document.documentElement).getPropertyValue("--uiScale").trim());
      const bar = document.querySelector(".bottom-nav.bar")!.getBoundingClientRect();
      const icons = [...document.querySelectorAll(".bottom-nav.bar button svg")].map((el) => {
        const r = el.getBoundingClientRect();
        const b = el.parentElement!.getBoundingClientRect();
        return { w: r.width, h: r.height, button: b.height, right: b.right };
      });
      return { scale, barRight: bar.right, icons };
    });

  const plain = await measure();
  expect(plain.icons.length).toBe(2);
  for (const i of plain.icons) {
    expect(i.w).toBeGreaterThanOrEqual(33.5);
    expect(i.w).toBeLessThanOrEqual(44 * plain.scale + 0.5);
    expect(i.h).toBeCloseTo(44 * plain.scale, 0);
    expect(i.button).toBeGreaterThanOrEqual(44 * plain.scale - 0.5);
  }

  await page.evaluate(() => document.documentElement.style.setProperty("--uiScale", "1.5"));
  await expect.poll(async () => (await measure()).icons[0].h).toBeCloseTo(66, 0);
  const large = await measure();
  for (const i of large.icons) {
    expect(i.button).toBeGreaterThanOrEqual(65.5);
    expect(i.w).toBeGreaterThanOrEqual(33.5);
    expect(i.right).toBeLessThanOrEqual(large.barRight + 0.5);
  }
});

test("the chapter name stays where it is when another screen opens", async ({ page }) => {
  await bootBottomBar(page);
  const bar = page.locator(".bottom-nav.bar");
  const left = async () => (await bar.locator(".passage").boundingBox())!.x;
  const reading = await left();

  await openFromMenu(page, "Study");
  await expect.poll(() => screen(page)).toBe("explore");
  await expect(bar.getByRole("button", { name: "Next chapter" })).toHaveCount(0);
  expect(await left()).toBeCloseTo(reading, 0);

  await bar.locator(".passage").click();
  await expect.poll(() => screen(page)).toBe("read");
  await expect(bar.getByRole("button", { name: "Next chapter" })).toBeVisible();
  expect(await left()).toBeCloseTo(reading, 0);
});

test("with the top bar hidden a screen carries a close mark and no bar of its own", async ({ page }) => {
  await bootBottomBar(page);
  await openFromMenu(page, "Sing");
  await expect.poll(() => screen(page)).toBe("hymnal");
  const bar = page.locator(".bar.bare");
  await expect(bar).toBeVisible();
  await expect(bar.locator(".menu")).toHaveCount(0);
  await bar.locator(".shut").click();
  await expect.poll(() => screen(page)).toBe("read");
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
