import { expect, test, type Page } from "@playwright/test";

interface Item {
  kind: string;
  text: string;
  verse: string | null;
  row?: string;
  links?: number[];
  part?: string;
  x: number;
  y: number;
  w: number;
  h: number;
}

async function boot(page: Page): Promise<void> {
  await page.setViewportSize({ width: 420, height: 860 });
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(page.locator('.pane .mirror p[data-verse="16"]')).toHaveCount(1, { timeout: 90_000 });
}

function painted(page: Page): Promise<Item[]> {
  return page.evaluate(() => [...((globalThis as any).__plumblinePaint?.items?.deref() ?? [])]);
}

async function openReading(page: Page) {
  await page.getByLabel("Menu").click();
  await page.locator(".menu").getByRole("button", { name: "Settings" }).click();
  const dialog = page.locator('[data-surface="settings"]');
  await dialog.locator('[data-settings-open="reading"]').click();
  return dialog;
}

test("the Greek is off until it is switched on, then sits with each verse and matches on a tap", async ({ page }) => {
  await boot(page);
  expect((await painted(page)).some((it) => it.row)).toBe(false);

  const dialog = await openReading(page);
  await expect(dialog.locator("[data-row-size]")).toHaveCount(0);
  await expect(dialog.locator("[data-rows-guide]")).toHaveCount(0);
  await dialog.locator('[data-row="greek"]').check();
  await dialog.locator('[data-row="roman"]').check();
  await expect(dialog.locator("[data-row-size]")).toHaveCount(2);
  await expect(dialog.locator('[data-row-size="greek"]')).toHaveValue("75");
  await expect(dialog.locator("[data-rows-guide]")).toHaveCount(1);
  await page.keyboard.press("Escape");

  await expect.poll(async () => (await painted(page)).some((it) => it.row === "greek"), { timeout: 60_000 }).toBe(true);
  const items = await painted(page);
  const of = (row: string | undefined, text: string) =>
    items.find((it) => it.kind === "word" && it.row === row && it.verse === "John 3:16" && it.text === text);
  const greek = of("greek", "ἠγάπησεν");
  const said = of("roman", "eegápeesen");
  const loved = of(undefined, "loved");
  expect(greek && said && loved).toBeTruthy();
  expect(said!.x).toBe(greek!.x);
  expect(said!.y).toBeGreaterThan(greek!.y);
  expect(loved!.y).toBeGreaterThan(said!.y);
  expect(loved!.links).toEqual(greek!.links);
  expect(greek!.h).toBeLessThan(loved!.h);
  expect(items.some((it) => it.kind === "mark")).toBe(false);
  await expect(page.locator('.pane .mirror p[data-verse="16"]')).toContainText("For God so loved the world");
  await expect(page.locator('.pane .mirror p[data-verse="16"]')).not.toContainText("ἠγάπησεν");

  const first = items.find((it) => it.kind === "word" && it.row === "greek" && it.links?.length)!;
  const box = (await page.locator(".pane canvas").first().boundingBox())!;
  const origin = await page.evaluate(() => {
    const s = (window as any).__plumbline;
    return { scrollY: s.panes[0].scrollY as number };
  });
  const left = box.x + (await marginX(page)) + first.x;
  await page.mouse.click(left + first.w / 2, box.y + 28 + first.y - origin.scrollY + first.h / 2);
  await expect(page.getByText("Tap again for word study")).toBeVisible();

  const alone = items.find((it) => it.kind === "word" && !it.row && !it.links?.length && it.y > first.y)!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.wheel(0, Math.max(0, alone.y - 300));
  const scrolled = () => page.evaluate(() => (window as any).__plumbline.panes[0].scrollY as number);
  await expect.poll(scrolled).toBeGreaterThanOrEqual(Math.min(1, alone.y - 300));
  await page.waitForTimeout(600);
  const at = { x: box.x + (await marginX(page)) + alone.x + alone.w / 2, y: box.y + 28 + alone.y - (await scrolled()) + alone.h / 2 };
  const panel = () => page.evaluate(() => (window as any).__plumbline.panel?.kind ?? null);
  await page.mouse.click(at.x, at.y);
  await page.waitForTimeout(400);
  expect(await panel(), "a word with no partner opened its card on the first tap").toBeNull();
  await page.mouse.click(at.x, at.y);
  await expect.poll(panel).toBe("wordUsage");
});

