import { expect, test, type Page } from "@playwright/test";

test.setTimeout(240_000);

const STOCK_THREAD = "threads/romans-road.json";
const STOCK_TAG = "tags/favorite-verses.json";
const MINE = "kept by the reader";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page).toHaveTitle("Plumbline Bible");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

function studyFiles(page: Page): Promise<Record<string, string>> {
  return page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((res, rej) => {
      const r = indexedDB.open("plumbline", 1);
      r.onsuccess = () => res(r.result);
      r.onerror = () => rej(r.error);
    });
    const [keys, values] = await Promise.all([
      new Promise<IDBValidKey[]>((res) => {
        const q = db.transaction("user").objectStore("user").getAllKeys();
        q.onsuccess = () => res(q.result);
        q.onerror = () => res([]);
      }),
      new Promise<unknown[]>((res) => {
        const q = db.transaction("user").objectStore("user").getAll();
        q.onsuccess = () => res(q.result);
        q.onerror = () => res([]);
      }),
    ]);
    db.close();
    const dec = new TextDecoder();
    const out: Record<string, string> = {};
    keys.forEach((k, i) => {
      const path = String(k);
      if (/^(threads|tags|weaves)\//.test(path)) out[path] = dec.decode(values[i] as Uint8Array);
    });
    return out;
  });
}

const countUnder = (files: Record<string, string>, dir: string) =>
  Object.keys(files).filter((k) => k.startsWith(`${dir}/`)).length;

function editStoredByOneByte(page: Page, path: string): Promise<string> {
  return page.evaluate(async (p) => {
    const db = await new Promise<IDBDatabase>((res, rej) => {
      const r = indexedDB.open("plumbline", 1);
      r.onsuccess = () => res(r.result);
      r.onerror = () => rej(r.error);
    });
    const before = await new Promise<Uint8Array>((res, rej) => {
      const q = db.transaction("user").objectStore("user").get(p);
      q.onsuccess = () => res(q.result as Uint8Array);
      q.onerror = () => rej(q.error);
    });
    const text = new TextDecoder().decode(before);
    const key = '"created":"';
    const at = text.indexOf(key) + key.length + 9;
    if (!text.includes(key)) throw new Error(`no created stamp in ${p}`);
    const swapped = text[at] === "1" ? "2" : "1";
    const after = text.slice(0, at) + swapped + text.slice(at + 1);
    if (after.length !== text.length) throw new Error("the fixture must keep the byte count");
    if (after === text) throw new Error("the fixture must change a byte");
    await new Promise<void>((res, rej) => {
      const tx = db.transaction("user", "readwrite");
      tx.objectStore("user").put(new TextEncoder().encode(after), p);
      tx.oncomplete = () => res();
      tx.onerror = () => rej(tx.error);
    });
    db.close();
    return after;
  }, path);
}

test("turning the bundled study set off keeps the reader's edits and takes only the untouched examples", async ({
  page,
}) => {
  await boot(page);

  const seeded = await studyFiles(page);
  expect(seeded[STOCK_THREAD], "the stock thread should have seeded").toBeTruthy();
  expect(seeded[STOCK_TAG], "the stock tag should have seeded").toBeTruthy();
  expect(countUnder(seeded, "weaves"), "the stock weaves should have seeded").toBeGreaterThan(20);
  const stockWeaves = Object.keys(seeded)
    .filter((k) => k.startsWith("weaves/"))
    .sort();
  const [otherTabWeave, pristineWeave] = stockWeaves;

  const err = await page.evaluate(async (mine) => {
    const s = (window as any).__plumbline;
    return (
      (await s.engine.threadSetNotes("Romans Road", mine)) ??
      (await s.engine.threadAdd("Kept by me", "Gen 1:1", null, "2026-07-29T00:00:00Z"))
    );
  }, MINE);
  expect(err, "the authoring calls must succeed").toBeNull();

  await expect
    .poll(() => studyFiles(page).then((f) => f[STOCK_THREAD] ?? ""), { timeout: 30_000 })
    .toContain(MINE);
  await expect
    .poll(() => studyFiles(page).then((f) => countUnder(f, "threads")), { timeout: 30_000 })
    .toBe(5);

  const otherTabBytes = await editStoredByOneByte(page, otherTabWeave);

  await page.evaluate(() => (window as any).__plumbline.rpc.setBundled(false));

  const after = await studyFiles(page);
  expect(after[STOCK_THREAD] ?? "", "the reader's edit to the stock thread was deleted").toContain(MINE);
  expect(countUnder(after, "threads"), "their own thread must be there too, untouched").toBe(2);
  expect(
    after[otherTabWeave],
    `a one-byte, same-length edit to ${otherTabWeave} was deleted — the rule compared counts, or only this tab's copy`,
  ).toBe(otherTabBytes);
  expect(after[pristineWeave], `an untouched stock weave (${pristineWeave}) should be gone`).toBeUndefined();
  expect(countUnder(after, "weaves"), "only the edited stock weave should be left").toBe(1);
  expect(after[STOCK_TAG], "the untouched stock tag should be gone").toBeUndefined();

  await page.reload();
  await boot(page);
  const state = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const threads: any[] = (await s.engine.threads()).threads ?? [];
    const weaves: any[] = (await s.engine.weaves()).weaves ?? [];
    const tags: any[] = (await s.engine.tags()).tags ?? [];
    return {
      names: threads.map((t) => t.name).sort(),
      notes: threads.map((t) => t.notes ?? "").join("\n"),
      weaves: weaves.length,
      tags: tags.length,
    };
  });
  expect(state.names, "the edited stock thread and the reader's own both survive a relaunch").toEqual([
    "Kept by me",
    "Romans Road",
  ]);
  expect(state.notes, "and the edit is still in it").toContain(MINE);
  expect(state.weaves, "the kept weave loads; the untouched ones stay gone").toBe(1);
  expect(state.tags, "the untouched stock tag stays gone").toBe(0);
});
