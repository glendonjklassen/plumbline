import { expect, test, type Page } from "@playwright/test";

test.setTimeout(240_000);

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page).toHaveTitle("Plumbline Bible");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

const THREAD = (name: string) =>
  JSON.stringify({
    format: "overlay-thread-v1",
    name,
    tokenization: "kjv1769-tok2",
    notes: "",
    entries: [],
    created: "2026-07-29T00:00:00Z",
  });

const STRANDED = "threads/.romans-road.json.4242.tmp";
const KEPT = {
  thread: "threads/romans-road.json",
  dotted: "threads/.mine.json",
  tmpish: "threads/summer.tmp",
  rescue: ".config/plumbline/config.json.bad",
};

function seedUserFiles(page: Page, files: Record<string, string>): Promise<void> {
  return page.evaluate(async (entries) => {
    const db = await new Promise<IDBDatabase>((res, rej) => {
      const r = indexedDB.open("plumbline", 1);
      r.onsuccess = () => res(r.result);
      r.onerror = () => rej(r.error);
    });
    const tx = db.transaction("user", "readwrite");
    const enc = new TextEncoder();
    for (const [path, body] of Object.entries(entries)) tx.objectStore("user").put(enc.encode(body), path);
    await new Promise<void>((res, rej) => {
      tx.oncomplete = () => res();
      tx.onerror = () => rej(tx.error);
    });
    db.close();
  }, files);
}

function userKeys(page: Page): Promise<string[]> {
  return page.evaluate(async () => {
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
    return keys.map(String);
  });
}

test("a stranded temp file never reaches a backup, and every dotted file the reader owns does", async ({
  page,
}) => {
  await boot(page);
  await expect
    .poll(async () => (await userKeys(page)).includes(".config/plumbline/config.json"), {
      timeout: 20_000,
    })
    .toBe(true);

  await seedUserFiles(page, {
    [STRANDED]: THREAD("Stranded copy"),
    [KEPT.thread]: THREAD("Romans Road"),
    [KEPT.dotted]: THREAD("Mine"),
    [KEPT.tmpish]: "not ours to judge",
    [KEPT.rescue]: "{ not json",
  });

  await page.reload();
  await boot(page);

  const exported = await page.evaluate(async () =>
    [...(await (window as any).__plumbline.rpc.exportUserData())].map(([p]: [string]) => p),
  );
  expect(exported, "a stranded temp got into the backup").not.toContain(STRANDED);
  for (const [what, path] of Object.entries(KEPT))
    expect(exported, `the backup dropped the reader's ${what}`).toContain(path);
  expect(exported, "the backup dropped the reader's settings").toContain(
    ".config/plumbline/config.json",
  );

  const threads = await page.evaluate(async () => {
    const loaded = await (window as any).__plumbline.engine.threads();
    return (loaded?.threads ?? []).map((t: { name: string }) => t.name);
  });
  expect(threads).toContain("Mine");
  expect(threads).toContain("Romans Road");
  expect(threads, "a stranded temp was loaded as a thread").not.toContain("Stranded copy");

  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.engine.userNoteAdd("Gen 1:1", "swept", "2026-07-29T00:00:00Z");
  });
  await expect
    .poll(async () => (await userKeys(page)).some((k) => k.startsWith("notes/")), { timeout: 20_000 })
    .toBe(true);

  const keys = await userKeys(page);
  expect(keys, "the stranded temp is still in IndexedDB").not.toContain(STRANDED);
  for (const [what, path] of Object.entries(KEPT))
    expect(keys, `the persist deleted the reader's ${what}`).toContain(path);
  expect(keys, "the persist deleted the reader's settings").toContain(
    ".config/plumbline/config.json",
  );
});

