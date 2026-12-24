import { expect, test, type Page } from "@playwright/test";
import { topBar } from "./chrome-helpers";

async function boot(page: Page): Promise<void> {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/");
  await topBar(page);
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(page.locator(".pane .mirror p").first()).toBeAttached({ timeout: 30_000 });
}

async function scrollToEnd(page: Page): Promise<void> {
  await page.evaluate(() => ((window as any).__plumbline.panes[0].scrollY = Number.MAX_SAFE_INTEGER));
}

async function readChapter(page: Page, c: { book: string; chapter: number }): Promise<void> {
  await page.evaluate(async (c) => {
    const s = (window as any).__plumbline;
    const t0 = Date.now();
    for (let i = 0; i < 2400; i++) {
      const out = await s.rpc.call("readingTick", c.book, c.chapter, 200, 1, true, new Date(t0 + i * 1000).toISOString());
      if (out?.completed) {
        await s.rpc.call("readingTick", null, 0, 0, 0, false, new Date(t0 + (i + 1) * 1000).toISOString());
        return;
      }
    }
    throw new Error("dwell never completed the chapter");
  }, c);
}

test("a finished chapter is marked in a bar pinned to the foot of the page, with the way to the next", async ({ page }) => {
  await boot(page);
  const end = page.locator('[data-surface="chapter-end"]');
  const here = await page.evaluate(() => {
    const p = (window as any).__plumbline.panes[0];
    return { book: p.book as string, chapter: p.chapter as number };
  });
  await expect(end, "the bar waits for the end of the chapter").toHaveCount(0);

  await scrollToEnd(page);
  await expect(end.locator(".next")).toHaveText(/\d+ ›$/);
  await expect(end.locator("[data-read]")).toHaveCount(0);

  const foot = async () => {
    const bar = (await end.boundingBox())!;
    const pane = (await page.locator(".pane").first().boundingBox())!;
    return { bar: bar.y + bar.height, pane: pane.y + pane.height };
  };
  const atEnd = await foot();
  expect(Math.abs(atEnd.bar - atEnd.pane), "the bar sits on the foot of the pane").toBeLessThan(1.5);
  const before = await page.evaluate(() => (window as any).__plumbline.panes[0].scrollY as number);
  await page.evaluate(() => ((window as any).__plumbline.panes[0].scrollY -= 60));
  await expect
    .poll(() => page.evaluate(() => (window as any).__plumbline.panes[0].scrollY as number))
    .toBeLessThan(before);
  const scrolled = await foot();
  expect(scrolled.bar, "the bar does not move with the text").toBe(atEnd.bar);

  await page.evaluate((c) => ((window as any).__plumbline.readJust = { ...c, at: performance.now() }), here);
  await expect(end.locator("[data-read]")).toHaveText("Read");

  await end.locator(".next").click();
  await expect
    .poll(() => page.evaluate(() => (window as any).__plumbline.panes[0].chapter as number))
    .toBe(here.chapter + 1);
  await expect(end).toHaveCount(0);
});

test("the chapter that closes a plan's day is named in a toast, and no other", async ({ page }) => {
  await boot(page);
  const chapters = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.author("planStart", "bible-365", new Date().toISOString());
    const plans = await s.fetchQ("plans", "");
    return plans.running.find((p: any) => p.id === "bible-365").today.chapters as { book: string; chapter: number }[];
  });
  expect(chapters.length, "the day must hold more than one chapter for the quiet half of this test").toBeGreaterThan(1);
  await expect(page.locator(".plan-chip-row .plan-chip").first()).toBeVisible({ timeout: 30_000 });

  const toast = page.locator(".toast");
  for (const [i, c] of chapters.entries()) {
    await page.evaluate((c) => ((window as any).__plumbline.readJust = { ...c, at: performance.now() }), c);
    await readChapter(page, c);
    if (i < chapters.length - 1) {
      await expect
        .poll(async () => {
          const plans = await page.evaluate(() => (window as any).__plumbline.fetchQ("plans", ""));
          return plans.running.find((p: any) => p.id === "bible-365").today.chapters[i].read;
        })
        .toBe(true);
      await expect(toast).toHaveCount(0);
    }
  }
  await expect(toast).toHaveText("Bible in a year: day 1 of 365 read", { timeout: 30_000 });
});

test("an answered prayer is remembered on its date a year later", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const pad = (n: number) => String(n).padStart(2, "0");
    const day = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
    const now = new Date();
    const yearAgo = new Date(now.getFullYear() - 1, now.getMonth(), now.getDate());
    if (yearAgo.getMonth() !== now.getMonth()) yearAgo.setDate(0);
    const dayBefore = new Date(yearAgo.getFullYear(), yearAgo.getMonth(), yearAgo.getDate() - 1);
    const stamp = new Date().toISOString();
    await s.author("prayerAdd", "A house for the Reimers", "request", stamp);
    await s.author("prayerAdd", "Rain before seeding", "request", stamp);
    const list = await s.fetchQ("prayers", day(now));
    const id = (title: string) => list.praying.find((p: any) => p.title === title).id;
    await s.author("prayerAnswer", id("A house for the Reimers"), "They moved in at Easter.", day(yearAgo), stamp);
    await s.author("prayerAnswer", id("Rain before seeding"), "", day(dayBefore), stamp);
  });

  const chip = page.locator(".plan-chip-row .answer-chip");
  await expect(chip).toHaveText("Answered 1 year ago", { timeout: 30_000 });
  await chip.click();
  const remembered = page.locator('[data-surface="prayer-remembered"] .item');
  await expect(remembered).toHaveCount(1);
  await expect(remembered).toContainText("Answered 1 year ago");
  await expect(remembered).toContainText("A house for the Reimers");
  await expect(remembered).toContainText("They moved in at Easter.");

  await page.locator(".bottom-nav").getByRole("button", { name: "Read", exact: true }).click();
  await expect(page.locator(".pane canvas").first()).toBeVisible();
  await expect(chip).toHaveCount(0);
});

test("a word's card names the original word and says nothing of its meaning", async ({ page }) => {
  await boot(page);
  const { entry, card } = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const wait = async (f: () => Promise<any>) => {
      for (let i = 0; i < 300; i++) {
        const v = await f();
        if (v) return v;
        await new Promise((r) => setTimeout(r, 200));
      }
      throw new Error("the dictionary never loaded");
    };
    const entry = await wait(() => s.fetchQ("strongs", "G2316"));
    const card = JSON.stringify(await s.fetchQ("codeStudyBlocks", "G2316"));
    return { entry, card };
  });
  expect(entry.lemma).toBe("θεός");
  for (const prose of ["def", "deriv", "kjv"]) expect(entry[prose] ?? null, prose).toBeNull();
  expect(card).toContain("θεός");
  expect(card).toContain("occ:G2316");
  for (const prose of ["a deity", "supreme Divinity", "a magistrate", "exceeding, God"]) expect(card).not.toContain(prose);
});
