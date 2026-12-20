import { expect, test, type Page } from "@playwright/test";

// The monthly backup reminder (shell/backupReminder.ts).
//
// The clock is a day in localStorage, so the tests set it instead of waiting a month. Each can
// fail against the feature being absent or wrong: without the reminder no notice is ever drawn
// (first test), a switch that did not store its answer would bring the notice back on the reload
// (second), and a first visit that reminded at once would show the notice the third forbids.

test.setTimeout(180_000);

const notice = (page: Page) => page.locator('[data-notice="backup"]');

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

/** A bare local date `days` ago, as the reminder stores it. */
function daysAgo(days: number): string {
  const d = new Date();
  d.setDate(d.getDate() - days);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

test("a device a month past its last backup is reminded, and dismissing starts the month again", async ({
  page,
}) => {
  const since = daysAgo(31);
  await page.addInitScript((day) => {
    if (!localStorage.getItem("plumbline:backupSince")) localStorage.setItem("plumbline:backupSince", day);
  }, since);
  await boot(page);
  await expect(notice(page)).toBeVisible();
  await expect(notice(page)).toContainText("No backup in the last 30 days");

  await notice(page).locator(".dismiss").click();
  await expect(notice(page)).toHaveCount(0);
  expect(await page.evaluate(() => localStorage.getItem("plumbline:backupSince"))).toBe(daysAgo(0));
  await page.reload();
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
  await expect(notice(page)).toHaveCount(0);
});

test("the reminder opens Backup, and its switch there turns it off for good", async ({ page }) => {
  // Set on every load, so only the switch can be what keeps the notice away after the reload.
  await page.addInitScript((day) => localStorage.setItem("plumbline:backupSince", day), daysAgo(45));
  await boot(page);
  await notice(page).locator(".upd").click();
  const dialog = page.locator('[data-surface="backup"]');
  await expect(dialog).toBeVisible();
  const toggle = dialog.locator('[data-setting="backupReminder"]');
  await expect(toggle).toBeChecked();
  await toggle.uncheck();
  await dialog.locator(".done").click();
  await expect(notice(page)).toHaveCount(0);

  await page.reload();
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
  await expect(notice(page)).toHaveCount(0);
});

test("a first visit starts the clock and shows no reminder", async ({ page }) => {
  await boot(page);
  await expect(notice(page)).toHaveCount(0);
  expect(await page.evaluate(() => localStorage.getItem("plumbline:backupSince"))).toBe(daysAgo(0));
});
