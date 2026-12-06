import { expect, test, type Page } from "@playwright/test";

// One "last chapter" is not enough: weekday study, a Sunday service and a midweek meeting are
// three separate places a reader was, so a position is kept per seating and each is picked up
// where it was left.
//
// The rule for which seating a moment falls in lives in the core (`core::session_slot`), asked
// through the engine with the reader's own local date and hour — a slot computed in UTC would put
// a Sunday-evening service in Monday for half the world.

async function boot(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1100, height: 800 });
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

const slotOf = (page: Page, date: string, hour: number): Promise<string> =>
  page.evaluate(([d, h]) => (window as any).__plumbline.rpc.static("sessionSlot", d, h), [date, hour] as const);

test("the core decides which seating a moment is, and both shells ask it", async ({ page }) => {
  await boot(page);
  // 2026-08-16 is a Sunday; 08-19 a Wednesday; 08-18 a Tuesday.
  expect(await slotOf(page, "2026-08-16", 9)).toBe("sunday-morning");
  expect(await slotOf(page, "2026-08-16", 11)).toBe("sunday-morning");
  // Noon is the evening side of the split.
  expect(await slotOf(page, "2026-08-16", 12)).toBe("sunday-evening");
  expect(await slotOf(page, "2026-08-19", 19)).toBe("wednesday-evening");
  // Wednesday morning is deliberately not a slot; the slot exists for the midweek meeting.
  expect(await slotOf(page, "2026-08-19", 9)).toBe("other");
  expect(await slotOf(page, "2026-08-18", 9)).toBe("other");
});

test("a Sunday service time redraws the Sunday seating as its window", async ({ page }) => {
  await boot(page);
  const at = (d: string, min: number, svc: number): Promise<string> =>
    page.evaluate(
      ([dd, m, sv]) => (window as any).__plumbline.rpc.static("sessionSlotAt", dd, m, sv),
      [d, min, svc] as const,
    );
  // Church at 10:30 (630 minutes): the seating runs from half an hour BEFORE the start — arriving
  // is being there (maintainer, 2026-09-21) — until 3 hours after it (a late service is still the service), so an early Sunday riser
  // resumes their ordinary reading rather than last week's service.
  expect(await at("2026-08-16", 9 * 60 + 59, 630)).toBe("other");
  expect(await at("2026-08-16", 10 * 60, 630)).toBe("sunday-morning");
  expect(await at("2026-08-16", 10 * 60 + 30, 630)).toBe("sunday-morning");
  expect(await at("2026-08-16", 11 * 60 + 59, 630)).toBe("sunday-morning");
  expect(await at("2026-08-16", 13 * 60 + 29, 630)).toBe("sunday-morning");
  expect(await at("2026-08-16", 13 * 60 + 30, 630)).toBe("sunday-evening");
  // An afternoon congregation's window outranks the noon split.
  expect(await at("2026-08-16", 13 * 60 + 30, 13 * 60)).toBe("sunday-morning");
  // -1 is "never set": the before-noon rule stands, exactly as above.
  expect(await at("2026-08-16", 9 * 60, -1)).toBe("sunday-morning");
});

test("a passage read now is remembered against this seating", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => (window as any).__plumbline.navigate(0, "Ps", 23));
  await expect(page.locator(".subtitle")).toHaveText("Psalms 23", { timeout: 30_000 });

  const saved = await page.evaluate(() => {
    const s = (window as any).__plumbline;
    // The slot is written by the config snapshot, so flush past the debounce.
    s.flushConfig();
    return { slot: s.slot, slots: s.config.slots };
  });
  // Whichever seating the test machine's clock is in: the test must not assume the day it runs on.
  expect(saved.slot).toBeTruthy();
  expect(saved.slots[saved.slot]).toMatchObject({ book: "Ps", chapter: 23 });
});

