import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1100, height: 900 });
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

const openStudy = (page: Page) => page.getByRole("button", { name: "Study" }).first().click();
const reads = (page: Page) => page.evaluate(() => (window as any).__plumbline.config.bibleReads);

test("unset, it asks; answered, it states — and the number sticks", async ({ page }) => {
  await boot(page);
  await openStudy(page);

  const invite = page.locator(".reads.unset");
  await expect(invite).toBeVisible({ timeout: 15_000 });
  await invite.click();

  const field = page.getByRole("dialog", { name: /How many times/ }).locator("input");
  await expect(field).toHaveAttribute("inputmode", "numeric");
  await field.fill("7");
  await page.getByRole("button", { name: "OK" }).click();

  await expect(page.locator(".reads-n")).toHaveText("7", { timeout: 15_000 });
  expect(await reads(page)).toBe(7);
  await expect(page.locator(".reads.unset")).toHaveCount(0);
});

test("nought is an answer, not a refusal to answer", async ({ page }) => {
  await boot(page);
  await openStudy(page);
  await page.locator(".reads.unset").click();
  await page.getByRole("dialog", { name: /How many times/ }).locator("input").fill("0");
  await page.getByRole("button", { name: "OK" }).click();

  await expect(page.locator(".reads-n")).toHaveText("0", { timeout: 15_000 });
  expect(await reads(page)).toBe(0);
  await expect(page.locator(".reads.unset")).toHaveCount(0);
});

test("cancelling leaves it unasked", async ({ page }) => {
  await boot(page);
  await openStudy(page);
  await page.locator(".reads.unset").click();
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(page.locator(".reads.unset")).toBeVisible();
  expect(await reads(page)).toBe(-1);
});

async function readTheCanon(page: Page, day: string): Promise<void> {
  await page.evaluate(async (day) => {
    const s = (window as any).__plumbline;
    const books = (s.q("toc")?.books ?? []) as any[];
    for (const b of books) {
      for (let c = 1; c <= b.chapters; c++) await s.engine.readingMarkRead(b.id, c, day);
    }
    s.invalidate();
  }, day);
}

test("every finish of the canon counts once, the second as much as the first", async ({ page }) => {
  test.setTimeout(240_000);
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    s.config.bibleReads = 2;
    s.saveConfig();
  });

  await readTheCanon(page, "2026-08-10T12:00:00Z");
  await openStudy(page);
  await expect(page.locator(".reads-n")).toHaveText("3", { timeout: 60_000 });

  await page.getByRole("button", { name: "Read" }).first().click();
  await openStudy(page);
  await expect(page.locator(".reads-n")).toHaveText("3", { timeout: 30_000 });
  expect(await reads(page)).toBe(2);
  await expect(page.locator(".coverage")).toContainText("0 of 1,189 chapters");

  await page.getByRole("button", { name: "Read" }).first().click();
  await readTheCanon(page, "2026-09-10T12:00:00Z");
  await openStudy(page);
  await expect(page.locator(".reads-n")).toHaveText("4", { timeout: 60_000 });
});

test("each part of the Bible is counted by its own least-read chapter", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    s.config.bibleReads = 10;
    s.saveConfig();
    for (const day of ["2026-08-10", "2026-09-10"]) {
      for (let c = 1; c <= 150; c++) await s.engine.readingMarkRead("Ps", c, day);
    }
    await s.engine.readingMarkRead("Ps", 23, "2026-10-01");
    s.invalidate();
  });
  await openStudy(page);

  await expect(page.locator(".reads-n")).toHaveText("10", { timeout: 30_000 });
  await expect(page.locator(".sections")).toHaveCount(0);
  await page.locator(".reads").click();
  await expect(page.locator(".reads")).toHaveAttribute("aria-expanded", "true");
  await expect(page.locator(".reads-card:has(> .reads) > .sections")).toBeVisible();

  const row = (name: string) => page.locator(".section", { has: page.locator(".section-name", { hasText: new RegExp(`^${name}$`) }) });
  await expect(row("Psalms").locator(".section-n")).toHaveText("12");
  await expect(row("Psalms").locator(".section-next")).toHaveText("1 of 150 chapters toward the next");
  await expect(row("Old Testament").locator(".section-n")).toHaveText("10");
  await expect(row("Wisdom").locator(".section-n")).toHaveText("10");
  await expect(row("Gospels & Acts").locator(".section-n")).toHaveText("10");
  await expect(row("Prophecy").locator(".section-n")).toHaveText("10");
  await expect(page.locator(".section-name")).toHaveText([
    "Old Testament", "Law", "History", "Psalms", "Wisdom", "Prophets",
    "New Testament", "Gospels & Acts", "Letters & Revelation", "Prophecy",
  ]);

  await expect(page.locator(".book")).toHaveCount(0);
  await expect(row("Old Testament").getByRole("button")).toHaveCount(0);
  await row("Wisdom").getByRole("button").click();
  const book = (name: string) => page.locator(".book", { has: page.locator(".book-name", { hasText: new RegExp(`^${name}$`) }) });
  await expect(page.locator(".book-name")).toHaveText(["Job", "Proverbs", "Ecclesiastes", "Song of Solomon"]);
  await expect(book("Job").locator(".book-n")).toHaveText("10");
  await expect(book("Job").locator(".book-next")).toHaveText("0 of 42 chapters toward the next");
  await row("Psalms").getByRole("button").click();
  await expect(book("Psalms").locator(".book-n")).toHaveText("12");
  await expect(book("Psalms").locator(".book-next")).toHaveText("1 of 150 chapters toward the next");
  await row("Psalms").getByRole("button").click();
  await expect(book("Psalms")).toHaveCount(0);
});
