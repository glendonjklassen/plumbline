import { expect, test, type Page } from "@playwright/test";

test.setTimeout(180_000);

const TAG = "Grafted branches";
const TAG_FILE = "tags/grafted-branches.json";
const WEAVE_FILE = "weaves/grafted-branches.json";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page).toHaveTitle("Plumbline Bible");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

async function authoredJson(page: Page, path: string): Promise<any> {
  const read = (): Promise<string | null> =>
    page.evaluate(async (want) => {
      const files = new Map<string, Uint8Array>(await (window as any).__plumbline.rpc.exportUserData());
      const bytes = files.get(want);
      return bytes ? new TextDecoder().decode(bytes) : null;
    }, path);
  await expect
    .poll(async () => (await read()) !== null, {
      timeout: 30_000,
      message: `${path} never reached the tree the backup is built from`,
    })
    .toBe(true);
  return JSON.parse((await read())!);
}

const verseMenu = (page: Page) => page.locator(".menu", { hasText: "Copy chapter" });

async function openVerseMenu(page: Page): Promise<string> {
  const canvas = page.locator(".pane canvas").first();
  const box = (await canvas.boundingBox())!;
  const menu = verseMenu(page);
  for (let i = 0; i < 40; i++) {
    if (await menu.isVisible().catch(() => false)) break;
    await canvas.click({ button: "right", position: { x: box.width * 0.4, y: 60 }, timeout: 10_000 });
    if (await menu.isVisible().catch(() => false)) break;
    await page.waitForTimeout(200);
  }
  await expect(menu, "a right-click on the chapter must open the verse menu").toBeVisible();
  const ref = await page.evaluate(() => (window as any).__plumbline.contextMenu?.refKey ?? null);
  expect(ref, "the menu opened with no verse under it").not.toBeNull();
  return ref as string;
}

test("a reader tags two verses from the verse menu and turns the tag into a weave", async ({ page }) => {
  await boot(page);
  const panel = page.locator("aside.panel");
  const picker = page.locator('[data-surface="tag picker"]');

  const refA = await openVerseMenu(page);
  await verseMenu(page).getByRole("button", { name: "Add to a topic…" }).click();
  await expect(picker, "Add to a topic… must open the picker sheet").toBeVisible();

  await picker.getByPlaceholder("Find or add a topic").fill(TAG);
  await picker.getByRole("button", { name: "Add topic", exact: true }).click();
  await expect(picker, "the sheet closes itself once the tag is added").toBeHidden();
  await expect(page.locator(".toast", { hasText: TAG })).toBeVisible({ timeout: 15_000 });

  const chapterOne = (await page.locator(".subtitle").textContent()) ?? "";
  await page.locator(".nav button[title='Next chapter']").first().click();
  await expect(page.locator(".subtitle"), "the reader moved on a chapter").not.toHaveText(chapterOne);
  const refB = await openVerseMenu(page);
  expect(refB, "the second verse has to be a different verse").not.toBe(refA);
  await verseMenu(page).getByRole("button", { name: "Add to a topic…" }).click();
  await expect(picker).toBeVisible();

  const row = picker.getByRole("button", { name: TAG });
  await expect(row, "the tag just created must be pickable, not retypable").toBeVisible({ timeout: 30_000 });
  await expect(row.locator(".count"), "the sheet should count the one verse it has").toHaveText("1");
  await row.click();
  await expect(picker).toBeHidden();

  await page.locator("nav.browse").getByRole("button", { name: "Study" }).click();
  await page.locator('[data-lead="tags"]').click();
  const tagRow = page.locator(".tag-row", { hasText: TAG });
  await expect(tagRow, "both verses are in the tag").toContainText("2 entries", { timeout: 30_000 });
  await tagRow.click();

  const makeWeave = panel.getByRole("button", { name: "link these passages" });
  await expect(makeWeave, "a two-verse tag offers the conversion").toBeVisible({ timeout: 30_000 });
  await makeWeave.click();

  const sheet = page.getByRole("dialog").filter({ hasText: "Link the passages in" });
  await expect(sheet, "the sheet defaults to every member checked").toContainText("2 of 2 passages");
  await sheet.getByRole("button", { name: "Link passages" }).click();
  await expect(sheet).toBeHidden();
  await expect(page.locator(".toast", { hasText: "Linked 2 passages" })).toBeVisible({ timeout: 30_000 });

  await page.locator("nav.browse").getByRole("button", { name: "Study" }).click();
  await page.locator(".ex-card", { hasText: /^Linked passages/ }).click();
  await page.locator(".ex-card", { hasText: /^Browse linked passages/ }).click();
  await expect(
    panel.locator("p", { hasText: TAG }),
    "two chained passages are one link, and it is in the weave library",
  ).toContainText("1 link", { timeout: 30_000 });

  const tag = await authoredJson(page, TAG_FILE);
  expect(tag.name).toBe(TAG);
  expect(
    tag.members.map((m: any) => m.target.ref).sort(),
    "the two verses in the file are the two the menu was opened on",
  ).toEqual([refA, refB].sort());

  const weave = await authoredJson(page, WEAVE_FILE);
  expect(weave.format, "the frozen on-disk tag").toBe("overlay-weave-v2");
  expect(weave.name).toBe(TAG);
  expect(weave.links).toHaveLength(1);
  expect([weave.links[0].a, weave.links[0].b], "the chain runs through the canon, not in click order").toEqual([
    refA,
    refB,
  ]);
});
