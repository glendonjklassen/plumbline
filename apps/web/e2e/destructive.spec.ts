import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

const confirm = (page: Page) => page.locator('[data-surface="confirm"]');

test("deleting a thread asks, and Cancel keeps it", async ({ page }) => {
  await boot(page);

  await page.evaluate(() =>
    (window as any).__plumbline.author("threadAdd", "Doomed", "John 3:16", null, new Date().toISOString()),
  );
  const names = async () =>
    ((await page.evaluate(() => (window as any).__plumbline.rpc.call("threads"))) as any).threads.map(
      (t: any) => t.name,
    );
  expect(await names()).toContain("Doomed");

  await page.evaluate(() => ((window as any).__plumbline.threadPickFor = "John 3:16"));
  await page.locator(".row", { hasText: "Doomed" }).locator("button.del").click();

  await expect(confirm(page)).toBeVisible();
  await expect(confirm(page)).toContainText("Doomed");
  await confirm(page).getByRole("button", { name: "Cancel" }).click();
  await expect(confirm(page)).toBeHidden();
  expect(await names(), "Cancel must not delete").toContain("Doomed");

  await page.locator(".row", { hasText: "Doomed" }).locator("button.del").click();
  await confirm(page).getByRole("button", { name: "Delete passage list" }).click();
  await expect.poll(names, { timeout: 15_000 }).not.toContain("Doomed");
});

test("deleting a tag asks, and Cancel keeps it", async ({ page }) => {
  await boot(page);

  await page.evaluate(() =>
    (window as any).__plumbline.author("tagAdd", "DoomedTag", "verse", "John 3:16", null, new Date().toISOString()),
  );
  const names = async () =>
    ((await page.evaluate(() => (window as any).__plumbline.rpc.call("tags"))) as any).tags.map(
      (t: any) => t.name,
    );
  expect(await names()).toContain("DoomedTag");

  const menu = async () => {
    await page.getByRole("button", { name: "Options for “DoomedTag”" }).click();
    await page.locator('[data-surface="pick"]').getByRole("button", { name: "Delete topic", exact: true }).click();
  };
  await page.evaluate(() => ((window as any).__plumbline.screen = "tags"));
  await menu();

  await expect(confirm(page)).toBeVisible();
  await expect(confirm(page)).toContainText("DoomedTag");
  await confirm(page).getByRole("button", { name: "Cancel" }).click();
  await expect(confirm(page)).toBeHidden();
  expect(await names(), "Cancel must not delete").toContain("DoomedTag");

  await menu();
  await confirm(page).getByRole("button", { name: "Delete topic" }).click();
  await expect.poll(names, { timeout: 15_000 }).not.toContain("DoomedTag");
});

test("deleting a weave from its compare card asks, and Cancel keeps it", async ({ page }) => {
  await boot(page);

  await page.evaluate(() =>
    (window as any).__plumbline.author("weaveAddLink", "DoomedWeave", "John 3:16", "Rom 5:8", new Date().toISOString()),
  );
  const weaves = async () =>
    ((await page.evaluate(() => (window as any).__plumbline.rpc.call("weaves"))) as any).weaves;
  const index = (await weaves()).find((w: any) => w.name === "DoomedWeave")?.index;
  expect(index).not.toBeUndefined();

  await page.evaluate((i) => ((window as any).__plumbline.panel = { kind: "compare", index: i }), index);
  const del = page.getByRole("button", { name: "✕ delete linked passages" });
  await expect(del).toBeVisible({ timeout: 15_000 });

  await del.click();
  await expect(confirm(page)).toBeVisible();
  await expect(confirm(page)).toContainText("DoomedWeave");
  await confirm(page).getByRole("button", { name: "Cancel" }).click();
  await expect(confirm(page)).toBeHidden();
  expect(
    (await weaves()).map((w: any) => w.name),
    "Cancel must not delete",
  ).toContain("DoomedWeave");

  await del.click();
  await confirm(page).getByRole("button", { name: "Delete linked passages" }).click();
  await expect
    .poll(async () => (await weaves()).map((w: any) => w.name), { timeout: 15_000 })
    .not.toContain("DoomedWeave");
  expect(await page.evaluate(() => (window as any).__plumbline.panel?.kind)).toBe("weaves");
});

