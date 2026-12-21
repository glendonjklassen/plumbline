import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page, url = "/"): Promise<void> {
  await page.goto(url);
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

async function reboot(page: Page, url: string): Promise<void> {
  await page.goto("about:blank");
  await boot(page, url);
}

async function where(page: Page): Promise<{ book: string; chapter: number; verse: number | null }> {
  return await page.evaluate(() => {
    const p = (window as any).__plumbline.panes[0];
    return { book: p.book, chapter: p.chapter, verse: p.targetVerse };
  });
}

const hashOf = (page: Page): string => new URL(page.url()).hash;

const historyLength = (page: Page): Promise<number> => page.evaluate(() => history.length);

test("the address bar follows the reader from chapter to chapter", async ({ page }) => {
  await boot(page);
  await expect
    .poll(() => hashOf(page), { message: "the chapter the app opened in has no address", timeout: 20_000 })
    .toBe("#/John/3");

  const before = await historyLength(page);
  for (let i = 0; i < 3; i++) await page.keyboard.press("]");
  await expect
    .poll(() => where(page), { message: "the ] key never turned the page", timeout: 20_000 })
    .toMatchObject({ book: "John", chapter: 6 });
  await expect
    .poll(() => hashOf(page), {
      message: "the address stayed behind while the reader moved",
      timeout: 10_000,
    })
    .toBe("#/John/6");

  expect(
    (await historyLength(page)) - before,
    "three chapter turns must not cost three Back presses to leave the app",
  ).toBe(0);

  await page.evaluate(() => (window as any).__plumbline.navigate(0, "1John", 3));
  await expect
    .poll(() => hashOf(page), { message: "a numbered book's address is not its OSIS id", timeout: 20_000 })
    .toBe("#/1John/3");
});

test("an address opens where it points, over the position the reader left", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    s.navigate(0, "Ps", 23);
    s.flushConfig();
    await s.rpc.flush();
  });

  await reboot(page, "/");
  await expect
    .poll(() => where(page), { message: "the session did not restore where it was left", timeout: 20_000 })
    .toMatchObject({ book: "Ps", chapter: 23 });

  await reboot(page, "/#/Rom/8");
  await expect
    .poll(() => where(page), {
      message: "a bookmarked address lost to the restored session",
      timeout: 20_000,
    })
    .toMatchObject({ book: "Rom", chapter: 8 });

  await reboot(page, "/#/Genesis/50");
  await expect
    .poll(() => where(page), { message: "a hand-typed book name opened nothing", timeout: 20_000 })
    .toMatchObject({ book: "Gen", chapter: 50 });

  await reboot(page, "/#/1%20John/3");
  await expect
    .poll(() => where(page), { message: "`#/1 John/3` opened nothing", timeout: 20_000 })
    .toMatchObject({ book: "1John", chapter: 3 });
  expect(hashOf(page), "the app should settle at the canonical address").toBe("#/1John/3");
});

test("the phone Back button closes an open surface instead of leaving the app", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 780 });
  await boot(page);
  await expect.poll(() => hashOf(page), { timeout: 20_000 }).toBe("#/John/3");

  const before = await historyLength(page);
  await page.evaluate(() => ((window as any).__plumbline.panel = { kind: "guide" }));
  await expect(page.locator('[data-surface="study panel"]')).toBeVisible({ timeout: 15_000 });
  await expect
    .poll(() => historyLength(page).then((n) => n - before), {
      message: "opening a surface must push exactly one history entry",
      timeout: 10_000,
    })
    .toBe(1);

  await page.evaluate(() => ((window as any).__stillHere = "yes"));
  await page.goBack({ timeout: 15_000 }).catch(() => {});

  expect(
    await page.evaluate(() => (window as any).__stillHere ?? "the app was left"),
    "Back left the document — the surface had no history entry of its own",
  ).toBe("yes");
  await expect
    .poll(
      () =>
        page.evaluate(() => {
          const s = (window as any).__plumbline;
          return s ? s.panel : "no app";
        }),
      { message: "Back did not close the surface", timeout: 10_000 },
    )
    .toBeNull();
  await expect(page.locator('[data-surface="study panel"]')).toHaveCount(0);
  await expect(page.locator(".pane canvas").first()).toBeVisible();
  expect(hashOf(page)).toBe("#/John/3");
  expect(await where(page)).toMatchObject({ book: "John", chapter: 3 });
});

test("the phone Back button peels one layer at a time, the way Escape does", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 780 });
  await boot(page);
  await expect.poll(() => hashOf(page), { timeout: 20_000 }).toBe("#/John/3");

  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.screen = "explore";
    s.screen = "tags";
    s.menuOpen = true;
  });
  await expect
    .poll(() => page.evaluate(() => (window as any).__plumbline.transientOpen), { timeout: 10_000 })
    .toBe(true);
  await page.evaluate(() => ((window as any).__stillHere = "yes"));

  const layer = () =>
    page.evaluate(() => {
      const s = (window as any).__plumbline;
      return s ? { menu: s.menuOpen, screen: s.screen } : "no app";
    });

  await page.goBack({ timeout: 15_000 }).catch(() => {});
  await expect.poll(layer, { message: "the first press must peel the menu alone", timeout: 10_000 })
    .toEqual({ menu: false, screen: "tags" });

  await page.goBack({ timeout: 15_000 }).catch(() => {});
  await expect.poll(layer, { message: "the second press must return Tags to the hub", timeout: 10_000 })
    .toEqual({ menu: false, screen: "explore" });

  await page.goBack({ timeout: 15_000 }).catch(() => {});
  await expect.poll(layer, { message: "the third press must land on the text", timeout: 10_000 })
    .toEqual({ menu: false, screen: "read" });
  expect(
    await page.evaluate(() => (window as any).__stillHere ?? "the app was left"),
    "three presses must not leave the document",
  ).toBe("yes");
  expect(hashOf(page)).toBe("#/John/3");
});

test("an address the app cannot read still boots to a readable chapter", async ({ page }) => {
  const JUNK = ["#/Nowhere/3", "#/John/0", "#/Ps/151", "#notaroute", "#/%E0%A4%A"];

  await boot(page);
  for (const junk of JUNK) {
    await reboot(page, `/${junk}`);
    await expect
      .poll(() => where(page), { message: `${junk} did not fall back to the reader`, timeout: 20_000 })
      .toMatchObject({ book: "John", chapter: 3 });
    await expect
      .poll(() => hashOf(page), { message: `${junk} was left in the address bar`, timeout: 20_000 })
      .toBe("#/John/3");
  }
});

test("a shared verse still wins over an address left in the same link", async ({ page }) => {
  await boot(page, "/?at=Isa%2053%3A5#/Rom/8");
  await expect
    .poll(() => where(page), { message: "the hash overrode the shared verse", timeout: 20_000 })
    .toEqual({ book: "Isa", chapter: 53, verse: 5 });
  const landed = new URL(page.url());
  expect(landed.search, "a bookmark must not be a link about somebody's church").toBe("");
  expect(landed.hash).toBe("#/Isa/53");
});