async function marginX(page: Page): Promise<number> {
  return page.evaluate(() => {
    const s = (window as any).__plumbline;
    const canvas = document.querySelector(".pane canvas") as HTMLCanvasElement;
    const width = canvas.clientWidth;
    const side = Math.max(Number(s.config.sideMargin ?? 28), s.config.pageTurn ? 44 : 0);
    const column = Math.max(120, Math.min(width - 2 * side, 720));
    return Math.max(side, (width - column) / 2);
  });
}

test("an aligned verse joins the article to its noun and a helper word to its verb", async ({ page }) => {
  await boot(page);
  const dialog = await openReading(page);
  await dialog.locator('[data-row="greek"]').check();
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await painted(page)).some((it) => it.row === "greek"), { timeout: 60_000 }).toBe(true);
  const items = (await painted(page)).filter((it) => it.kind === "word" && it.verse === "John 3:16");
  const greek = items.filter((it) => it.row === "greek");
  const bible = items.filter((it) => !it.row);
  const linksOf = (row: Item[], text: string) => row.find((it) => it.text === text)?.links;
  const article = greek.findIndex((it) => it.text === "ὁ") + 1;
  expect(article, "the verse has no article").toBeGreaterThan(0);
  expect(linksOf(greek, "ὁ")).toEqual([article, article + 1]);
  expect(linksOf(greek, "Θεὸς")).toEqual([article, article + 1]);
  expect(linksOf(bible, "God")).toEqual([article, article + 1]);
  expect(linksOf(bible, "he"), "the helper word carries no number of its own").toEqual(linksOf(bible, "gave"));
  expect(linksOf(bible, "gave")).toEqual(linksOf(greek, "ἔδωκεν,"));
  const partOf = (row: Item[], text: string) => row.find((it) => it.text === text)?.part;
  expect(partOf(greek, "ὁ"), "the article helps its noun").toBe("helper");
  expect(partOf(greek, "Θεὸς")).toBeUndefined();
  expect(partOf(bible, "he"), "a word the verb's form supplies helps the verb").toBe("helper");
  expect(partOf(bible, "gave")).toBeUndefined();
});

test("a chapter the Greek does not hold is the plain page", async ({ page }) => {
  await boot(page);
  const dialog = await openReading(page);
  await dialog.locator('[data-row="greek"]').check();
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await painted(page)).some((it) => it.row === "greek"), { timeout: 60_000 }).toBe(true);
  await page.evaluate(() => (window as any).__plumbline.navigate(0, "Gen", 1));
  await expect(page.locator('.pane .mirror p[data-verse="1"]')).toContainText("In the beginning", { timeout: 30_000 });
  await expect.poll(async () => (await painted(page)).some((it) => it.row)).toBe(false);
});

test("the Greek arrives by itself after its download failed", async ({ page }) => {
  let refusing = true;
  let refused = 0;
  await page.route(/tr1894/, (r) => {
    if (!refusing) return r.continue();
    refused++;
    return r.abort();
  });
  await boot(page);
  const before = refused;
  const dialog = await openReading(page);
  await dialog.locator('[data-row="greek"]').check();
  await page.keyboard.press("Escape");
  await expect.poll(() => refused, { timeout: 60_000 }).toBeGreaterThan(before);
  await page.waitForTimeout(500);
  expect((await painted(page)).some((it) => it.row)).toBe(false);

  refusing = false;
  await expect.poll(async () => (await painted(page)).some((it) => it.row === "greek"), { timeout: 60_000 }).toBe(true);
});

