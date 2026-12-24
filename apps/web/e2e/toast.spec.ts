import { expect, test, type Page } from "@playwright/test";
import { topBar } from "./chrome-helpers";

async function boot(page: Page, size = { width: 1100, height: 800 }): Promise<void> {
  await page.setViewportSize(size);
  await page.goto("/");
  await topBar(page);
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

const toast = (page: Page) => page.locator(".toast.brief");
const show = (page: Page, msg: string) => page.evaluate((m) => (window as any).__plumbline.showToast(m), msg);

test("a toast raised inside another's stay is not cut short by the first one's clock", async ({ page }) => {
  await boot(page);
  await show(page, "Copied");
  await expect(toast(page)).toHaveText("Copied");
  await page.waitForTimeout(1500);
  const second = "Tagged Isaiah 53:5 — Atonement";
  await show(page, second);
  await expect(toast(page)).toHaveText(second);
  await page.waitForTimeout(1300);
  await expect(toast(page), "the previous toast's timer took the new one down").toHaveText(second);
});

test("a long message stays longer than a short one, and both do go", async ({ page }) => {
  await boot(page);
  const long = "Backed up 12 files as plumbline-backup-2026-08-25.zip";
  await show(page, long);
  await expect(toast(page)).toHaveText(long);
  await page.waitForTimeout(3400);
  await expect(toast(page), "a 52-character message was given a one-word stay").toHaveText(long);
  await expect(toast(page)).toHaveCount(0, { timeout: 6000 });

  await show(page, "Copied");
  await expect(toast(page)).toHaveText("Copied");
  await expect(toast(page), "a one-word toast is not a seven-second one").toHaveCount(0, { timeout: 3500 });
});

test("on a phone the toast sits above the bottom bar, not on it", async ({ page }) => {
  await boot(page, { width: 360, height: 740 });
  await show(page, "Marked read — today");
  await expect(toast(page)).toHaveText("Marked read — today");
  const t = await toast(page).boundingBox();
  const nav = await page.locator(".bottom-nav").boundingBox();
  expect(t, "no toast box").toBeTruthy();
  expect(nav, "no bottom bar at phone width").toBeTruthy();
  expect(t!.y + t!.height, "the toast lies over the destinations").toBeLessThanOrEqual(nav!.y + 0.5);
});

test("the toast shows over Present", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.showPresent = true;
    s.showToast("Link copied");
  });
  await expect(page.locator(".present")).toBeVisible();
  await expect(toast(page)).toHaveText("Link copied");
  const box = (await toast(page).boundingBox())!;
  const onTop = await page.evaluate(
    ([x, y]) => {
      const el = document.elementFromPoint(x, y);
      return !!el && !!el.closest(".toast.brief");
    },
    [box.x + box.width / 2, box.y + box.height / 2],
  );
  expect(onTop, "Present (z 60) is covering the toast").toBe(true);
});
