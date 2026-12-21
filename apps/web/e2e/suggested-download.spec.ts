import { expect, test, type Page } from "@playwright/test";

test.setTimeout(240_000);

const BUNDLE = "weaves/suggested.bundle.json";

function watchPack(page: Page): string[] {
  const seen: string[] = [];
  page.on("request", (r) => {
    const u = r.url();
    if (u.includes("/pack/")) seen.push(u);
  });
  return seen;
}

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page).toHaveTitle("Plumbline Bible");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

async function settle(page: Page): Promise<void> {
  await page.waitForFunction(
    async () => {
      const w = (window as any).__plumbline;
      if (!w?.rpc) return false;
      const st = await w.rpc.suggestedState().catch(() => null);
      return st !== null;
    },
    undefined,
    { timeout: 90_000 },
  );
  await page.waitForTimeout(2_000);
}

async function openSettings(page: Page): Promise<void> {
  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.showSettings = true;
    s.settingsPage = "downloads";
  });
  await expect(page.getByText("Suggested weaves")).toBeVisible({ timeout: 30_000 });
}

test("a first visit never fetches the optional bundle", async ({ page }) => {
  const packed = watchPack(page);
  await boot(page);
  await settle(page);

  expect(packed.length).toBeGreaterThan(0);
  expect(packed.filter((u) => u.includes(BUNDLE))).toEqual([]);

  const st = await page.evaluate(() => (window as any).__plumbline.rpc.suggestedState());
  expect(st).toMatchObject({ available: true, installed: false });
  expect(st.gzBytes).toBeGreaterThan(0);
});

test("asking for it downloads it once, and the weaves arrive", async ({ page }) => {
  const packed = watchPack(page);
  await boot(page);
  await settle(page);
  await openSettings(page);

  const before = await page.evaluate(async () => {
    const w = (window as any).__plumbline;
    return (await w.rpc.call("suggestedWeaves"))?.suggested?.length ?? 0;
  });

  await page.getByRole("button", { name: "Download", exact: true }).click();
  await expect(page.getByText(/Installed\./)).toBeVisible({ timeout: 90_000 });
  await expect(page.getByRole("button", { name: "Download", exact: true })).toHaveCount(0);

  expect(packed.filter((u) => u.includes(BUNDLE)).length).toBe(1);

  const after = await page.evaluate(async () => {
    const w = (window as any).__plumbline;
    return (await w.rpc.call("suggestedWeaves"))?.suggested?.length ?? 0;
  });
  expect(after).toBeGreaterThan(before);
  expect(after).toBeGreaterThan(100);
});

test("a reload after installing neither forgets nor re-downloads", async ({ page }) => {
  await boot(page);
  await settle(page);
  await openSettings(page);
  await page.getByRole("button", { name: "Download", exact: true }).click();
  await expect(page.getByText(/Installed\./)).toBeVisible({ timeout: 90_000 });
  const installed = await page.evaluate(async () => {
    const w = (window as any).__plumbline;
    return (await w.rpc.call("suggestedWeaves"))?.suggested?.length ?? 0;
  });

  const packed = watchPack(page);
  await page.reload();
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
  await settle(page);

  expect(packed.filter((u) => u.includes(BUNDLE))).toEqual([]);
  const st = await page.evaluate(() => (window as any).__plumbline.rpc.suggestedState());
  expect(st.installed).toBe(true);
  const still = await page.evaluate(async () => {
    const w = (window as any).__plumbline;
    return (await w.rpc.call("suggestedWeaves"))?.suggested?.length ?? 0;
  });
  expect(still).toBe(installed);

  const pinned = await page.evaluate(async () => {
    const hit = await caches.match(new URL("__depot/pack-pin.json", location.href).href, { ignoreVary: true });
    const pin = hit ? await hit.json() : null;
    const entry = (pin?.files ?? []).find((f: { path: string }) => f.path === "weaves/suggested.bundle.json");
    return { hasPin: pin !== null, url: entry?.url ?? null };
  });
  expect(pinned).toEqual({ hasPin: true, url: null });
});

async function seedUserFile(page: Page, path: string, text: string): Promise<void> {
  await page.evaluate(
    async ({ path, text }) => {
      const db = await new Promise<IDBDatabase>((res, rej) => {
        const r = indexedDB.open("plumbline", 1);
        r.onsuccess = () => res(r.result);
        r.onerror = () => rej(r.error);
      });
      await new Promise<void>((res, rej) => {
        const tx = db.transaction("user", "readwrite");
        tx.objectStore("user").put(new TextEncoder().encode(text), path);
        tx.oncomplete = () => res();
        tx.onerror = () => rej(tx.error);
      });
    },
    { path, text },
  );
}

async function readUserFile(page: Page, path: string): Promise<string | null> {
  return page.evaluate(async (path) => {
    const db = await new Promise<IDBDatabase>((res, rej) => {
      const r = indexedDB.open("plumbline", 1);
      r.onsuccess = () => res(r.result);
      r.onerror = () => rej(r.error);
    });
    const raw = await new Promise<unknown>((res) => {
      const q = db.transaction("user").objectStore("user").get(path);
      q.onsuccess = () => res(q.result);
      q.onerror = () => res(null);
    });
    if (!raw) return null;
    const bytes = raw instanceof Uint8Array ? raw : new Uint8Array(raw as ArrayBuffer);
    return new TextDecoder().decode(bytes);
  }, path);
}

test("the reader's own copy of a suggestion survives the install", async ({ page }) => {
  await boot(page);
  await settle(page);

  const path = "weaves/suggested/accounted-as-sheep-for-the-slaughter.json";
  const mine = JSON.stringify({
    format: "overlay-weave-v2",
    name: "MINE — do not overwrite",
    kind: "quotation",
    tokenization: "kjv1769-tok2",
    notes: "",
    notesSource: "",
    created: "2026-01-01T00:00:00Z",
    approved: false,
    links: [],
  });
  await seedUserFile(page, path, mine);
  await page.reload();
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
  await settle(page);

  await openSettings(page);
  await page.getByRole("button", { name: "Download", exact: true }).click();
  await expect(page.getByText(/Installed\./)).toBeVisible({ timeout: 90_000 });

  expect(await readUserFile(page, path)).toContain("MINE — do not overwrite");
  const count = await page.evaluate(
    async () => ((await (window as any).__plumbline.rpc.call("suggestedWeaves"))?.suggested ?? []).length,
  );
  expect(count).toBeGreaterThan(100);
});
