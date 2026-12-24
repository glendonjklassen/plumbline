import { expect, type Page } from "@playwright/test";

export async function topBar(page: Page): Promise<void> {
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    if (!s.topBarHidden && s.canonStripShown) return;
    if (s.topBarHidden) s.config.hideTopBar = false;
    if (!s.canonStripShown) s.config.canonStrip = true;
    s.flushConfig();
  });
  await expect(page.locator(".frame > header")).toBeVisible();
}

export async function bootDark(page: Page): Promise<void> {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.emulateMedia({ colorScheme: "dark" });
  await page.goto("/");
  await topBar(page);
  await page.evaluate(() => ((window as any).__plumbline.config.theme = "nord"));
  await settled(page);
}

export async function settled(page: Page): Promise<void> {
  await expect
    .poll(() =>
      page.evaluate(() => {
        const s = (window as any).__plumbline;
        const root = document.documentElement;
        return (
          root.style.getPropertyValue("--paneNavBg") === s.palette.paneNavBg &&
          root.style.colorScheme === (s.chrome.dark ? "dark" : "light")
        );
      }),
    )
    .toBe(true);
}

export const chrome = (page: Page) =>
  page.evaluate(() =>
    [...document.querySelectorAll('meta[name="theme-color"]')].map((m) =>
      (m.getAttribute("content") ?? "").toLowerCase(),
    ),
  );

export const paintedUnderTheBar = (page: Page, sel: string) =>
  page.evaluate((q) => {
    const [r, g, b] = getComputedStyle(document.querySelector(q)!)
      .backgroundColor.match(/\d+/g)!
      .map(Number);
    return "#" + [r, g, b].map((n) => n.toString(16).padStart(2, "0")).join("");
  }, sel);

export const chromeState = (page: Page) =>
  page.evaluate(() => ({
    tags: [...document.querySelectorAll('meta[name="theme-color"]')].map((m) =>
      (m.getAttribute("content") ?? "").toLowerCase(),
    ),
    scheme: document.documentElement.style.colorScheme,
  }));

export async function chromeFollows(page: Page, sel: string, scheme: "light" | "dark"): Promise<void> {
  const painted = await paintedUnderTheBar(page, sel);
  await expect
    .poll(() => chromeState(page), {
      message: `the clock is drawn onto ${sel}'s paper, so the tags and the UA controls belong to it too`,
    })
    .toEqual({ tags: [painted, painted], scheme });
}

export const chromeIsTheme = (page: Page) => chromeFollows(page, "header", "dark");