test("a stored seating is what reopens, over the plain last position", async ({ page }) => {
  await boot(page);
  // Seed: this seating remembers Romans 8, while the last position is elsewhere. Written straight
  // to the home (configSave), not through saveConfig — every shell save refreshes this seating's
  // slot from the live pane, so a divergent slot has to be planted below the snapshot, with
  // `restoring` keeping the shell's own saves off it. `restoring` goes FIRST: the shell can have a
  // debounced save pending from boot (the weekly feature tile's first pick saves one), and set
  // after the plant it left a window in which that save re-filed John 3 under this seating
  // (CI, 2026-10-30, twice).
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    s.restoring = true;
    const cfg = JSON.parse(JSON.stringify(s.config));
    cfg.slots = { ...(cfg.slots ?? {}), [s.slot]: { book: "Rom", chapter: 8 } };
    cfg.openPanes = [{ book: "John", chapter: 3 }];
    await s.rpc.static("configSave", cfg);
    await s.rpc.flush();
  });

  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(page.locator(".subtitle")).toHaveText("Romans 8", { timeout: 30_000 });
});

test("a seating never used falls through to the plain last position", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    s.restoring = true; // first, for the reason the test above gives
    // A slot table with an entry for a different seating than this one.
    const other = s.slot === "other" ? "sunday-morning" : "other";
    const cfg = JSON.parse(JSON.stringify(s.config));
    cfg.slots = { [other]: { book: "Rev", chapter: 22 } };
    cfg.openPanes = [{ book: "John", chapter: 3 }];
    await s.rpc.static("configSave", cfg);
    await s.rpc.flush();
  });

  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(page.locator(".subtitle")).toHaveText("John 3", { timeout: 30_000 });
});

// Fails against a slot marked chapter-only at navigation time, with only openPanes carrying the
// first-visible verse: the slot wins the restore, so every same-seating reopen found its chapter
// and landed at the top. Red at the first assertion — the flushed slot carries no verse.
test("a reopened seating restores the scroll position, not just the chapter", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => (window as any).__plumbline.navigate(0, "Ps", 119));
  await expect(page.locator(".subtitle")).toHaveText("Psalms 119", { timeout: 30_000 });

  // scrollTop clamps to 0 until the layout has grown the container. Ps 119 has 176 verses and the
  // John 3 the app booted into has 36, so >100 is the new layout rather than the old one.
  await expect
    .poll(
      () => page.evaluate(() => (window as any).__plumbline.paneVerseGeom[0]?.size ?? 0),
      { timeout: 60_000 },
    )
    .toBeGreaterThan(100);
  // Scroll the way a reader does: the browser fires the scroll event and ReaderPane's user branch
  // takes the offset from there.
  await page.evaluate(() => {
    (document.querySelector(".pane .scroll") as HTMLElement).scrollTop = 4000;
  });
  await expect
    .poll(() => page.evaluate(() => (window as any).__plumbline.panes[0].scrollY))
    .toBeGreaterThan(0);

  // The flush must be awaited before the reload: flushConfig only queues the configSave, and the
  // worker's persist of it is fire-and-forget, so a reload that outruns the IndexedDB write
  // reopens on the previous, verse-less save.
  const savedVerse = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    s.flushConfig();
    await s.rpc.flush();
    return s.config.slots?.[s.slot]?.verse;
  });
  expect(savedVerse).toBeGreaterThan(1);

  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(page.locator(".subtitle")).toHaveText("Psalms 119", { timeout: 30_000 });

  // The verse it closed on is back at the top edge, computed the shell's own way: an unconsumed
  // scroll target is the position (pendingScroll holds until the reader scrolls), and after that
  // it is read off the pane's published verse geometry.
  await expect
    .poll(
      () =>
        page.evaluate(() => {
          const s = (window as any).__plumbline;
          const pane = s.panes[0];
          const geom = s.paneVerseGeom[0];
          if (!pane || !geom || pane.scrollY <= 0) return null;
          if (pane.pendingScroll && pane.targetVerse > 1) return pane.targetVerse;
          let best: number | null = null;
          let bestY = Infinity;
          for (const [v, g] of geom)
            if (g.y + g.h > pane.scrollY && g.y < bestY) {
              bestY = g.y;
              best = v;
            }
          return best;
        }),
      { timeout: 30_000 },
    )
    .toBe(savedVerse);
});

// ── the seating is asked again on a return to the foreground ──────────────────────────────────
//
// An installed PWA is almost never launched; it is brought back. Resolved once per launch, the
// seating on Sunday in the pew was still Saturday night's: nothing restored, and the whole service
// was saved to the everyday slot (maintainer, 2026-09-21: "when I'm at church on Sunday morning,
// it's not working"). The clock is the page's own `Date`, which Playwright can fix; the seating is
// asked of the engine WITH that date and minute, so the engine itself needs no faking.

