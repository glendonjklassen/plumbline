import { expect, test, type Page } from "@playwright/test";

// The Study hub has to change with the reader's own study, so these tests put real study
// data in and check the screen reflects it.
//
// Every number here is a query some other screen already makes, arriving through the session
// cache. A count that is fetched but never invalidated looks perfect until the reader writes
// something, so the assertions below write first and then look.

const DESKTOP = { width: 1100, height: 900 };

async function boot(page: Page): Promise<void> {
  await page.setViewportSize(DESKTOP);
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

const openStudy = (page: Page) => page.getByRole("button", { name: "Study" }).first().click();

/** The count chip on a named card, or null when the card shows none. */
async function countOn(page: Page, cardName: string): Promise<string | null> {
  const chip = page.locator(".ex-card", { hasText: cardName }).first().locator(".ex-count");
  return (await chip.count()) ? chip.innerText() : null;
}

const ymd = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;

// Plans are on the Plans screen, not rows of the Study page (maintainer,
// 2026-12-08: three running plans were three rows under the Plans door). The
// door counts the plans with something to read today.
//
// Can it fail? Three plans run and one is paused, so the count must be exactly
// 2: a door that counts every running plan says 3, one that counts none shows
// no count, and a row per plan puts a plan's name in the band.
test("running plans are counted on the Plans door and have no rows on the Study page", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    // Three different classes, which is what lets them run at once.
    await s.engine.planStart("bible-365", "2026-08-13T12:00:00Z");
    await s.engine.planStart("nt-90", "2026-08-13T12:00:00Z");
    await s.engine.planStart("psalms-proverbs-30", "2026-08-13T12:00:00Z");
    await s.engine.planSetPaused("psalms-proverbs-30", true);
  });
  await openStudy(page);

  await expect(page.locator('[data-lead="plans"] .ex-count')).toHaveText("2", { timeout: 15_000 });
  const band = page.locator('section.band[aria-label="In progress"]');
  await expect(band).not.toContainText("Bible in a year");
  await expect(band).not.toContainText("Genesis 1");
});

// A concept study is a plan in the same list but not a schedule: no day, no chapters, no
// builtin — so the old `running[0]` read could put its raw id on screen as a plan name.
test("a concept study is not a schedule, and is not counted on the Plans door", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.engine.planStart("bible-365", "2026-08-13T12:00:00Z");
    await s.engine.conceptStudyStart("grace", "2026-08-13T12:00:00Z");
  });
  await openStudy(page);

  // The door counts the schedule and not the study: 1, where a count of
  // every running plan says 2. A study merely on file has no band row either.
  await expect(page.locator('[data-lead="plans"] .ex-count')).toHaveText("1", { timeout: 15_000 });
  await expect(page.locator('section.band[aria-label="In progress"]')).not.toContainText("grace");
});

// The Concept Study is a hub card of its own, and the sweep the reader is IN is a band
// row — a run merely on file (the test above) is not. Dies if the card leaves the hub, if
// the band stops reading `config.conceptStudy`, or if the row loses its tag and count.
test("the Concept Study has its own card, and the active sweep sits in the band", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    await (window as any).__plumbline.startConceptStudy("grace");
  });
  await openStudy(page);

  const band = page.locator('section.band[aria-label="In progress"]');
  await expect(band).toContainText("Concept Study: “grace”", { timeout: 15_000 });
  await expect(band).toContainText(/\d+ \/ \d+ chapters studied/);

  const card = page.locator(".ex-card", { hasText: /^Concept Study/ });
  await expect(card).toBeVisible();
  await card.click();
  const screen = page.getByRole("region", { name: "Concept Study" });
  await expect(screen).toBeVisible();
  await expect(screen.locator(".plan-card.concept-study", { hasText: "grace" })).toBeVisible();
  await expect(screen.getByRole("button", { name: "Exit Concept Study" })).toBeVisible();
});

