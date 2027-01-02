import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

const spot = (page: Page) => page.evaluate(() => (window as any).__plumbline.config.spotlight ?? null);

const today = (page: Page) =>
  page.evaluate(() => {
    const d = new Date();
    const p = (n: number) => String(n).padStart(2, "0");
    return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
  });

async function place(page: Page, spotlight: Record<string, unknown>): Promise<void> {
  await page.evaluate((sp) => {
    const s = (window as any).__plumbline;
    s.config.spotlight = sp;
    s.saveConfig();
  }, spotlight);
}

test("the first tip is the first chip on a fresh install, opens its card, and Done clears it", async ({ page }) => {
  await boot(page);

  const chip = page.locator(".spot-chip");
  await expect(chip).toBeVisible({ timeout: 30_000 });
  await expect(chip).toHaveAttribute("data-spotlight", "wordStudy");
  await expect(chip).toContainText("Words and verses");
  expect(await chip.evaluate((el) => el === el.parentElement?.firstElementChild)).toBe(true);
  expect(await spot(page)).toMatchObject({ id: "wordStudy", done: false, count: 1 });

  await chip.click();
  const card = page.locator('[data-surface="spotlight"]');
  await expect(card).toBeVisible();
  await expect(card).toContainText("Tap a word");
  await expect(card).toContainText("Press and hold a verse");
  await expect(card).toContainText("Any word or verse in the text.");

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

test("the first tip's two buttons open a word's study and a verse's menu, and the chip stays", async ({ page }) => {
  await boot(page);
  const chip = page.locator(".spot-chip");
  await expect(chip).toBeVisible({ timeout: 30_000 });
  const card = page.locator('[data-surface="spotlight"]');

  await chip.click();
  await card.getByRole("button", { name: "Show word study" }).click();
  await expect(card).toHaveCount(0);
  expect(await page.evaluate(() => (window as any).__plumbline.panel)).toMatchObject({
    kind: "wordUsage",
    refKey: expect.stringMatching(/^\w+ \d+:\d+$/),
  });
  await expect(chip).toBeVisible();

  await chip.click();
  await card.getByRole("button", { name: "Show verse menu" }).click();
  await expect(card).toHaveCount(0);
  await expect
    .poll(() => page.evaluate(() => (window as any).__plumbline.contextMenu?.refKey ?? null))
    .toMatch(/^\w+ \d+:\d+$/);
  expect(await spot(page)).toMatchObject({ id: "wordStudy", done: false });
});

test("a tip waits a day in the first week, three days after it, and a week once settled", async ({ page }) => {
  await boot(page);
  const chip = page.locator(".spot-chip");
  await expect(chip).toBeVisible({ timeout: 30_000 });
  const day = await today(page);
  const ago = (n: number) =>
    page.evaluate(
      ([from, back]) => {
        const [y, m, d] = (from as string).split("-").map(Number);
        const t = new Date(y, m - 1, d - (back as number));
        const p = (v: number) => String(v).padStart(2, "0");
        return `${t.getFullYear()}-${p(t.getMonth() + 1)}-${p(t.getDate())}`;
      },
      [day, n] as const,
    );

  await place(page, { week: day, id: "search", last: "search", done: true, count: 2 });
  await page.waitForTimeout(1_000);
  await expect(chip).toHaveCount(0);

  await place(page, { week: await ago(1), id: "search", last: "search", done: true, count: 2 });
  await expect(chip).toHaveAttribute("data-spotlight", "notes", { timeout: 30_000 });
  expect(await spot(page)).toMatchObject({ week: day, count: 3, last: "notes" });

  await place(page, { week: await ago(2), id: "search", last: "search", done: true, count: 7 });
  await page.waitForTimeout(1_000);
  await expect(chip).toHaveCount(0);
  await place(page, { week: await ago(3), id: "search", last: "search", done: true, count: 7 });
  await expect(chip).toHaveAttribute("data-spotlight", "notes", { timeout: 30_000 });

  await place(page, { week: await ago(6), id: "search", last: "search", done: true, count: 13 });
  await page.waitForTimeout(1_000);
  await expect(chip).toHaveCount(0);
  await place(page, { week: await ago(7), id: "search", last: "search", done: true, count: 13 });
  await expect(chip).toHaveAttribute("data-spotlight", "notes", { timeout: 30_000 });
});

test("every fourth tip is the first one again, and it keeps the place in the list", async ({ page }) => {
  await boot(page);
  const chip = page.locator(".spot-chip");
  await expect(chip).toBeVisible({ timeout: 30_000 });

  await place(page, { week: "2000-01-03", id: "plans", last: "plans", done: true, count: 4 });
  await expect(chip).toHaveAttribute("data-spotlight", "wordStudy", { timeout: 30_000 });
  expect(await spot(page)).toMatchObject({ id: "wordStudy", last: "plans", count: 5 });

  await place(page, { week: "2000-01-03", id: "wordStudy", last: "plans", done: true, count: 5 });
  await expect(chip).toHaveAttribute("data-spotlight", "memorize", { timeout: 30_000 });
});

test("a position stored before tips were counted gets the first tip next, at a week's pace", async ({ page }) => {
  await boot(page);
  const chip = page.locator(".spot-chip");
  await expect(chip).toBeVisible({ timeout: 30_000 });
  const day = await today(page);

  await place(page, { week: day, id: "search", done: true });
  await page.waitForTimeout(1_000);
  await expect(chip).toHaveCount(0);

  await place(page, { week: "2000-01-03", id: "search", done: true });
  await expect(chip).toHaveAttribute("data-spotlight", "wordStudy", { timeout: 30_000 });
  expect(await spot(page)).toMatchObject({ last: "search", count: 13 });
});

test("the next tip skips a feature the reader uses, Open goes there, and the list wraps", async ({ page }) => {
  await boot(page);
  await expect(page.locator(".spot-chip")).toBeVisible({ timeout: 30_000 });

  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.engine.userNoteAdd("John 3:16", "spotlight probe", "2026-08-13T00:00:00Z");
    s.invalidate();
  });
  await place(page, { week: "2000-01-03", id: "search", last: "search", done: true, count: 13 });
  const chip = page.locator(".spot-chip");
  await expect(chip).toHaveAttribute("data-spotlight", "plans", { timeout: 30_000 });

  await place(page, { week: "2000-01-03", id: "memorize", last: "memorize", done: true, count: 13 });
  await expect(chip).toHaveAttribute("data-spotlight", "originals", { timeout: 30_000 });
  await expect(chip).toContainText("Greek and Hebrew");
  await chip.click();
  await page.locator('[data-surface="spotlight"]').getByRole("button", { name: "Open" }).click();
  await expect(page.getByText("Original languages", { exact: true })).toBeVisible();
  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.showSettings = false;
    s.setRow("greek", true);
  });

  await place(page, { week: "2000-01-03", id: "memorize", last: "memorize", done: true, count: 13 });
  await expect(chip).toHaveAttribute("data-spotlight", "tags", { timeout: 30_000 });
  await expect(chip).toContainText("Topics");

  await chip.click();
  await page.locator('[data-surface="spotlight"]').getByRole("button", { name: "Open" }).click();
  await expect(page.getByRole("region", { name: "Topics" })).toBeVisible();
  expect(await spot(page)).toMatchObject({ id: "tags", done: true });

  await page.evaluate(() => (window as any).__plumbline.goRead());
  await place(page, { week: "2000-01-03", id: "offline", last: "offline", done: true, count: 13 });
  await expect(chip).toHaveAttribute("data-spotlight", "textSize", { timeout: 30_000 });

  await chip.click();
  await page.locator('[data-surface="spotlight"]').getByRole("button", { name: "Open" }).click();
  const settings = page.getByRole("dialog", { name: "Settings" });
  await expect(settings.locator('input[type="range"]').first()).toBeVisible();
  expect(
    await settings.evaluate((el) => {
      const slider = el.querySelector('input[type="range"]');
      const theme = el.querySelector('[data-surface="theme-picker"]');
      return !!slider && !!theme && !!(slider.compareDocumentPosition(theme) & Node.DOCUMENT_POSITION_FOLLOWING);
    }),
  ).toBe(true);
});
