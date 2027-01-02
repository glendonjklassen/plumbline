import { expect, test, type Page } from "@playwright/test";
import { topBar } from "./chrome-helpers";

async function boot(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1100, height: 800 });
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

test("a stored seating is not a chip: the bookmark is the seating itself", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    s.config.slots = {
      other: { book: "Rom", chapter: 8 },
      "sunday-morning": { book: "Ps", chapter: 23, verse: 4 },
      "sunday-evening": { book: "John", chapter: 17 },
      "wednesday-evening": { book: "Acts", chapter: 2 },
    };
    await s.author("planStart", "nt-90", new Date().toISOString());
  });
  await expect(page.locator(".plan-chip-row .plan-chip")).toHaveCount(1, { timeout: 10_000 });
  await expect(page.locator(".bm-tile")).toHaveCount(0);
});

test("several chips are visible at once, not one page at a time", async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 740 });
  await page.goto("/");
  await topBar(page);
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.author("planStart", "nt-90", new Date().toISOString());
    await s.author("planStart", "bible-365", new Date().toISOString());
  });
  await expect(page.locator(".plan-chip-row .plan-chip")).toHaveCount(2, { timeout: 10_000 });
  const chips = page.locator(".plan-chip-row .spot-chip, .plan-chip-row .plan-chip, .plan-chip-row .bm-tile");
  await expect(chips.nth(0)).toHaveAttribute("data-spotlight", "wordStudy");
  await expect(chips.nth(0)).toBeInViewport({ ratio: 1 });
  await expect(chips.nth(1)).toBeInViewport({ ratio: 1 });
  await chips.last().scrollIntoViewIfNeeded();
  await expect(chips.last()).toBeInViewport({ ratio: 1 });
});