test("the tool cards count what is in them, and stay quiet at zero", async ({ page }) => {
  await boot(page);
  await openStudy(page);

  // Wait for the counts to land before claiming anything is zero: `q` answers null on its
  // first call and fills the cache behind it, so "no chip yet" and "nothing in this tool"
  // look identical for the first frames. The stock set seeds weaves, so that chip appearing
  // is the signal that these queries have resolved.
  await expect.poll(async () => countOn(page, "Weaves"), { timeout: 30_000 }).not.toBeNull();

  // Now zero means zero: user notes are never seeded, so an empty tool reads as quiet
  // rather than as a score of nought.
  expect(await countOn(page, "Notes")).toBeNull();

  await page.evaluate(async () => {
    await (window as any).__plumbline.engine.userNoteAdd("John 3:16", "hub probe", "2026-08-13T00:00:00Z");
  });
  // The chip appears without a reload: an authoring write invalidates the cache these read
  // through, which is the half a fetched-once count misses.
  await expect.poll(async () => countOn(page, "Notes"), { timeout: 15_000 }).toBe("1");
  await page.evaluate(async () => {
    await (window as any).__plumbline.engine.userNoteAdd("Rom 8:28", "second", "2026-08-13T00:00:00Z");
  });
  await expect.poll(async () => countOn(page, "Notes"), { timeout: 15_000 }).toBe("2");

  // Threads are seeded by the stock set, so this asserts a delta — hardcoding the stock
  // count would make the test a hostage of the bundled study set.
  const before = Number(await countOn(page, "Threads")) || 0;
  await page.evaluate(async () => {
    await (window as any).__plumbline.engine.threadAdd("Sermon: grace", "John 3:16", null, "2026-08-13T00:00:00Z");
  });
  await expect.poll(async () => Number(await countOn(page, "Threads")), { timeout: 15_000 }).toBe(before + 1);
});

// Visualizations is a door, not a branch: a destination replaces what came before. The
// distinction an inline expansion would fail is that the hub's own cards have to be gone
// while the page is up, and ‹ has to come back to the hub rather than to the reader.
test("Visualizations opens a page of its own, and ‹ returns to the hub", async ({ page }) => {
  await boot(page);
  await openStudy(page);
  await expect(page.getByRole("button", { name: /^Devotionals and reading plans/ })).toBeVisible();

  await page.getByRole("button", { name: /^Visualizations/ }).click();

  // A page: its own bar, and the hub it came from is no longer on screen.
  await expect(page.locator(".bar h2")).toHaveText("Visualizations");
  await expect(page.getByRole("button", { name: /^Devotionals and reading plans/ })).toHaveCount(0);
  // Both maps, each with its full description rather than an indented line.
  await expect(page.getByRole("button", { name: /^Constellation/ })).toBeVisible();
  await expect(page.getByRole("button", { name: /^Weave map/ })).toBeVisible();

  // ‹ goes up one layer, to Study — not back to the reader.
  await page.locator(".bar .back").click();
  await expect(page.locator(".bar h2")).toHaveText("Study");
  await expect(page.getByRole("button", { name: /^Devotionals and reading plans/ })).toBeVisible();

  // Escape agrees with the ‹: same page, same parent. All three back affordances — ‹,
  // Escape and the phone's Back button (routing.spec.ts) — climb one ladder, in
  // Session.popOneLayer. Mutation: route "viz" there through `goRead()` instead of
  // "explore" → red on the bar reading "Study".
  await page.getByRole("button", { name: /^Visualizations/ }).click();
  await expect(page.locator(".bar h2")).toHaveText("Visualizations");
  await page.keyboard.press("Escape");
  await expect(page.locator(".bar h2")).toHaveText("Study");
  await expect(page.getByRole("button", { name: /^Devotionals and reading plans/ })).toBeVisible();
});

// Weaves is a door too: the hub spent two sibling cards — Weaves and Suggested — on two views
// of the same library, so both live on one page. The band's "to review" row is the only
// suggested surface left on the hub itself.
test("Weaves opens a page holding the library and the review queue", async ({ page }) => {
  await boot(page);
  await openStudy(page);
  // The stock set seeds weaves, so the count landing means the hub settled.
  await expect.poll(async () => countOn(page, "Weaves"), { timeout: 30_000 }).not.toBeNull();
  await expect(page.locator(".ex-card", { hasText: /^Suggested/ }), "Suggested is no longer a hub card").toHaveCount(0);

  await page.locator(".ex-card", { hasText: /^Weaves/ }).click();
  await expect(page.locator(".bar h2")).toHaveText("Weaves");
  await expect(page.locator(".ex-card", { hasText: /^Review suggested/ })).toBeVisible();

  // Browse raises the library panel the hub card used to raise directly.
  await page.locator(".ex-card", { hasText: /^Browse weaves/ }).click();
  await expect(page.locator("aside.panel")).toContainText("Weaves");

  // Escape climbs the same ladder: panel first, then the page up to its parent hub.
  // Mutation: drop "weaves" from the sub-page rung in Session.popOneLayer → the second
  // press lands in the reader, and the bar below reads Genesis instead of Study.
  await page.keyboard.press("Escape");
  await expect(page.locator("aside.panel")).toHaveCount(0);
  await expect(page.locator(".bar h2")).toHaveText("Weaves");
  await page.keyboard.press("Escape");
  await expect(page.locator(".bar h2")).toHaveText("Study");
});