const SATURDAY_NIGHT = new Date("2026-09-19T21:00:00"); // local time: a Saturday
const SUNDAY_IN_THE_PEW = new Date("2026-09-20T10:20:00"); // ten minutes before a 10:30 service
const CHURCH_AT = 10 * 60 + 30;

/** Come back to the foreground: the event the app listens for, fired by hand. A headless page is
 *  already "visible", so the listener's own check passes. */
const resume = (page: Page) =>
  page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));

// Can fail: without the foreground listener the slot never changes after boot, so the subtitle
// stays on Genesis 5 and the Psalms expectation times out.
test("a return to the foreground in a new seating reopens that seating's place", async ({ page }) => {
  await page.clock.setFixedTime(SATURDAY_NIGHT);
  await boot(page);
  expect(await page.evaluate(() => (window as any).__plumbline.slot)).toBe("other");
  await page.evaluate((svc) => {
    const s = (window as any).__plumbline;
    s.config.sundayService = svc;
    // Last Sunday's place, planted: the reader has not been there this session.
    s.config.slots = { ...(s.config.slots ?? {}), "sunday-morning": { book: "Ps", chapter: 23 } };
    s.navigate(0, "Gen", 5);
  }, CHURCH_AT);
  await expect(page.locator(".subtitle")).toHaveText("Genesis 5", { timeout: 30_000 });
  // Putting the phone down: the hide flush files Saturday's place under Saturday's seating.
  await page.evaluate(() => (window as any).__plumbline.flushConfig());

  await page.clock.setFixedTime(SUNDAY_IN_THE_PEW);
  await resume(page);
  await expect(page.locator(".subtitle")).toHaveText("Psalms 23", { timeout: 30_000 });
  expect(await page.evaluate(() => (window as any).__plumbline.slot)).toBe("sunday-morning");
  // Saturday's place is still Saturday's: the restore reads the new seating and does not rewrite
  // the old one.
  await page.evaluate(() => (window as any).__plumbline.flushConfig());
  expect(await page.evaluate(() => (window as any).__plumbline.config.slots)).toMatchObject({
    other: { book: "Gen", chapter: 5 },
    "sunday-morning": { book: "Ps", chapter: 23 },
  });
});

// Can fail: without the write-side re-ask in saveConfig, the slot is still "other" when the
// foreground asks, the answer differs, and the planted Psalm 23 is restored over Romans 8.
test("a window that opens while the reader is here moves the seating, not the reader", async ({ page }) => {
  await page.clock.setFixedTime(SATURDAY_NIGHT);
  await boot(page);
  await page.evaluate((svc) => {
    const s = (window as any).__plumbline;
    s.config.sundayService = svc;
    s.config.slots = { ...(s.config.slots ?? {}), "sunday-morning": { book: "Ps", chapter: 23 } };
  }, CHURCH_AT);

  // The window opens under a page that stays in the foreground: the reader turns to the sermon's
  // passage at 10:20 with the app already open. The save that navigation makes asks the seating
  // first, so the slot moves with it.
  await page.clock.setFixedTime(SUNDAY_IN_THE_PEW);
  await page.evaluate(() => (window as any).__plumbline.navigate(0, "Rom", 8));
  await expect(page.locator(".subtitle")).toHaveText("Romans 8", { timeout: 30_000 });
  await expect.poll(() => page.evaluate(() => (window as any).__plumbline.slot)).toBe("sunday-morning");

  // A lock and unlock mid-sermon: the seating is unchanged, so nothing is restored. The answer
  // is a few ms away; the wait is for the negative, which has no event to hang on.
  await resume(page);
  await page.waitForTimeout(500);
  await expect(page.locator(".subtitle")).toHaveText("Romans 8");
  await page.evaluate(() => (window as any).__plumbline.flushConfig());
  expect(
    await page.evaluate(() => (window as any).__plumbline.config.slots["sunday-morning"]),
  ).toMatchObject({ book: "Rom", chapter: 8 });
});

