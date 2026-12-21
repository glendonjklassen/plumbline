import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page, url = "/"): Promise<void> {
  await page.goto(url);
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

async function reenter(page: Page, url: string): Promise<void> {
  await page.goto("about:blank");
  await page.goto(url);
}

const shellState = (page: Page): Promise<{ screen: string; view: string | null; search: string }> =>
  page.evaluate(() => {
    const s = (window as any).__plumbline;
    return { screen: s?.screen ?? "", view: s?.memorize?.view ?? null, search: location.search };
  });

test("a Review-due shortcut cold-starts into the drill, and consumes its query", async ({ page }) => {
  await boot(page);
  await reenter(page, "/?open=review");

  await expect(page.getByRole("button", { name: "Review due (0)" })).toBeVisible({ timeout: 90_000 });
  expect(await shellState(page)).toEqual({ screen: "memorize", view: "hub", search: "" });
});

test("a Hymnal shortcut cold-starts into the hymnal", async ({ page }) => {
  await boot(page);
  await reenter(page, "/?open=hymnal");

  await expect(page.locator('section[aria-label="Hymnal"]')).toBeVisible({ timeout: 90_000 });
  expect((await shellState(page)).search, "the shortcut query must not survive into the address bar").toBe("");
});

test("an ?open value the app does not route falls through to the reader", async ({ page }) => {
  await boot(page);
  await reenter(page, "/?open=constellation");

  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  expect((await shellState(page)).screen).toBe("read");
});

test("the installed icon's badge is the due-card count", async ({ page }) => {
  await page.addInitScript(() => {
    const calls: (number | "clear")[] = [];
    (window as any).__badgeCalls = calls;
    Object.defineProperty(navigator, "setAppBadge", {
      configurable: true,
      value: (n: number) => {
        calls.push(n);
        return Promise.resolve();
      },
    });
    Object.defineProperty(navigator, "clearAppBadge", {
      configurable: true,
      value: () => {
        calls.push("clear");
        return Promise.resolve();
      },
    });
  });
  await boot(page);

  await expect
    .poll(() => page.evaluate(() => (window as any).__badgeCalls.at(-1) ?? null), {
      message: "boot never touched the badge — the idle call site is gone",
      timeout: 30_000,
    })
    .toBe("clear");

  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.engine.memoryAdd("John 3:16", new Date().toISOString());
  });
  await expect
    .poll(() => page.evaluate(() => (window as any).__badgeCalls.at(-1) ?? null), {
      message: "a due card never reached the badge — the authored call site is gone",
      timeout: 30_000,
    })
    .toBe(1);

  await page.evaluate(async () => {
    await (window as any).__plumbline.engine.memoryRemove("John 3:16");
  });
  await expect
    .poll(() => page.evaluate(() => (window as any).__badgeCalls.at(-1) ?? null), {
      message: "removing the last due card left the badge standing",
      timeout: 30_000,
    })
    .toBe("clear");
});
