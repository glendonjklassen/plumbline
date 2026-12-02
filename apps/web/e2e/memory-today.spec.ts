import { expect, test, type Page } from "@playwright/test";

// Memorization scheduled with the reading plans (maintainer, 2026-10-24): the
// plans screen carries a Memorize card with today's capped queue, and the
// bookmark row a chip for the same queue; a review launched from either walks
// exactly that slice, and grading it retires both for the day. The per-day cap
// itself is a Settings row (maintainer, 2026-10-29: "the memorize settings need
// to live in settings"). Dies if the card or chip stop reading `memoryToday`,
// if the cap stops being honoured, if a grade stops counting against it, or if
// Settings loses the row.
//
// Can it fail? Drop the cap from the core's queue and the chip reads "3 to
// review" against the asserted 2; stop counting today's grades and the card
// keeps offering a verse after two are graded.

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

test("today's memorization rides the plans surface under a daily cap", async ({ page }) => {
  await boot(page);

  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const now = new Date().toISOString();
    for (const ref of ["John 3:16", "Ps 23:1", "Gen 1:1"]) await s.author("memoryAdd", ref, now);
    s.setMemorizePerDay(2);
  });

  // The bookmark row: two of the three, because the cap says two.
  const chip = page.locator(".plan-chip-row [data-memory]");
  await expect(chip).toBeVisible({ timeout: 10_000 });
  await expect(chip).toHaveAttribute("data-memory", "2");
  await expect(chip).toContainText("2 to review");

  // The plans screen's card says the same, with the cap's bookkeeping.
  await page.evaluate(() => (((window as any).__plumbline as any).screen = "plans"));
  const card = page.locator('[data-surface="memory-today"]');
  await expect(card).toBeVisible();
  await expect(card).toContainText("2 verses to review today");
  await expect(card).toContainText("0 of 2 reviewed today");
  // The cap is set in Settings, and shows the value the session holds.
  await expect(card.locator('input[type="number"]')).toHaveCount(0);
  await page.evaluate(() => (((window as any).__plumbline as any).showSettings = true));
  const capInput = page.locator('[data-surface="settings"] [data-surface="memorize-per-day"]');
  await expect(capInput).toHaveValue("2");
  await page.evaluate(() => (((window as any).__plumbline as any).showSettings = false));

  // Review from the card: exactly the two scheduled cards, then the day is done.
  await card.getByRole("button", { name: /to review today/ }).click();
  for (let i = 0; i < 2; i++) {
    await page.locator('[data-grade="good"]').click();
  }
  await expect(page.getByText("Done — every card reviewed.")).toBeVisible();

  await page.evaluate(() => (((window as any).__plumbline as any).screen = "plans"));
  await expect(card).toContainText("Done for today.");
  await expect(card).toContainText("2 of 2 reviewed today");

  // The chip retires with the day's cap spent, though a card is still due.
  await page.evaluate(() => (((window as any).__plumbline as any).screen = "read"));
  await expect(page.locator(".plan-chip-row [data-memory]")).toHaveCount(0);

  // No limit, set through the Settings row: the remaining card is offered again.
  await page.evaluate(() => (((window as any).__plumbline as any).showSettings = true));
  await capInput.fill("0");
  await capInput.dispatchEvent("change");
  await page.evaluate(() => (((window as any).__plumbline as any).showSettings = false));
  await expect(page.locator(".plan-chip-row [data-memory]")).toHaveAttribute("data-memory", "1");
});

// The review log replaced a table of counts and a bar per day (2026-12-01): it
// says which verses were reviewed on which days.
//
// Can it fail? John 3:16 is passed 3 days ago and forgotten today; Gen 1:1 is
// added and never reviewed. John's row leads (most recently reviewed, though
// Genesis is first in reading order) with exactly two dots: a pass in the
// column 3 days back and a miss in today's, the last. A log that counts
// reviews per day has no rows; one that does not tell a pass from "Again"
// draws the same dot twice. Genesis says it has not been reviewed and has no
// dot. On the hub the level is a word in the reader's language — "New", where
// the raw wire value is "new" — and the remove button has a name. The drill
// last chosen is still chosen on the next visit, where it used to go back to
// first letters.
test("the review log shows which verses were reviewed when, and the hub reads in words", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const ago = (days: number) => new Date(Date.now() - days * 24 * 3600 * 1000).toISOString().replace(/\.\d{3}Z$/, "Z");
    const run = async (...args: unknown[]) => {
      const err = await s.author(...args);
      if (err) throw new Error(err);
    };
    await run("memoryAdd", "John 3:16", ago(5));
    await run("memoryGrade", "John 3:16", "good", ago(3));
    await run("memoryGrade", "John 3:16", "again", ago(0));
    await run("memoryAdd", "Gen 1:1", ago(0));
    s.screen = "memorize";
    s.memorize = { view: "hub" };
  });
  await expect(page.locator(".card .mastery").first()).toHaveText("New", { timeout: 15_000 });
  await expect(page.getByRole("button", { name: "Remove card: Gen 1:1" })).toBeVisible();

  await page.getByRole("button", { name: "Review log" }).click();
  const rows = page.locator('[data-surface="memorize-log"] tbody tr');
  await expect(rows).toHaveCount(2);
  await expect(rows.nth(0)).toHaveAttribute("data-ref", "John 3:16");
  await expect(rows.nth(0).locator("td")).toHaveCount(14);
  await expect(rows.nth(0).locator(".dot")).toHaveCount(2);
  await expect(rows.nth(0).locator("td").nth(10).locator(".dot")).toHaveAttribute("data-day", "1");
  await expect(rows.nth(0).locator("td").nth(13).locator(".dot")).toHaveAttribute("data-day", "2");
  await expect(rows.nth(1)).toContainText("Not reviewed yet");
  await expect(rows.nth(1).locator(".dot")).toHaveCount(0);

  // The drill chosen is remembered.
  await page.evaluate(() => (((window as any).__plumbline as any).memorize = { view: "review", only: "Gen 1:1" }));
  await page.getByRole("button", { name: "Type it" }).click();
  await expect(page.locator("textarea")).toBeVisible();
  await page.evaluate(() => (((window as any).__plumbline as any).memorize = { view: "hub" }));
  await page.evaluate(() => (((window as any).__plumbline as any).memorize = { view: "review", only: "Gen 1:1" }));
  await expect(page.locator("textarea")).toBeVisible();
});
