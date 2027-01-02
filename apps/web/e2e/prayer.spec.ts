import { expect, test, type Page } from "@playwright/test";
import { topBar } from "./chrome-helpers";

async function open(page: Page): Promise<void> {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/");
  await topBar(page);
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

async function boot(page: Page): Promise<void> {
  await open(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const d = new Date();
    const day = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
    for (const p of (await s.fetchQ("prayers", day)).praying) await s.author("prayerDelete", p.id);
  });
}

function tool(page: Page, name: "Filter" | "Edit" | "Add a prayer") {
  return page.locator('[data-surface="prayer-tools"]').getByRole("button", { name, exact: true });
}

async function addPrayer(page: Page, title: string, kind?: string): Promise<void> {
  await tool(page, "Add a prayer").click();
  const form = page.getByRole("dialog", { name: "New prayer" });
  if (kind) await form.locator('[data-surface="prayer-kind"]').selectOption(kind);
  await form.getByPlaceholder("New prayer…").fill(title);
  await form.getByRole("button", { name: "Save" }).click();
  await expect(form).toHaveCount(0);
}

async function openPrayer(page: Page): Promise<void> {
  await page.locator(".bottom-nav").getByRole("button", { name: "Pray", exact: true }).click();
  await expect(page.locator('section[aria-label="Prayer"]')).toBeVisible();
}

test("a new home has one prayer, Psalm 119:18, kept as ongoing", async ({ page }) => {
  await open(page);
  const reminder = page.locator(".plan-chip-row [data-prayer]");
  await expect(reminder).toHaveText("1 prayer", { timeout: 30_000 });
  await reminder.click();
  const list = page.locator('[data-surface="prayer-list"] .item');
  await expect(list).toHaveCount(1, { timeout: 30_000 });
  await expect(list.first().locator(".title")).toHaveText(
    "Open thou mine eyes, that I may behold wondrous things out of thy law. (Psalm 119:18)",
  );
  await expect(list.first().getByRole("button", { name: "Prayed", exact: true })).toBeVisible();
  await expect(list.first().getByRole("button", { name: "Answered", exact: true })).toHaveCount(0);
});

