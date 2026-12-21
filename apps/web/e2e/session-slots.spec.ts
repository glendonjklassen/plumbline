import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1100, height: 800 });
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

const slotOf = (page: Page, date: string, hour: number): Promise<string> =>
  page.evaluate(([d, h]) => (window as any).__plumbline.rpc.static("sessionSlot", d, h), [date, hour] as const);

test("the core decides which seating a moment is, and both shells ask it", async ({ page }) => {
  await boot(page);
  expect(await slotOf(page, "2026-08-16", 9)).toBe("sunday-morning");
  expect(await slotOf(page, "2026-08-16", 11)).toBe("sunday-morning");
  expect(await slotOf(page, "2026-08-16", 12)).toBe("sunday-evening");
  expect(await slotOf(page, "2026-08-19", 19)).toBe("wednesday-evening");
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
  expect(await at("2026-08-16", 9 * 60 + 59, 630)).toBe("other");
  expect(await at("2026-08-16", 10 * 60, 630)).toBe("sunday-morning");
  expect(await at("2026-08-16", 10 * 60 + 30, 630)).toBe("sunday-morning");
  expect(await at("2026-08-16", 11 * 60 + 59, 630)).toBe("sunday-morning");
  expect(await at("2026-08-16", 13 * 60 + 29, 630)).toBe("sunday-morning");
  expect(await at("2026-08-16", 13 * 60 + 30, 630)).toBe("sunday-evening");
  expect(await at("2026-08-16", 13 * 60 + 30, 13 * 60)).toBe("sunday-morning");
  expect(await at("2026-08-16", 9 * 60, -1)).toBe("sunday-morning");
});

test("a passage read now is remembered against this seating", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => (window as any).__plumbline.navigate(0, "Ps", 23));
  await expect(page.locator(".subtitle")).toHaveText("Psalms 23", { timeout: 30_000 });

  const saved = await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.flushConfig();
    return { slot: s.slot, slots: s.config.slots };
  });
  expect(saved.slot).toBeTruthy();
  expect(saved.slots[saved.slot]).toMatchObject({ book: "Ps", chapter: 23 });
});

test("a stored seating is what reopens, over the plain last position", async ({ page }) => {
  await boot(page);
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
    s.restoring = true;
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

test("a reopened seating restores the scroll position, not just the chapter", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => (window as any).__plumbline.navigate(0, "Ps", 119));
  await expect(page.locator(".subtitle")).toHaveText("Psalms 119", { timeout: 30_000 });

  await expect
    .poll(
      () => page.evaluate(() => (window as any).__plumbline.paneVerseGeom[0]?.size ?? 0),
      { timeout: 60_000 },
    )
    .toBeGreaterThan(100);
  await page.evaluate(() => {
    (document.querySelector(".pane .scroll") as HTMLElement).scrollTop = 4000;
  });
  await expect
    .poll(() => page.evaluate(() => (window as any).__plumbline.panes[0].scrollY))
    .toBeGreaterThan(0);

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

const SATURDAY_NIGHT = new Date("2026-09-19T21:00:00");
const SUNDAY_IN_THE_PEW = new Date("2026-09-20T10:20:00");
const CHURCH_AT = 10 * 60 + 30;

const resume = (page: Page) =>
  page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));

test("a return to the foreground in a new seating reopens that seating's place", async ({ page }) => {
  await page.clock.setFixedTime(SATURDAY_NIGHT);
  await boot(page);
  expect(await page.evaluate(() => (window as any).__plumbline.slot)).toBe("other");
  await page.evaluate((svc) => {
    const s = (window as any).__plumbline;
    s.config.sundayService = svc;
    s.config.slots = { ...(s.config.slots ?? {}), "sunday-morning": { book: "Ps", chapter: 23 } };
    s.navigate(0, "Gen", 5);
  }, CHURCH_AT);
  await expect(page.locator(".subtitle")).toHaveText("Genesis 5", { timeout: 30_000 });
  await page.evaluate(() => (window as any).__plumbline.flushConfig());

  await page.clock.setFixedTime(SUNDAY_IN_THE_PEW);
  await resume(page);
  await expect(page.locator(".subtitle")).toHaveText("Psalms 23", { timeout: 30_000 });
  expect(await page.evaluate(() => (window as any).__plumbline.slot)).toBe("sunday-morning");
  await page.evaluate(() => (window as any).__plumbline.flushConfig());
  expect(await page.evaluate(() => (window as any).__plumbline.config.slots)).toMatchObject({
    other: { book: "Gen", chapter: 5 },
    "sunday-morning": { book: "Ps", chapter: 23 },
  });
});

