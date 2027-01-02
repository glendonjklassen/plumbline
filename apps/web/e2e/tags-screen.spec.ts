import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1100, height: 900 });
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

async function seedTags(page: Page): Promise<void> {
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.engine.tagAdd("Zeta grace", "verse", "Eph 2:8", null, "2026-08-14T00:00:00Z");
    await s.engine.tagAdd("Zeta mercy", "verse", "Ps 23:6", null, "2026-08-14T00:00:00Z");
    s.invalidate();
  });
  await expect
    .poll(
      async () => {
        const names = await tagNames(page);
        return names.includes("Zeta grace") && names.includes("Zeta mercy");
      },
      { timeout: 15_000 },
    )
    .toBe(true);
}

async function openTags(page: Page): Promise<void> {
  await page.getByRole("button", { name: "Study" }).first().click();
  await page.getByRole("button", { name: /^Topics/ }).click();
  await expect(page.locator(".bar h2")).toHaveText("Topics", { timeout: 15_000 });
}

async function act(page: Page, tag: string, entry: string): Promise<void> {
  await page.getByRole("button", { name: `Options for “${tag}”` }).click();
  await page.getByRole("dialog", { name: tag, exact: true }).getByRole("button", { name: entry, exact: true }).click();
}

const tagNames = (page: Page): Promise<string[]> =>
  page.evaluate(() => ((window as any).__plumbline.q("tags")?.tags ?? []).map((t: any) => t.name));

test("Tags is a page under Study, and ‹ returns to the hub", async ({ page }) => {
  await boot(page);
  await openTags(page);
  await expect(page.getByRole("button", { name: /^Devotionals and reading plans/ })).toHaveCount(0);
  await expect(page.locator(".tag-row").first()).toBeVisible({ timeout: 15_000 });
  await expect(page.locator(".trow .more").first()).toBeVisible();

  await page.locator(".tag-row").first().click();
  await expect(page.locator(".panel")).toBeVisible();
  await page.keyboard.press("Escape");

  await page.locator(".bar .back").click();
  await expect(page.locator(".bar h2")).toHaveText("Study");
});

test("renaming keeps the tag's members", async ({ page }) => {
  await boot(page);
  await seedTags(page);
  await openTags(page);

  await act(page, "Zeta grace", "Rename");
  const field = page.getByRole("dialog", { name: /New name/ }).locator("input");
  await field.fill("Zeta favour");
  await page.getByRole("button", { name: "OK" }).click();

  await expect
    .poll(async () => (await tagNames(page)).includes("Zeta favour"), { timeout: 15_000 })
    .toBe(true);
  const names = await tagNames(page);
  expect(names, "a rename is not a copy").not.toContain("Zeta grace");

  await expect
    .poll(() => page.evaluate(() => ((window as any).__plumbline.q("tags")?.tags ?? []).find((t: any) => t.name === "Zeta favour")?.members?.length ?? null), { timeout: 15_000 })
    .toBe(1);
});

test("merging asks first, names both sides, and deletes the source", async ({ page }) => {
  await boot(page);
  await seedTags(page);
  await openTags(page);

  await act(page, "Zeta mercy", "Merge into another topic");
  const into = page.getByRole("dialog", { name: /Choose the topic to merge/ });
  await expect(into.getByRole("button", { name: "Zeta mercy" })).toHaveCount(0);
  await into.getByRole("button", { name: "Zeta grace" }).click();

  const ask = page.getByRole("dialog", { name: /Merge “Zeta mercy” into “Zeta grace”/ });
  await expect(ask).toBeVisible();
  await ask.getByRole("button", { name: "Merge" }).click();

  await expect
    .poll(async () => (await tagNames(page)).includes("Zeta mercy"), { timeout: 15_000 })
    .toBe(false);
  await expect
    .poll(() => page.evaluate(() => ((window as any).__plumbline.q("tags")?.tags ?? []).find((t: any) => t.name === "Zeta grace")?.members?.length ?? null), {
      message: "both verses ended up in the tag that was kept",
      timeout: 15_000,
    })
    .toBe(2);
});

test("backing out of the merge question changes nothing", async ({ page }) => {
  await boot(page);
  await seedTags(page);
  await openTags(page);

  await act(page, "Zeta mercy", "Merge into another topic");
  await page.getByRole("dialog", { name: /Choose the topic to merge/ }).getByRole("button", { name: "Zeta grace" }).click();
  await page.getByRole("button", { name: "Cancel" }).click();

  const names = await tagNames(page);
  expect(names).toContain("Zeta mercy");
  expect(names).toContain("Zeta grace");
});

test("the tag list is searched and sorted, and a sorted row still opens its own tag", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    for (let i = 1; i <= 8; i++) await s.engine.tagAdd(`Zeta ${i}`, "verse", "Eph 2:8", null, `2026-08-0${i}T00:00:00Z`);
    await s.engine.tagAdd("Zeta grace", "verse", "Eph 2:8", null, "2026-08-14T00:00:00Z");
    for (const [ref, day] of [["Ps 23:6", "15"], ["Ps 23:5", "16"], ["Titus 3:5", "2030-01-01"]])
      await s.engine.tagAdd("Zeta mercy", "verse", ref, null, day.length > 2 ? `${day}T00:00:00Z` : `2026-08-${day}T00:00:00Z`);
    s.invalidate();
  });
  await expect.poll(async () => (await tagNames(page)).includes("Zeta mercy"), { timeout: 15_000 }).toBe(true);
  await openTags(page);
  const names = page.locator(".trow .tname");
  await expect(names.first()).not.toHaveText("Zeta mercy", { timeout: 15_000 });

  const sorts = page.locator('[data-surface="tags-sort"]');
  await sorts.getByRole("button", { name: "Most verses" }).click();
  await expect(names.first()).toHaveText("Zeta mercy");
  await sorts.getByRole("button", { name: "Name", exact: true }).click();
  await expect(names.first()).not.toHaveText("Zeta mercy");
  await sorts.getByRole("button", { name: "Recent" }).click();
  await expect(names.first()).toHaveText("Zeta mercy");
  await page.locator(".tag-row").first().click();
  await expect(page.locator(".panel")).toContainText("Zeta mercy");
  await page.keyboard.press("Escape");

  await page.locator('[data-surface="tags-find"]').fill("zeta g");
  await expect(names).toHaveText(["Zeta grace"]);
  await page.locator('[data-surface="tags-find"]').fill("no such tag");
  await expect(page.getByText("No topics match.")).toBeVisible();
});