test("removing a memorize card asks, and Cancel keeps it", async ({ page }) => {
  await boot(page);

  await page.evaluate(() =>
    (window as any).__plumbline.author("memoryAdd", "John 3:16", new Date().toISOString()),
  );
  const cards = async () =>
    ((await page.evaluate(() =>
      (window as any).__plumbline.rpc.call("memoryCoverage", new Date().toISOString()),
    )) as any).cards.map((c: any) => c.ref);
  await expect.poll(cards, { timeout: 15_000 }).toContain("John 3:16");

  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.screen = "memorize";
    s.memorize = { view: "hub" };
  });
  const remove = page.locator("button.remove").first();
  await expect(remove).toBeVisible({ timeout: 15_000 });

  await remove.click();
  await expect(confirm(page), "removing a card must ask — it takes the review log with it").toBeVisible();
  await confirm(page).getByRole("button", { name: "Cancel" }).click();
  expect(await cards(), "Cancel must not remove the card").toContain("John 3:16");

  await page.locator("button.remove").first().click();
  await confirm(page).getByRole("button", { name: "Remove card" }).click();
  await expect.poll(cards, { timeout: 15_000 }).not.toContain("John 3:16");
});

test("clearing a chapter's reading history asks", async ({ page }) => {
  await boot(page);

  await page.evaluate(() =>
    (window as any).__plumbline.author("readingMarkRead", "Gen", 1, "2026-01-01"),
  );
  const lastRead = async () =>
    ((await page.evaluate(() =>
      (window as any).__plumbline.rpc.call("readingChapters", "Gen", new Date().toISOString()),
    )) as any).chapters.find((c: any) => c.chapter === 1)?.lastRead ?? null;
  await expect.poll(lastRead, { timeout: 15_000 }).toBe("2026-01-01");

  await page.evaluate(() => ((window as any).__plumbline.markReadFor = { book: "Gen", chapter: 1 }));
  await page.getByRole("button", { name: "Clear history" }).click();
  await expect(confirm(page)).toBeVisible();
  await confirm(page).getByRole("button", { name: "Cancel" }).click();
  expect(await lastRead(), "Cancel must not clear it").toBe("2026-01-01");

  await page.getByRole("button", { name: "Clear history" }).click();
  await confirm(page).getByRole("button", { name: "Clear history" }).click();
  await expect.poll(lastRead, { timeout: 15_000 }).toBe(null);
});

test("deleting a note from the browser asks, clears the gutter mark, and Cancel keeps it", async ({ page }) => {
  await boot(page);
  await page.evaluate(() =>
    (window as any).__plumbline.author("userNoteAdd", "John 3:16", "Doomed note", new Date().toISOString()),
  );
  const notes = async () =>
    ((await page.evaluate(() => (window as any).__plumbline.rpc.call("userNotes"))) as any).notes.map(
      (n: any) => n.verse,
    );
  await expect.poll(notes, { timeout: 15_000 }).toContain("John 3:16");
  const marked = async () =>
    (await page.evaluate(() => Array.from((window as any).__plumbline.noteVerses("John", 3)))) as number[];
  await expect.poll(marked, { timeout: 15_000 }).toContain(16);

  await page.evaluate(() => ((window as any).__plumbline.panel = { kind: "notesBrowser" }));
  const del = page.locator(".nb-note .nb-del").first();
  await expect(del).toBeVisible({ timeout: 15_000 });

  await del.click();
  await expect(confirm(page)).toBeVisible();
  await expect(confirm(page)).toContainText("John 3:16");
  await confirm(page).getByRole("button", { name: "Cancel" }).click();
  await expect(confirm(page)).toBeHidden();
  expect(await notes(), "Cancel must not delete").toContain("John 3:16");

  await del.click();
  await confirm(page).getByRole("button", { name: "Delete note" }).click();
  await expect.poll(notes, { timeout: 15_000 }).not.toContain("John 3:16");
  await expect.poll(marked, { timeout: 15_000 }).not.toContain(16);
});

