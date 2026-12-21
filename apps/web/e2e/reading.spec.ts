import { expect, test, type Page } from "@playwright/test";
import { settleBackground } from "./settle";

async function boot(page: Page): Promise<void> {
  await page.addInitScript(() => {
    try {
      if (!localStorage.getItem("plumbline:themeChoice")) localStorage.setItem("plumbline:themeChoice", "light");
    } catch {
    }
  });
  await page.goto("/");
  await expect(page).toHaveTitle("Plumbline Bible");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

async function openChapterGrid(page: Page, bookName: string): Promise<void> {
  await page.evaluate(() => {
    (window as any).__plumbline.bookNavFor = 0;
  });
  const otBooks = new Set(["Genesis", "Exodus", "Psalms", "Isaiah", "Malachi"]);
  await page.locator(`.dialog [data-testament="${otBooks.has(bookName) ? "ot" : "nt"}"]`).click();
  const book = page.getByRole("button", { name: bookName, exact: true });
  await expect(book).toBeVisible({ timeout: 15_000 });
  await book.click();
  await expect(page.locator(".grid.nums button").first()).toBeVisible();
}

function chapterTile(page: Page, n: number) {
  return page.locator(".grid.nums button").nth(n - 1);
}

const GOLD = "201, 162, 39";
const SAGE = "111, 143, 106";

async function expectHue(page: Page, n: number, rgb: string): Promise<void> {
  await expect(chapterTile(page, n)).toHaveAttribute("style", new RegExp(rgb.replace(/ /g, "\\s*")));
}

async function waitForPersist(page: Page): Promise<void> {
  await expect
    .poll(
      () =>
        page.evaluate(async () => {
          const db = await new Promise<IDBDatabase>((res, rej) => {
            const r = indexedDB.open("plumbline", 1);
            r.onsuccess = () => res(r.result);
            r.onerror = () => rej(r.error);
          });
          const keys = await new Promise<IDBValidKey[]>((res) => {
            const q = db.transaction("user").objectStore("user").getAllKeys();
            q.onsuccess = () => res(q.result);
            q.onerror = () => res([]);
          });
          db.close();
          return keys.some((k) => String(k).startsWith("reading/"));
        }),
      { timeout: 20_000, message: "the reading store should reach IndexedDB" },
    )
    .toBe(true);
}

test("an unread canon invites, and a chapter marked read is tinted and titled", async ({ page }) => {
  await boot(page);

  await openChapterGrid(page, "Genesis");
  await expectHue(page, 1, GOLD);
  const before = await chapterTile(page, 1).getAttribute("style");
  expect(before, "unread must invite immediately").toContain("box-shadow");
  await expect(chapterTile(page, 1)).toHaveAttribute("title", /not read yet/);

  const stale = new Date();
  stale.setUTCFullYear(stale.getUTCFullYear() - 2);
  const staleDay = stale.toISOString().slice(0, 10);
  const err = await page.evaluate(
    (d) => (window as any).__plumbline.author("readingMarkRead", "Gen", 1, d),
    staleDay,
  );
  expect(err, "markRead should succeed").toBeNull();

  await page.evaluate(() => {
    (window as any).__plumbline.bookNavFor = null;
  });
  await openChapterGrid(page, "Genesis");

  await expect(chapterTile(page, 1)).toHaveAttribute("title", /read through, last .* years? ago/);
  await expectHue(page, 1, SAGE);
  const after = await chapterTile(page, 1).getAttribute("style");
  expect(after, "two years untouched must bloom").toContain("box-shadow");

  await expectHue(page, 2, GOLD);
  await expect(chapterTile(page, 2)).toHaveAttribute("title", /not read yet/);
});

test("reading time is credited, and only with both scroll and dwell", async ({ page }) => {
  await boot(page);

  const flipped = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    return s.rpc.call("readingRecord", "Gen", 2, 25, 0, new Date().toISOString());
  });
  expect(flipped.pct, "scrolling with no dwell must credit nothing").toBe(0);
  expect(flipped.completed).toBe(false);

  const parked = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    return s.rpc.call("readingRecord", "Gen", 3, 1, 3600, new Date().toISOString());
  });
  expect(parked.completed, "an hour on verse 1 is not a read chapter").toBe(false);
  expect(parked.pct).toBeGreaterThan(0);
  expect(parked.pct).toBeLessThan(0.2);

  const read = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    return s.rpc.call("readingRecord", "Gen", 4, 999, 3600, new Date().toISOString());
  });
  expect(read.completed, "scrolled through with ample dwell must complete").toBe(true);
  expect(read.pct).toBe(1);

  await openChapterGrid(page, "Genesis");
  await expect(chapterTile(page, 4)).toHaveAttribute("title", /read through, last today/);
  await expectHue(page, 4, SAGE);
  const style = await chapterTile(page, 4).getAttribute("style");
  expect(style, "read today must not bloom").not.toContain("box-shadow");
});

