import { expect, test, type Page } from "@playwright/test";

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

test("the picker's box narrows the list, and Enter takes the tag of that name or makes it", async ({ page }) => {
  await boot(page);
  await makeTag(page, "kingdom", "Matt 6:33");
  await makeTag(page, "mercy", "Titus 3:5");
  await makeTag(page, "zeal", "Rom 12:11");
  const mine = async () => (await tagNames(page)).filter((n) => ["kingdom", "mercy", "zeal", "king", "MERCY"].includes(n));

  await page.evaluate(() => ((window as any).__plumbline.tagPickFor = "John 3:16"));
  const box = sheet(page).getByPlaceholder("Find or add a topic");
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

  await page.evaluate(() => ((window as any).__plumbline.tagPickFor = "John 3:16"));
  await box.fill("mercy");
  await box.press("Enter");
  await expect(sheet(page)).toBeHidden();
  expect((await membersOf(page, "mercy")).filter((v) => v === "John 3:16")).toHaveLength(1);
});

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
  await sheet(page).getByPlaceholder("Find or add a topic").fill("t0");
  await expect(chips).toHaveCount(0);
});

test("a tag is renamed from its own card in the study panel, and the card follows it", async ({ page }) => {
  await boot(page);
  await makeTag(page, "kingdom", "Matt 6:33");
  await makeTag(page, "mercy", "Titus 3:5");
  await makeTag(page, "zeal", "Rom 12:11");

  const index = (await tagNames(page)).indexOf("mercy");
  expect(index).toBeGreaterThanOrEqual(0);
  await page.evaluate((i) => ((window as any).__plumbline.panel = { kind: "tag", index: i }), index);
  const panel = page.locator("aside.panel");
  const rename = panel.getByRole("button", { name: "✎ rename topic" });
  await expect(rename).toBeVisible({ timeout: 15_000 });

  await rename.click();
  await expect(prompt(page)).toBeVisible();
  await expect(prompt(page).locator("input[data-modal-focus]")).toHaveValue("mercy");
  await prompt(page).locator("input[data-modal-focus]").fill("zz mercy");
  await prompt(page).locator("button.primary").click();

  await expect.poll(() => tagNames(page), { timeout: 15_000 }).toContain("zz mercy");
  await expect(panel).toContainText("zz mercy", { timeout: 15_000 });
  await expect(panel).toContainText("Titus 3:5");
  await expect(panel).not.toContainText("zeal");
});

test("a verse is taken out of a tag from the picker sheet, after asking", async ({ page }) => {
  await boot(page);
  await makeTag(page, "kingdom", "John 3:16");
  await makeTag(page, "mercy", "Titus 3:5");

  await page.evaluate(() => ((window as any).__plumbline.tagPickFor = "John 3:16"));
  const kingdom = sheet(page).locator("button.tag", { hasText: "kingdom" });
  const mercy = sheet(page).locator("button.tag", { hasText: "mercy" });
  await expect(kingdom).toHaveAttribute("aria-pressed", "true");
  await expect(mercy).toHaveAttribute("aria-pressed", "false");

  await kingdom.click();
  await expect(confirm(page)).toBeVisible();
  await expect(confirm(page)).toContainText("kingdom");
  await expect(confirm(page)).toContainText("John 3:16");
  await confirm(page).getByRole("button", { name: "Cancel" }).click();
  await expect(confirm(page)).toBeHidden();
  expect(await membersOf(page, "kingdom"), "Cancel must not remove").toContain("John 3:16");
  await expect(sheet(page), "the sheet stays open either way").toBeVisible();

  await kingdom.click();
  await confirm(page).getByRole("button", { name: "Remove" }).click();
  await expect.poll(() => membersOf(page, "kingdom"), { timeout: 15_000 }).not.toContain("John 3:16");
  expect(await tagNames(page)).toContain("kingdom");
  await expect(sheet(page)).toBeVisible();
  await expect(kingdom).toHaveAttribute("aria-pressed", "false");
});
