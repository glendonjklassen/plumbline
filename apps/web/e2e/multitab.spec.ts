import { expect, test, type Page } from "@playwright/test";

test.setTimeout(240_000);

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page).toHaveTitle("Plumbline Bible");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

function userValuesContaining(page: Page, needle: string): Promise<number> {
  return page.evaluate(async (n) => {
    const db = await new Promise<IDBDatabase>((res, rej) => {
      const r = indexedDB.open("plumbline", 1);
      r.onsuccess = () => res(r.result);
      r.onerror = () => rej(r.error);
    });
    const values = await new Promise<unknown[]>((res) => {
      const q = db.transaction("user").objectStore("user").getAll();
      q.onsuccess = () => res(q.result);
      q.onerror = () => res([]);
    });
    db.close();
    const dec = new TextDecoder();
    return values.filter((v) => dec.decode(v as Uint8Array).includes(n)).length;
  }, needle);
}

function userKeysWithPrefix(page: Page, prefix: string): Promise<number> {
  return page.evaluate(async (p) => {
    const db = await new Promise<IDBDatabase>((res, rej) => {
      const r = indexedDB.open("plumbline", 1);
      r.onsuccess = () => res(r.result);
      r.onerror = () => rej(r.error);
    });
    const keys = await new Promise<IDBValidKey[]>((res) => {
      const q = db.transaction("user").objectStore("user").getAllKeys();
      q.onsuccess = () => res(q.result);
      q.onerror = () => res([]);
    });
    db.close();
    return keys.filter((k) => String(k).startsWith(p)).length;
  }, prefix);
}

test("a write in one tab neither clobbers another tab's edits nor resurrects its deletions", async ({
  page,
  context,
}) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.engine.userNoteAdd("Gen 1:1", "first draft", "2026-07-29T00:00:00Z");
    await s.engine.memoryAdd("Gen 2:5", "2026-07-29T00:00:00Z");
  });
  await expect
    .poll(() => userValuesContaining(page, "first draft"), { timeout: 20_000 })
    .toBeGreaterThan(0);
  await expect.poll(() => userKeysWithPrefix(page, "memory/"), { timeout: 20_000 }).toBeGreaterThan(0);

  const two = await context.newPage();
  await boot(two);
  await two.evaluate(async () => {
    const s = (window as any).__plumbline;
    const id = ((await s.engine.userNotes()).notes as any[]).find((n) => n.verse === "Gen 1:1").id;
    await s.engine.userNoteEdit(id, "edited in tab two", "2026-07-29T01:00:00Z");
    await s.engine.memoryRemove("Gen 2:5");
  });
  await expect
    .poll(() => userValuesContaining(two, "edited in tab two"), { timeout: 20_000 })
    .toBeGreaterThan(0);
  await expect.poll(() => userKeysWithPrefix(two, "memory/"), { timeout: 20_000 }).toBe(0);

  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.engine.userNoteAdd("John 3:16", "note from tab one", "2026-07-29T02:00:00Z");
  });
  await expect
    .poll(() => userValuesContaining(page, "note from tab one"), { timeout: 20_000 })
    .toBeGreaterThan(0);

  expect(await userValuesContaining(page, "edited in tab two")).toBeGreaterThan(0);
  expect(await userValuesContaining(page, "first draft")).toBe(0);
  expect(await userKeysWithPrefix(page, "memory/")).toBe(0);

  await two.close();
  const three = await context.newPage();
  await boot(three);
  const state = await three.evaluate(async () => {
    const s = (window as any).__plumbline;
    return {
      gen: ((await s.engine.userNotes()).notes as any[]).filter((n) => n.verse === "Gen 1:1").map((n) => n.text),
      john: ((await s.engine.userNotes()).notes as any[]).filter((n) => n.verse === "John 3:16").map((n) => n.text),
      card: await s.engine.memoryCard("Gen 2:5"),
    };
  });
  expect(state.gen, "one note, edited — not a second one beside it").toEqual(["edited in tab two"]);
  expect(state.john).toEqual(["note from tab one"]);
  expect(state.card).toBeNull();
});
