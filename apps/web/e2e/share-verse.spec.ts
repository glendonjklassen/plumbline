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

async function recordShares(page: Page): Promise<void> {
  await page.addInitScript(() => {
    (window as any).__shared = [];
    Object.defineProperty(navigator, "share", {
      configurable: true,
      value: async (data: unknown) => void (window as any).__shared.push(data),
    });
  });
}

async function noShareSheet(page: Page): Promise<void> {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "share", { configurable: true, value: undefined });
  });
}

async function openVerseMenu(page: Page, refKey: string): Promise<void> {
  await page.evaluate((ref) => {
    (window as any).__plumbline.contextMenu = { x: 40, y: 180, refKey: ref };
  }, refKey);
  await expect(page.locator(".menu .ref")).toHaveText(SHOWN);
}

async function clickShareLink(page: Page): Promise<void> {
  const button = page.locator(".menu").getByRole("button", { name: "Share link" });
  await expect(button, "the verse menu gives a reader no way to send the verse").toBeVisible({ timeout: 15_000 });
  await button.click({ timeout: 20_000 });
  await expect(page.locator(".menu")).toHaveCount(0);
}

const REF = "Isa 53:5";
const SHOWN = "Isaiah 53:5";

test("the verse menu shares a link, and that link opens the reader at that verse", async ({ page }) => {
  await recordShares(page);
  await boot(page);
  expect(await page.evaluate(() => typeof navigator.share), "the share stub did not take").toBe("function");

  await openVerseMenu(page, REF);
  await clickShareLink(page);

  const shared: { title?: string; url?: string }[] = await page.evaluate(() => (window as any).__shared);
  expect(shared, "the platform share sheet was never handed anything").toHaveLength(1);
  expect(shared[0].title, "the share should name the verse, whatever the target does with a url").toContain(SHOWN);

  const url = new URL(shared[0].url!);
  expect(url.search, "a display name must not reach the wire").not.toContain("Isaiah");
  expect(
    url.origin + url.pathname,
    "the link must point at the hosted PWA — a relative link is no link to anyone else",
  ).toBe("https://plumblinebible.org/");
  expect(url.searchParams.get("at"), "?at= must carry the refKey whole, in the frozen compact form").toBe(REF);
  expect(url.searchParams.get("start"), "an ordinary verse share is not a Present card").toBeNull();

  await boot(page, `/${url.search}`);
  await expect
    .poll(() => where(page), { message: `the shared link did not open at ${REF}`, timeout: 20_000 })
    .toEqual({ book: "Isa", chapter: 53, verse: 5 });
});

test("a shared verse carries the reader's church to whoever opens it", async ({ page, browser }) => {
  await recordShares(page);
  await boot(page);
  await page.evaluate(() =>
    (window as any).__plumbline.setChurch({
      name: "Grace Bible Church",
      service: 600,
      url: "https://example.org",
    }),
  );

  await openVerseMenu(page, REF);
  await clickShareLink(page);
  const url = new URL(await page.evaluate(() => (window as any).__shared[0].url));

  expect(url.searchParams.get("church"), "the reader's church did not ride the shared verse").toBe(
    "Grace Bible Church",
  );
  expect(url.searchParams.get("churchService"), "when they meet was dropped from the link").toBe("600");
  expect(url.searchParams.get("churchUrl"), "the church's own link was dropped from the link").toBe(
    "https://example.org",
  );
  expect(url.searchParams.get("at"), "?at= must carry the refKey whole, in the frozen compact form").toBe(REF);

  const context = await browser.newContext();
  try {
    const guest = await context.newPage();
    await boot(guest, `/${url.search}`);
    const got = await guest.evaluate(() => (window as any).__plumbline.church);
    expect(got.name, "the church did not ride the link to the person who opened it").toBe("Grace Bible Church");
    expect(got.service).toBe(600);
    await expect
      .poll(() => where(guest), { message: `the shared link did not open at ${REF}`, timeout: 20_000 })
      .toEqual({ book: "Isa", chapter: 53, verse: 5 });
  } finally {
    await context.close();
  }
});

test("with no share sheet, Share link copies the link and says so", async ({ page }) => {
  await noShareSheet(page);
  await boot(page);
  expect(await page.evaluate(() => typeof navigator.share), "this test needs a device with no share sheet").toBe(
    "undefined",
  );
  await page.evaluate(() => {
    (window as any).__copied = [];
    navigator.clipboard.writeText = async (t: string) => void (window as any).__copied.push(t);
  });

  await openVerseMenu(page, REF);
  await clickShareLink(page);

  const copied: string[] = await page.evaluate(() => (window as any).__copied);
  expect(copied, "with no share sheet the link went nowhere at all").toHaveLength(1);
  expect(
    new URL(copied[0]).searchParams.get("at"),
    "?at= must carry the refKey whole, in the frozen compact form",
  ).toBe(REF);

  const toast = page.locator(".toast");
  await expect(toast, "a silent clipboard fallback tells the reader nothing").toBeVisible({ timeout: 5_000 });
  await expect(toast).toContainText(SHOWN);
});
