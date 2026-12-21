import { expect, test, type Page } from "@playwright/test";
import { settleBackground } from "./settle";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

async function makeTags(page: Page): Promise<void> {
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const mk = (tag: string, ref: string) => s.author("tagAdd", tag, "verse", ref, null, new Date().toISOString());
    await mk("kingdom", "Matt 6:33");
    await mk("mercy", "Titus 3:5");
    await mk("zeal", "Rom 12:11");
    await s.fetchQ("tags");
  });
}

async function categoryOf(page: Page, tag: string): Promise<void> {
  await page.getByRole("button", { name: `Options for “${tag}”` }).click();
  await page.locator('[data-surface="pick"]').getByRole("button", { name: "Category", exact: true }).click();
}

test("a category set on the management screen groups the picker and the library", async ({ page }) => {
  await boot(page);
  await makeTags(page);

  await page.evaluate(() => ((window as any).__plumbline.screen = "tags"));
  await categoryOf(page, "kingdom");
  const dialog = page.locator('.dialog[role="dialog"]');
  await dialog.locator("input[data-modal-focus]").fill("Doctrine");
  await dialog.locator("button.primary").click();

  await page.evaluate(() => ((window as any).__plumbline.screen = "read"));
  await page.evaluate(() => ((window as any).__plumbline.tagPickFor = "John 3:16"));
  const sheet = page.locator('[data-surface="tag picker"]');
  await expect(sheet.locator(".ghead").first()).toHaveText("Doctrine");
  await expect(sheet.locator(".ghead").nth(1)).toHaveText("No category");
  const names = await sheet.locator("button.tag").allInnerTexts();
  expect(names[0]).toContain("kingdom");
  await page.keyboard.press("Escape");

  await page.evaluate(() => ((window as any).__plumbline.panel = { kind: "tags" }));
  const panel = page.locator("aside.panel");
  await expect(panel).toContainText("Doctrine");
  await expect(panel).toContainText("No category");
  const text = await panel.innerText();
  expect(text.indexOf("Doctrine"), "the heading precedes its tag").toBeLessThan(text.indexOf("kingdom"));
  expect(text.indexOf("kingdom"), "filed before unfiled").toBeLessThan(text.indexOf("mercy"));

  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.author("tagSetCategory", "kingdom", "");
    await s.fetchQ("tags");
  });
  await expect(panel).not.toContainText("No category");
  await page.evaluate(() => ((window as any).__plumbline.tagPickFor = "John 3:16"));
  await expect(sheet.locator("button.tag").first()).toBeVisible();
  expect(await sheet.locator(".ghead").count(), "flat again once no tag is filed").toBe(0);
});

test("an existing category is picked, not retyped — and freetext stays behind New", async ({ page }) => {
  await boot(page);
  await settleBackground(page);
  await makeTags(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.author("tagSetCategory", "kingdom", "Doctrine");
    await s.fetchQ("tags");
  });

  await page.evaluate(() => ((window as any).__plumbline.screen = "tags"));
  await categoryOf(page, "mercy");

  const pick = page.locator('[data-surface="pick"]');
  await expect(pick.getByRole("button", { name: "Doctrine", exact: true })).toBeVisible();
  await expect(pick.getByRole("button", { name: "New category…" })).toBeVisible();
  await expect(pick.getByRole("button", { name: "No category", exact: true })).toBeVisible();
  await pick.getByRole("button", { name: "Doctrine", exact: true }).click();

  await page.evaluate(() => ((window as any).__plumbline.panel = { kind: "tags" }));
  const panel = page.locator("aside.panel");
  await expect(panel).toContainText("Doctrine");
  const text = await panel.innerText();
  expect(text.indexOf("kingdom")).toBeGreaterThan(text.indexOf("Doctrine"));
  expect(text.indexOf("mercy")).toBeGreaterThan(text.indexOf("Doctrine"));
  expect(text.match(/Doctrine/g)?.length, "one heading, not a fork").toBe(1);

  await page.evaluate(() => ((window as any).__plumbline.screen = "tags"));
  await categoryOf(page, "zeal");
  await pick.getByRole("button", { name: "New category…" }).click();
  const dialog = page.locator('.dialog[role="dialog"]');
  await dialog.locator("input[data-modal-focus]").fill("Virtue");
  await dialog.locator("button.primary").click();
  await expect
    .poll(async () =>
      page.evaluate(async () => {
        const tags = (await (window as any).__plumbline.fetchQ("tags"))?.tags ?? [];
        return tags.find((x: any) => x.name === "zeal")?.category ?? "";
      }),
    )
    .toBe("Virtue");
});
