import { expect, test, type Page } from "@playwright/test";

// "Today" is the reader's own day, in the browser, end to end (maintainer,
// 2026-11-28: at UTC−6 the day rolled over at six in the evening).
//
// The core's rule is proved natively (`crates/core/src/civil.rs`,
// `crates/ffi/tests/local_day.rs`). What only a browser can show is the wiring:
// that the engine WORKER reads the device's zone and tells the wasm before it
// answers. So this runs the real app in a zone whose calendar date differs
// from the UTC date at the moment the test runs, does one review through the
// same call the grade buttons make — stamped with the UTC instant, as the app
// stamps it — and asks the engine which day that was.
//
// Can it fail? Without the offset the engine files the review under the UTC
// date: the question asked for the reader's own day answers 0 and the one for
// the UTC date answers 1, the reverse of what is asserted. A worker that never
// sets the offset, sets it with the wrong sign, or an emulated zone that does
// not reach the worker all land there. The premise — that the two dates really
// differ right now — is asserted first, so the test cannot pass by coincidence
// on a day when they agree.
//
// Two zones, because no single one is off the UTC date all day: twelve hours
// behind UTC is yesterday until noon UTC, fourteen ahead is tomorrow from ten.
// Whichever does not apply at this hour is skipped.

const localDate = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

async function reviewedOn(page: Page): Promise<{ local: string; utc: string; onLocal: number; onUtc: number }> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  const local = await page.evaluate(localDate);
  const utc = await page.evaluate(() => new Date().toISOString().slice(0, 10));
  expect(local, "the premise: this zone's date is not the UTC date right now").not.toBe(utc);
  return page.evaluate(
    async ({ local, utc }) => {
      const s = (window as any).__plumbline;
      const now = new Date().toISOString().replace(/\.\d{3}Z$/, "Z");
      for (const args of [
        ["memoryAdd", "John 3:16", now],
        ["memoryGrade", "John 3:16", "hard", now],
      ]) {
        const err = await s.author(...args);
        if (err) throw new Error(err);
      }
      const on = async (day: string) => Number((await s.rpc.call("memoryToday", day, 0)).reviewedToday);
      return { local, utc, onLocal: await on(local), onUtc: await on(utc) };
    },
    { local, utc },
  );
}

for (const zone of [
  { id: "Etc/GMT+12", applies: () => new Date().getUTCHours() < 12, where: "twelve hours behind UTC" },
  { id: "Etc/GMT-14", applies: () => new Date().getUTCHours() >= 10, where: "fourteen hours ahead of UTC" },
]) {
  test.describe(`a reader ${zone.where}`, () => {
    test.use({ timezoneId: zone.id });

    test("a review done now was done today, on their own calendar", async ({ page }) => {
      test.skip(!zone.applies(), "this zone is on the UTC date at this hour; the other one is not");
      const r = await reviewedOn(page);
      expect(r.onLocal, `reviewed on ${r.local}, the reader's day`).toBe(1);
      expect(r.onUtc, `and not on ${r.utc}, the UTC date`).toBe(0);
      // The Study page's count agrees: today's work is done, so nothing is due.
      await page.getByRole("button", { name: "Study", exact: true }).click();
      await expect(page.locator('[data-lead="memorize"] .ex-count')).toHaveCount(0);
      await page.locator('[data-surface="pace"] .chip', { hasText: "Today" }).click();
      await expect(page.locator('[data-surface="pace-memory"] .pace-fact').first()).toHaveText("1 review");
    });
  });
}