test("a prayer is added, prayed for, answered, moved back and deleted", async ({ page }) => {
  await boot(page);
  const reminder = page.locator(".plan-chip-row [data-prayer]");
  await expect(reminder).toHaveAttribute("data-prayer", "add", { timeout: 30_000 });
  await expect(reminder).toHaveText("Add a prayer");
  await reminder.click();
  await expect(page.locator('section[aria-label="Prayer"]')).toBeVisible();
  await expect(page.locator(".bottom-nav button.on")).toHaveText(/Pray/);
  const opened = page.getByRole("dialog", { name: "New prayer" });
  await expect(opened).toBeVisible();
  await opened.getByRole("button", { name: "Cancel" }).click();
  await expect(opened).toHaveCount(0);

  const list = page.locator('[data-surface="prayer-list"] .item');
  await expect(page.locator('section[aria-label="Prayer"] .empty')).toHaveText("No prayers yet.", { timeout: 30_000 });

  const section = page.locator('section[aria-label="Prayer"]');
  await expect(section.locator("input, select")).toHaveCount(0);
  await expect(tool(page, "Filter")).toBeDisabled();
  await expect(tool(page, "Edit")).toBeDisabled();

  await addPrayer(page, "Anna's surgery");
  await expect(list).toHaveCount(1, { timeout: 30_000 });
  await expect(list.first().locator(".title")).toHaveText("Anna's surgery");
  await expect(list.first().locator(".actions").getByRole("button")).toHaveText(["Prayed", "Answered"]);

  await page.locator(".bottom-nav").getByRole("button", { name: "Read", exact: true }).click();
  await expect(reminder).toHaveText("1 prayer", { timeout: 30_000 });
  await reminder.click();

  await list.first().getByRole("button", { name: "Prayed", exact: true }).click();
  await expect(list.first()).toContainText("Prayed 1 day", { timeout: 30_000 });
  await expect(list.first().getByRole("button", { name: "Prayed today" })).toBeDisabled();

  await page.locator(".bottom-nav").getByRole("button", { name: "Read", exact: true }).click();
  await expect(page.locator(".pane canvas").first()).toBeVisible();
  await expect(reminder).toHaveCount(0);

  await page.evaluate(() => (window as any).__plumbline.rpc.flush());
  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await openPrayer(page);
  await expect(list).toHaveCount(1, { timeout: 30_000 });
  await expect(list.first()).toContainText("Prayed 1 day");

  await list.first().getByRole("button", { name: "Answered", exact: true }).click();
  const prompt = page.getByRole("dialog", { name: "Comment (optional)" });
  await prompt.locator("input").fill("Went well");
  await prompt.getByRole("button", { name: "Answered", exact: true }).click();
  await expect(list).toHaveCount(0, { timeout: 30_000 });
  await page.locator(".views .chip", { hasText: "Answered" }).click();
  const answered = page.locator('[data-surface="prayer-answered"] .item');
  await expect(answered).toHaveCount(1);
  await expect(answered.first()).toContainText("Anna's surgery");
  await expect(answered.first().locator(".answer")).toHaveText("Went well");
  await expect(answered.first()).toContainText(/Answered .*\d{4}/);
  await expect(answered.first()).toContainText("Prayed 1 day");

  await expect(answered.first().getByRole("button")).toHaveCount(0);
  await tool(page, "Edit").click();
  await expect(tool(page, "Edit")).toHaveAttribute("aria-pressed", "true");
  await expect(answered.first().getByRole("button", { name: "Delete prayer" })).toBeVisible();

  await answered.first().getByRole("button", { name: "Move to prayer list" }).click();
  await expect(page.locator('section[aria-label="Prayer"] .empty')).toHaveText("No answered prayers yet.", { timeout: 30_000 });
  await page.locator(".views .chip", { hasText: "Prayer list" }).click();
  await expect(list).toHaveCount(1);
  await expect(tool(page, "Edit")).toHaveAttribute("aria-pressed", "false");
  await expect(list.first().getByRole("button", { name: "Delete prayer" })).toHaveCount(0);
  await tool(page, "Edit").click();

  const id = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const d = new Date();
    const day = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
    return (await s.rpc.call("prayers", day)).praying[0].id as string;
  });
  await list.first().getByRole("button", { name: "Delete prayer" }).click();
  await page.locator('[data-surface="confirm"] button.danger').click();
  await expect(list).toHaveCount(0, { timeout: 30_000 });
  const files = await page.evaluate(async () => {
    const out: Record<string, string> = {};
    for (const [path, bytes] of await (window as any).__plumbline.rpc.exportUserData()) {
      out[path] = new TextDecoder().decode(bytes);
    }
    return out;
  });
  expect(Object.keys(files).filter((p) => p.startsWith("prayers/")), "the prayer's file is gone").toEqual([]);
  expect(files["deleted/tombstones.json"] ?? "", "a delete records a deletion").toContain(`prayer:${id}`);
});

