import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

const REF = "1Cor 13:4";
const SHOWN = "1 Corinthians 13:4";

test("the tag sheet names the book in full, and the tag file still holds the refKey", async ({ page }) => {
  await boot(page);
  await page.evaluate((ref) => ((window as any).__plumbline.tagPickFor = ref), REF);

  const sheet = page.locator('[data-surface="tag picker"]');
  await expect(sheet).toBeVisible({ timeout: 15_000 });
  await expect(sheet.locator("h2"), "the tag sheet is reading out an OSIS id").toHaveText(`Add ${SHOWN} to a topic`);

  const name = "Charity";
  await sheet.getByPlaceholder("Find or add a topic").fill(name);
  await sheet.getByRole("button", { name: "Add topic", exact: true }).click();

  await expect(page.locator(".toast"), "the toast is reading out an OSIS id").toContainText(`Added ${SHOWN} to`);

  const members = async () =>
    ((await page.evaluate(() => (window as any).__plumbline.rpc.call("tags"))) as any).tags
      .find((t: any) => t.name === name)
      ?.members.map((m: any) => m.verse);
  await expect
    .poll(members, { message: "the tag must store the refKey, whatever the sheet showed", timeout: 15_000 })
    .toEqual([REF]);
});

test("the thread sheet names the book in full, and the thread still holds the refKey", async ({ page }) => {
  await boot(page);
  await page.evaluate((ref) => ((window as any).__plumbline.threadPickFor = ref), REF);

  const sheet = page.locator('[data-surface="thread picker"]');
  await expect(sheet).toBeVisible({ timeout: 15_000 });
  await expect(sheet.locator("h2"), "the thread sheet is reading out an OSIS id").toHaveText(
    `Add ${SHOWN} to a passage list`,
  );

  const name = "The greater gifts";
  await sheet.getByPlaceholder("New passage list…").fill(name);
  await sheet.getByRole("button", { name: "＋", exact: true }).click();

  await expect(page.locator(".toast"), "the toast is reading out an OSIS id").toContainText(`Added ${SHOWN} to`);

  const entries = async () =>
    ((await page.evaluate(() => (window as any).__plumbline.rpc.call("threads"))) as any).threads
      .find((t: any) => t.name === name)
      ?.entries.map((e: any) => e.verse);
  await expect
    .poll(entries, { message: "the thread must store the refKey, whatever the sheet showed", timeout: 15_000 })
    .toEqual([REF]);
});

test("the verse menu's Memorize toast names the book in full, and the card keeps the refKey", async ({ page }) => {
  await boot(page);
  await page.evaluate((ref) => {
    (window as any).__plumbline.contextMenu = { x: 40, y: 180, refKey: ref };
  }, REF);

  const menu = page.locator(".menu");
  await expect(menu.locator(".ref"), "the verse menu is reading out an OSIS id").toHaveText(SHOWN);
  await menu.getByRole("button", { name: "Memorize this verse" }).click();

  await expect(page.locator(".toast"), "the toast is reading out an OSIS id").toContainText(`Memorizing ${SHOWN}`);

  const cards = async () =>
    (
      (await page.evaluate(() =>
        (window as any).__plumbline.rpc.call("memoryCoverage", new Date().toISOString()),
      )) as any
    ).cards.map((c: any) => c.ref);
  await expect
    .poll(cards, { message: "the memorize card must store the refKey, whatever the toast said", timeout: 15_000 })
    .toEqual([REF]);
});