// Today's window is totals, not a rate. Fails without the core's one-day window:
// there is then no "Today" chip to click. A read dated months ago must not count,
// which is what tells today's window from "All time" (2 chapters there).
test("the pace shows what was read today", async ({ page }) => {
  await boot(page);
  await openStudy(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.engine.readingMarkRead("Gen", 1, "2026-08-10T12:00:00Z");
    await s.engine.readingMarkRead("Gen", 2, new Date().toISOString());
  });
  const pace = page.locator('[data-surface="pace"]');
  await expect(pace).toBeVisible({ timeout: 15_000 });
  await pace.locator(".chip", { hasText: "Today" }).click();
  // Words first, then chapters — the order every other window uses.
  await expect(pace.locator(".pace-line").nth(0)).toHaveText(/^[\d,]+ words$/);
  await expect(pace.locator(".pace-line").nth(1)).toHaveText("1 chapter");
  await expect(pace).not.toContainText("a day");
  // Today against the 7 days before it, which hold nothing: both lines point
  // up, and the label names the period measured against. An inverted
  // comparison draws "down". The mark holds no text — the lines above are
  // matched whole, with it inside them.
  await expect(pace.locator('[data-trend="up"]')).toHaveCount(2);
  await expect(pace.locator("[data-trend]").first()).toHaveAttribute("aria-label", "More than the previous 7 days");
  // Reading is the one practice with anything in it, and it is up: the card
  // carries the star. A mark drawn only for "steady" fails the attribute.
  await expect(pace.locator("[data-standing]")).toHaveAttribute("data-standing", "ahead");
  await expect(pace.locator("[data-standing]")).toHaveAttribute("aria-label", "Ahead of the previous 7 days");
  // A phone has no hover: a tap on an arrow says what it means.
  await pace.locator("[data-trend]").first().click();
  await expect(page.locator(".toast", { hasText: "More than the previous 7 days" })).toBeVisible();
  // The last 7 days as dots, today last: read today and on no other of them.
  // They sit in one labelled block, under the weekdays' letters.
  const week = pace.locator('[data-surface="pace-week"]');
  await expect(week).toContainText("Last 7 days");
  await expect(week.locator(".week-day")).toHaveCount(7);
  const dots = week.locator('[data-week="reading"] i');
  await expect(dots).toHaveCount(7);
  await expect(dots.last()).toHaveAttribute("data-day", "1");
  await expect(week.locator('[data-week="reading"] i[data-day="1"]')).toHaveCount(1);
});

