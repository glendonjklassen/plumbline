import { expect, test, type Page } from "@playwright/test";

test.setTimeout(240_000);

const PUNJABI_WALK = "ਮੁਕਤੀ ਕਿਵੇਂ ਮਿਲਦੀ ਹੈ";

async function booted(page: Page): Promise<void> {
  await expect(page).toHaveTitle("Plumbline Bible");
  await expect(page.locator(".subtitle")).toHaveText(/\S+ \d+/, { timeout: 120_000 });
}

test("a link's language picks the Bible for a reader who never chose one", async ({ page }) => {
  await page.goto("/");
  await booted(page);
  expect(await page.evaluate(() => localStorage.getItem("plumbline.lang"))).toBe("en");
  expect(await page.evaluate(() => localStorage.getItem("plumbline.langChosen"))).toBeNull();

  await page.goto(`/?lang=pa&thread=${encodeURIComponent(PUNJABI_WALK)}`);
  await expect(page.locator(".present .overview")).toBeVisible({ timeout: 180_000 });
  expect(await page.evaluate(() => document.documentElement.lang)).toBe("pa");
  await expect(page.locator(".present .title")).toContainText(PUNJABI_WALK);
  const firstVerse = page.locator(".overview .entry .body").first();
  await expect(firstVerse).toHaveText(/[਀-੿]/, { timeout: 60_000 });
  expect(await page.evaluate(() => localStorage.getItem("plumbline.langChosen"))).toBe("1");
});

test("the Bible follows the language the engine resolves, whatever the corpus hint said", async ({ page }) => {
  await page.goto("/");
  await booted(page);
  await page.evaluate(() => localStorage.setItem("plumbline.langChosen", "1"));
  expect(await page.evaluate(() => localStorage.getItem("plumbline.lang"))).toBe("en");

  await page.goto(`/?lang=pa&thread=${encodeURIComponent(PUNJABI_WALK)}`);
  await expect(page.locator(".present .overview")).toBeVisible({ timeout: 180_000 });
  expect(await page.evaluate(() => document.documentElement.lang)).toBe("pa");
  const firstVerse = page.locator(".overview .entry .body").first();
  await expect(firstVerse).toHaveText(/[਀-੿]/, { timeout: 60_000 });
  const trace = (await page.evaluate(() => (window as any).__plumbline.rpc.bootTrace())) as [string, number][];
  const stages = trace.map(([k]) => k);
  expect(stages.find((k) => k.startsWith("corpus loaded"))).toBe("corpus loaded (corpusCache)");
  expect(stages.some((k) => k.startsWith("corpus reconciled (corpus:pa"))).toBe(true);
});

test("a stashed link is honoured by the build that reloads into it", async ({ page }) => {
  await page.addInitScript(() => {
    if (!sessionStorage.getItem("plumbline.retriedLink"))
      sessionStorage.setItem("plumbline.pendingLink", "?thread=Romans%20Road");
  });
  await page.goto("/");
  await booted(page);
  await expect(page.locator(".present .title")).toContainText("Romans Road", { timeout: 60_000 });
  expect(await page.evaluate(() => sessionStorage.getItem("plumbline.pendingLink"))).toBeNull();
  expect(await page.evaluate(() => sessionStorage.getItem("plumbline.retriedLink"))).toBe("?thread=Romans%20Road");
});
