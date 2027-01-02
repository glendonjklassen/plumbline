import { expect, test, type Page } from "@playwright/test";

const DESKTOP = { width: 1100, height: 900 };

async function boot(page: Page): Promise<void> {
  await page.setViewportSize(DESKTOP);
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

const openStudy = (page: Page) => page.getByRole("button", { name: "Study" }).first().click();

async function countOn(page: Page, cardName: string): Promise<string | null> {
  const chip = page.locator(".ex-card", { hasText: cardName }).first().locator(".ex-count");
  return (await chip.count()) ? chip.innerText() : null;
}

const ymd = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;

test("running plans are counted on the Plans door and have no rows on the Study page", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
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

test("a concept study is not a schedule, and is not counted on the Plans door", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.engine.planStart("bible-365", "2026-08-13T12:00:00Z");
    await s.engine.conceptStudyStart("grace", "2026-08-13T12:00:00Z");
  });
  await openStudy(page);

  await expect(page.locator('[data-lead="plans"] .ex-count')).toHaveText("1", { timeout: 15_000 });
  await expect(page.locator('section.band[aria-label="In progress"]')).not.toContainText("grace");
});

test("the Concept Study has its own card, and the active sweep sits in the band", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    await (window as any).__plumbline.startConceptStudy("grace");
  });
  await openStudy(page);

  const band = page.locator('section.band[aria-label="In progress"]');
  await expect(band).toContainText("Topic study: “grace”", { timeout: 15_000 });
  await expect(band).toContainText(/\d+ \/ \d+ chapters studied/);

  const card = page.locator(".ex-card", { hasText: /^Topic study/ });
  await expect(card).toBeVisible();
  await card.click();
  const screen = page.getByRole("region", { name: "Topic study" });
  await expect(screen).toBeVisible();
  await expect(screen.locator(".plan-card.concept-study", { hasText: "grace" })).toBeVisible();
  await expect(screen.getByRole("button", { name: "Exit topic study" })).toBeVisible();
});

test("the tool cards count what is in them, and stay quiet at zero", async ({ page }) => {
  await boot(page);
  await openStudy(page);

  await expect.poll(async () => countOn(page, "Linked passages"), { timeout: 30_000 }).not.toBeNull();

  expect(await countOn(page, "Notes")).toBeNull();

  await page.evaluate(async () => {
    await (window as any).__plumbline.engine.userNoteAdd("John 3:16", "hub probe", "2026-08-13T00:00:00Z");
  });
  await expect.poll(async () => countOn(page, "Notes"), { timeout: 15_000 }).toBe("1");
  await page.evaluate(async () => {
    await (window as any).__plumbline.engine.userNoteAdd("Rom 8:28", "second", "2026-08-13T00:00:00Z");
  });
  await expect.poll(async () => countOn(page, "Notes"), { timeout: 15_000 }).toBe("2");

  const before = Number(await countOn(page, "Passage lists")) || 0;
  await page.evaluate(async () => {
    await (window as any).__plumbline.engine.threadAdd("Sermon: grace", "John 3:16", null, "2026-08-13T00:00:00Z");
  });
  await expect.poll(async () => Number(await countOn(page, "Passage lists")), { timeout: 15_000 }).toBe(before + 1);
});

test("Visualizations opens a page of its own, and ‹ returns to the hub", async ({ page }) => {
  await boot(page);
  await openStudy(page);
  await expect(page.getByRole("button", { name: /^Devotionals and reading plans/ })).toBeVisible();

  await page.getByRole("button", { name: /^Visualizations/ }).click();

  await expect(page.locator(".bar h2")).toHaveText("Visualizations");
  await expect(page.getByRole("button", { name: /^Devotionals and reading plans/ })).toHaveCount(0);
  await expect(page.getByRole("button", { name: /^Constellation/ })).toBeVisible();
  await expect(page.getByRole("button", { name: /^Map of linked passages/ })).toBeVisible();

  await page.locator(".bar .back").click();
  await expect(page.locator(".bar h2")).toHaveText("Study");
  await expect(page.getByRole("button", { name: /^Devotionals and reading plans/ })).toBeVisible();

  await page.getByRole("button", { name: /^Visualizations/ }).click();
  await expect(page.locator(".bar h2")).toHaveText("Visualizations");
  await page.keyboard.press("Escape");
  await expect(page.locator(".bar h2")).toHaveText("Study");
  await expect(page.getByRole("button", { name: /^Devotionals and reading plans/ })).toBeVisible();
});

