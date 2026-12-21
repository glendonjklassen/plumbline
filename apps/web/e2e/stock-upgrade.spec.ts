import { expect, test, type Page } from "@playwright/test";

test.setTimeout(360_000);

const NEW_STOCK = "threads/how-to-be-saved.json";
const LEGACY_STOCK = "threads/romans-road.json";
const SEEDED_PATHS = "meta:stockSeededPaths";
const SEEDED_LEGACY = "meta:stockSeeded";

async function boot(page: Page): Promise<void> {
  await expect(page).toHaveTitle("Plumbline Bible");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

function storeKeys(page: Page, store: "user" | "cache"): Promise<string[]> {
  return page.evaluate(async (store) => {
    const db = await new Promise<IDBDatabase>((res, rej) => {
      const r = indexedDB.open("plumbline", 1);
      r.onsuccess = () => res(r.result);
      r.onerror = () => rej(r.error);
    });
    const keys = await new Promise<IDBValidKey[]>((res) => {
      const q = db.transaction(store).objectStore(store).getAllKeys();
      q.onsuccess = () => res(q.result);
      q.onerror = () => res([]);
    });
    db.close();
    return keys.map(String);
  }, store);
}

function mutate(
  page: Page,
  edits: { user?: { drop?: string[] }; cache?: { drop?: string[]; put?: Record<string, string> } },
): Promise<void> {
  return page.evaluate(async (edits) => {
    const db = await new Promise<IDBDatabase>((res, rej) => {
      const r = indexedDB.open("plumbline", 1);
      r.onsuccess = () => res(r.result);
      r.onerror = () => rej(r.error);
    });
    const apply = (store: string, drop: string[], put: Record<string, string>) =>
      new Promise<void>((res, rej) => {
        const tx = db.transaction(store, "readwrite");
        const os = tx.objectStore(store);
        for (const k of drop) os.delete(k);
        for (const [k, v] of Object.entries(put)) os.put(new TextEncoder().encode(v), k);
        tx.oncomplete = () => res();
        tx.onerror = () => rej(tx.error);
      });
    await apply("user", edits.user?.drop ?? [], {});
    await apply("cache", edits.cache?.drop ?? [], edits.cache?.put ?? {});
    db.close();
  }, edits);
}

test("a stock file added in a release seeds into an existing install, once", async ({ page }) => {
  await page.goto("/");
  await boot(page);
  expect(await storeKeys(page, "user")).toContain(NEW_STOCK);
  expect(await storeKeys(page, "cache")).toContain(SEEDED_PATHS);

  await mutate(page, {
    user: { drop: [NEW_STOCK] },
    cache: { drop: [SEEDED_PATHS], put: { [SEEDED_LEGACY]: "1" } },
  });
  await page.reload();
  await boot(page);
  const upgraded = await storeKeys(page, "user");
  expect(upgraded, "the release's new stock file seeds into the legacy install").toContain(NEW_STOCK);
  expect(upgraded, "the legacy stock the install already had is untouched").toContain(LEGACY_STOCK);

  await mutate(page, { user: { drop: [NEW_STOCK] } });
  await page.reload();
  await boot(page);
  expect(await storeKeys(page, "user"), "a deleted stock file stays deleted").not.toContain(NEW_STOCK);
});
