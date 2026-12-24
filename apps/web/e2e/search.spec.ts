import { readFileSync } from "node:fs";
import { expect, test, type Page } from "@playwright/test";
import { topBar } from "./chrome-helpers";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await topBar(page);
  await expect(page).toHaveTitle("Plumbline Bible");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

async function settleBackground(page: Page): Promise<void> {
  const traceLen = () =>
    page.evaluate(async () => ((await (window as any).__plumbline.rpc.bootTrace()) ?? []).length);
  const deadline = Date.now() + 120_000;
  let prev = -1;
  for (;;) {
    const n = await traceLen();
    if (n === prev && n > 10) return;
    if (Date.now() > deadline) {
      throw new Error(`the background pipeline never stopped appending boot-trace entries (${n})`);
    }
    prev = n;
    await new Promise((r) => setTimeout(r, 1500));
  }
}

async function openSearch(page: Page) {
  await page.getByLabel("Open search").click();
  const field = page.getByLabel("Search", { exact: true });
  await expect(field).toBeFocused();
  return field;
}

async function watchSearches(page: Page): Promise<void> {
  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    const asked: string[] = [];
    (window as any).__asked = asked;
    const call = s.rpc.call.bind(s.rpc);
    s.rpc.call = (method: string, ...args: unknown[]) => {
      if (method === "searchBlocksScoped") asked.push(String(args[0]));
      return call(method, ...args);
    };
  });
}

test("a burst of keystrokes reaches the engine as one query", async ({ page }) => {
  await boot(page);
  await settleBackground(page);
  await watchSearches(page);

  const field = await openSearch(page);

  const word = "shepherd";
  await page.keyboard.type(word, { delay: 15 });
  expect(await field.inputValue(), "the field itself must never lag the keyboard").toBe(word);

  await expect
    .poll(() => page.evaluate(() => ((window as any).__asked as string[]).at(-1)), { timeout: 15_000 })
    .toBe(word);
  await page.waitForTimeout(1000);

  const asked: string[] = await page.evaluate(() => (window as any).__asked);
  const real = asked.filter((q) => q !== "");
  expect(
    real.length,
    `a typed word must reach the engine once per pause, not once per keystroke — ` +
      `${word.length} characters produced ${JSON.stringify(real)}`,
  ).toBeLessThanOrEqual(3);
  expect(real.at(-1), "and the query that lands is the whole word").toBe(word);
});

test("the cache keeps one search answer, not one per query", async ({ page }) => {
  await boot(page);
  await settleBackground(page);

  const r = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const before = s.cacheSize as number;
    const queries = ["shep", "sheph", "shephe", "shepher", "shepherd", "shepherds"];
    for (const q of queries) await s.fetchQ("searchBlocksScoped", q, "all");
    const held = queries.filter((q) => s.q("searchBlocksScoped", q, "all") !== null);
    return {
      held,
      asked: queries.length,
      cap: s.constructor.PER_METHOD_CAP.searchBlocksScoped as number,
      grew: (s.cacheSize as number) - before,
      last: queries[queries.length - 1],
    };
  });

  expect(r.asked, "the flood must ask for more searches than the cap").toBeGreaterThan(r.cap);
  expect(r.held.length, "only the search on screen is worth keeping").toBe(r.cap);
  expect(r.held, "and it is the most recent one, not the first").toEqual([r.last]);
  expect(r.grew, "six searches must not cost six cache entries").toBeLessThanOrEqual(r.cap);
});

test("the glass opens a search screen, not a field in the bar", async ({ page }) => {
  await page.setViewportSize({ width: 412, height: 915 });
  await boot(page);

  await expect(page.locator("header .search")).toHaveCount(0);
  const field = await openSearch(page);

  const box = (await field.boundingBox())!;
  expect(box.width / 412).toBeGreaterThan(0.8);

  await field.fill("shepherd");
  await expect(page.getByRole("button", { name: /Psalms 23:1/ }).first()).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: /Psalms 23:1/ }).first().click();
  await expect(page.locator(".subtitle")).toHaveText("Psalms 23", { timeout: 30_000 });
});

test("a scope chip narrows the search", async ({ page }) => {
  await boot(page);
  const field = await openSearch(page);
  await field.fill("shepherd");

  const count = async (): Promise<number> => {
    const head = await page.locator('[data-surface="search results"] >> text=/\\d+ results?/').first().textContent();
    return Number(/(\d[\d,]*)/.exec(head ?? "")?.[1]?.replace(/,/g, "") ?? -1);
  };
  await expect.poll(count, { timeout: 30_000 }).toBeGreaterThan(0);
  const everywhere = await count();

  await page.getByRole("button", { name: "New Testament" }).click();
  await expect.poll(count, { timeout: 30_000 }).toBeLessThan(everywhere);
  const nt = await count();

  await page.getByRole("button", { name: "Old Testament" }).click();
  await expect.poll(count, { timeout: 30_000 }).not.toBe(nt);
  const ot = await count();

  expect(ot + nt, `everywhere ${everywhere}, OT ${ot}, NT ${nt}`).toBe(everywhere);
});