test("Weaves opens a page holding the library and the review queue", async ({ page }) => {
  await boot(page);
  await openStudy(page);
  await expect.poll(async () => countOn(page, "Linked passages"), { timeout: 30_000 }).not.toBeNull();
  await expect(page.locator(".ex-card", { hasText: /^Suggested/ }), "Suggested is no longer a hub card").toHaveCount(0);

  await page.locator(".ex-card", { hasText: /^Linked passages/ }).click();
  await expect(page.locator(".bar h2")).toHaveText("Linked passages");
  await expect(page.locator(".ex-card", { hasText: /^Review suggested/ })).toBeVisible();

  await page.locator(".ex-card", { hasText: /^Browse linked passages/ }).click();
  await expect(page.locator("aside.panel")).toContainText("Linked passages");

  await page.keyboard.press("Escape");
  await expect(page.locator("aside.panel")).toHaveCount(0);
  await expect(page.locator(".bar h2")).toHaveText("Linked passages");
  await page.keyboard.press("Escape");
  await expect(page.locator(".bar h2")).toHaveText("Study");
});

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
  await expect(pace.locator(".pace-line").nth(0)).toHaveText(/^[\d,]+ words$/);
  await expect(pace.locator(".pace-line").nth(1)).toHaveText("1 chapter");
  await expect(pace).not.toContainText("a day");
  await expect(pace.locator('[data-trend="up"]')).toHaveCount(2);
  await expect(pace.locator("[data-trend]").first()).toHaveAttribute("aria-label", "More than the previous 7 days");
  await expect(pace.locator("[data-standing]")).toHaveAttribute("data-standing", "ahead");
  await expect(pace.locator("[data-standing]")).toHaveAttribute("aria-label", "Ahead of the previous 7 days");
  await pace.locator("[data-trend]").first().click();
  await expect(page.locator(".toast", { hasText: "More than the previous 7 days" })).toBeVisible();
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
  await expect(coverage).toContainText("1,189 chapters", { timeout: 15_000 });
  await expect(coverage).toContainText("0 of");

  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    for (let c = 1; c <= 50; c++) await s.engine.readingMarkRead("Gen", c, "2026-08-10T12:00:00Z");
  });

  await expect(coverage).toContainText("50 of 1,189 chapters", { timeout: 15_000 });
  const width = await page.locator(".cov-fill").evaluate((el) => (el as HTMLElement).style.width);
  expect(Number.parseFloat(width)).toBeGreaterThan(3);
  expect(Number.parseFloat(width)).toBeLessThan(6);

  const pace = page.locator('[data-surface="pace"]');
  await expect(pace).toBeVisible();
  await pace.locator(".chip", { hasText: "7 days" }).click();
  await expect(pace).toContainText("0 chapters a day");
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
  await expect(pace.locator("[data-standing]")).toHaveAttribute("data-next", /^[\d,]+ more words a day for the next badge$/);
  await expect(pace.locator(".pace-line").nth(1)).toHaveText("50 chapters");
  await expect(reading).not.toContainText("a day");
  const words = Number.parseInt(((await pace.locator(".pace-line").nth(0).textContent()) ?? "").replace(/[^\d]/g, ""), 10);
  expect(words).toBeGreaterThan(30_000);
  expect(words).toBeLessThan(45_000);
  await pace.locator(".chip", { hasText: "Year" }).click();
  await expect(pace.locator(".pace-line").nth(1)).toHaveText(/ chapters a day$/);
  await pace.locator(".chip", { hasText: "All time" }).click();
  await page.reload();
  await openStudy(page);
  await expect(page.locator('[data-surface="pace"] .chip.on')).toHaveText("All time", { timeout: 15_000 });
});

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
    const id = (await s.rpc.call("prayers", local(new Date()))).praying.find((p: any) => p.title === "Daily bread").id as string;
    await run("prayerPrayed", id, local(ago(10)));
    return id;
  });
  await openStudy(page);
  const pace = page.locator('[data-surface="pace"]');
  const memory = pace.locator('[data-surface="pace-memory"]');
  const prayer = pace.locator('[data-surface="pace-prayer"]');
  await pace.locator(".chip", { hasText: "7 days" }).click();
  await expect(memory.locator(".pace-fact")).toHaveText(["Up to date on 6 of 7 days", "0 verses added"], { timeout: 15_000 });
  await expect(memory.locator("[data-trend]")).toHaveCount(1);
  await expect(memory.locator('[data-fact="added"] [data-trend]')).toHaveCount(0);
  await expect(memory.locator('[data-fact="kept"] [data-trend]')).toHaveAttribute("data-trend", "up");
  await expect(memory.locator('[data-fact="kept"] [data-trend]')).toHaveAttribute("aria-label", "More than the previous 7 days");
  const memDots = pace.locator('[data-week="memory"] i');
  await expect(pace.locator('[data-week="memory"] i[data-day="2"]')).toHaveCount(6);
  await expect(memDots.last()).toHaveAttribute("data-day", "0");
  await expect(prayer.locator(".pace-fact")).toHaveText("Prayed 0 of 7 days");
  await expect(prayer.locator('[data-trend="down"]')).toHaveCount(1);
  await expect(pace.locator("[data-standing]")).toHaveAttribute("data-standing", "low");
  await expect(pace.locator("[data-standing]")).toHaveAttribute("aria-label", "Under half of the previous 7 days");
  await expect(pace.locator("[data-standing]")).toHaveAttribute("data-next", "1 more day of prayer for the next badge");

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
  await pace.locator(".chip", { hasText: "Today" }).click();
  await expect(memory.locator(".pace-fact")).toHaveText(["1 review", "0 verses added"], { timeout: 15_000 });
  await expect(memDots.last()).toHaveAttribute("data-day", "1");
  await expect(prayer.locator('[data-trend="up"]')).toHaveCount(1);
  await expect(memory.locator('[data-fact="reviews"] [data-trend]')).toHaveAttribute("data-trend", "up");
  await expect(memory.locator('[data-fact="reviews"] [data-trend]')).toHaveAttribute("aria-label", "No days missed, same as the previous 7 days");
  await expect(pace.locator("[data-standing]")).toHaveAttribute("data-standing", "ahead");
});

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
    const id = (await s.rpc.call("prayers", local(new Date()))).praying.find((p: any) => p.title === "Daily bread").id as string;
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
  await mark.click();
  await expect(page.locator(".toast")).toContainText(
    "At this pace you read the whole Bible 2 times a year. Memorize a verse or pray as well for the next badge.",
  );
});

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
  await pace.locator(".chip", { hasText: "30 days" }).click();
  await expect(memoryLine(pace)).toHaveText("Up to date on 3 of 4 days");
  await expect(mark).toHaveAttribute("data-mem", "1");
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const err = await s.author("memoryGrade", "Ps 119:61", "again", new Date().toISOString().replace(/\.\d{3}Z$/, "Z"));
    if (err) throw new Error(err);
  });
  await expect(memoryLine(pace)).toHaveText("Up to date on 4 of 4 days");
  await expect(mark).toHaveAttribute("data-mem", "1");
  await expect(mark).toHaveAttribute("aria-label", /Reviews are up to date for 50 memorized verses\.$/);
});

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
    const id = (await s.rpc.call("prayers", local(new Date()))).praying.find((p: any) => p.title === "Daily bread").id as string;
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