test("a prayer has a type, thanks is not answered, and the list filters and pages", async ({ page }) => {
  await boot(page);
  await openPrayer(page);
  const section = page.locator('section[aria-label="Prayer"]');
  const list = page.locator('[data-surface="prayer-list"] .item');

  await addPrayer(page, "A good harvest", "thanks");
  await expect(list).toHaveCount(1, { timeout: 30_000 });
  await expect(list.first()).toHaveAttribute("data-kind", "thanks");
  await expect(list.first()).toContainText("Thanks ·");
  await expect(list.first().getByRole("button", { name: "Prayed", exact: true })).toBeVisible();
  await expect(list.first().getByRole("button", { name: "Answered", exact: true })).toHaveCount(0);

  const nav = page.locator(".bottom-nav");
  await nav.getByRole("button", { name: "Study", exact: true }).click();
  const prayed = page.locator('[data-surface="pace-prayer"] .pace-fact');
  await page.locator('[data-surface="pace"] .chip', { hasText: "Today" }).click();
  await expect(prayed).toHaveText("Not prayed", { timeout: 30_000 });
  await nav.getByRole("button", { name: "Pray", exact: true }).click();
  await list.first().getByRole("button", { name: "Prayed", exact: true }).click();
  await expect(list.first()).toContainText("Prayed 1 day", { timeout: 30_000 });
  await nav.getByRole("button", { name: "Study", exact: true }).click();
  await expect(prayed).toHaveText("Prayed", { timeout: 30_000 });
  await page.locator('[data-surface="pace"] .chip', { hasText: "7 days" }).click();
  await expect(prayed).toHaveText("Prayed 1 of 7 days");
  await nav.getByRole("button", { name: "Pray", exact: true }).click();

  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    for (let i = 1; i <= 21; i++) {
      const err = await s.author("prayerAdd", `Request ${i}`, "request", `2020-03-01T12:${String(i).padStart(2, "0")}:00Z`);
      if (err) throw new Error(err);
    }
  });
  const pager = page.locator('[data-surface="prayer-pager"]');
  await expect(pager).toContainText("Page 1 of 3", { timeout: 30_000 });
  await expect(list).toHaveCount(10);
  await expect(list.nth(0).locator(".title")).toHaveText("A good harvest");
  await expect(list.nth(1).locator(".title")).toHaveText("Request 21");
  await expect(list.nth(1).getByRole("button", { name: "Answered", exact: true })).toBeVisible();
  await pager.getByRole("button", { name: "Next" }).click();
  await expect(pager).toContainText("Page 2 of 3");
  await expect(list).toHaveCount(10);
  await expect(list.nth(0).locator(".title")).toHaveText("Request 12");
  await pager.getByRole("button", { name: "Next" }).click();
  await expect(pager).toContainText("Page 3 of 3");
  await expect(list).toHaveCount(2);
  await expect(list.nth(1).locator(".title")).toHaveText("Request 1");
  await expect(pager.getByRole("button", { name: "Next" })).toBeDisabled();

  const filters = page.getByRole("dialog", { name: "Filter" });
  const done = filters.getByRole("button", { name: "Done" });
  await expect(filters).toHaveCount(0);
  await expect(tool(page, "Filter")).toHaveAttribute("data-filtering", "false");
  await tool(page, "Filter").click();
  await filters.locator("select").selectOption("thanks");
  await done.click();
  await expect(filters).toHaveCount(0);
  await expect(tool(page, "Filter")).toHaveAttribute("data-filtering", "true");
  await expect(list).toHaveCount(1);
  await expect(list.first().locator(".title")).toHaveText("A good harvest");
  await expect(pager).toHaveCount(0);
  await tool(page, "Filter").click();
  await expect(filters.locator("select")).toHaveValue("thanks");
  await filters.locator('input[type="date"]').nth(1).fill("2020-03-01");
  await done.click();
  await expect(list).toHaveCount(0);
  await expect(section.locator(".empty")).toHaveText("No prayers match the filters.");
  await tool(page, "Filter").click();
  await filters.locator("select").selectOption("");
  await done.click();
  await expect(pager).toContainText("Page 1 of 3");
  await expect(list.first().locator(".title")).toHaveText("Request 21");
  await tool(page, "Filter").click();
  await filters.getByRole("button", { name: "Clear" }).click();
  await done.click();
  await expect(tool(page, "Filter")).toHaveAttribute("data-filtering", "false");
  await expect(list.first().locator(".title")).toHaveText("A good harvest");

  await expect(list.first().getByRole("button", { name: "Edit", exact: true })).toHaveCount(0);
  await tool(page, "Edit").click();
  await expect(list.first().getByRole("button", { name: "Prayed today" })).toHaveCount(0);
  await expect(list.first().getByRole("button", { name: "Delete prayer" })).toBeVisible();
  await list.first().getByRole("button", { name: "Edit", exact: true }).click();
  const editForm = page.getByRole("dialog", { name: "Edit prayer" });
  await expect(editForm.getByPlaceholder("New prayer…")).toHaveValue("A good harvest");
  await expect(editForm.locator('[data-surface="prayer-kind"]')).toHaveValue("thanks");
  await expect(editForm.locator('[data-surface="prayer-kind"] option')).toHaveCount(7);
  await editForm.locator('[data-surface="prayer-kind"]').selectOption("request");
  await editForm.getByRole("button", { name: "Save" }).click();
  await expect(list.first()).toHaveAttribute("data-kind", "request", { timeout: 30_000 });
  await expect(list.first().locator(".title")).toHaveText("A good harvest");
  await tool(page, "Edit").click();
  await expect(list.first().getByRole("button", { name: "Answered", exact: true })).toBeVisible();

  await tool(page, "Add a prayer").click();
  const form = page.getByRole("dialog", { name: "New prayer" });
  const picker = form.locator('[data-surface="prayer-kind"]');
  const info = form.locator('[data-surface="prayer-kind-info"]');
  await expect(picker.locator("option")).toHaveText([
    "Request",
    "Intercession",
    "Question",
    "Praise",
    "Thanks",
    "Lament",
    "Imprecation",
    "Confession",
  ]);
  await picker.selectOption("question");
  await expect(info).toContainText("Asking God a question.");
  await expect(info.getByRole("button", { name: "1 Samuel 23:2" })).toBeVisible();
  await picker.selectOption("imprecation");
  await expect(info).toContainText("Asking God to judge the wicked.");
  await expect(info.getByRole("button", { name: "Psalms 69:24" })).toBeVisible();
  await picker.selectOption("praise");
  await expect(info.getByRole("button", { name: "Psalms 145:1–3" })).toBeVisible();
  await picker.selectOption("lament");
  await expect(info.getByRole("button", { name: "Psalms 13:1–2" })).toBeVisible();

  const count = await list.count();
  await picker.selectOption("confession");
  await expect(form.getByPlaceholder("New prayer…")).toHaveCount(0);
  await expect(form.getByRole("button", { name: "Save" })).toHaveCount(0);
  const passages = form.locator('[data-surface="prayer-confession"] .passage');
  await expect(passages).toHaveCount(3);
  await expect(passages.nth(0).locator(".ref")).toHaveText("Psalms 51:1–4");
  await expect(passages.nth(0)).toContainText("Have mercy upon me, O God", { timeout: 30_000 });
  await expect(passages.nth(1)).toContainText("As far as the east is from the west");
  await expect(passages.nth(2).locator(".ref")).toHaveText("Hebrews 8:12");
  await expect(passages.nth(2)).toContainText("will I remember no more");
  await expect(list).toHaveCount(count);
  await expect(info).toHaveCount(0);

  await picker.selectOption("request");
  await info.getByRole("button", { name: "1 Samuel 1:11" }).click();
  await expect(section).toHaveCount(0);
  await expect(form).toHaveCount(0);
  await expect(page.locator(".pane canvas").first()).toBeVisible();
});

