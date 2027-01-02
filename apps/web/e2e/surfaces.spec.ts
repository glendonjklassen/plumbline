import { expect, test, type Page } from "@playwright/test";

const VIEWPORTS = [
  { name: "tall phone", width: 390, height: 780 },
  { name: "short phone", width: 390, height: 620 },
];

async function boot(page: Page, vp: { width: number; height: number }): Promise<void> {
  await page.setViewportSize(vp);
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(page.locator("nav.bottom-nav")).toBeVisible();
}

const SURFACES: { name: string; open: string }[] = [
  { name: "thread picker", open: `s.threadPickFor = "John 3:16"` },
  { name: "tag picker", open: `s.tagPickFor = "John 3:16"` },
  { name: "study panel", open: `s.panel = { kind: "guide" }` },
  { name: "settings", open: `s.showSettings = true` },
  { name: "backup", open: `s.showBackup = true` },
  { name: "history", open: `s.showHistory = true` },
  { name: "mark read", open: `s.markReadFor = { book: "Gen", chapter: 1 }` },
  { name: "passage picker", open: `s.memorizePassageFrom = "John 3:16"` },
];

for (const vp of VIEWPORTS) {
  test(`no surface hides under the destination bar (${vp.name})`, async ({ page }) => {
    await boot(page, vp);

    const navTop = await page.locator("nav.bottom-nav").evaluate((n) => n.getBoundingClientRect().top);
    expect(navTop, "the bar should sit at the bottom of the screen").toBeGreaterThan(vp.height * 0.7);

    const offenders: string[] = [];
    for (const s of SURFACES) {
      await page.evaluate(() => (window as any).__plumbline.dismissTransient());
      await page.evaluate(`(() => { const s = window.__plumbline; ${s.open}; })()`);

      const el = page.locator(`[data-surface="${s.name}"]`);
      await expect(el, `${s.name} should open`).toBeVisible({ timeout: 15_000 });
      const bottom = await el.evaluate((n) => n.getBoundingClientRect().bottom);
      if (bottom > navTop + 1) {
        offenders.push(`${s.name}: ends at ${Math.round(bottom)}px, bar starts at ${Math.round(navTop)}px`);
      }
    }
    await page.evaluate(() => (window as any).__plumbline.dismissTransient());

    expect(offenders, `these surfaces run under the destination bar:\n  ${offenders.join("\n  ")}`).toEqual([]);
  });
}

test("a bottom sheet's own last control is reachable, not just its box", async ({ page }) => {
  await boot(page, VIEWPORTS[0]);

  await page.evaluate(() => ((window as any).__plumbline.threadPickFor = "John 3:16"));
  const field = page.getByPlaceholder("New passage list…");
  await expect(field).toBeVisible();

  const navTop = await page.locator("nav.bottom-nav").evaluate((n) => n.getBoundingClientRect().top);
  const box = (await field.boundingBox())!;
  expect(box.y + box.height, "the New thread… field must sit above the bar").toBeLessThanOrEqual(navTop + 1);

  await field.fill("Reachable");
  const add = page.getByRole("button", { name: "＋", exact: true });
  const addBox = (await add.boundingBox())!;
  expect(addBox.y + addBox.height, "and so must its Add button").toBeLessThanOrEqual(navTop + 1);
  await add.click();

  await expect(page.locator(".toast")).toContainText("Reachable", { timeout: 15_000 });
});