test("coverage counts the chapters actually read", async ({ page }) => {
  await boot(page);
  await openStudy(page);

  const coverage = page.locator(".coverage");
  // The canon's own size, so the row means something before anything is read.
  await expect(coverage).toContainText("1,189 chapters", { timeout: 15_000 });
  await expect(coverage).toContainText("0 of");

  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    for (let c = 1; c <= 50; c++) await s.engine.readingMarkRead("Gen", c, "2026-08-10T12:00:00Z");
  });

  await expect(coverage).toContainText("50 of 1,189 chapters", { timeout: 15_000 });
  // The bar is filled to match, not merely relabelled.
  const width = await page.locator(".cov-fill").evaluate((el) => (el as HTMLElement).style.width);
  expect(Number.parseFloat(width)).toBeGreaterThan(3);
  expect(Number.parseFloat(width)).toBeLessThan(6);

  // The pace rides the same read: fifty chapters logged on one day in 2026-08 lie
  // outside the week and the month, so those windows read zero; the year holds
  // them as a figure per day and "All time" as totals.
  const pace = page.locator('[data-surface="pace"]');
  await expect(pace).toBeVisible();
  await pace.locator(".chip", { hasText: "7 days" }).click();
  await expect(pace).toContainText("0 chapters a day");
  // Each window is measured against the period before it, not against a
  // broader one. Nothing was read in the last 7 days or the 7 before them, nor
  // in the last 30 or the 30 before those: level, so a dash on both lines —
  // where a comparison with all time, which holds the fifty chapters, draws
  // two "down" at "30 days" (the defect: a window marked down against a window
  // that contains it). With nothing in the window the card's mark is the
  // empty ring. All time has nothing before it: every line carries the three
  // dots and the card the dotted ring, where a card that drops its marks
  // there has none to find.
  const reading = pace.locator('[data-surface="pace-reading"]');
  await expect(reading.locator('[data-trend="level"]')).toHaveCount(2);
  await expect(pace.locator('[data-trend="up"], [data-trend="down"]')).toHaveCount(0);
  await expect(pace.locator("[data-standing]")).toHaveAttribute("data-standing", "empty");
  await expect(pace.locator("[data-standing]")).toHaveAttribute("aria-label", "Nothing in this period");
  await pace.locator(".chip", { hasText: "30 days" }).click();
  await expect(pace).toContainText("0 chapters a day");
  await expect(pace.locator('[data-trend="up"], [data-trend="down"]')).toHaveCount(0);
  await pace.locator(".chip", { hasText: "All time" }).click();
  await expect(reading.locator('[data-trend="none"]')).toHaveCount(2);
  await expect(pace.locator('[data-trend]:not([data-trend="none"])')).toHaveCount(0);
  await expect(pace.locator("[data-standing]")).toHaveAttribute("data-standing", "none");
  await expect(pace.locator("[data-standing]")).toHaveAttribute("aria-label", "No earlier period to compare");
  // What the next badge takes is said in words, the figure the levels are
  // worked out in. Fails against chapters ("2.5 more chapters a day").
  await expect(pace.locator("[data-standing]")).toHaveAttribute("data-next", /^[\d,]+ more words a day for the next badge$/);
  // All time is totals, not a figure per day (maintainer, 2026-12-08): the
  // fifty chapters and their own words, Genesis being about 38,000. An average
  // over the days since that date reads under 1 chapter and under 1,000 words,
  // and says "a day".
  await expect(pace.locator(".pace-line").nth(1)).toHaveText("50 chapters");
  await expect(reading).not.toContainText("a day");
  const words = Number.parseInt(((await pace.locator(".pace-line").nth(0).textContent()) ?? "").replace(/[^\d]/g, ""), 10);
  expect(words).toBeGreaterThan(30_000);
  expect(words).toBeLessThan(45_000);
  // The year is a figure per day, as the 7 and the 30 days are.
  await pace.locator(".chip", { hasText: "Year" }).click();
  await expect(pace.locator(".pace-line").nth(1)).toHaveText(/ chapters a day$/);
  await pace.locator(".chip", { hasText: "All time" }).click();
  // The window picked survives a revisit (a per-viewer convenience).
  await page.reload();
  await openStudy(page);
  await expect(page.locator('[data-surface="pace"] .chip.on')).toHaveText("All time", { timeout: 15_000 });
});

