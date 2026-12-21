import { expect, test, type Page } from "@playwright/test";

const DESKTOP = { width: 1100, height: 800 };

async function boot(page: Page): Promise<void> {
  await page.setViewportSize(DESKTOP);
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

async function openAdvanced(page: Page): Promise<void> {
  await page.getByLabel("Menu").click();
  await page.getByRole("button", { name: "Settings" }).click();
  await page.locator('[data-settings-open="reading"]').click();
}

async function painted(page: Page): Promise<{ numbers: number; words: number; firstWordX: number }> {
  return await page.evaluate(() => {
    const items = (window as any).__plumblinePaint?.items?.deref?.() ?? [];
    const words = items.filter((i: any) => i.kind === "word");
    return {
      numbers: items.filter((i: any) => i.kind === "verseNumber").length,
      words: words.length,
      firstWordX: words.length ? words[0].x : -1,
    };
  });
}

async function settleConfigWrite(page: Page): Promise<void> {
  await page.waitForTimeout(400);
  await page.evaluate(async () => {
    await (window as any).__plumbline.rpc.static("routeLink", "go:John:3:16");
  });
}

async function paintedPage(page: Page): Promise<{ numbers: number; words: number; firstWordX: number }> {
  await expect.poll(async () => (await painted(page)).words, { timeout: 90_000 }).toBeGreaterThan(20);
  return painted(page);
}

test("verse numbers off removes them AND reclaims the space they held", async ({ page }) => {
  await boot(page);

  const before = await paintedPage(page);
  expect(before.numbers, "the shipped reader paints verse numbers").toBeGreaterThan(0);

  await openAdvanced(page);
  await page.getByRole("checkbox", { name: /^Verse numbers(?! on Sunday)/ }).uncheck();
  await page.keyboard.press("Escape");

  await expect
    .poll(async () => (await painted(page)).numbers, { timeout: 15_000 })
    .toBe(0);

  const after = await painted(page);
  expect(after.words).toBe(before.words);
  expect(after.firstWordX).toBeLessThan(before.firstWordX);
  expect(after.firstWordX).toBe(0);

  await openAdvanced(page);
  await page.getByRole("checkbox", { name: /^Verse numbers(?! on Sunday)/ }).check();
  await page.keyboard.press("Escape");
  await expect
    .poll(async () => (await painted(page)).numbers, { timeout: 15_000 })
    .toBe(before.numbers);
});

test("verse numbers come back for the Sunday morning seating when asked, and only then", async ({ page }) => {
  await boot(page);
  const before = await paintedPage(page);

  await openAdvanced(page);
  const sunday = page.locator('[data-setting="verseNumbersSunday"]');
  await expect(sunday, "nothing to do while the numbers are on").toBeDisabled();
  await page.getByRole("checkbox", { name: /^Verse numbers(?! on Sunday)/ }).uncheck();
  await sunday.check();
  await page.keyboard.press("Escape");
  await settleConfigWrite(page);

  await page.evaluate(() => ((window as any).__plumbline.slot = "other"));
  await expect.poll(async () => (await painted(page)).numbers, { timeout: 15_000 }).toBe(0);

  await page.evaluate(() => ((window as any).__plumbline.slot = "sunday-morning"));
  await expect.poll(async () => (await painted(page)).numbers, { timeout: 15_000 }).toBe(before.numbers);

  await page.evaluate(() => ((window as any).__plumbline.slot = "sunday-evening"));
  await expect.poll(async () => (await painted(page)).numbers, { timeout: 15_000 }).toBe(0);
});

test("supplied-word italics off changes the painted page, and leaves the layout alone", async ({ page }) => {
  await boot(page);

  await paintedPage(page);
  const addedWords = await page.evaluate(() => {
    const items = (window as any).__plumblinePaint?.items?.deref?.() ?? [];
    return items.filter((i: any) => i.kind === "word" && i.flags & 1).length;
  });
  expect(addedWords, "the opening chapter must contain KJV italics for this to mean anything").toBeGreaterThan(0);

  const canvas = page.locator(".pane canvas").first();
  const before = await canvas.screenshot();
  const geometryBefore = await paintedPage(page);

  await openAdvanced(page);
  await page.getByRole("checkbox", { name: "Italicize supplied words" }).uncheck();
  await page.keyboard.press("Escape");

  await expect
    .poll(async () => (await canvas.screenshot()).equals(before), { timeout: 15_000 })
    .toBe(false);

  const geometryAfter = await paintedPage(page);
  expect(geometryAfter).toEqual(geometryBefore);

  await openAdvanced(page);
  await page.getByRole("checkbox", { name: "Italicize supplied words" }).check();
  await page.keyboard.press("Escape");
  await expect
    .poll(async () => (await canvas.screenshot()).equals(before), { timeout: 15_000 })
    .toBe(true);
});

test("both switches survive a reload", async ({ page }) => {
  await boot(page);
  await paintedPage(page);
  await openAdvanced(page);
  await page.getByRole("checkbox", { name: /^Verse numbers(?! on Sunday)/ }).uncheck();
  await page.getByRole("checkbox", { name: "Italicize supplied words" }).uncheck();
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await painted(page)).numbers, { timeout: 15_000 }).toBe(0);
  await settleConfigWrite(page);

  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });

  await paintedPage(page);
  expect((await painted(page)).numbers).toBe(0);
  expect(
    await page.evaluate(() => {
      const c = (window as any).__plumbline.config;
      return [c.verseNumbers, c.addedItalics];
    }),
  ).toEqual([false, false]);
});
