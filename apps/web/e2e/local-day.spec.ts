import { expect, test, type Page } from "@playwright/test";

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
      await page.getByRole("button", { name: "Study", exact: true }).click();
      await expect(page.locator('[data-lead="memorize"] .ex-count')).toHaveCount(0);
      await page.locator('[data-surface="pace"] .chip', { hasText: "Today" }).click();
      await expect(page.locator('[data-surface="pace-memory"] .pace-fact').first()).toHaveText("1 review");
    });
  });
}