// Memorization and prayer are measured the way reading is (maintainer,
// 2026-11-28), each against the period before, and the card's mark is drawn
// from all of them. Memorization is judged by the days its reviews were kept
// up, not by how many there were (2026-12-01).
//
// The timeline, in days ago: the verse is added and graded Easy at 20 (back in
// 4 days, so owed from 16), graded Easy again at 10 (back in 10: owed today);
// the prayer is added at 20 and prayed at 10.
//
// Can it fail? At "7 days" the reviews were kept up on 6 days — every day but
// today, which owes one — against 4 of the 7 before (owed and missed 13 to 11
// days ago): UP, though the reviews are "0 a day" against one in the period
// before. An arrow drawn from the review count points DOWN, and a rule that
// calls every day without a review missed reads "0 of 7". Verses added are
// level, none against none: a dash. Prayer is 0 days against 1: down, and
// under half of the period before, so the card's ring is a quarter filled
// ("low") — a card that only knows tick and star has no mark to read. At
// "30 days" the reader's 20 days do not cover the 30 before, so every line
// carries the three dots and the card the dotted ring: a comparison against
// all time draws arrows there. After a review and a prayer today, "Today" is
// kept and prayed against a week with no prayer: the card shows the star.
test("memorization is judged by reviews kept up, prayer by days, each against the period before", async ({ page }) => {
  await boot(page);
  const prayerId = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const ago = (days: number) => new Date(Date.now() - days * 24 * 3600 * 1000);
    const stamp = (d: Date) => d.toISOString().replace(/\.\d{3}Z$/, "Z");
    const local = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
    const run = async (...args: unknown[]) => {
      const err = await s.author(...args);
      if (err) throw new Error(err);
    };
    await run("memoryAdd", "John 3:16", stamp(ago(20)));
    await run("memoryGrade", "John 3:16", "easy", stamp(ago(20)));
    await run("memoryGrade", "John 3:16", "easy", stamp(ago(10)));
    await run("prayerAdd", "Daily bread", "request", stamp(ago(20)));
    const id = (await s.rpc.call("prayers", local(new Date()))).praying[0].id as string;
    await run("prayerPrayed", id, local(ago(10)));
    return id;
  });
  await openStudy(page);
  const pace = page.locator('[data-surface="pace"]');
  const memory = pace.locator('[data-surface="pace-memory"]');
  const prayer = pace.locator('[data-surface="pace-prayer"]');
  await pace.locator(".chip", { hasText: "7 days" }).click();
  // Verses added is the window's count: no figure per day and no arrow, which
  // read as a daily duty. Fails against "0 verses added a day" and against an
  // arrow on that line (two marks in the column, not one).
  await expect(memory.locator(".pace-fact")).toHaveText(["Up to date on 6 of 7 days", "0 verses added"], { timeout: 15_000 });
  await expect(memory.locator("[data-trend]")).toHaveCount(1);
  await expect(memory.locator('[data-fact="added"] [data-trend]')).toHaveCount(0);
  await expect(memory.locator('[data-fact="kept"] [data-trend]')).toHaveAttribute("data-trend", "up");
  await expect(memory.locator('[data-fact="kept"] [data-trend]')).toHaveAttribute("aria-label", "More than the previous 7 days");
  // The dots: six days that owed nothing, then today, which owes a review.
  const memDots = pace.locator('[data-week="memory"] i');
  await expect(pace.locator('[data-week="memory"] i[data-day="2"]')).toHaveCount(6);
  await expect(memDots.last()).toHaveAttribute("data-day", "0");
  await expect(prayer.locator(".pace-fact")).toHaveText("Prayed 0 of 7 days");
  await expect(prayer.locator('[data-trend="down"]')).toHaveCount(1);
  await expect(pace.locator("[data-standing]")).toHaveAttribute("data-standing", "low");
  await expect(pace.locator("[data-standing]")).toHaveAttribute("aria-label", "Under half of the previous 7 days");
  // The weakest practice is prayer, none against one day of seven: half of
  // that is one day, which is what the next level names. A hint drawn from
  // reading, which this reader does not do, names chapters.
  await expect(pace.locator("[data-standing]")).toHaveAttribute("data-next", "1 more day of prayer for the next badge");

  // Twenty days with the app do not cover the 30 before the last 30.
  await pace.locator(".chip", { hasText: "30 days" }).click();
  await expect(prayer.locator(".pace-fact")).toHaveText("Prayed 1 of 30 days");
  await expect(prayer.locator('[data-trend="none"]')).toHaveCount(1);
  await expect(pace.locator('[data-trend]:not([data-trend="none"])')).toHaveCount(0);
  await expect(pace.locator("[data-standing]")).toHaveAttribute("data-standing", "none");

  await page.evaluate(
    async ([id, today]) => {
      const s = (window as any).__plumbline;
      for (const args of [
        ["memoryGrade", "John 3:16", "good", new Date().toISOString()],
        ["prayerPrayed", id, today],
      ]) {
        const err = await s.author(...args);
        if (err) throw new Error(err);
      }
    },
    [prayerId, ymd(new Date())],
  );
  // Today is what was done today, not a rate, and has no "up to date" line.
  await pace.locator(".chip", { hasText: "Today" }).click();
  await expect(memory.locator(".pace-fact")).toHaveText(["1 review", "0 verses added"], { timeout: 15_000 });
  await expect(memDots.last()).toHaveAttribute("data-day", "1");
  await expect(prayer.locator('[data-trend="up"]')).toHaveCount(1);
  // Today's reviews are done, and none was missed in the 7 days before: level
  // by the arithmetic, at the most a day can hold, so the line points up and
  // says so. Fails two ways against the card before: Today's memorization
  // lines had no mark at all, and level drew the dash.
  await expect(memory.locator('[data-fact="reviews"] [data-trend]')).toHaveAttribute("data-trend", "up");
  await expect(memory.locator('[data-fact="reviews"] [data-trend]')).toHaveAttribute("aria-label", "No days missed, same as the previous 7 days");
  await expect(pace.locator("[data-standing]")).toHaveAttribute("data-standing", "ahead");
});

