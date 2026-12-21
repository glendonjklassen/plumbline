import { expect, test, type Page } from "@playwright/test";

import { zipWrite } from "../src/engine/zip";

test.setTimeout(240_000);

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

function userStore(page: Page): Promise<string[]> {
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
    return keys.map((k, i) => `${String(k)}\n${dec.decode(values[i] as Uint8Array)}`);
  });
}

const enc = new TextEncoder();

function backupZip(): Buffer {
  return Buffer.from(
    zipWrite(
      new Map<string, Uint8Array>([
        [
          "threads/From the backup.json",
          enc.encode(JSON.stringify({ name: "From the backup", verses: ["John 3:16"] })),
        ],
        ["plumbline-backup.json", enc.encode(JSON.stringify({ format: 1, app: "web" }))],
      ]),
    ),
  );
}

test("a restore that fails leaves a session that can still save", async ({ page }) => {
  await page.addInitScript(() => {
    const put = IDBObjectStore.prototype.put;
    IDBObjectStore.prototype.put = function (this: IDBObjectStore, ...args: unknown[]) {
      if ((window as any).__failUserWrites && this.name === "user")
        throw new DOMException("no space left on device (injected)", "QuotaExceededError");
      return (put as any).apply(this, args);
    } as typeof put;
  });

  await boot(page);

  await expect
    .poll(async () => (await userStore(page)).some((e) => e.startsWith(".config/")), {
      timeout: 30_000,
      message: "the config should reach IndexedDB before we reload the page",
    })
    .toBe(true);

  await page.evaluate(() => ((window as any).__plumbline.showBackup = true));
  const surface = page.locator('[data-surface="backup"]');
  await expect(surface).toBeVisible();

  await page.evaluate(() => {
    (window as any).__beforeRestore = true;
    (window as any).__failUserWrites = true;
  });
  await surface.locator('input[type="file"]').setInputFiles({
    name: "plumbline-backup-2026-07-29.zip",
    mimeType: "application/zip",
    buffer: backupZip(),
  });

  const notice = page.locator('[data-surface="restore-failed"], .toast');
  await notice
    .first()
    .waitFor({ state: "visible", timeout: 90_000 })
    .catch(() => {});

  expect(
    (await userStore(page)).filter((e) => e.includes("From the backup")),
    "the injected failure must actually have stopped the restore",
  ).toEqual([]);

  await page.evaluate(() =>
    (window as any).__plumbline.author(
      "threadAdd",
      "After the failed restore",
      "John 3:16",
      null,
      new Date().toISOString(),
    ),
  );
  await expect
    .poll(async () => (await userStore(page)).some((e) => e.includes("After the failed restore")), {
      timeout: 30_000,
      message:
        "authoring after a failed restore must reach IndexedDB — a session left frozen accepts every write and keeps none",
    })
    .toBe(true);

  expect(
    await page.evaluate(() => (window as any).__beforeRestore === true),
    "a failed restore must reload the page — the freeze it took out has no undo",
  ).toBe(false);

  const blocking = page.locator('[data-surface="restore-failed"]');
  await expect(blocking, "a failed restore is reported blocking, not as a 2.2 s toast").toBeVisible();
  await expect(blocking).toContainText("nothing changed");
  await expect(blocking).toContainText("your own study data is as it was");

  await page.locator('[data-surface="restore-failed"] button').click();
  await expect(blocking).toBeHidden();
});