// ── what the seating DOES, driven by the clock rather than by setting `slot` by hand ───────────
//
// The two tests above prove the seating moves. These prove the things that hang off it — the
// Sunday verse numbers and the bar's service mark — follow a real clock through the app's own
// paths, because that is the half that shipped untested: reader-typography.spec.ts assigns
// `slot` directly, so it passes whether or not anything ever asks what time it is (maintainer,
// 2026-11-29: "today at church my time-sensitive verse numbers didn't work").

/** Verse numbers and words in the last painted frame, off the production paint probe. */
const paintedFrame = (page: Page): Promise<{ numbers: number; words: number }> =>
  page.evaluate(() => {
    const items = (window as any).__plumblinePaint?.items?.deref?.() ?? [];
    return {
      numbers: items.filter((i: any) => i.kind === "verseNumber").length,
      words: items.filter((i: any) => i.kind === "word").length,
    };
  });
const numbersPainted = async (page: Page): Promise<number> => (await paintedFrame(page)).numbers;
const slotNow = (page: Page): Promise<string> => page.evaluate(() => (window as any).__plumbline.slot);
const mark = (page: Page) => page.locator("header .seating");

/** Numbers off, except in the Sunday service; church at 10:30. */
const sundayNumbersOnly = (page: Page) =>
  page.evaluate((svc) => {
    const s = (window as any).__plumbline;
    s.config.sundayService = svc;
    s.config.verseNumbers = false;
    s.config.verseNumbersSunday = true;
    s.saveConfig();
  }, CHURCH_AT);

// Can fail: nothing below taps, saves, or leaves and returns, so the only thing that can ask the
// time again is the app's own once-a-minute ask. Without it the seating is still "other" after
// the clock passes 10:00 and the first poll times out. The clock is INSTALLED, not fixed, so the
// page's timers run on it and `fastForward` fires the due ones.
test("a service that starts and ends under an open app turns the Sunday numbers and the mark on and off", async ({ page }) => {
  await page.clock.install({ time: new Date("2026-09-20T09:40:00") }); // a Sunday, before the 10:00 lead
  await boot(page);
  await expect.poll(async () => (await paintedFrame(page)).words, { timeout: 90_000 }).toBeGreaterThan(20);
  await sundayNumbersOnly(page);
  await expect.poll(() => numbersPainted(page), { timeout: 15_000 }).toBe(0);
  expect(await slotNow(page)).toBe("other");
  await expect(mark(page)).toHaveCount(0);

  // 10:05: inside the half hour before a 10:30 service.
  await page.clock.fastForward(25 * 60_000);
  await expect.poll(() => slotNow(page), { timeout: 15_000 }).toBe("sunday-morning");
  await expect.poll(() => numbersPainted(page), { timeout: 15_000 }).toBeGreaterThan(0);
  await expect(mark(page)).toHaveAttribute("data-seating", "sunday-morning");
  await expect(mark(page)).toHaveAccessibleName("Sunday morning");

  // 12:15: the late service, still inside 10:30 + 3 h. Fails against the 90-minute window, which
  // had closed at noon.
  await page.clock.fastForward(130 * 60_000);
  // A negative has no event to wait on: give the minute's ask time to land (it is a few ms), so
  // this reads the seating AFTER 12:15 was asked about and not the one left over from 10:05.
  await page.waitForTimeout(500);
  expect(await slotNow(page)).toBe("sunday-morning");
  expect(await numbersPainted(page)).toBeGreaterThan(0);

  // 13:35: past 10:30 + 3 h. The numbers go again and the mark names the afternoon.
  await page.clock.fastForward(80 * 60_000);
  await expect.poll(() => slotNow(page), { timeout: 15_000 }).toBe("sunday-evening");
  await expect.poll(() => numbersPainted(page), { timeout: 15_000 }).toBe(0);
  await expect(mark(page)).toHaveAttribute("data-seating", "sunday-evening");
});

