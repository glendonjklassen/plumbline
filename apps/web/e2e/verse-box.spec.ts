import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

test("the Notes page starts a note from a typed reference", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.screen = "explore";
    s.panel = { kind: "notesBrowser" };
  });
  const box = page.locator('[data-surface="notes-add"]');
  const field = box.getByLabel("Add a note to a verse");
  await expect(field).toBeVisible({ timeout: 30_000 });

  await field.fill("Romans");
  await field.press("Enter");
  await expect(box).toContainText("Type one verse, such as John 3:16.");

  await field.fill("Romans 8:28");
  await box.getByRole("button", { name: "Write note" }).click();
  await expect
    .poll(() => page.evaluate(() => JSON.stringify((window as any).__plumbline.promptReq ?? (window as any).__plumbline.panel ?? null)))
    .toContain("Rom 8:28");
});

test("the Tags page opens the tag picker for a typed reference", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => ((window as any).__plumbline.screen = "tags"));
  const box = page.locator('[data-surface="tags-add"]');
  const field = box.getByLabel("Add a verse to a topic");
  await expect(field).toBeVisible({ timeout: 30_000 });
  await field.fill("Psalm 23:1");
  await box.getByRole("button", { name: "Choose topic" }).click();
  await expect.poll(() => page.evaluate(() => (window as any).__plumbline.tagPickFor)).toBe("Ps 23:1");
});
