import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1100, height: 800 });
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

async function seed(page: Page, entries: [string, number, string?][]): Promise<void> {
  await page.evaluate((h) => {
    const s = (window as any).__plumbline;
    s.config.history = h.map(([book, chapter, slot]) => ({ book, chapter, ...(slot ? { slot } : {}) }));
  }, entries);
}

async function lines(page: Page): Promise<string[]> {
  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.slot = "other";
    s.showHistory = true;
  });
  const list = page.locator('[data-surface="history"] .list button');
  await expect(list.first()).toBeVisible({ timeout: 15_000 });
  return list.allInnerTexts();
}

test("a run of contiguous chapters is one line", async ({ page }) => {
  await boot(page);
  await seed(page, [["Gen", 3], ["Gen", 2], ["Gen", 1]]);
  expect(await lines(page)).toEqual(["Genesis 1–3"]);
});

test("a tap opens where the reader was, not the lowest chapter in the span", async ({ page }) => {
  await boot(page);
  await seed(page, [["Gen", 3], ["Gen", 2], ["Gen", 1]]);
  await lines(page);
  await page.locator('[data-surface="history"] .list button').first().click();
  await expect(page.locator(".subtitle")).toHaveText("Genesis 3", { timeout: 30_000 });
});

test("another book breaks the run, even when the chapters would have joined", async ({ page }) => {
  await boot(page);
  await seed(page, [["Gen", 3], ["John", 1], ["Gen", 2]]);
  expect(await lines(page)).toEqual(["Genesis 3", "John 1", "Genesis 2"]);
});

test("gaps stand apart, and several runs each get their own line", async ({ page }) => {
  await boot(page);
  await seed(page, [["Ps", 119], ["Matt", 7], ["Matt", 6], ["Matt", 5], ["Gen", 5], ["Gen", 2], ["Gen", 1]]);
  expect(await lines(page)).toEqual(["Psalms 119", "Matthew 5–7", "Genesis 5", "Genesis 1–2"]);
});

test("a run read at church carries the seating's icon; everyday reading carries none", async ({ page }) => {
  await boot(page);
  await seed(page, [["Rom", 8, "sunday-morning"], ["Gen", 5]]);
  expect(await lines(page)).toEqual(["Romans 8", "Genesis 5"]);
  const rows = page.locator('[data-surface="history"] .list button');
  const icon = rows.nth(0).locator("svg.seat");
  await expect(icon).toHaveAttribute("data-slot", "sunday-morning");
  await expect(icon).toHaveAttribute("aria-label", "Sunday morning");
  await expect(rows.nth(1).locator("svg.seat")).toHaveCount(0);
});

test("a seating breaks a run: Saturday night's chapter is not filed under Sunday", async ({ page }) => {
  await boot(page);
  await seed(page, [["Gen", 3, "sunday-morning"], ["Gen", 2]]);
  expect(await lines(page)).toEqual(["Genesis 3", "Genesis 2"]);
});

test("a navigation stamps the seating it was made in", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.slot = "sunday-morning";
    s.navigate(0, "Ps", 23);
    s.slot = "other";
    s.navigate(0, "Gen", 1);
  });
  const d = new Date();
  const day = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  expect(await page.evaluate(() => (window as any).__plumbline.config.history.slice(0, 2))).toEqual([
    { book: "Gen", chapter: 1, day },
    { book: "Ps", chapter: 23, slot: "sunday-morning", day },
  ]);
});

test("each line says when it was read", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    const ymd = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
    const now = new Date();
    const yesterday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
    s.config.history = [
      { book: "Gen", chapter: 2, day: ymd(now) },
      { book: "Gen", chapter: 1, day: ymd(yesterday) },
      { book: "John", chapter: 1, day: ymd(yesterday) },
      { book: "Ps", chapter: 23, day: "2025-03-09" },
      { book: "Rom", chapter: 8 },
    ];
    s.slot = "other";
    s.showHistory = true;
  });
  const rows = page.locator('[data-surface="history"] .list button');
  await expect(rows).toHaveCount(4, { timeout: 15_000 });
  await expect(rows.nth(0).locator(".when")).toHaveText("Today");
  await expect(rows.nth(1).locator(".when")).toHaveText("Yesterday");
  await expect(rows.nth(2).locator(".when")).toHaveText(/^(9 Mar|Mar 9),? 2025$/);
  await expect(rows.nth(3).locator(".when")).toHaveCount(0);
});

test("in a seating, that seating's history leads the sheet in its own short list", async ({ page }) => {
  await boot(page);
  const weekday: [string, number, string?][] = [["Gen", 1], ["Exod", 1], ["Lev", 1]];
  const sunday: [string, number, string?][] = ["Ps", "Isa", "John", "Rom", "Heb"].map((b) => [b, 1, "sunday-morning"]);
  await seed(page, [...weekday, ...sunday]);

  await page.evaluate(() => ((window as any).__plumbline.slot = "sunday-morning"));
  await page.evaluate(() => ((window as any).__plumbline.showHistory = true));
  const sheet = page.locator('[data-surface="history"]');
  await expect(sheet.locator("h3").first()).toHaveText("Sunday morning");
  await expect(sheet.locator('[data-list="seating"] button')).toHaveText(["Psalms 1", "Isaiah 1", "John 1", "Romans 1"]);
  await expect(sheet.locator("h3").nth(1)).toHaveText("Other reading");
  await expect(sheet.locator('[data-list="recent"] button')).toHaveText(["Genesis 1", "Exodus 1", "Leviticus 1"]);

  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.showHistory = false;
    s.slot = "other";
    s.showHistory = true;
  });
  await expect(sheet.locator("h3")).toHaveCount(0);
  await expect(sheet.locator('[data-list="recent"] button')).toHaveCount(8);
});

test("a seating's history survives a reload and a weekday visit to the same chapter", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.slot = "sunday-morning";
    s.navigate(0, "Ps", 23);
    s.slot = "other";
    s.navigate(0, "Gen", 1);
    s.navigate(0, "Ps", 23);
  });
  const stamped = () =>
    page.evaluate(() =>
      ((window as any).__plumbline.config.history as any[]).filter((h) => h.book === "Ps" && h.chapter === 23).map((h) => h.slot ?? ""),
    );
  expect(await stamped()).toEqual(["", "sunday-morning"]);
  await page.waitForTimeout(400);
  await page.evaluate(() => (window as any).__plumbline.rpc.flush());
  await page.reload();
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
  const after = await stamped();
  expect(after).toContain("sunday-morning");
  expect(after).toContain("");
});
