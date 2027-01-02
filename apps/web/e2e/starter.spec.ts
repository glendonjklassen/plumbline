import { expect, test, type Page } from "@playwright/test";

test.use({ storageState: { cookies: [], origins: [] } });

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

async function held(page: Page): Promise<{ plans: string[]; cards: string[]; prayers: string[]; files: Record<string, string> }> {
  return page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const d = new Date();
    const day = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
    const files: Record<string, string> = {};
    for (const [path, bytes] of await s.rpc.exportUserData()) files[path] = new TextDecoder().decode(bytes);
    return {
      plans: ((await s.rpc.call("plans", "")).running ?? []).map((p: any) => p.id as string),
      cards: ((await s.rpc.call("memoryCoverage", new Date().toISOString())).cards ?? []).map((c: any) => c.ref as string),
      prayers: ((await s.rpc.call("prayers", day)).praying ?? []).map((p: any) => p.title as string),
      files,
    };
  });
}

test("a new home starts with a prayer, John 3:16 to memorize and Bible in a year under way", async ({ page }) => {
  await boot(page);
  const home = await held(page);
  expect(home.plans).toEqual(["bible-365"]);
  expect(home.cards).toEqual(["John 3:16"]);
  expect(home.prayers).toEqual(["Open thou mine eyes, that I may behold wondrous things out of thy law. (Psalm 119:18)"]);

  const fresh = (stamp: string) => Date.now() - Date.parse(stamp) < 10 * 60_000;
  const prayer = JSON.parse(Object.entries(home.files).find(([path]) => path.startsWith("prayers/"))![1]);
  expect(fresh(prayer.created), "the prayer is dated the day the home began").toBe(true);
  expect(prayer.ongoing).toBe(true);
  expect(fresh(JSON.parse(home.files["memory/john-3-16.json"]).created)).toBe(true);

  await expect(page.locator(".plan-chip-row [data-memory]")).toHaveAttribute("data-memory", "1", { timeout: 30_000 });
  await expect(page.locator(".plan-chip-row [data-prayer]")).toHaveText("1 prayer");
  await expect(page.locator(".plan-chip-row .plan-chip[aria-label^='Day 1 · ']")).toHaveCount(1);
});

test("what the reader deletes from a new home stays deleted", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    for (const call of [["memoryRemove", "John 3:16"], ["planStop", "bible-365"]]) {
      const err = await s.author(...call);
      if (err) throw new Error(err);
    }
    await s.rpc.flush();
  });
  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  const home = await held(page);
  expect(home.plans).toEqual([]);
  expect(home.cards).toEqual([]);
});

test("a home that already holds something is given nothing", async ({ page }) => {
  await page.addInitScript(() => {
    if (sessionStorage.getItem("began")) return;
    sessionStorage.setItem("began", "1");
    localStorage.setItem("plumbline:starter", "off");
  });
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const err = await s.author("memoryAdd", "Ps 23:1", new Date().toISOString());
    if (err) throw new Error(err);
    await s.rpc.flush();
    localStorage.removeItem("plumbline:starter");
  });
  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  const home = await held(page);
  expect(home.plans).toEqual([]);
  expect(home.cards).toEqual(["Ps 23:1"]);
  expect(home.prayers).toEqual([]);
});
