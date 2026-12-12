import { expect, test, type Page } from "@playwright/test";

// The glow is the reader's to switch, theme by theme (maintainer, 2026-12-12):
// Revelation has it until it is turned off, any other dark theme once it is
// turned on, and a light theme never.
//
// Can it fail? The glow was `palette.glow` alone, which only Revelation sets:
// under that code Nord never carries `data-glow` whatever is stored, and
// Revelation cannot lose it, so both the first and the third expectation go
// red. The reload is what tells a stored choice from one held in memory: a
// `glowThemes` the core's config did not keep would come back off.

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

const setTheme = (page: Page, theme: string): Promise<void> =>
  page.evaluate((theme) => {
    const s = (window as any).__plumbline;
    s.config.theme = theme;
    s.saveConfig();
  }, theme);
const setGlow = (page: Page, on: boolean): Promise<void> => page.evaluate((on) => (window as any).__plumbline.setGlow(on), on);
const html = (page: Page) => page.locator("html");

test("the glow is switched for one theme and is kept", async ({ page }) => {
  await boot(page);
  await setTheme(page, "nord");
  await expect(html(page)).not.toHaveAttribute("data-glow");
  await setGlow(page, true);
  await expect(html(page)).toHaveAttribute("data-glow");

  // Revelation's own, untouched by Nord's; then put out, with Nord's left on.
  await setTheme(page, "revelation");
  await expect(html(page)).toHaveAttribute("data-glow");
  await setGlow(page, false);
  await expect(html(page)).not.toHaveAttribute("data-glow");
  await setTheme(page, "nord");
  await expect(html(page)).toHaveAttribute("data-glow");

  // A light theme is not lit, whatever is asked.
  await setTheme(page, "nord-light");
  await setGlow(page, true);
  await expect(html(page)).not.toHaveAttribute("data-glow");

  await setTheme(page, "nord");
  await expect(html(page)).toHaveAttribute("data-glow");
  // Saved before the reload: the config the engine holds has the choice.
  await expect
    .poll(async () => ((await page.evaluate(() => (window as any).__plumbline.rpc.static("configLoad"))) as any)?.glowThemes?.nord, { timeout: 15_000 })
    .toBe(true);
  await page.reload();
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
  await expect(html(page)).toHaveAttribute("data-glow");
});
