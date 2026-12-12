import { expect, test, type Page } from "@playwright/test";

// TAG HOUSEKEEPING WHERE THE READER IS (feedback, 2026-10-11): a reader looked
// for "rename a tag" in the study panel and for "take this verse out of a tag"
// in the tag sheet, and found neither — both lived only on the Tags screen and
// in the verse's own tag list. Rename is on the tag's own card and its menu on
// the Tags screen, and untagging is in the sheet, through ONE implementation
// each (`study/tagActions`), so what a rename asks and says cannot differ by
// door. The sheet itself is for tagging: a box, recent tags, the list.

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

const tagNames = async (page: Page): Promise<string[]> =>
  ((await page.evaluate(() => (window as any).__plumbline.rpc.call("tags"))) as any).tags.map((t: any) => t.name);

async function makeTag(page: Page, tag: string, ref: string): Promise<void> {
  await page.evaluate(
    async ([tag, ref]) => {
      const s = (window as any).__plumbline;
      await s.author("tagAdd", tag, "verse", ref, null, new Date().toISOString());
      await s.fetchQ("tags");
    },
    [tag, ref],
  );
}

const confirm = (page: Page) => page.locator('[data-surface="confirm"]');
const membersOf = async (page: Page, tag: string): Promise<string[]> => {
  const tags = ((await page.evaluate(() => (window as any).__plumbline.rpc.call("tags"))) as any).tags;
  return (tags.find((t: any) => t.name === tag)?.members ?? []).map((m: any) => m.verse);
};
const prompt = (page: Page) => page.locator('.dialog[role="dialog"]');
const sheet = (page: Page) => page.locator('[data-surface="tag picker"]');

// The picker is a box first: typing narrows the list, Enter tags the verse with
// the tag of that name or makes it, and a row carries no rename or delete.
//
// Can it fail? "king" narrows three tags to one, so a box that does not filter
// leaves three rows. "MERCY" entered must land in "mercy": a picker that adds
// whatever was typed makes a second tag, and the name list grows. "king" entered
// is a new tag though "kingdom" holds it: one that takes the first match tags
// the verse "kingdom" and the name list does not grow. Reasoned, not run.
test("the picker's box narrows the list, and Enter takes the tag of that name or makes it", async ({ page }) => {
  await boot(page);
  await makeTag(page, "kingdom", "Matt 6:33");
  await makeTag(page, "mercy", "Titus 3:5");
  await makeTag(page, "zeal", "Rom 12:11");
  const mine = async () => (await tagNames(page)).filter((n) => ["kingdom", "mercy", "zeal", "king", "MERCY"].includes(n));

  await page.evaluate(() => ((window as any).__plumbline.tagPickFor = "John 3:16"));
  const box = sheet(page).getByPlaceholder("Find or add a tag");
  // Housekeeping is not here.
  await expect(sheet(page).getByRole("button", { name: /Rename|Delete/ })).toHaveCount(0);

  await box.fill("king");
  await expect(sheet(page).locator(".row button.tag")).toHaveText([/kingdom/]);
  await expect(sheet(page).locator('[data-surface="tag create"]')).toHaveText(/Add “king”/);

  await box.fill("MERCY");
  await expect(sheet(page).locator('[data-surface="tag create"]')).toHaveCount(0);
  await box.press("Enter");
  await expect(sheet(page)).toBeHidden();
  await expect.poll(() => membersOf(page, "mercy"), { timeout: 15_000 }).toContain("John 3:16");
  expect(await mine()).toEqual(["kingdom", "mercy", "zeal"]);

  await page.evaluate(() => ((window as any).__plumbline.tagPickFor = "John 3:16"));
  await box.fill("king");
  await box.press("Enter");
  await expect.poll(mine, { timeout: 15_000 }).toEqual(["king", "kingdom", "mercy", "zeal"]);
  expect(await membersOf(page, "kingdom")).not.toContain("John 3:16");

  // Entering a tag the verse is already in leaves it in: Enter never removes,
  // and adding twice is adding once.
  await page.evaluate(() => ((window as any).__plumbline.tagPickFor = "John 3:16"));
  await box.fill("mercy");
  await box.press("Enter");
  await expect(sheet(page)).toBeHidden();
  expect((await membersOf(page, "mercy")).filter((v) => v === "John 3:16")).toHaveLength(1);
});

