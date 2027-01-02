import { expect, test, type Page } from "@playwright/test";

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

  const chip = page.locator(".plan-chip-row [data-memory]");
  await expect(chip).toBeVisible({ timeout: 10_000 });
  await expect(chip).toHaveAttribute("data-memory", "2");
  await expect(chip).toContainText("2 to review");

  await page.evaluate(() => (((window as any).__plumbline as any).screen = "plans"));
  const card = page.locator('[data-surface="memory-today"]');
  await expect(card).toBeVisible();
  await expect(card).toContainText("2 verses to review today");
  await expect(card).toContainText("0 of 2 reviewed today");
  await expect(card.locator('input[type="number"]')).toHaveCount(0);
  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.showSettings = true;
    s.settingsPage = "reading";
  });
  const capInput = page.locator('[data-surface="settings"] [data-surface="memorize-per-day"]');
  await expect(capInput).toHaveValue("2");
  await page.evaluate(() => (((window as any).__plumbline as any).showSettings = false));

  await card.getByRole("button", { name: /to review today/ }).click();
  for (let i = 0; i < 2; i++) {
    await page.locator('[data-grade="good"]').click();
  }
  await expect(page.locator('[data-surface="memorize-hub"] .card')).toHaveCount(3);

  await page.evaluate(() => (((window as any).__plumbline as any).screen = "plans"));
  await expect(card).toContainText("Done for today.");
  await expect(card).toContainText("2 of 2 reviewed today");

  await page.evaluate(() => (((window as any).__plumbline as any).screen = "read"));
  await expect(page.locator(".plan-chip-row [data-memory]")).toHaveCount(0);

  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.showSettings = true;
    s.settingsPage = "reading";
  });
  await capInput.fill("0");
  await capInput.dispatchEvent("change");
  await page.evaluate(() => (((window as any).__plumbline as any).showSettings = false));
  await expect(page.locator(".plan-chip-row [data-memory]")).toHaveAttribute("data-memory", "1");
});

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

  await page.getByRole("button", { name: "Review history" }).click();
  const rows = page.locator('[data-surface="memorize-log"] tbody tr');
  await expect(rows).toHaveCount(2);
  await expect(rows.nth(0)).toHaveAttribute("data-ref", "John 3:16");
  await expect(rows.nth(0).locator("td")).toHaveCount(14);
  await expect(rows.nth(0).locator(".dot")).toHaveCount(2);
  await expect(rows.nth(0).locator("td").nth(10).locator(".dot")).toHaveAttribute("data-day", "1");
  await expect(rows.nth(0).locator("td").nth(13).locator(".dot")).toHaveAttribute("data-day", "2");
  await expect(rows.nth(1)).toContainText("Not reviewed yet");
  await expect(rows.nth(1).locator(".dot")).toHaveCount(0);

  await page.evaluate(() => (((window as any).__plumbline as any).memorize = { view: "review", only: "Gen 1:1" }));
  await page.getByRole("button", { name: "Type it" }).click();
  await expect(page.locator("textarea")).toBeVisible();
  await page.evaluate(() => (((window as any).__plumbline as any).memorize = { view: "hub" }));
  await page.evaluate(() => (((window as any).__plumbline as any).memorize = { view: "review", only: "Gen 1:1" }));
  await expect(page.locator("textarea")).toBeVisible();
});