test("a custom chapter range narrows the search", async ({ page }) => {
  await boot(page);
  const field = await openSearch(page);
  await field.fill("God");

  const count = async (): Promise<number> => {
    const head = await page.locator('[data-surface="search results"] >> text=/\\d+ results?/').first().textContent();
    return Number(/(\d[\d,]*)/.exec(head ?? "")?.[1]?.replace(/,/g, "") ?? -1);
  };
  await expect.poll(count, { timeout: 30_000 }).toBeGreaterThan(0);
  const everywhere = await count();

  await page.getByRole("button", { name: "Range…" }).click();
  const [fromBook, fromCh, toBook, toCh] = await page.locator(".range-panel select").all();
  await fromBook.selectOption({ label: "Genesis" });
  await fromCh.selectOption("1");
  await toBook.selectOption({ label: "Genesis" });
  await toCh.selectOption("50");
  await page.getByRole("button", { name: "Search this range" }).click();
  await expect.poll(count, { timeout: 30_000 }).toBeLessThan(everywhere);
  const wholeBook = await count();

  await page.getByRole("button", { name: "Range…" }).click();
  await (await page.locator(".range-panel select").all())[3].selectOption("3");
  await page.getByRole("button", { name: "Search this range" }).click();
  await expect.poll(count, { timeout: 30_000 }).toBeLessThan(wholeBook);
  expect(await count()).toBeGreaterThan(0);

  await expect(page.getByRole("button", { name: /Genesis 1–3/ })).toBeVisible();
});

test("a canon preset searches its whole section", async ({ page }) => {
  await boot(page);
  const field = await openSearch(page);
  await field.fill("God");

  const count = async (): Promise<number> => {
    const head = await page.locator('[data-surface="search results"] >> text=/\\d+ results?/').first().textContent();
    return Number(/(\d[\d,]*)/.exec(head ?? "")?.[1]?.replace(/,/g, "") ?? -1);
  };
  await expect.poll(count, { timeout: 30_000 }).toBeGreaterThan(0);

  await page.getByRole("button", { name: "Range…" }).click();
  await page.getByRole("button", { name: /Gospels/ }).click();
  await expect.poll(count, { timeout: 30_000 }).toBeGreaterThan(0);
  const gospels = await count();

  await page.getByRole("button", { name: "Range…" }).click();
  const selects = await page.locator(".range-panel select").all();
  await selects[0].selectOption({ label: "Matthew" });
  await selects[1].selectOption("1");
  await selects[2].selectOption({ label: "Matthew" });
  await selects[3].selectOption("28");
  await page.getByRole("button", { name: "Search this range" }).click();
  await expect.poll(count, { timeout: 30_000 }).toBeLessThan(gospels);
});

const DE_CAT: Record<string, string> = JSON.parse(
  readFileSync(new URL("../../../crates/core/src/i18n/de.json", import.meta.url), "utf8"),
);

test.describe("a German reader", () => {
  test.use({ locale: "de-DE" });

  test("is offered the canon's sections in German", async ({ page }) => {
    await page.goto("/");
    const canvas = page.locator(".pane canvas").first();
    await expect(canvas).toBeVisible({ timeout: 90_000 });

    await page.getByLabel(DE_CAT["common.openSearch"]).click();
    await page.getByRole("button", { name: DE_CAT["search.scopeRange"] }).click();
    await expect(page.getByRole("button", { name: /Evangelien/ })).toBeVisible({ timeout: 30_000 });
    await expect(page.getByRole("button", { name: /Gesetz/ })).toBeVisible();
    await expect(page.getByRole("button", { name: /^Gospels/ })).toHaveCount(0);
  });
});

test("a match chip narrows the search, and every chip says what it would find", async ({ page }) => {
  await boot(page);
  const field = await openSearch(page);
  await field.fill("worker");

  const count = async (): Promise<number> => {
    const head = await page.locator('[data-surface="search results"] >> text=/\\d+ results?/').first().textContent();
    return Number(/(\d[\d,]*)/.exec(head ?? "")?.[1]?.replace(/,/g, "") ?? -1);
  };
  const chipCount = async (label: string): Promise<number> => {
    const chip = page.getByRole("group", { name: "How to match" }).getByRole("button", { name: new RegExp(`^${label}`) });
    const n = await chip.locator(".count").textContent();
    return Number((n ?? "").replace(/,/g, ""));
  };
  await expect.poll(count, { timeout: 30_000 }).toBeGreaterThan(0);

  const forms = await count();
  await expect.poll(() => chipCount("Word forms"), { timeout: 30_000 }).toBe(forms);
  const exact = await chipCount("Exact");
  const similar = await chipCount("Similar");
  expect(exact, `exact ${exact} < forms ${forms}`).toBeLessThan(forms);
  expect(exact).toBeGreaterThan(0);
  expect(similar, `similar ${similar} >= forms ${forms}`).toBeGreaterThanOrEqual(forms);

  await page.getByRole("button", { name: /^Exact/ }).click();
  await expect.poll(count, { timeout: 30_000 }).toBe(exact);
  await expect(page.locator('[data-surface="search results"]').getByText("word form")).toHaveCount(0);

  await page.getByRole("button", { name: /^Similar/ }).click();
  await expect.poll(count, { timeout: 30_000 }).toBe(similar);
});