// The most recently used tags lead the sheet as chips, eight at most, once the
// list is long enough for a shortcut to save anything.
//
// Can it fail? Twelve tags stamped a day apart: the eight newest are t12…t05, in
// that order. Chips drawn alphabetically start at t01, chips without a limit
// number twelve, and typing must put them away.
test("the picker leads with the eight most recently used tags", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    for (let i = 1; i <= 12; i++) {
      const n = String(i).padStart(2, "0");
      const err = await s.author("tagAdd", `t${n}`, "verse", "Matt 6:33", null, `2030-01-${n}T00:00:00Z`);
      if (err) throw new Error(err);
    }
    await s.fetchQ("tags");
    s.tagPickFor = "John 3:16";
  });
  const chips = sheet(page).locator('[data-surface="tag recent"] .chip');
  await expect(chips).toHaveText(["t12", "t11", "t10", "t09", "t08", "t07", "t06", "t05"], { timeout: 15_000 });
  await chips.first().click();
  await expect(sheet(page)).toBeHidden();
  await expect.poll(() => membersOf(page, "t12"), { timeout: 15_000 }).toContain("John 3:16");

  await page.evaluate(() => ((window as any).__plumbline.tagPickFor = "John 3:16"));
  await sheet(page).getByPlaceholder("Find or add a tag").fill("t0");
  await expect(chips).toHaveCount(0);
});

// MUTATION this would catch: remove the `renametag:` run from `tag_detail`
// (there is no button to click), or drop the re-aim in links.ts. The library
// sorts by name, so renaming "mercy" to "zz mercy" moves it past "zeal": the
// card left on the old ordinal would now be zeal's card, and the last two
// assertions are exactly what a stale ordinal gets wrong. Reasoned, not run.
test("a tag is renamed from its own card in the study panel, and the card follows it", async ({ page }) => {
  await boot(page);
  await makeTag(page, "kingdom", "Matt 6:33");
  await makeTag(page, "mercy", "Titus 3:5");
  await makeTag(page, "zeal", "Rom 12:11");

  // The library sorts by name: kingdom 0, mercy 1, zeal 2.
  const index = (await tagNames(page)).indexOf("mercy");
  expect(index).toBeGreaterThanOrEqual(0);
  await page.evaluate((i) => ((window as any).__plumbline.panel = { kind: "tag", index: i }), index);
  const panel = page.locator("aside.panel");
  const rename = panel.getByRole("button", { name: "✎ rename tag" });
  await expect(rename).toBeVisible({ timeout: 15_000 });

  await rename.click();
  await expect(prompt(page)).toBeVisible();
  await expect(prompt(page).locator("input[data-modal-focus]")).toHaveValue("mercy");
  // Sorts AFTER zeal, so the ordinal changes: 0 kingdom, 1 zeal, 2 "zz mercy".
  await prompt(page).locator("input[data-modal-focus]").fill("zz mercy");
  await prompt(page).locator("button.primary").click();

  await expect.poll(() => tagNames(page), { timeout: 15_000 }).toContain("zz mercy");
  // The card still shows the tag that was renamed, under its new name — not
  // whatever now sits at the old ordinal. A tag card lists only its own name
  // and members, so zeal's name on it can only mean the card was re-aimed wrong.
  await expect(panel).toContainText("zz mercy", { timeout: 15_000 });
  await expect(panel).toContainText("Titus 3:5");
  await expect(panel).not.toContainText("zeal");
});


// MUTATION this would catch: drop the `carried` toggle in TagPicker so a tap on
// a carried tag ADDS again — the sheet closes on the add and the confirmation
// below never appears; or confirm-then-remove regardless of the answer — the
// Cancel half fails. Both halves asserted, as destructive.spec.ts does.
// Reasoned, not run.
test("a verse is taken out of a tag from the picker sheet, after asking", async ({ page }) => {
  await boot(page);
  await makeTag(page, "kingdom", "John 3:16");
  await makeTag(page, "mercy", "Titus 3:5");

  await page.evaluate(() => ((window as any).__plumbline.tagPickFor = "John 3:16"));
  const kingdom = sheet(page).locator("button.tag", { hasText: "kingdom" });
  const mercy = sheet(page).locator("button.tag", { hasText: "mercy" });
  // The sheet says which tags THIS verse already carries.
  await expect(kingdom).toHaveAttribute("aria-pressed", "true");
  await expect(mercy).toHaveAttribute("aria-pressed", "false");

  await kingdom.click();
  await expect(confirm(page)).toBeVisible();
  await expect(confirm(page)).toContainText("kingdom");
  // Named the way a reader says it, not as the wire key.
  await expect(confirm(page)).toContainText("John 3:16");
  await confirm(page).getByRole("button", { name: "Cancel" }).click();
  await expect(confirm(page)).toBeHidden();
  expect(await membersOf(page, "kingdom"), "Cancel must not remove").toContain("John 3:16");
  await expect(sheet(page), "the sheet stays open either way").toBeVisible();

  // Now mean it.
  await kingdom.click();
  await confirm(page).getByRole("button", { name: "Remove" }).click();
  await expect.poll(() => membersOf(page, "kingdom"), { timeout: 15_000 }).not.toContain("John 3:16");
  // The tag itself survives — only the verse left it — and the sheet, still
  // open, shows it unchecked, so the next tap would add the verse back.
  expect(await tagNames(page)).toContain("kingdom");
  await expect(sheet(page)).toBeVisible();
  await expect(kingdom).toHaveAttribute("aria-pressed", "false");
});
