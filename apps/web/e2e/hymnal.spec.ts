import { expect, test, type Page } from "@playwright/test";
import { topBar } from "./chrome-helpers";

async function boot(page: Page, vp = { width: 1280, height: 900 }): Promise<void> {
  await page.setViewportSize(vp);
  await page.goto("/");
  await topBar(page);
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

async function openHymnal(page: Page): Promise<void> {
  await page.evaluate(() => ((window as any).__plumbline.screen = "hymnal"));
  await expect(page.locator('section[aria-label="Hymnal"]')).toBeVisible();
  await expect(page.locator(".row").first()).toBeVisible({ timeout: 60_000 });
}

test("the hymnal is a destination, and it has hymns in it", async ({ page }) => {
  await boot(page);
  await openHymnal(page);
  expect(await page.locator(".row").count()).toBeGreaterThan(5);
  const first = page.locator(".row").first();
  await expect(first.locator(".num")).not.toBeEmpty();
  await expect(first.locator(".rtitle")).not.toBeEmpty();
});

test("phone: its tab reaches it, and Read comes back", async ({ page }) => {
  await boot(page, { width: 390, height: 780 });
  const bar = page.locator("nav.bottom-nav");
  await expect(bar).toBeVisible();
  await expect(bar.locator("button")).toHaveCount(5);

  await bar.getByRole("button", { name: "Sing" }).click();
  await expect(page.locator('section[aria-label="Hymnal"]')).toBeVisible();
  await bar.getByRole("button", { name: "Read" }).click();
  await expect(page.locator('section[aria-label="Hymnal"]')).toHaveCount(0);
  await expect(page.locator(".pane canvas").first()).toBeVisible();
});

test("the finder matches number, title and first line", async ({ page }) => {
  await boot(page);
  await openHymnal(page);
  const all = await page.locator(".row").count();

  const target = page.locator(".row").first();
  const num = ((await target.locator(".num").textContent()) ?? "").trim();
  const title = ((await target.locator(".rtitle").textContent()) ?? "").trim();
  const find = page.getByLabel("Find a hymn");

  await find.fill(num);
  await expect(page.locator(".row")).toHaveCount(1);
  await expect(page.locator(".row .rtitle")).toHaveText(title);

  await find.fill(title.slice(1, Math.min(title.length - 1, 12)));
  const byTitle = await page.locator(".row").count();
  expect(byTitle).toBeGreaterThanOrEqual(1);
  expect(byTitle).toBeLessThan(all);

  await find.fill("zzzznotahymn");
  await expect(page.locator(".row")).toHaveCount(0);
  await expect(page.locator(".empty")).toBeVisible();
});

test("the finder narrows by language — code, English name and endonym alike", async ({ page }) => {
  await boot(page);
  await openHymnal(page);
  const all = await page.locator(".row").count();

  const german = await page.evaluate(async () => {
    const ix = await (window as any).__plumbline.rpc.call("hymnal");
    return (ix?.hymns ?? []).filter((h: any) => Object.keys(h.titles ?? {}).includes("de")).length;
  });
  expect(german).toBeGreaterThan(0);
  expect(german).toBeLessThan(all);

  const find = page.getByLabel("Find a hymn");
  for (const q of ["de", "German", "deutsch", "DE"]) {
    await find.fill(q);
    await expect(page.locator(".row"), `"${q}" should list every German hymn`).toHaveCount(german);
  }

  const pickTitle = await page.evaluate(async () => {
    const ix = await (window as any).__plumbline.rpc.call("hymnal");
    const h = (ix?.hymns ?? []).find((x: any) => Object.keys(x.titles ?? {}).includes("de"));
    return h?.titles?.de ?? null;
  });
  expect(pickTitle).toBeTruthy();
  const slice = (pickTitle as string).slice(0, 6).toLowerCase();
  await find.fill(`de ${slice}`);
  const combined = await page.locator(".row").count();
  expect(combined).toBeGreaterThanOrEqual(1);
  expect(combined).toBeLessThanOrEqual(german);
});

test("language chips narrow the book and pick the text; a star files a favourite", async ({ page }) => {
  await boot(page);
  await openHymnal(page);
  const all = await page.locator(".row").count();
  const german = await page.evaluate(async () => {
    const ix = await (window as any).__plumbline.rpc.call("hymnal");
    return (ix?.hymns ?? []).filter((h: any) => Object.keys(h.titles ?? {}).includes("de")).length;
  });
  expect(german).toBeGreaterThan(0);
  expect(german).toBeLessThan(all);

  const chips = page.locator(".filters .chip");
  await expect(chips.first()).toHaveText("All");
  await expect(chips.first()).toHaveClass(/on/);
  await page.locator(".filters .chip", { hasText: "Deutsch" }).click();
  await expect(page.locator(".row")).toHaveCount(german);
  const firstDe = await page.evaluate(async () => {
    const ix = await (window as any).__plumbline.rpc.call("hymnal");
    return (ix?.hymns ?? []).find((h: any) => Object.keys(h.titles ?? {}).includes("de"))?.titles?.de ?? null;
  });
  await expect(page.locator(".row .rtitle").first()).toHaveText(firstDe as string);
  await page.getByLabel("Find a hymn").fill("zzzznotahymn");
  await expect(page.locator(".row")).toHaveCount(0);
  await page.getByLabel("Find a hymn").fill("");
  await page.locator(".filters .chip", { hasText: "All" }).click();
  await expect(page.locator(".row")).toHaveCount(all);

  const faves = page.locator(".filters .chip.faves");
  await faves.click();
  await expect(page.locator(".empty")).toHaveText(/No favourite hymns yet/);
  await faves.click();

  const title = ((await page.locator(".row .rtitle").first().textContent()) ?? "").trim();
  await page.locator(".row").first().click();
  await expect(page.locator(".stanza").first()).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Add to favourites" }).click();
  await expect(page.getByRole("button", { name: "Remove from favourites" })).toBeVisible();
  await page.getByRole("button", { name: "Back to the hymn list" }).click();
  await expect(page.locator(".row").first().locator(".rstar")).toBeVisible();
  await faves.click();
  await expect(page.locator(".row")).toHaveCount(1);
  await expect(page.locator(".row .rtitle")).toHaveText(title);
  const ids = await page.evaluate(async () => (await (window as any).__plumbline.rpc.call("hymnFavourites"))?.ids ?? []);
  expect(ids).toHaveLength(1);

  await page.locator(".row").first().click();
  await page.getByRole("button", { name: "Remove from favourites" }).click();
  await expect(page.getByRole("button", { name: "Add to favourites" })).toBeVisible();
  await page.getByRole("button", { name: "Back to the hymn list" }).click();
  await expect(page.locator(".empty")).toHaveText(/No favourite hymns yet/);
});

test("chords appear on request and transpose by a real interval", async ({ page }) => {
  await boot(page);
  await openHymnal(page);
  await page.locator(".row").first().click();
  await expect(page.locator(".stanza").first()).toBeVisible({ timeout: 60_000 });

  await expect(page.locator(".chord")).toHaveCount(0);

  await page.getByRole("button", { name: "Chords", exact: true }).click();
  const chords = page.locator(".chord");
  await expect(chords.first()).toBeVisible();
  const before = await chords.allTextContents();
  expect(before.length).toBeGreaterThan(2);

  const keyOf = async (): Promise<string> =>
    ((await page.locator(".transpose .key").textContent()) ?? "").trim();
  const startKey = await keyOf();

  await page.getByRole("button", { name: "Transpose up" }).click();
  await page.getByRole("button", { name: "Transpose up" }).click();
  await expect(page.locator(".transpose .key")).not.toHaveText(startKey);
  const after = await page.locator(".chord").allTextContents();

  expect(after.length).toBe(before.length);
  expect(after.join(" ")).not.toBe(before.join(" "));
  const roots = (xs: string[]): string[] => xs.map((c) => c.replace(/^[A-G][#b]?/, ""));
  expect(roots(after)).toEqual(roots(before));

  await page.getByRole("button", { name: "Transpose down" }).click();
  await page.getByRole("button", { name: "Transpose down" }).click();
  await expect(page.locator(".transpose .key")).toHaveText(startKey);
  expect(await page.locator(".chord").allTextContents()).toEqual(before);
});

test("a bilingual hymn switches language and keeps the tune's chart", async ({ page }) => {
  await boot(page);
  await openHymnal(page);

  const two = await page.evaluate(async () => {
    const ix = await (window as any).__plumbline.rpc.call("hymnal");
    return (ix?.hymns ?? []).find((h: any) => Object.keys(h.titles ?? {}).length > 1)?.id ?? null;
  });
  test.skip(!two, "no bilingual hymn in the shipped book yet");

  await page.evaluate((id) => ((window as any).__plumbline.hymn = { id, semis: 0 }), two);
  await expect(page.locator(".stanza").first()).toBeVisible({ timeout: 60_000 });
  await page.getByRole("button", { name: "Chords", exact: true }).click();

  const langs = page.locator(".langs .chip");
  await expect(langs).toHaveCount(2);
  const firstText = await page.locator(".lyric").first().textContent();
  const firstChords = await page.locator(".chord").allTextContents();

  await page.locator(".langs .chip:not(.on)").click();
  await expect(page.locator(".lyric").first()).not.toHaveText(firstText ?? "");
  expect((await page.locator(".chord").allTextContents())[0]).toBe(firstChords[0]);
});

test("sing mode is a fullscreen sunlight surface that Escape leaves", async ({ page }) => {
  await boot(page, { width: 390, height: 780 });
  await openHymnal(page);
  await page.locator(".row").first().click();
  await expect(page.locator(".stanza").first()).toBeVisible({ timeout: 60_000 });

  await page.locator("button.sing").click();
  const host = page.locator(".sing-host");
  await expect(host).toBeVisible();

  const box = (await host.boundingBox())!;
  const bar = (await page.locator("nav.bottom-nav").boundingBox())!;
  expect(box.x).toBeLessThanOrEqual(1);
  expect(box.width).toBeGreaterThan(388);
  expect(box.y + box.height).toBeLessThanOrEqual(bar.y + 1);

  const size = (sel: string) =>
    page.locator(sel).first().evaluate((el) => parseFloat(getComputedStyle(el).fontSize));
  expect(await size(".sline")).toBeGreaterThan(20);

  await page.keyboard.press("Escape");
  await expect(host).toHaveCount(0);
  await expect(page.locator(".stanza").first()).toBeVisible();
});

test("sing mode scrolls itself, and holds still when told to", async ({ page }) => {
  await boot(page, { width: 390, height: 780 });
  await openHymnal(page);
  await page.locator(".row").first().click();
  await expect(page.locator(".stanza").first()).toBeVisible({ timeout: 60_000 });
  await page.locator("button.sing").click();
  await expect(page.locator(".sing-host")).toBeVisible();

  const top = () => page.locator(".sbody").evaluate((el) => el.scrollTop);

  await expect(page.locator(".sing-host .key")).toHaveText("hold");
  await page.waitForTimeout(900);
  expect(await top()).toBe(0);

  for (let i = 0; i < 6; i++) await page.getByRole("button", { name: "Scroll faster" }).click();
  await page.waitForTimeout(700);
  const mid = await top();
  expect(mid).toBeGreaterThan(0);
  await page.waitForTimeout(700);
  expect(await top()).toBeGreaterThan(mid);

  await page.evaluate(() => ((window as any).__plumbline.hymnScroll = 0));
  await page.waitForTimeout(250);
  const stopped = await top();
  await page.waitForTimeout(700);
  expect(await top()).toBe(stopped);
});

test("a reader whose language has no text of a hymn is shown the English, not the first language on file", async ({ page }) => {
  await boot(page);
  await openHymnal(page);

  const pair = await page.evaluate(async () => {
    const ix = await (window as any).__plumbline.rpc.call("hymnal");
    const h = (ix?.hymns ?? []).find((x: any) => {
      const codes = Object.keys(x.titles ?? {});
      return codes.includes("en") && codes[0] !== "en";
    });
    return h ? { id: h.id, en: h.titles.en, first: h.titles[Object.keys(h.titles)[0]] } : null;
  });
  test.skip(!pair, "no hymn files a language ahead of English");

  await page.evaluate(() => ((window as any).__plumbline.hymnLang = "es"));
  await page.getByLabel("Find a hymn").fill(pair!.en);
  await expect(page.locator(".row .rtitle").first()).toHaveText(pair!.en);

  await page.evaluate((id) => ((window as any).__plumbline.hymn = { id, semis: 0 }), pair!.id);
  await expect(page.locator(".stanza").first()).toBeVisible({ timeout: 60_000 });
  await expect(page.locator(".langs .chip.on")).toHaveText("English");
});