test("finishing a chapter updates the map without a relaunch", async ({ page }) => {
  await boot(page);
  await settleBackground(page);

  const cachedGen1 = () =>
    page.evaluate(() => {
      const s = (window as any).__plumbline;
      const d = new Date();
      const stamp = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
      const r = s.q("readingChapters", "Gen", stamp);
      return r?.chapters?.find((c: any) => c.chapter === 1) ?? null;
    });

  await openChapterGrid(page, "Genesis");
  await expect(chapterTile(page, 1)).toHaveAttribute("title", /not read yet/);
  await page.evaluate(() => ((window as any).__plumbline.bookNavFor = null));
  expect((await cachedGen1())?.standing, "primed as unread").toBe("unread");

  const done = await page.evaluate(() =>
    (window as any).__plumbline.rpc.call("readingRecord", "Gen", 1, 999, 3600, new Date().toISOString()),
  );
  expect(done.completed, "the chapter should have completed").toBe(true);

  await expect
    .poll(async () => (await cachedGen1())?.standing, {
      timeout: 15_000,
      message: "the map should know the chapter was finished, in this session",
    })
    .toBe("read");

  await openChapterGrid(page, "Genesis");
  await expect(chapterTile(page, 1)).toHaveAttribute("title", /read through, last today/);
  await expectHue(page, 1, SAGE);
});

test("invalidateOnly drops only what it is told to", async ({ page }) => {
  await boot(page);
  await settleBackground(page);

  const state = () =>
    page.evaluate(() => {
      const s = (window as any).__plumbline;
      const stamp = ((d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`)(new Date());
      return {
        reading: s.q("readingChapters", "Gen", stamp) !== null,
        threads: s.q("threads") !== null,
      };
    });

  await expect.poll(async () => (await state()).reading, { timeout: 20_000 }).toBe(true);
  await expect.poll(async () => (await state()).threads, { timeout: 20_000 }).toBe(true);

  const after = await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.invalidateOnly("readingBooks", "readingChapters");
    const stamp = ((d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`)(new Date());
    return {
      reading: s.q("readingChapters", "Gen", stamp) !== null,
      threads: s.q("threads") !== null,
    };
  });
  expect(after.reading, "the reading map is dropped and will refetch").toBe(false);
  expect(after.threads, "everything else is left alone").toBe(true);
});

test("the reading map survives a relaunch and rides in the backup", async ({ page }) => {
  await boot(page);

  const day = "2026-03-09";
  const markErr = await page.evaluate(
    (d) => (window as any).__plumbline.author("readingMarkRead", "Exod", 3, d),
    day,
  );
  expect(markErr, "markRead should succeed").toBeNull();

  await waitForPersist(page);
  await page.reload();
  await boot(page);
  const chapters = await page.evaluate(() =>
    (window as any).__plumbline.rpc.call("readingChapters", "Exod", new Date().toISOString()),
  );
  const ch3 = chapters.chapters.find((c: any) => c.chapter === 3);
  expect(ch3.lastRead, "a logged read must outlive the tab").toBe(day);
  expect(ch3.standing).toBe("read");

  const paths = await page.evaluate(async () =>
    [...(await (window as any).__plumbline.rpc.exportUserData())].map(([p]: [string]) => p),
  );
  expect(paths.some((p: string) => p.startsWith("reading/"))).toBe(true);
});

test("navigating to a verse scrolls it into view, not just the chapter", async ({ page }) => {
  await boot(page);
  const scrollTop = () =>
    page.locator(".pane .scroll").first().evaluate((el) => (el as HTMLElement).scrollTop);

  await page.evaluate(() => (window as any).__plumbline.navigate(0, "Ps", 119, 170));
  await expect
    .poll(() => page.evaluate(() => (window as any).__plumbline.panes[0].targetVerse))
    .toBe(170);
  await expect.poll(scrollTop, "a late verse must scroll the pane down").toBeGreaterThan(400);

  await page.evaluate(() => (window as any).__plumbline.navigate(0, "Ps", 119, 1));
  await expect.poll(scrollTop, "verse 1 sits at the top of the chapter").toBeLessThan(40);
});

test("a long chapter left open at its end is not read through", async ({ page }) => {
  await boot(page);
  await settleBackground(page);
  const onScreen = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    s.navigate(0, "Ps", 119);
    for (let i = 0; i < 200 && !(s.panes[0].book === "Ps" && s.panes[0].onScreen?.last); i++)
      await new Promise((r) => setTimeout(r, 50));
    const box = document.querySelector(".pane .scroll, .pane [data-scroll]") as HTMLElement | null;
    const scroller =
      box ?? ([...document.querySelectorAll(".pane *")].find((e) => e.scrollHeight > e.clientHeight + 200) as HTMLElement);
    scroller.scrollTop = scroller.scrollHeight;
    for (let i = 0; i < 200 && s.panes[0].onScreen?.last !== 176; i++) await new Promise((r) => setTimeout(r, 50));
    return { ...s.panes[0].onScreen };
  });
  expect(onScreen.last, "the pane reports the last verse on screen").toBe(176);
  expect(onScreen.first, "and the first, which is far from verse 1").toBeGreaterThan(100);

  const out = await page.evaluate(async (v) => {
    const s = (window as any).__plumbline;
    const t0 = Date.now();
    let completed = false;
    for (let i = 0; i < 260; i++) {
      const r = await s.rpc.call("readingTick", "Ps", 119, v.last, 1, true, new Date(t0 + i * 1000).toISOString(), v.first);
      completed ||= !!r?.completed;
    }
    await s.rpc.call("readingTick", null, 0, 0, 0, false, new Date(t0 + 261_000).toISOString());
    const chapters = await s.rpc.call("readingChapters", "Ps", new Date().toISOString());
    return { completed, pct: (chapters.chapters ?? chapters).find((c: any) => c.chapter === 119).pct };
  }, onScreen);
  expect(out.completed, "the last screen is not the chapter").toBe(false);
  expect(out.pct).toBeGreaterThan(0);
  expect(out.pct).toBeLessThan(0.5);
});