test("a daily limit shows that many prayers, least recently prayed first, and keeps them through the day", async ({ page }) => {
  await boot(page);
  await openPrayer(page);
  for (const title of ["First", "Second", "Third"]) {
    await addPrayer(page, title);
    await page.waitForTimeout(1100);
  }
  const list = page.locator('[data-surface="prayer-list"] .item .title');
  await expect(list).toHaveText(["Third", "Second", "First"], { timeout: 30_000 });
  const limit = page.locator('[data-surface="prayer-limit"]');
  await expect(limit).toHaveCount(0);

  await page.evaluate(() => (window as any).__plumbline.setPrayersPerDay(2));
  await expect(list).toHaveText(["First", "Second"], { timeout: 30_000 });
  await expect(limit.locator(".note")).toHaveText("Showing 2 of 3");
  await page.locator(".bottom-nav").getByRole("button", { name: "Read", exact: true }).click();
  await expect(page.locator(".plan-chip-row [data-prayer]")).toHaveAttribute("data-prayer", "2", { timeout: 30_000 });
  await openPrayer(page);

  const first = page.locator('[data-surface="prayer-list"] .item', { hasText: "First" });
  await first.getByRole("button", { name: "Prayed", exact: true }).click();
  await expect(first.locator("button.primary")).toBeDisabled({ timeout: 30_000 });
  await expect(list).toHaveText(["First", "Second"]);

  await limit.getByRole("button", { name: "Show all" }).click();
  await expect(list).toHaveText(["Third", "Second", "First"]);
  await expect(limit.locator(".note")).toHaveText("Showing 3 of 3");
  await limit.getByRole("button", { name: "Show today's prayers" }).click();
  await expect(list).toHaveText(["First", "Second"]);

  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    s.flushConfig();
    await s.rpc.flush();
  });
  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await openPrayer(page);
  await expect(list).toHaveText(["First", "Second"], { timeout: 30_000 });
  expect(await page.evaluate(() => (window as any).__plumbline.prayersPerDay)).toBe(2);
});