// Level with the period before is the tick, and Today draws no down arrow.
//
// Can it fail? The prayer is 20 days old, prayed 10 days ago and 3 days ago:
// one day in the last 7 and one in the 7 before. "7 days" is level — a dash
// — and prayer is the only practice, so the card shows the tick; a mark drawn
// only when something is up shows something else. "Today" has no prayer
// against one day in the 7 before it, which is DOWN by the arithmetic: the
// line must carry the dash that says the day is not finished, and a rule
// without the Today exception draws "down". Nothing done today is the empty
// ring. The
// dots show the one day prayed, four from the left (3 days ago).
test("level with the period before is a tick, and today draws no down arrow", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const ago = (days: number) => new Date(Date.now() - days * 24 * 3600 * 1000);
    const local = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
    const run = async (...args: unknown[]) => {
      const err = await s.author(...args);
      if (err) throw new Error(err);
    };
    await run("prayerAdd", "Daily bread", "request", ago(20).toISOString().replace(/\.\d{3}Z$/, "Z"));
    const id = (await s.rpc.call("prayers", local(new Date()))).praying[0].id as string;
    await run("prayerPrayed", id, local(ago(10)));
    await run("prayerPrayed", id, local(ago(3)));
  });
  await openStudy(page);
  const pace = page.locator('[data-surface="pace"]');
  const prayer = pace.locator('[data-surface="pace-prayer"]');
  await pace.locator(".chip", { hasText: "7 days" }).click();
  await expect(prayer.locator(".pace-fact")).toHaveText("Prayed 1 of 7 days", { timeout: 15_000 });
  await expect(prayer.locator('[data-trend="level"]')).toHaveCount(1);
  await expect(pace.locator('[data-trend="up"], [data-trend="down"]')).toHaveCount(0);
  await expect(pace.locator("[data-standing]")).toHaveAttribute("data-standing", "steady");
  await expect(pace.locator("[data-standing]")).toHaveAttribute("aria-label", "Keeping pace with the previous 7 days");
  await expect(pace.locator('[data-week="prayer"] i').nth(3)).toHaveAttribute("data-day", "1");
  await expect(pace.locator('[data-week="prayer"] i[data-day="1"]')).toHaveCount(1);

  await pace.locator(".chip", { hasText: "Today" }).click();
  await expect(prayer.locator(".pace-fact")).toHaveText("Not prayed");
  await expect(prayer.locator('[data-trend="open"]')).toHaveAttribute("aria-label", "Today is not finished");
  await expect(pace.locator('[data-trend="up"], [data-trend="down"]')).toHaveCount(0);
  await expect(pace.locator("[data-standing]")).toHaveAttribute("data-standing", "empty");
});

