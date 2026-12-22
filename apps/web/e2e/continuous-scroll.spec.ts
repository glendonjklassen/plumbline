import { expect, test, type Page } from "@playwright/test";

const pane = (page: Page) =>
  page.evaluate(() => {
    const p = (window as any).__plumbline.panes[0];
    return { book: p.book as string, chapter: p.chapter as number, scrollY: p.scrollY as number };
  });

async function boot(page: Page): Promise<void> {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(page.locator(".pane .mirror p").first()).toBeAttached({ timeout: 30_000 });
}

async function openContinuous(page: Page, book: string, chapter: number): Promise<void> {
  await page.evaluate(
    ({ book, chapter }) => {
      const s = (window as any).__plumbline;
      s.config.continuousScroll = true;
      s.navigate(0, book, chapter);
    },
    { book, chapter },
  );
  await expect.poll(async () => (await pane(page)).chapter).toBe(chapter);
}

test("continuous scroll is off until the reader turns it on", async ({ page }) => {
  await boot(page);
  expect(await page.evaluate(() => (window as any).__plumbline.config.continuousScroll ?? false)).toBe(false);
});

test("a book scrolls on through its chapters, down and up", async ({ page }) => {
  await boot(page);
  await openContinuous(page, "Ps", 117);
  await expect.poll(async () => (await pane(page)).scrollY, "the chapter above is laid in").toBeGreaterThan(0);
  expect((await pane(page)).chapter, "laying in the chapter above does not move the reader").toBe(117);

  const start = (await pane(page)).scrollY;
  await page.evaluate((y) => ((window as any).__plumbline.panes[0].scrollY = y + 700), start);
  await expect.poll(async () => (await pane(page)).chapter).toBe(118);
  expect((await pane(page)).book).toBe("Ps");

  await page.evaluate(() => ((window as any).__plumbline.panes[0].scrollY = 0));
  await expect.poll(async () => (await pane(page)).chapter).toBeLessThan(117);
});

test("each chapter of a continuous book starts with its number", async ({ page }) => {
  await boot(page);
  const numbers = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const cfg = { font: 20, width: 320, lineSpacing: 1.35, versePerLine: false, verseNumbers: true };
    const of = async (chapterLabel: boolean) =>
      (await s.rpc.layout("Ps", 41, { ...cfg, chapterLabel })).items
        .filter((it: any) => it.kind === "verseNumber")
        .slice(0, 2)
        .map((it: any) => it.text as string);
    return { plain: await of(false), labelled: await of(true) };
  });
  expect(numbers.plain).toEqual(["1", "2"]);
  expect(numbers.labelled).toEqual(["41:1", "2"]);
});

test("the end of a continuous book names the next book", async ({ page }) => {
  await boot(page);
  await openContinuous(page, "Obad", 1);
  const end = page.locator('[data-surface="chapter-end"]');
  await expect(end, "the bar waits for the end of the book").toHaveCount(0);
  await page.evaluate(() => ((window as any).__plumbline.panes[0].scrollY = Number.MAX_SAFE_INTEGER));
  await expect(end.locator(".next")).toHaveText("Jonah ›");
  await end.locator(".next").click();
  await expect.poll(async () => (await pane(page)).book).toBe("Jonah");
});
