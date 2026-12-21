import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

const setTheme = (page: Page, theme: string): Promise<void> =>
  page.evaluate((theme) => (window as any).__plumbline.setTheme(theme), theme);
const setGlow = (page: Page, on: boolean): Promise<void> => page.evaluate((on) => (window as any).__plumbline.setGlow(on), on);
const html = (page: Page) => page.locator("html");
const verseGlows = (page: Page): Promise<boolean[]> =>
  page.evaluate(() => {
    const c = (window as any).__plumbline.config;
    return [c.glowTagged === true, c.glowNotesOff !== true, c.glowMemorizedOff !== true];
  });

test("the glow is switched for the theme on screen, and a change of theme puts it back", async ({ page }) => {
  await boot(page);
  await setTheme(page, "nord");
  await expect(html(page)).not.toHaveAttribute("data-glow");
  await setGlow(page, true);
  await expect(html(page)).toHaveAttribute("data-glow");

  for (const theme of ["phosphor", "synthwave", "revelation"]) {
    await setTheme(page, theme);
    await expect(html(page), theme).toHaveAttribute("data-glow");
    expect(await verseGlows(page), theme).toEqual([true, true, true]);
  }
  await setGlow(page, false);
  await expect(html(page)).not.toHaveAttribute("data-glow");
  await setTheme(page, "nord");
  await expect(html(page)).not.toHaveAttribute("data-glow");
  expect(await verseGlows(page)).toEqual([false, true, true]);
  await page.evaluate(() => ((window as any).__plumbline.config.glowTagged = true));
  await setTheme(page, "nord");
  expect(await verseGlows(page)).toEqual([true, true, true]);
  await setTheme(page, "lagoon");
  expect(await verseGlows(page)).toEqual([false, true, true]);
  await setTheme(page, "revelation");
  await expect(html(page)).toHaveAttribute("data-glow");
  expect(await verseGlows(page)).toEqual([true, true, true]);

  await setTheme(page, "nord-light");
  await setGlow(page, true);
  await expect(html(page)).not.toHaveAttribute("data-glow");

  await setTheme(page, "nord");
  await setGlow(page, true);
  await expect(html(page)).toHaveAttribute("data-glow");
  await expect
    .poll(async () => ((await page.evaluate(() => (window as any).__plumbline.rpc.static("configLoad"))) as any)?.glowThemes?.nord, { timeout: 15_000 })
    .toBe(true);
  await page.reload();
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
  await expect(html(page)).toHaveAttribute("data-glow");
});