// A high level held is ahead, and reading past once a year makes the mark
// shine (maintainer, 2026-12-04: growth alone has a ceiling, and a reader of
// ten chapters a day for a year was held to the tick; but a chapter a day is
// not the star either).
//
// Can it fail? Numbers (about 32,900 words) was read 10 days ago and Exodus
// (about 32,700) 3 days ago: the last 7 days are level with the 7 before, at
// some 4,700 words a day — twice the Bible-in-a-year pace of 2,162. By growth
// alone that is the tick; the star here can only come from the bar, and the
// label says so. Two glints are twice a year, one for each: a mark that does
// not know the pace has data-read 0. Reading alone cannot be "best", which needs two practices.
// The first reader has Ruth 1 ten days ago and Ruth 4 three days ago (649
// words against 621: within a tenth, where Ruth 2 is not), level again
// and far under the bar: the tick, no glint — a rule that gives the star for
// steadiness alone fails there.
test("a high level held is the star, and reading past once a year makes the mark shine", async ({ page }) => {
  await boot(page);
  const read = (chapters: [string, number][], daysAgo: number) =>
    page.evaluate(
      async ([list, days]) => {
        const s = (window as any).__plumbline;
        const stamp = new Date(Date.now() - (days as number) * 24 * 3600 * 1000).toISOString();
        for (const [book, ch] of list as [string, number][]) await s.engine.readingMarkRead(book, ch, stamp);
      },
      [chapters, daysAgo] as const,
    );
  const book = (id: string, n: number): [string, number][] => Array.from({ length: n }, (_, i) => [id, i + 1]);
  await page.evaluate(async () => (window as any).__plumbline.engine.readingMarkRead("Ps", 117, "2026-08-10T12:00:00Z"));
  await read([["Ruth", 1]], 10);
  await read([["Ruth", 4]], 3);
  await openStudy(page);
  const pace = page.locator('[data-surface="pace"]');
  const mark = pace.locator("[data-standing]");
  await pace.locator(".chip", { hasText: "7 days" }).click();
  await expect(mark).toHaveAttribute("data-standing", "steady", { timeout: 15_000 });
  await expect(mark).toHaveAttribute("data-read", "0");
  await expect(mark.locator(".glint")).toHaveCount(0);

  await read(book("Num", 36), 10);
  await read(book("Exod", 40), 3);
  await expect(mark).toHaveAttribute("data-standing", "ahead", { timeout: 15_000 });
  await expect(mark).toHaveAttribute("data-read", "2");
  await expect(mark.locator(".glint")).toHaveCount(2);
  await expect(mark).toHaveAttribute("aria-label", "Keeping pace with the previous 7 days. At this pace you read the whole Bible 2 times a year.");
  // A tap also says what the next level takes (maintainer, 2026-12-05). This
  // reader holds the star on reading alone, so the next level is gold, which
  // takes memorization or prayer beside it. Without the hint the toast ends at "a year.".
  await mark.click();
  await expect(page.locator(".toast")).toContainText(
    "At this pace you read the whole Bible 2 times a year. Memorize a verse or pray as well for the next badge.",
  );
});

// With no earlier period the mark is still the tick, with its shine, for a
// practice over its bar (maintainer, 2026-12-04: all time is the window a
// faithful reader looks at, and it showed them a dotted ring).
//
// Can it fail? The reader began 12 days ago: Numbers then, Exodus 3 days ago,
// some 65,600 words over 13 days — about 5,000 a day, twice the bar of 2,162
// (and still twice if the window is counted a day short). "All time" has
// nothing before it, so a mark that needs a comparison draws the dotted ring
// ("none"). Fifty verses were added and passed 3 days ago and none is owed
// since: at "30 days", which the reader's time does not cover either,
// memorization is over its bar too once today's review is done, one glint on
// its side, and the line counts the 4 days since the first verse, not 30. A count of verses
// merely added would say 110 — sixty more were added today and not passed:
// the label must say 50.
const memoryLine = (pace: import("@playwright/test").Locator) => pace.locator('[data-surface="pace-memory"] [data-fact="kept"]');

test("all time carries the tick and its shine for a practice over its bar", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const stamp = (days: number) => new Date(Date.now() - days * 24 * 3600 * 1000).toISOString().replace(/\.\d{3}Z$/, "Z");
    const run = async (...args: unknown[]) => {
      const err = await s.author(...args);
      if (err) throw new Error(err);
    };
    for (let c = 1; c <= 36; c++) await s.engine.readingMarkRead("Num", c, stamp(12));
    for (let c = 1; c <= 40; c++) await s.engine.readingMarkRead("Exod", c, stamp(3));
    for (let v = 1; v <= 50; v++) {
      await run("memoryAdd", `Ps 119:${v}`, stamp(3));
      await run("memoryGrade", `Ps 119:${v}`, "easy", stamp(3));
    }
    await run("memoryAddPassage", "Ps 119:61", "Ps 119:120", stamp(0));
  });
  await openStudy(page);
  const pace = page.locator('[data-surface="pace"]');
  const mark = pace.locator("[data-standing]");
  await pace.locator(".chip", { hasText: "All time" }).click();
  await expect(mark).toHaveAttribute("data-standing", "steady", { timeout: 15_000 });
  await expect(mark).toHaveAttribute("data-read", "2");
  await expect(mark).toHaveAttribute("data-mem", "1");
  await expect(mark.locator(".glint")).toHaveCount(3);
  await expect(mark).toHaveAttribute("aria-label", /^At this pace you read the whole Bible 2 times a year\. .*50 memorized verses\.$/);
  // Memorization began 3 days ago, so every window is 4 days of it at most:
  // the 30 days are those same 4, never 30 (the days before the first verse
  // were counted as kept until 2026-12-16). Today's unpassed passage is owed
  // and not done, 3 of 4, which is under the bar; but today is not over, and
  // the bar leaves it out: 3 of 3, so the glint is there. A bar that counts
  // an unfinished today reads data-mem 0 here.
  await pace.locator(".chip", { hasText: "30 days" }).click();
  await expect(memoryLine(pace)).toHaveText("Up to date on 3 of 4 days");
  await expect(mark).toHaveAttribute("data-mem", "1");
  // A review today, not recalled: the day is kept and the verse is not known,
  // so the reviews are up to date on 4 of 4 and the fifty known count.
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const err = await s.author("memoryGrade", "Ps 119:61", "again", new Date().toISOString().replace(/\.\d{3}Z$/, "Z"));
    if (err) throw new Error(err);
  });
  await expect(memoryLine(pace)).toHaveText("Up to date on 4 of 4 days");
  await expect(mark).toHaveAttribute("data-mem", "1");
  await expect(mark).toHaveAttribute("aria-label", /Reviews are up to date for 50 memorized verses\.$/);
});

