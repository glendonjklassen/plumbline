import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page, url = "/"): Promise<void> {
  await page.goto(url);
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

async function where(page: Page): Promise<{ book: string; chapter: number; verse: number | null }> {
  return await page.evaluate(() => {
    const s = (window as any).__plumbline;
    const p = s.panes[s.activePane];
    return { book: p.book, chapter: p.chapter, verse: p.targetVerse };
  });
}

test("a shared link to a numbered book opens at its verse", async ({ page }) => {
  await boot(page, "/?at=1John+3%3A16");
  await expect(page.locator(".subtitle")).toHaveText("1 John 3", { timeout: 90_000 });
  await expect.poll(() => where(page), { timeout: 15_000 }).toEqual({ book: "1John", chapter: 3, verse: 16 });
});

test("a note on a numbered book opens its verse from the notes browser", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const err = await s.author("userNoteAdd", "2Chr 7:14", "If my people shall humble themselves…", new Date().toISOString());
    if (err) throw new Error(`userNoteAdd: ${err}`);
    s.panel = { kind: "notesBrowser" };
  });
  const ref = page.locator(".nb-ref");
  await expect(ref).toHaveText("2 Chronicles 7:14", { timeout: 90_000 });
  await ref.click();

  await expect(page.locator(".subtitle")).toHaveText("2 Chronicles 7", { timeout: 90_000 });
  await expect.poll(() => where(page), { timeout: 15_000 }).toEqual({ book: "2Chr", chapter: 7, verse: 14 });
});

test("a memorize card on a numbered book opens its verse", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const err = await s.author("memoryAdd", "1Pet 5:7", new Date().toISOString());
    if (err) throw new Error(`memoryAdd: ${err}`);
    s.screen = "memorize";
    s.memorize = { view: "hub" };
  });
  const ref = page.locator(".card .ref");
  await expect(ref).toHaveText("1Pet 5:7", { timeout: 90_000 });
  await ref.click();

  await expect(page.locator(".subtitle")).toHaveText("1 Peter 5", { timeout: 90_000 });
  await expect.poll(() => where(page), { timeout: 15_000 }).toEqual({ book: "1Pet", chapter: 5, verse: 7 });
});