test("a window that opens while the reader is here moves the seating, not the reader", async ({ page }) => {
  await page.clock.setFixedTime(SATURDAY_NIGHT);
  await boot(page);
  await page.evaluate((svc) => {
    const s = (window as any).__plumbline;
    s.config.sundayService = svc;
    s.config.slots = { ...(s.config.slots ?? {}), "sunday-morning": { book: "Ps", chapter: 23 } };
  }, CHURCH_AT);

  await page.clock.setFixedTime(SUNDAY_IN_THE_PEW);
  await page.evaluate(() => (window as any).__plumbline.navigate(0, "Rom", 8));
  await expect(page.locator(".subtitle")).toHaveText("Romans 8", { timeout: 30_000 });
  await expect.poll(() => page.evaluate(() => (window as any).__plumbline.slot)).toBe("sunday-morning");

  await resume(page);
  await page.waitForTimeout(500);
  await expect(page.locator(".subtitle")).toHaveText("Romans 8");
  await page.evaluate(() => (window as any).__plumbline.flushConfig());
  expect(
    await page.evaluate(() => (window as any).__plumbline.config.slots["sunday-morning"]),
  ).toMatchObject({ book: "Rom", chapter: 8 });
});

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

const sundayNumbersOnly = (page: Page) =>
  page.evaluate((svc) => {
    const s = (window as any).__plumbline;
    s.config.sundayService = svc;
    s.config.verseNumbers = false;
    s.config.verseNumbersSunday = true;
    s.saveConfig();
  }, CHURCH_AT);

test("a service that starts and ends under an open app turns the Sunday numbers and the mark on and off", async ({ page }) => {
  await page.clock.install({ time: new Date("2026-09-20T09:40:00") });
  await boot(page);
  await expect.poll(async () => (await paintedFrame(page)).words, { timeout: 90_000 }).toBeGreaterThan(20);
  await sundayNumbersOnly(page);
  await expect.poll(() => numbersPainted(page), { timeout: 15_000 }).toBe(0);
  expect(await slotNow(page)).toBe("other");
  await expect(mark(page)).toHaveCount(0);

  await page.clock.fastForward(25 * 60_000);
  await expect.poll(() => slotNow(page), { timeout: 15_000 }).toBe("sunday-morning");
  await expect.poll(() => numbersPainted(page), { timeout: 15_000 }).toBeGreaterThan(0);
  await expect(mark(page)).toHaveAttribute("data-seating", "sunday-morning");
  await expect(mark(page)).toHaveAccessibleName("Sunday morning");

  await page.clock.fastForward(130 * 60_000);
  await page.waitForTimeout(500);
  expect(await slotNow(page)).toBe("sunday-morning");
  expect(await numbersPainted(page)).toBeGreaterThan(0);

  await page.clock.fastForward(80 * 60_000);
  await expect.poll(() => slotNow(page), { timeout: 15_000 }).toBe("sunday-evening");
  await expect.poll(() => numbersPainted(page), { timeout: 15_000 }).toBe(0);
  await expect(mark(page)).toHaveAttribute("data-seating", "sunday-evening");
});

test("opening the app in the service shows the numbers and the mark, a tap explains it, and detection can be turned off", async ({ page }) => {
  await page.clock.setFixedTime(SATURDAY_NIGHT);
  await boot(page);
  await expect.poll(async () => (await paintedFrame(page)).words, { timeout: 90_000 }).toBeGreaterThan(20);
  await sundayNumbersOnly(page);
  await expect.poll(() => numbersPainted(page), { timeout: 15_000 }).toBe(0);
  await expect(mark(page)).toHaveCount(0);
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

  await mark(page).click();
  await expect(page.locator(".toast.brief")).toHaveText("Service detected: Sunday morning. Double tap the icon to remove it.");
  await expect(mark(page)).toHaveCount(1);
  await expect(page.locator('[data-surface="history"]')).toHaveCount(0);

  await page.getByLabel("Menu").click();
  await page.getByRole("button", { name: "Settings" }).click();
  await page.locator('[data-settings-open="reading"]').click();
  const detection = page.locator('[data-setting="serviceDetection"]');
  await expect(detection).toBeChecked();
  await detection.uncheck();
  await page.keyboard.press("Escape");
  await expect.poll(() => slotNow(page), { timeout: 15_000 }).toBe("other");
  await expect(mark(page)).toHaveCount(0);
  await expect.poll(() => numbersPainted(page), { timeout: 15_000 }).toBe(0);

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

  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    s.flushConfig();
    await s.rpc.flush();
  });
  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await page.waitForTimeout(1000);
  expect(await slotNow(page)).toBe("other");
  await expect(mark(page)).toHaveCount(0);

  await page.clock.setFixedTime(new Date("2026-09-27T10:20:00"));
  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(mark(page)).toHaveAttribute("data-seating", "sunday-morning", { timeout: 30_000 });
});