// Nothing on the card moves when a chip is picked or the mark comes and goes
// (maintainer, 2026-12-02: the star pushed the chips to a second line, and the
// columns changed places between "Today" and the longer windows).
//
// Can it fail? At a phone's width, with reading only: "Today" carries the star
// (a chapter today against none in the 7 days before) and "Year" carries
// the dotted ring and the three dots, and its lines are longer. The card must be the same
// height on both and the chips in the same place. With the mark beside the
// title and the chips sharing its row, the chips drop a line when the star is
// drawn; with columns that wrap by their text, the card grows on "All time".
test("the activity card holds its shape across chips at a phone's width", async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 800 });
  await boot(page);
  await openStudy(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.engine.readingMarkRead("Gen", 1, "2026-08-10T12:00:00Z");
    await s.engine.readingMarkRead("Gen", 2, new Date().toISOString());
  });
  const pace = page.locator('[data-surface="pace"]');
  await expect(pace).toBeVisible({ timeout: 15_000 });
  const shape = async () => {
    const card = (await pace.boundingBox())!;
    const chips = (await pace.locator(".pace-chips").boundingBox())!;
    return { height: Math.round(card.height), chipsTop: Math.round(chips.y - card.y), chipsHeight: Math.round(chips.height) };
  };
  await pace.locator(".chip", { hasText: "Today" }).click();
  await expect(pace.locator("[data-standing]")).toHaveAttribute("data-standing", "ahead");
  const withMark = await shape();
  await pace.locator(".chip", { hasText: "Year" }).click();
  await expect(pace.locator("[data-standing]")).toHaveAttribute("data-standing", "none");
  await expect(pace).toContainText("a day");
  expect(await shape()).toEqual(withMark);
  await pace.locator(".chip", { hasText: "All time" }).click();
  await expect(pace.locator("[data-standing]")).toHaveAttribute("data-standing", "none");
  expect(await shape()).toEqual(withMark);
});

// Prayer has glints of its own, under the ring (maintainer, 2026-12-09).
//
// Can it fail? The prayer is 20 days old and prayed on each of the last 7
// days: 7 of 7 against none in the 7 before, so the card is lit (the star),
// and 7 of the last 7 is prayer's first tier: one glint, and the tap says
// why. The last 30 days hold 7, far under 90%, so not two. A mark that does
// not know prayer has no data-pray and no glint at all, since this reader
// neither reads nor memorizes.
test("prayer kept up puts a glint under the mark", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const ago = (days: number) => new Date(Date.now() - days * 24 * 3600 * 1000);
    const local = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
    const run = async (...args: unknown[]) => {
      const err = await s.author(...args);
      if (err) throw new Error(err);
    };
    await run("prayerAdd", "Daily bread", "request", ago(20).toISOString().replace(/\.\d{3}Z$/, "Z"));
    const id = (await s.rpc.call("prayers", local(new Date()))).praying[0].id as string;
    for (let d = 6; d >= 0; d--) await run("prayerPrayed", id, local(ago(d)));
  });
  await openStudy(page);
  const pace = page.locator('[data-surface="pace"]');
  await pace.locator(".chip", { hasText: "7 days" }).click();
  const mark = pace.locator("[data-standing]");
  await expect(mark).toHaveAttribute("data-pray", "1", { timeout: 15_000 });
  await expect(mark.locator(".glint")).toHaveCount(1);
  await expect(mark).toHaveAttribute("aria-label", /You prayed on 90% or more of the last 7 days\.$/);
});