test("a pinned prayer leads the list every day, beside the daily limit, until it is unpinned", async ({ page }) => {
  await boot(page);
  await openPrayer(page);
  for (const title of ["First", "Second", "Third"]) {
    await addPrayer(page, title);
    await page.waitForTimeout(1100);
  }
  const list = page.locator('[data-surface="prayer-list"] .item .title');
  await expect(list).toHaveText(["Third", "Second", "First"], { timeout: 30_000 });
  await page.evaluate(() => (window as any).__plumbline.setPrayersPerDay(1));
  await expect(list).toHaveText(["First"], { timeout: 30_000 });
  const limit = page.locator('[data-surface="prayer-limit"]');
  await limit.getByRole("button", { name: "Show all" }).click();
  await expect(list).toHaveText(["Third", "Second", "First"]);

  const third = page.locator('[data-surface="prayer-list"] .item', { hasText: "Third" });
  await third.getByRole("button", { name: "Pin", exact: true }).click();
  await expect(third).toHaveAttribute("data-pinned", "true", { timeout: 30_000 });
  await expect(third.locator("[data-pinned-label]")).toHaveText("Pinned");
  await limit.getByRole("button", { name: "Show today's prayers" }).click();
  await expect(list).toHaveText(["Third", "First"], { timeout: 30_000 });
  await expect(limit.locator(".note")).toHaveText("Showing 2 of 3");
  await page.locator(".bottom-nav").getByRole("button", { name: "Read", exact: true }).click();
  await expect(page.locator(".plan-chip-row [data-prayer]")).toHaveAttribute("data-prayer", "2", { timeout: 30_000 });
  await openPrayer(page);

  await third.getByRole("button", { name: "Unpin", exact: true }).click();
  await expect(list).toHaveText(["First"], { timeout: 30_000 });
  await expect(page.locator('[data-surface="prayer-list"] [data-pinned-label]')).toHaveCount(0);
});

test("a request kept as ongoing stays on the list until it is archived from Edit", async ({ page }) => {
  await boot(page);
  await openPrayer(page);
  await addPrayer(page, "Mum's health");
  await addPrayer(page, "A new job");
  const list = page.locator('[data-surface="prayer-list"] .item');
  await expect(list).toHaveCount(2, { timeout: 30_000 });
  const mum = list.filter({ hasText: "Mum's health" });
  const job = list.filter({ hasText: "A new job" });

  await mum.getByRole("button", { name: "Answered", exact: true }).click();
  const ask = page.getByRole("dialog", { name: "Comment (optional)" });
  await ask.getByRole("button", { name: "Ongoing", exact: true }).click();
  await expect(ask).toHaveCount(0);
  await expect(mum.locator("[data-ongoing]")).toHaveText("Ongoing", { timeout: 30_000 });
  await expect(list).toHaveCount(2);
  await expect(mum.getByRole("button", { name: "Answered", exact: true })).toHaveCount(0);
  await expect(mum.getByRole("button", { name: "Prayed", exact: true })).toBeVisible();
  await expect(job.getByRole("button", { name: "Answered", exact: true })).toBeVisible();
  await expect(job.locator("[data-ongoing]")).toHaveCount(0);

  await tool(page, "Edit").click();
  await job.getByRole("button", { name: "Edit", exact: true }).click();
  const form = page.getByRole("dialog", { name: "Edit prayer" });
  await expect(form.getByRole("button", { name: "Archive" })).toHaveCount(0);
  await form.getByRole("button", { name: "Cancel" }).click();
  await mum.getByRole("button", { name: "Edit", exact: true }).click();
  await form.getByRole("button", { name: "Archive" }).click();
  await expect(list).toHaveCount(1, { timeout: 30_000 });

  await page.locator(".views .chip", { hasText: "Answered" }).click();
  const answered = page.locator('[data-surface="prayer-answered"] .item');
  await expect(answered).toHaveCount(1);
  await expect(answered.first()).toContainText("Mum's health");
  await expect(answered.first()).toContainText(/Archived .*\d{4}/);
  await expect(answered.first()).not.toContainText("Answered");

  await tool(page, "Edit").click();
  await answered.first().getByRole("button", { name: "Move to prayer list" }).click();
  await page.locator(".views .chip", { hasText: "Prayer list" }).click();
  await expect(list).toHaveCount(2, { timeout: 30_000 });
  await expect(mum.locator("[data-ongoing]")).toHaveText("Ongoing");
});

test("a question is a type of prayer that can be answered", async ({ page }) => {
  await boot(page);
  await openPrayer(page);
  const list = page.locator('[data-surface="prayer-list"] .item');
  await addPrayer(page, "Should we move?", "question");
  await expect(list).toHaveCount(1, { timeout: 30_000 });
  await expect(list.first()).toHaveAttribute("data-kind", "question");
  await expect(list.first()).toContainText("Question ·");
  await expect(list.first().getByRole("button", { name: "Answered", exact: true })).toBeVisible();
  const result = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const d = new Date();
    const day = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
    const p = (await s.rpc.call("prayers", day)).praying[0];
    const err = await s.author("prayerAnswer", p.id, "Stay", day, new Date().toISOString());
    const after = await s.rpc.call("prayers", day);
    return { err, praying: after.praying.length, answered: after.answered.map((a: any) => [a.kind, a.answer]) };
  });
  expect(result).toEqual({ err: null, praying: 0, answered: [["question", "Stay"]] });
});
