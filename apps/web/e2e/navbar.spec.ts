import { expect, test, type Page } from "@playwright/test";
import { topBar } from "./chrome-helpers";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await topBar(page);
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

test("phone: the five destinations are in the bottom bar, not the menu", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await boot(page);
  const nav = page.locator(".bottom-nav");
  await expect(nav).toBeVisible();
  await expect(nav.locator("button")).toHaveCount(5);
  for (const label of ["Read", "Study", "Pray", "Share", "Sing"]) {
    await expect(nav.getByRole("button", { name: label, exact: true })).toBeVisible();
  }
  await expect(nav.locator("button.on")).toHaveText(/Read/);
  await expect(nav.locator("svg")).toHaveCount(5);

  await page.getByLabel("Menu").click();
  const menu = page.locator(".menu");
  await expect(menu.getByRole("button", { name: "Settings" })).toBeVisible();
  for (const gone of ["Study", "Pray", "Share", "Sing"]) {
    await expect(menu.getByRole("button", { name: gone })).toHaveCount(0);
  }
});

test("phone: one bar of chrome above the text, with no app title", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await boot(page);

  await expect(page.locator("header .title")).toHaveCount(0);
  await expect(page.getByText("Plumbline", { exact: true })).toHaveCount(0);

  const inHeader = page.locator("header .chapter-nav");
  await expect(inHeader).toBeVisible();
  await expect(inHeader.locator(".passage")).toHaveText(/\w+ \d+ ▾/);
  await expect(page.locator(".pane > .nav")).toBeHidden();

  const header = (await page.locator("header").boundingBox())!;
  const canvas = (await page.locator(".pane canvas").first().boundingBox())!;
  expect(
    canvas.y - (header.y + header.height),
    "there is a second strip of chrome between the header and the text",
  ).toBeLessThan(12);

  await page.locator(".bottom-nav").getByRole("button", { name: "Share" }).click();
  await expect(page.getByText("Share Plumbline")).toBeVisible();
});

test("phone: the church rides the Share destination, not the ≡ menu", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/");
  await page.evaluate(() => localStorage.setItem("plumbline:intro", "new"));
  await boot(page);
  await page.evaluate(() =>
    (window as any).__plumbline.setChurch({ name: "Grace Chapel", service: 600, url: "" }),
  );

  await page.getByLabel("Menu").click();
  await expect(page.locator(".menu").getByRole("button", { name: "Settings" })).toBeVisible();
  await expect(page.locator(".menu").getByRole("button", { name: "Church" })).toHaveCount(0);
  await expect(page.locator(".menu").getByRole("button", { name: "Welcome" })).toHaveCount(0);
  await page.keyboard.press("Escape");

  await page.locator(".bottom-nav").getByRole("button", { name: "Share" }).click();
  await expect(page.getByText("with Grace Chapel")).toBeVisible();
  await expect(page.getByRole("button", { name: "Church" })).toBeVisible();

  await page.locator(".bottom-nav").getByRole("button", { name: "Read" }).click();
  const header = (await page.locator("header").boundingBox())!;
  expect(header.height).toBeLessThan(90);
});

test("phone: Present keeps the four destinations, picking and presenting alike", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await boot(page);
  const nav = page.locator(".bottom-nav");

  await nav.getByRole("button", { name: "Share" }).click();
  await page.locator('[data-present="pick"]').click();
  await expect(page.locator(".present")).toBeVisible();
  await expect(nav, "the picker covered the bottom bar").toBeVisible();
  await expect(nav.locator("button.on")).toHaveText(/Share/);

  const picks = page.locator(".present .pick");
  await expect(picks.first(), "the stock set should give the picker a thread").toBeVisible();
  await picks.first().click();
  await expect(page.locator(".present.picking")).toHaveCount(0);
  await expect(nav, "presenting a passage covered the bottom bar").toBeVisible();
  await expect(nav.getByRole("button", { name: "Read" })).toBeVisible();

  const pres = await page.locator(".present").boundingBox();
  const bar = await nav.boundingBox();
  expect(pres && bar, "both surfaces should be on screen").toBeTruthy();
  expect(
    Math.round(pres!.y + pres!.height),
    `Present runs to ${Math.round(pres!.y + pres!.height)}px but the bar starts at ` +
      `${Math.round(bar!.y)}px — it is underlapping the bar, so whatever Present ` +
      `draws at its bottom edge is hidden behind the destinations`,
  ).toBeLessThanOrEqual(Math.round(bar!.y));

  await nav.getByRole("button", { name: "Read" }).click();
  await expect(page.locator(".present")).toHaveCount(0);
});

