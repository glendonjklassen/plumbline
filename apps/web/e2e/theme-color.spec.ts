import { expect, test } from "@playwright/test";

import { bootDark, chrome, chromeFollows, chromeIsTheme } from "./chrome-helpers";

test("every theme-color tag carries the surface under the bar, on a dark-mode device too", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "dark" });
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });

  const bar = await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.config.theme = "light";
    return (s.chrome.color as string).toLowerCase();
  });
  expect(bar, "the bar takes the header's surface, not the page's paper").toBe("#efeae1");
  await expect
    .poll(() => chrome(page), { message: "a tag the UA may be reading was left stale" })
    .toEqual([bar, bar]);
});

test("Sing paints over the status bar, so the chrome follows it and not the theme", async ({ page }) => {
  await bootDark(page);
  await chromeIsTheme(page);

  await page.locator(".bottom-nav").getByRole("button", { name: "Sing" }).click();
  await page.locator(".content button.row").first().click();
  await page.locator("button.sing").click();
  await expect(page.locator(".sing-host")).toBeVisible();
  await chromeFollows(page, ".sing-host", "light");

  await page.keyboard.press("Escape");
  await expect(page.locator(".sing-host")).toBeHidden();
  await chromeIsTheme(page);
});

test("Present's picker keeps the theme; only the presentation pulls the chrome to sunlight", async ({ page }) => {
  await bootDark(page);

  await page.locator(".bottom-nav").getByRole("button", { name: "Share" }).click();
  await page.locator('[data-present="pick"]').click();
  await expect(page.locator(".present.picking")).toBeVisible();
  await chromeFollows(page, ".present", "dark");

  await page.locator(".present .pick").first().click();
  await expect(page.locator(".present.picking")).toBeHidden();
  await chromeFollows(page, ".present", "light");

  await page.locator(".present .close").click();
  await expect(page.locator(".present.picking")).toBeVisible();
  await chromeFollows(page, ".present", "dark");
});

for (const scheme of ["light", "dark"] as const) {
  test(`a home that never chose a theme follows a ${scheme} device`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.goto("/");
    await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
    const seen = await page.evaluate(() => {
      const s = (window as any).__plumbline;
      return { choice: s.themeChoice as string, dark: s.chrome.dark as boolean };
    });
    expect(seen).toEqual({ choice: "system", dark: scheme === "dark" });
  });
}
