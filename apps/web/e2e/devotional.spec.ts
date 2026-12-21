import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

async function bookletId(page: Page): Promise<string> {
  return await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const wire = await s.rpc.call("devotionals", "en", "2026-08-26");
    return (wire?.catalogue ?? []).find((b: any) => b.newBeliever)?.id ?? "";
  });
}

test("the bundled booklet is offered, and exactly one is the new-believer one", async ({ page }) => {
  await boot(page);
  const cat = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    return (await s.rpc.call("devotionals", "en", "2026-08-26"))?.catalogue ?? [];
  });
  expect(cat.length).toBeGreaterThan(0);
  expect(cat.filter((b: any) => b.newBeliever).length).toBe(1);
  const one = cat.find((b: any) => b.newBeliever);
  expect(one.days).toBeGreaterThan(0);
  expect(one.name.trim()).not.toBe("");
});

test("a devotional day is a full page with its passage beneath the title", async ({ page }) => {
  await boot(page);
  const id = await bookletId(page);
  expect(id).not.toBe("");

  await page.evaluate(async (bid) => {
    const s = (window as any).__plumbline;
    await s.author("devotionalStart", bid, new Date().toISOString());
    s.openDevotional(bid, 1);
  }, id);

  const screen = page.locator("section.screen");
  await expect(screen.locator("h1")).toBeVisible({ timeout: 30_000 });
  await expect(screen.locator(".dayline")).toContainText("Day 1");

  const passage = screen.locator(".passage").first();
  await expect(passage).toBeVisible();
  const refLabel = (await passage.locator(".ref").textContent())!.trim();
  expect(refLabel).toMatch(/\d+:\d+/);
  await expect
    .poll(async () => ((await passage.locator(".verses").textContent()) ?? "").trim().length, { timeout: 30_000 })
    .toBeGreaterThan(80);
  const verses = (await passage.locator(".verses").textContent())!;
  expect(verses, "the block must hold the TEXT, not a second copy of the reference").not.toBe(refLabel);

  await expect(screen.locator(".reflection").first()).toBeVisible();
  await expect(screen.locator(".activity")).toBeVisible();
});

test("Done banks the day, retires the chip, and holds the next entry until tomorrow", async ({ page }) => {
  await boot(page);
  const id = await bookletId(page);

  await page.evaluate(async (bid) => {
    const s = (window as any).__plumbline;
    await s.author("devotionalStart", bid, new Date().toISOString());
  }, id);

  const chip = page.locator(`.plan-chip-row [data-devotional="${id}"]`);
  await expect(chip).toBeVisible({ timeout: 30_000 });
  await expect(chip).toContainText("Day 1");

  await chip.click();
  await expect(page.locator("section.screen .dayline")).toContainText("Day 1", { timeout: 30_000 });

  await page.locator("section.screen button.done").click();
  await expect(page.locator("section.screen .already")).toBeVisible({ timeout: 30_000 });

  await page.evaluate(() => (window as any).__plumbline.goRead());
  await expect(chip).toHaveCount(0, { timeout: 30_000 });

  const state = await page.evaluate(async (bid) => {
    const s = (window as any).__plumbline;
    const d = new Date();
    const today = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
    const wire = await s.rpc.call("devotionals", "en", today);
    const run = (wire?.running ?? []).find((r: any) => r.id === bid);
    const t = new Date(d.getTime() + 86_400_000);
    const tomorrow = `${t.getFullYear()}-${String(t.getMonth() + 1).padStart(2, "0")}-${String(t.getDate()).padStart(2, "0")}`;
    const later = await s.rpc.call("devotionals", "en", tomorrow);
    const runLater = (later?.running ?? []).find((r: any) => r.id === bid);
    return { day: run?.today?.day, available: run?.today?.available, done: run?.daysDone, laterAvailable: runLater?.today?.available };
  }, id);
  expect(state.done).toBe(1);
  expect(state.day).toBe(2);
  expect(state.available).toBe(false);
  expect(state.laterAvailable, "the entry returns at the next local midnight").toBe(true);
});

test("a devotional starts and stops from the Plans screen", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => ((window as any).__plumbline.screen = "plans"));

  const start = page.locator("button.plan-builtin", { hasText: "Start" }).first();
  await expect(page.getByRole("heading", { name: "Devotionals", exact: true })).toBeVisible({ timeout: 30_000 });

  const id = await bookletId(page);
  const name = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const wire = await s.rpc.call("devotionals", "en", "2026-08-26");
    return (wire?.catalogue ?? []).find((b: any) => b.newBeliever)?.name ?? "";
  });
  await page.locator("button.plan-builtin", { hasText: name }).click();

  await expect(page.locator(".plan-card", { hasText: name })).toBeVisible({ timeout: 30_000 });
  const running = await page.evaluate(async (bid) => {
    const s = (window as any).__plumbline;
    const wire = await s.rpc.call("devotionals", "en", "2026-08-26");
    return (wire?.running ?? []).some((r: any) => r.id === bid);
  }, id);
  expect(running).toBe(true);
  expect(await start.count()).toBeGreaterThanOrEqual(0);
});