// Can fail four ways: a boot that does not honour the stored service time leaves the seating
// "other" at 10:20 (before-noon would need no service time, so the Saturday half pins that the
// rule in force is the window); a reader that ignored the seating paints no numbers; a mark that
// still opened History on a tap fails the History count; and a switch that hid only the mark
// leaves the seating "sunday-morning" and the numbers painted at the end.
test("opening the app in the service shows the numbers and the mark, a tap explains it, and detection can be turned off", async ({ page }) => {
  await page.clock.setFixedTime(SATURDAY_NIGHT);
  await boot(page);
  await expect.poll(async () => (await paintedFrame(page)).words, { timeout: 90_000 }).toBeGreaterThan(20);
  await sundayNumbersOnly(page);
  await expect.poll(() => numbersPainted(page), { timeout: 15_000 }).toBe(0);
  await expect(mark(page)).toHaveCount(0);
  // The settings have to be on disk before the reload: flushConfig only queues the save.
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    s.flushConfig();
    await s.rpc.flush();
  });

  await page.clock.setFixedTime(SUNDAY_IN_THE_PEW);
  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect.poll(() => slotNow(page), { timeout: 30_000 }).toBe("sunday-morning");
  await expect.poll(() => numbersPainted(page), { timeout: 30_000 }).toBeGreaterThan(0);
  await expect(mark(page)).toHaveAttribute("data-seating", "sunday-morning");

  // A tap says why the mark is there and how to remove it. It opens nothing.
  await mark(page).click();
  await expect(page.locator(".toast.brief")).toHaveText("Service detected: Sunday morning. Double tap the icon to remove it.");
  await expect(mark(page)).toHaveCount(1);
  await expect(page.locator('[data-surface="history"]')).toHaveCount(0);

  // Detection is an Advanced setting, on by default. Off, this is an ordinary hour: no named
  // seating, so no mark and no Sunday numbers — at once, with no reload.
  await page.getByLabel("Menu").click();
  await page.getByRole("button", { name: "Settings" }).click();
  const advanced = page.locator('[data-surface="settings"] details.advanced');
  if (!(await advanced.evaluate((d) => (d as HTMLDetailsElement).open))) await advanced.locator("> summary").click();
  const detection = page.locator('[data-setting="serviceDetection"]');
  await expect(detection).toBeChecked();
  await detection.uncheck();
  await page.keyboard.press("Escape");
  await expect.poll(() => slotNow(page), { timeout: 15_000 }).toBe("other");
  await expect(mark(page)).toHaveCount(0);
  await expect.poll(() => numbersPainted(page), { timeout: 15_000 }).toBe(0);

  // And it stays off: the choice is on disk, so the next open in the pew is ordinary too.
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    s.flushConfig();
    await s.rpc.flush();
  });
  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect.poll(async () => (await paintedFrame(page)).words, { timeout: 90_000 }).toBeGreaterThan(20);
  expect(await slotNow(page)).toBe("other");
  await expect(mark(page)).toHaveCount(0);
});

// The service window runs three and a half hours and the mark had no way out but turning detection
// off for good. A double tap removes the service for this window only.
//
// Can fail three ways: a mark that only explains itself is still there after the double tap; a
// removal held in memory alone comes back on the reload, which asks the engine again at the same
// 10:20; and a removal that is really the Advanced switch leaves next Sunday without a mark.
test("a double tap on the mark removes the service for this window, and next Sunday has it again", async ({ page }) => {
  await page.clock.setFixedTime(SATURDAY_NIGHT);
  await boot(page);
  await sundayNumbersOnly(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    s.flushConfig();
    await s.rpc.flush();
  });

  await page.clock.setFixedTime(SUNDAY_IN_THE_PEW);
  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(mark(page)).toHaveAttribute("data-seating", "sunday-morning", { timeout: 30_000 });

  await mark(page).dblclick();
  await expect(page.locator(".toast.brief")).toHaveText("Service removed");
  await expect(mark(page)).toHaveCount(0);
  expect(await slotNow(page)).toBe("other");
  expect(await page.evaluate(() => (window as any).__plumbline.config.serviceDetectionOff)).not.toBe(true);

  // The same service, asked about again by a fresh boot: still removed.
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    s.flushConfig();
    await s.rpc.flush();
  });
  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  // A negative has no event to wait on: give boot's ask time to land.
  await page.waitForTimeout(1000);
  expect(await slotNow(page)).toBe("other");
  await expect(mark(page)).toHaveCount(0);

  // A week on, the service is detected as usual.
  await page.clock.setFixedTime(new Date("2026-09-27T10:20:00"));
  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(mark(page)).toHaveAttribute("data-seating", "sunday-morning", { timeout: 30_000 });
});