test("phone: the bottom bar switches destinations and tracks which is current", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await boot(page);
  const nav = page.locator(".bottom-nav");

  await nav.getByRole("button", { name: "Study" }).click();
  await expect(nav.locator("button.on")).toHaveText(/Study/);

  await page.locator('[data-lead="memorize"]').click();
  await expect(nav.locator("button.on")).toHaveText(/Study/);

  await nav.getByRole("button", { name: "Read" }).click();
  await expect(nav.locator("button.on")).toHaveText(/Read/);
  const state = await page.evaluate(() => {
    const s = (window as any).__plumbline;
    return { panel: s.panel, memorize: s.memorize, present: s.showPresent };
  });
  expect(state).toEqual({ panel: null, memorize: null, present: false });
  await expect(page.locator(".pane canvas").first()).toBeVisible();
});

test("the bottom bar does not cover the reader, and is absent on a desktop width", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await boot(page);
  const pane = (await page.locator(".panes").boundingBox())!;
  const bar = (await page.locator(".bottom-nav").boundingBox())!;
  expect(bar.y).toBeGreaterThanOrEqual(pane.y + pane.height - 1);
  expect(bar.height).toBeGreaterThanOrEqual(48);

  await page.setViewportSize({ width: 1280, height: 900 });
  await expect(page.locator(".bottom-nav")).toBeHidden();
  await expect(page.locator("nav.browse").getByRole("button", { name: "Study" })).toBeVisible();
});

test("phone: a destination shows its own bar and not the reader's", async ({ page }) => {
  await page.setViewportSize({ width: 430, height: 860 });
  await boot(page);

  await expect(page.locator("header")).toBeVisible();
  await expect(page.locator("header .chapter-nav")).toBeVisible();

  for (const [label, barTitle] of [["Study", "Study"], ["Share", "Share"], ["Sing", "Hymnal"]] as const) {
    await page.locator(".bottom-nav").getByRole("button", { name: label }).click();

    await expect(page.locator("header"), `${label} still shows the reader's bar`).toBeHidden();

    const bar = page.locator(".screen .bar, section .bar").first();
    await expect(bar).toBeVisible();
    await expect(bar.locator("h2")).toHaveText(barTitle);

    const top = await bar.evaluate((el) => parseFloat(getComputedStyle(el).paddingTop));
    expect(top, `${label}'s bar lost the safe-area inset`).toBeGreaterThanOrEqual(10);

    await page.locator(".bottom-nav").getByRole("button", { name: "Read" }).click();
    await expect(page.locator("header")).toBeVisible();
  }
});

test("Random verse in the menu opens a verse in the reader, and another press opens another", async ({ page }) => {
  await page.setViewportSize({ width: 1200, height: 800 });
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  const place = () =>
    page.evaluate(() => {
      const p = (window as any).__plumbline.panes[0];
      return `${p.book} ${p.chapter}:${p.targetVerse}`;
    });
  const seen = new Set<string>();
  for (let i = 0; i < 4; i++) {
    await page.getByLabel("Menu").click();
    await page.locator('.menu [data-menu="randomVerse"]').click();
    await expect(page.locator(".menu")).toHaveCount(0);
    await expect.poll(place).toMatch(/^\S+ \d+:\d+$/);
    await expect.poll(() => page.evaluate(() => (window as any).__plumbline.screen)).toBe("read");
    seen.add(await place());
    await page.evaluate(() => ((window as any).__plumbline.panes[0].targetVerse = null));
  }
  expect(seen.size, "four picks of 31,102 verses gave one verse").toBeGreaterThan(1);
});