test("the note editor's Delete asks, and only then deletes that one note", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.author("userNoteAdd", "John 3:16", "Doomed note", "2026-10-01T00:00:00Z");
    await s.author("userNoteAdd", "John 3:16", "Keeper", "2026-10-02T00:00:00Z");
  });
  const texts = async () =>
    ((await page.evaluate(() => (window as any).__plumbline.rpc.call("userNotes"))) as any).notes
      .map((n: any) => n.text)
      .sort();
  await expect.poll(texts, { timeout: 15_000 }).toEqual(["Doomed note", "Keeper"]);

  await page.evaluate(() => ((window as any).__plumbline.panel = { kind: "notesBrowser" }));
  const doomed = page.locator(".nb-note", { hasText: "Doomed note" });
  const editor = page.locator('[role="dialog"]', { has: page.locator("textarea") });

  await doomed.locator(".nb-edit").click();
  await expect(editor).toBeVisible();
  await editor.getByRole("button", { name: "Delete" }).click();
  await expect(confirm(page), "Delete in the editor must ask first").toBeVisible();
  await confirm(page).getByRole("button", { name: "Cancel" }).click();
  expect(await texts(), "Cancel must not delete").toEqual(["Doomed note", "Keeper"]);

  await doomed.locator(".nb-edit").click();
  await editor.getByRole("button", { name: "Delete" }).click();
  await confirm(page).getByRole("button", { name: "Delete note" }).click();
  await expect.poll(texts, { timeout: 15_000 }).toEqual(["Keeper"]);
});

test("emptying the note editor asks too — it is the same delete", async ({ page }) => {
  await boot(page);
  await page.evaluate(() =>
    (window as any).__plumbline.author("userNoteAdd", "John 3:16", "Doomed note", new Date().toISOString()),
  );
  const notes = async () =>
    ((await page.evaluate(() => (window as any).__plumbline.rpc.call("userNotes"))) as any).notes.map(
      (n: any) => n.verse,
    );
  await expect.poll(notes, { timeout: 15_000 }).toContain("John 3:16");
  const marked = async () =>
    (await page.evaluate(() => Array.from((window as any).__plumbline.noteVerses("John", 3)))) as number[];
  await expect.poll(marked, { timeout: 15_000 }).toContain(16);

  await page.evaluate(() => ((window as any).__plumbline.panel = { kind: "notesBrowser" }));
  const edit = page.locator(".nb-note .nb-edit").first();
  await expect(edit).toBeVisible({ timeout: 15_000 });

  const field = page.locator('[role="dialog"] textarea');
  await edit.click();
  await expect(field).toBeVisible();
  await field.fill("");
  await page.getByRole("button", { name: "OK" }).click();

  await expect(confirm(page), "emptying the editor must ask before it deletes").toBeVisible();
  await confirm(page).getByRole("button", { name: "Cancel" }).click();
  await expect(confirm(page)).toBeHidden();
  expect(await notes(), "Cancel must not delete").toContain("John 3:16");

  await edit.click();
  await expect(field).toBeVisible();
  await field.fill("");
  await page.getByRole("button", { name: "OK" }).click();
  await confirm(page).getByRole("button", { name: "Delete note" }).click();
  await expect.poll(notes, { timeout: 15_000 }).not.toContain("John 3:16");
  await expect.poll(marked, { timeout: 15_000 }).not.toContain(16);
});

test("a confirmation always settles — Escape and navigating away both mean no", async ({ page }) => {
  await boot(page);

  const escaped = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const p = s.askConfirm("Escape?", "body", "Do it");
    await new Promise((r) => setTimeout(r, 50));
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    return Promise.race([p, new Promise((r) => setTimeout(() => r("HUNG"), 3000))]);
  });
  expect(escaped, "Escape resolves the promise as a no").toBe(false);

  const navigated = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const p = s.askConfirm("Navigate?", "body", "Do it");
    await new Promise((r) => setTimeout(r, 50));
    s.dismissTransient();
    return Promise.race([p, new Promise((r) => setTimeout(() => r("HUNG"), 3000))]);
  });
  expect(navigated, "navigating away resolves the promise as a no").toBe(false);
});
