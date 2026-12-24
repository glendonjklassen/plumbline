import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

const spot = (page: Page) => page.evaluate(() => (window as any).__plumbline.config.spotlight ?? null);

test("the week's feature chip appears on a fresh install, opens its card, and Done clears it for the week", async ({ page }) => {
  await boot(page);

  const chip = page.locator(".spot-chip");
  await expect(chip).toBeVisible({ timeout: 30_000 });
  await expect(chip).toHaveAttribute("data-spotlight", "wordStudy");
  await expect(chip).toContainText("Word study");
  expect(await spot(page)).toMatchObject({ id: "wordStudy", done: false });

  await chip.click();
  const card = page.locator('[data-surface="spotlight"]');
  await expect(card).toBeVisible();
  await expect(card).toContainText("Word study");
  await expect(card).toContainText("Click or tap a word");
  await expect(card).toContainText("Any word in the text.");

  await page.keyboard.press("Escape");
  await expect(card).toHaveCount(0);
  await expect(chip).toBeVisible();

  await chip.click();
  await card.getByRole("button", { name: "Done" }).click();
  await expect(card).toHaveCount(0);
  await expect(chip).toHaveCount(0);
  expect(await spot(page)).toMatchObject({ id: "wordStudy", done: true });

  await page.waitForTimeout(800);
  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await page.waitForTimeout(1_500);
  await expect(page.locator(".spot-chip")).toHaveCount(0);
});

test("a new week picks the next feature the reader does not use, Open goes there, and the cycle wraps", async ({ page }) => {
  await boot(page);
  await expect(page.locator(".spot-chip")).toBeVisible({ timeout: 30_000 });

  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.engine.userNoteAdd("John 3:16", "spotlight probe", "2026-08-13T00:00:00Z");
    s.invalidate();
    s.config.spotlight = { week: "2000-01-03", id: "search", done: true };
    s.saveConfig();
  });
  const chip = page.locator(".spot-chip");
  await expect(chip).toHaveAttribute("data-spotlight", "tags", { timeout: 30_000 });
  await expect(chip).toContainText("Tags");

  await chip.click();
  await page.locator('[data-surface="spotlight"]').getByRole("button", { name: "Open" }).click();
  await expect(page.getByRole("region", { name: "Tags" })).toBeVisible();
  expect(await spot(page)).toMatchObject({ id: "tags", done: true });

  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.goRead();
    s.config.spotlight = { week: "2000-01-03", id: "history", done: true };
    s.saveConfig();
  });
  await expect(chip).toHaveAttribute("data-spotlight", "wordStudy", { timeout: 30_000 });
});