test("the Bible has no switch, and the Greek is copied by its own menu row, never the Latin letters", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => {
    (window as any).__copied = [];
    navigator.clipboard.writeText = async (t: string) => void (window as any).__copied.push(t);
  });
  const openMenu = (refKey: string) =>
    page.evaluate((refKey) => ((window as any).__plumbline.contextMenu = { refKey, x: 40, y: 200 }), refKey);
  const copied = () => page.evaluate(() => (window as any).__copied as string[]);
  const greekRow = page.locator('.menu [data-copy="greek"]');

  await openMenu("John 3:16");
  await expect(page.locator(".menu").getByRole("button", { name: "Copy", exact: true })).toBeVisible();
  await expect(greekRow).toHaveCount(0);
  await page.keyboard.press("Escape");

  const dialog = await openReading(page);
  await expect(dialog.locator('[data-row="bible"]')).toHaveCount(0);
  await dialog.locator('[data-row="greek"]').check();
  await dialog.locator('[data-row="roman"]').check();
  await page.keyboard.press("Escape");
  await expect.poll(async () => (await painted(page)).some((it) => it.row === "roman"), { timeout: 60_000 }).toBe(true);
  expect((await painted(page)).some((it) => it.kind === "word" && !it.row)).toBe(true);

  await openMenu("John 3:16");
  await page.locator(".menu").getByRole("button", { name: "Copy", exact: true }).click();
  await expect.poll(copied).toHaveLength(1);
  await openMenu("John 3:16");
  await greekRow.click();
  await expect.poll(copied).toHaveLength(2);
  const [bible, greek] = await copied();
  expect(bible).toContain("For God so loved");
  expect(bible).not.toMatch(/ἠγάπησεν|eegápeesen/);
  expect(greek).toContain("ἠγάπησεν");
  expect(greek).toMatch(/John 3:16$/);
  expect(greek).not.toMatch(/eegápeesen|For God/);
  expect(greek).not.toContain("\n");

  await openMenu("Gen 1:1");
  await expect(page.locator(".menu").getByRole("button", { name: "Copy", exact: true })).toBeVisible();
  await page.waitForTimeout(500);
  await expect(greekRow).toHaveCount(0);
});

test("the Old Testament shows the Hebrew from the right edge with its Latin letters under each word", async ({ page }) => {
  await boot(page);
  const dialog = await openReading(page);
  await dialog.locator('[data-row="greek"]').check();
  await dialog.locator('[data-row="roman"]').check();
  await page.keyboard.press("Escape");
  await page.evaluate(() => (window as any).__plumbline.navigate(0, "Gen", 1));

  const inVerse = (items: Item[]) => items.filter((it) => it.kind === "word" && it.verse === "Gen 1:1");
  await expect
    .poll(async () => inVerse(await painted(page)).some((it) => it.row === "greek"), { timeout: 90_000 })
    .toBe(true);
  const items = inVerse(await painted(page));
  const of = (row: string | undefined, text: string) => items.find((it) => it.row === row && it.text === text);
  const hebrew = items.filter((it) => it.row === "greek").sort((l, r) => r.x - l.x);
  const [first, second] = hebrew;
  const said = of("roman", "beresheet");
  const beginning = of(undefined, "beginning");
  const opens = of(undefined, "In");
  expect(first && second && said && beginning && opens).toBeTruthy();
  expect(second!.x + second!.w).toBeLessThan(first!.x);
  expect(said!.x + said!.w).toBeCloseTo(first!.x + first!.w, 3);
  expect(said!.y).toBeGreaterThan(first!.y);
  expect(beginning!.y).toBeGreaterThan(said!.y);
  expect(opens!.x).toBeLessThan(beginning!.x);
  expect(beginning!.links).toEqual(first!.links);
  expect(items.filter((it) => it.row === "greek").every((it) => it.x >= opens!.x)).toBe(true);
});
