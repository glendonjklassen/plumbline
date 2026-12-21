import { expect, test, type Page, type Worker } from "@playwright/test";

test.setTimeout(240_000);

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page).toHaveTitle("Plumbline Bible");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

async function engineWorker(page: Page): Promise<Worker> {
  const found = page.workers().find((w) => /engine\.worker/.test(w.url()));
  return found ?? (await page.waitForEvent("worker", { predicate: (w) => /engine\.worker/.test(w.url()) }));
}

function setQuotaFailure(w: Worker, budget: number): Promise<void> {
  return w.evaluate((n) => {
    const g = self as any;
    g.__putBudget = n;
    if (g.__putPatched) return;
    g.__putPatched = true;
    g.__putAttempts = 0;
    const real = IDBObjectStore.prototype.put;
    IDBObjectStore.prototype.put = function (this: IDBObjectStore, ...args: any[]) {
      if (this.name === "user") {
        g.__putAttempts++;
        if (g.__putBudget !== 0) {
          if (g.__putBudget > 0) g.__putBudget--;
          throw new DOMException("Quota exceeded (test).", "QuotaExceededError");
        }
      }
      return (real as any).apply(this, args);
    };
  }, budget);
}

const putAttempts = (w: Worker): Promise<number> => w.evaluate(() => (self as any).__putAttempts ?? 0);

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

test("a save this device refuses is reported, retried, and lands once it can", async ({ page }) => {
  await boot(page);
  const worker = await engineWorker(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.engine.userNoteAdd("John 3:16", "a note on a healthy disk", "2026-07-29T00:00:00Z");
  });
  await expect
    .poll(() => userValuesContaining(page, "a note on a healthy disk"), {
      message: "nothing was persisting even before the storage was broken",
      timeout: 20_000,
    })
    .toBeGreaterThan(0);
  await setQuotaFailure(worker, -1);

  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.engine.userNoteAdd("Gen 1:1", "a note on a full disk", "2026-07-29T00:00:00Z");
  });

  const notice = page.locator(".toast.warn");
  await expect(
    notice,
    "the save to IndexedDB failed and the reader was never told — the note exists only in this tab",
  ).toBeVisible({ timeout: 20_000 });
  await expect(notice).toContainText(/Couldn't save your last change/);
  expect(
    await userValuesContaining(page, "a note on a full disk"),
    "the notice claimed a failure but the bytes did land — this test is not testing a failure",
  ).toBe(0);
  await page.waitForTimeout(3_500);
  await expect(notice, "the failure notice faded like an ordinary toast").toBeVisible();

  await expect
    .poll(() => putAttempts(worker), {
      message: "the failed save was never retried — one refused write and the note was abandoned",
      timeout: 20_000,
    })
    .toBeGreaterThan(1);

  await setQuotaFailure(worker, 0);
  await expect
    .poll(() => userValuesContaining(page, "a note on a full disk"), {
      message: "storage started accepting writes again and the abandoned note never followed",
      timeout: 30_000,
    })
    .toBeGreaterThan(0);
  await expect(notice, "the save succeeded but the notice stayed up").toBeHidden({ timeout: 10_000 });
});

test("a note written 5 ms before the tab is put away still reaches storage", async ({ page }) => {
  await boot(page);
  const worker = await engineWorker(page);

  await worker.evaluate(() => {
    const g = self as any;
    const real = self.setTimeout;
    g.__frozen = 0;
    (self as any).setTimeout = function (fn: any, ms?: number, ...rest: any[]) {
      if (typeof ms === "number" && ms > 0 && ms <= 200) {
        g.__frozen++;
        return real.call(self, () => {}, 1e9);
      }
      return real.call(self, fn, ms as any, ...rest);
    };
  });

  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.engine.userNoteAdd("Ps 23:1", "written just before leaving", "2026-07-29T00:00:00Z");
    await new Promise((r) => setTimeout(r, 5));
  });

  expect(
    await worker.evaluate(() => (self as any).__frozen ?? 0),
    "no short timer was suppressed, so the debounce could still have done the saving",
  ).toBeGreaterThan(0);
  expect(
    await userValuesContaining(page, "written just before leaving"),
    "the note reached storage without a flush — the debounce was not actually frozen",
  ).toBe(0);
  await page.waitForTimeout(800);
  expect(await userValuesContaining(page, "written just before leaving")).toBe(0);

  await page.evaluate(() => dispatchEvent(new Event("pagehide")));

  await expect
    .poll(() => userValuesContaining(page, "written just before leaving"), {
      message:
        "the tab was put away 5 ms after the note was written and the note never reached storage — " +
        "the 50 ms debounce ate it",
      timeout: 20_000,
    })
    .toBeGreaterThan(0);
});

test("the theme survives a fast close, with no explicit flush", async ({ page }) => {
  await boot(page);

  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.showSettings = true;
    s.settingsPage = "appearance";
  });
  await page.locator('[data-surface="theme-open"]').click();
  await page.getByRole("radio", { name: "Night (true black)" }).click();
  await page.evaluate(() => ((window as any).__plumbline.showSettings = false));

  await page.reload({ timeout: 45_000 });
  await boot(page);

  expect(
    await page.evaluate(() => (window as any).__plumbline.config.theme),
    "the theme chosen last launch must survive a fast close",
  ).toBe("night");
});