test("the hub is cards with the least known first, a finished review returns to it, and the log filters", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const ago = (days: number) => new Date(Date.now() - days * 24 * 3600 * 1000).toISOString().replace(/\.\d{3}Z$/, "Z");
    const run = async (...args: unknown[]) => {
      const err = await s.author(...args);
      if (err) throw new Error(err);
    };
    await run("memoryAdd", "Gen 1:1", ago(6));
    await run("memoryGrade", "Gen 1:1", "good", ago(5));
    await run("memoryGrade", "Gen 1:1", "good", ago(3));
    await run("memoryAdd", "Rev 22:21", ago(0));
    s.screen = "memorize";
    s.memorize = { view: "hub" };
  });
  const cards = page.locator('[data-surface="memorize-hub"] .card');
  await expect(cards.locator(".ref")).toHaveText(["Rev 22:21", "Gen 1:1"], { timeout: 15_000 });
  await expect(cards.nth(1).locator(".opening")).toHaveText("In the beginning God created the heaven and…");
  await expect(cards.nth(0).locator(".meter i.on")).toHaveCount(0);
  await expect(cards.nth(1).locator(".meter i.on")).not.toHaveCount(0);
  await expect(page.locator('[data-surface="memorize-find"]')).toHaveCount(0);

  await page.getByRole("button", { name: "Review history" }).click();
  const rows = page.locator('[data-surface="memorize-log"] tbody tr');
  await expect(rows).toHaveCount(2);
  const shows = page.locator('[data-surface="memorize-log-show"]');
  await shows.getByRole("button", { name: "Not reviewed", exact: true }).click();
  await expect(rows).toHaveCount(1);
  await expect(rows.first()).toHaveAttribute("data-ref", "Rev 22:21");
  await shows.getByRole("button", { name: "Reviewed, not recalled" }).click();
  await expect(rows).toHaveCount(0);
  await expect(page.getByText("No verses match.")).toBeVisible();
  await shows.getByRole("button", { name: "All", exact: true }).click();
  await expect(rows).toHaveCount(2);

  await page.evaluate(() => (((window as any).__plumbline as any).memorize = { view: "review", only: "Rev 22:21" }));
  await page.locator('[data-grade="good"]').click();
  await expect(cards).toHaveCount(2);
  expect(await page.evaluate(() => (window as any).__plumbline.memorize.view)).toBe("hub");
});

test("the hub and the review log are paged and can be searched", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const now = new Date().toISOString();
    for (let v = 1; v <= 26; v++) {
      const err = await s.author("memoryAdd", `Ps 119:${v}`, now);
      if (err) throw new Error(err);
    }
    s.screen = "memorize";
    s.memorize = { view: "hub" };
  });
  const cards = page.locator('[data-surface="memorize-hub"] .card');
  await expect(cards).toHaveCount(24, { timeout: 15_000 });
  const pager = page.locator('[data-surface="memorize-pager"]');
  await expect(pager).toContainText("Page 1 of 2");
  await pager.getByRole("button", { name: "Next" }).click();
  await expect(cards.locator(".ref")).toHaveText(["Ps 119:25", "Ps 119:26"]);
  await page.locator('[data-surface="memorize-find"]').fill("119:26");
  await expect(cards.locator(".ref")).toHaveText(["Ps 119:26"]);
  await expect(pager).toHaveCount(0);

  await page.getByRole("button", { name: "Review history" }).click();
  const rows = page.locator('[data-surface="memorize-log"] tbody tr');
  await expect(rows).toHaveCount(20);
  const logPager = page.locator('[data-surface="memorize-log-pager"]');
  await expect(logPager).toContainText("Page 1 of 2");
  await logPager.getByRole("button", { name: "Next" }).click();
  await expect(rows).toHaveCount(6);
  await page.locator('[data-surface="memorize-log-find"]').fill("119:26");
  await expect(rows).toHaveCount(1);
  await expect(rows.first()).toHaveAttribute("data-ref", "Ps 119:26");
});

test("a verse is added for memorization by typing its reference on the Memorize page", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.memorize = { view: "hub" };
    s.screen = "memorize";
  });
  const add = page.locator('[data-surface="memorize-add"]');
  const field = add.getByLabel("Add a verse");
  await expect(field).toBeVisible({ timeout: 30_000 });
  await expect(add.getByRole("button", { name: "Add" })).toBeDisabled();

  await field.fill("John 3");
  await field.press("Enter");
  await expect(add).toContainText("Type one verse, such as John 3:16.");
  await expect(page.locator('[data-surface="memorize-hub"] .card')).toHaveCount(0);

  await field.fill("john 3:16");
  await add.getByRole("button", { name: "Add" }).click();
  const card = page.locator('[data-surface="memorize-hub"] .card');
  await expect(card).toHaveCount(1, { timeout: 30_000 });
  await expect(card).toHaveAttribute("data-ref", "John 3:16");
  await expect(field).toHaveValue("");
});
