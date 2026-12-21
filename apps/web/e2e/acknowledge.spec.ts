import { expect, test, type Page } from "@playwright/test";

// 2026-12-20: a finished chapter is acknowledged under its last verse, a plan
// day closed by it is named once, an answered prayer comes back on its date in
// later years, and a word's card says nothing about what the word means.
//
// Can each fail? Reasoned, not mutated:
//   - the row under the chapter did not exist, so both of its locators count
//     zero on the build before; "Read" is asserted absent first and absent
//     again on the next chapter, so a mark drawn for every chapter fails;
//   - the plan toast is asserted absent after a chapter that leaves the day
//     open, so a toast on every completed chapter fails, and its text carries
//     the day and the plan's length, which come back from the engine's read;
//   - a prayer answered a year and a day ago is on the same list and must not
//     be among the remembered, so "every answered prayer" fails the count;
//   - the entry read here (G2316) has a definition and a list of renderings in
//     the shipped dictionary. Both reached the card and the wire before.

async function boot(page: Page): Promise<void> {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(page.locator('[data-surface="chapter-end"]')).toHaveCount(1, { timeout: 30_000 });
}

/** A reading pass over `c`, through the dwell path the tracker uses. */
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

test("a finished chapter is marked under its last verse, with the way to the next", async ({ page }) => {
  await boot(page);
  const end = page.locator('[data-surface="chapter-end"]');
  const here = await page.evaluate(() => {
    const p = (window as any).__plumbline.panes[0];
    return { book: p.book as string, chapter: p.chapter as number };
  });
  await expect(end.locator(".next")).toHaveText(/\d+ ›$/);
  await expect(end.locator("[data-read]")).toHaveCount(0);

  // The tracker's verdict, as Shell.svelte records it.
  await page.evaluate((c) => ((window as any).__plumbline.readJust = { ...c, at: performance.now() }), here);
  await expect(end.locator("[data-read]")).toHaveText("Read");

  // On to the next chapter, which has not been read.
  await end.locator(".next").click();
  await expect
    .poll(() => page.evaluate(() => (window as any).__plumbline.panes[0].chapter as number))
    .toBe(here.chapter + 1);
  await expect(end.locator("[data-read]")).toHaveCount(0);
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
  // The chip row reads the plans, so the shell has seen day 0 before any read.
  await expect(page.locator(".plan-chip-row .plan-chip").first()).toBeVisible({ timeout: 30_000 });

  const toast = page.locator(".toast");
  for (const [i, c] of chapters.entries()) {
    await page.evaluate((c) => ((window as any).__plumbline.readJust = { ...c, at: performance.now() }), c);
    await readChapter(page, c);
    if (i < chapters.length - 1) {
      // The plans read has come back with this chapter read, and nothing was said.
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
    // The same date last year, and the day before it: only the first is today's.
    // 28 February stands in for the 29th in a year without one, as the core has it.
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

  // Seen: the chip does not ask again today.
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
  // Strong's own words for G2316, from the shipped dictionary.
  for (const prose of ["a deity", "supreme Divinity", "a magistrate", "exceeding, God"]) expect(card).not.toContain(prose);
});
