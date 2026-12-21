import { expect, test, type Page } from "@playwright/test";

// The glow is the reader's to switch for the theme on screen, and a change of
// theme puts it back to the new theme's own (maintainer, 2026-12-14): on for
// Phosphor, Synthwave and Revelation, off for every other dark theme, and a
// light theme never glows. The glow on tagged verses, on verses with a note
// and on verses being memorized comes with those three themes too, and is
// shut off by a change to any other.
//
// Can it fail? The reader's choice was kept per theme: under that code Nord,
// lit and then left, is still lit on the way back, and Revelation, put out
// and then left, is still out, so both expectations after a change of theme
// go red. Phosphor and Synthwave did not set `palette.glow`, so theirs do
// too, and no change of theme touched the three verse switches, so every
// `verseGlows` expectation is red. The reload is what tells a stored choice from one held in memory: a
// `glowThemes` the core's config did not keep would come back off.

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

const setTheme = (page: Page, theme: string): Promise<void> =>
  page.evaluate((theme) => (window as any).__plumbline.setTheme(theme), theme);
const setGlow = (page: Page, on: boolean): Promise<void> => page.evaluate((on) => (window as any).__plumbline.setGlow(on), on);
const html = (page: Page) => page.locator("html");
/** The three verse switches, as the config has them: tagged is on when set,
 *  and the ones for notes and memorized verses are on unless switched off. */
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

  // The three that come with it.
  for (const theme of ["phosphor", "synthwave", "revelation"]) {
    await setTheme(page, theme);
    await expect(html(page), theme).toHaveAttribute("data-glow");
    expect(await verseGlows(page), theme).toEqual([true, true, true]);
  }
  // Put out, then left: Nord is back to none, and Revelation back to its own.
  await setGlow(page, false);
  await expect(html(page)).not.toHaveAttribute("data-glow");
  await setTheme(page, "nord");
  await expect(html(page)).not.toHaveAttribute("data-glow");
  expect(await verseGlows(page)).toEqual([false, true, true]);
  // One turned on by hand for Nord is the reader's, until the next change.
  await page.evaluate(() => ((window as any).__plumbline.config.glowTagged = true));
  await setTheme(page, "nord");
  expect(await verseGlows(page)).toEqual([true, true, true]);
  await setTheme(page, "lagoon");
  expect(await verseGlows(page)).toEqual([false, true, true]);
  await setTheme(page, "revelation");
  await expect(html(page)).toHaveAttribute("data-glow");
  expect(await verseGlows(page)).toEqual([true, true, true]);

  // A light theme is not lit, whatever is asked.
  await setTheme(page, "nord-light");
  await setGlow(page, true);
  await expect(html(page)).not.toHaveAttribute("data-glow");

  // A choice for the theme on screen is kept across a reload.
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
