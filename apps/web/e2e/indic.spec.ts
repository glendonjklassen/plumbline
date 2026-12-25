import { expect, test, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";

const cat = (code: string): Record<string, string> =>
  JSON.parse(readFileSync(new URL(`../../../crates/core/src/i18n/${code}.json`, import.meta.url), "utf8"));

const EN = cat("en");
const PA = cat("pa");
const HI = cat("hi");

const GURMUKHI = /[਀-੿]/;
const DEVANAGARI = /[ऀ-ॿ]/;

interface Box {
  x: number;
  y: number;
  w: number;
  text: string;
  kind: string;
}

async function reader(page: Page, lang: Record<string, string>): Promise<void> {
  await page.goto("/");
  const canvas = page.locator(".pane canvas").first();
  await expect(canvas).toBeVisible({ timeout: 90_000 });
}

async function pick(page: Page, now: Record<string, string>, want: string): Promise<void> {
  await page.getByLabel(now["common.menu"]).click();
  await page.locator(".menu").getByRole("button", { name: now["shell.settings"] }).click();
  const dialog = page.locator('[data-surface="settings"]');
  await expect(dialog).toBeVisible();
  await dialog.locator('[data-settings-open="language"]').click();
  await page.evaluate(() => ((globalThis as any).__beforeSwitch = true));
  await dialog.getByLabel(now["settings.language"], { exact: true }).selectOption(want);
  await page.waitForFunction(() => !(globalThis as any).__beforeSwitch && !!(globalThis as any).__plumbline, undefined, {
    timeout: 180_000,
  });
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 180_000 });
}

async function boxes(page: Page): Promise<Box[]> {
  const read = () =>
    page.evaluate(() => {
      const items = (globalThis as any).__plumblinePaint?.items?.deref() ?? [];
      return items.map((i: any) => ({ x: i.x, y: i.y, w: i.w, text: i.text, kind: i.kind }));
    });
  await expect
    .poll(async () => (await read()).length, { timeout: 60_000, message: "no display list ever reached the painter" })
    .toBeGreaterThan(5);
  return await read();
}

async function settings(page: Page, lang: Record<string, string>, at: "language" | "appearance") {
  await page.getByLabel(lang["common.menu"]).click();
  await page.locator(".menu").getByRole("button", { name: lang["shell.settings"] }).click();
  const dialog = page.locator('[data-surface="settings"]');
  await expect(dialog).toBeVisible();
  await dialog.locator(`[data-settings-open="${at}"]`).click();
  await expect(dialog).toHaveAttribute("data-page", at);
  return dialog;
}

for (const lang of [
  { code: "pa", endonym: "ਪੰਜਾਬੀ", strings: PA, script: GURMUKHI, face: "Noto Serif Gurmukhi" },
  { code: "hi", endonym: "हिन्दी", strings: HI, script: DEVANAGARI, face: "Noto Serif Devanagari" },
]) {
  test(`${lang.code}: its own Bible, in a face that can set it, running left to right`, async ({ page }) => {
    await reader(page, EN);
    await pick(page, EN, lang.code);

    await expect(page.locator("html")).toHaveAttribute("dir", "ltr");
    await expect(page.locator("html")).toHaveAttribute("lang", lang.code);

    const words = (await boxes(page)).filter((b) => b.kind === "word");
    expect(words.length).toBeGreaterThan(3);
    expect(words.some((w) => lang.script.test(w.text)), `no ${lang.code} script in the reader`).toBe(true);

    const firstY = Math.min(...words.map((w) => w.y));
    const line = words.filter((w) => w.y === firstY);
    expect(line.length, "the first line has too few words to order").toBeGreaterThan(2);
    for (let i = 1; i < line.length; i++) {
      expect(line[i].x, `word ${i} is not right of word ${i - 1} — the line is mirrored`).toBeGreaterThan(
        line[i - 1].x,
      );
    }

    await expect
      .poll(async () => page.evaluate(() => (globalThis as any).__plumblinePaint?.bodyFont ?? ""), {
        timeout: 30_000,
        message: "no frame painted after the switch",
      })
      .toContain(lang.face);

    const dialog = await settings(page, lang.strings, "appearance");
    await expect(dialog.getByLabel(lang.strings["settings.textFont"], { exact: true })).toHaveCount(0);
    await expect(dialog.getByLabel(lang.strings["settings.chromeFont"], { exact: true })).toHaveCount(0);
  });
}

test("every picker names each language twice, in the reader's own words", async ({ page }) => {
  await reader(page, EN);
  const options = async (lang: Record<string, string>) =>
    (await settings(page, lang, "language"))
      .getByLabel(lang["settings.language"], { exact: true })
      .locator("option")
      .allTextContents();

  const en = await options(EN);
  for (const want of [
    "Deutsch (German)",
    `Español (Spanish) · ${EN["settings.languagePreview"]}`,
    `العربية (Arabic) · ${EN["settings.languagePreview"]}`,
    `ਪੰਜਾਬੀ (Punjabi) · ${EN["settings.languagePreview"]}`,
    `हिन्दी (Hindi) · ${EN["settings.languagePreview"]}`,
  ]) {
    expect(en, `the English picker does not offer "${want}"`).toContain(want);
  }
  expect(en).toContain("English");
  expect(en.join(" ")).not.toContain("English (English)");
  await page.keyboard.press("Escape");

  await pick(page, EN, "hi");
  const hi = await options(HI);
  for (const want of ["English (अंग्रेज़ी)", "Deutsch (जर्मन)", `ਪੰਜਾਬੀ (पंजाबी) · ${HI["settings.languagePreview"]}`, `العربية (अरबी) · ${HI["settings.languagePreview"]}`]) {
    expect(hi, `the Hindi picker does not offer "${want}"`).toContain(want);
  }
  expect(hi).toContain(`हिन्दी · ${HI["settings.languagePreview"]}`);
  expect(hi.join(" "), "the Hindi reader's own row is bracketed").not.toContain("हिन्दी (हिन्दी)");
  expect(hi.join(" "), "an English name leaked into a Hindi picker").not.toContain("Punjabi");
});

test("no painted word begins inside a grapheme cluster", async ({ page }) => {
  await reader(page, EN);
  await pick(page, EN, "hi");
  const words = (await boxes(page)).filter((b) => b.kind === "word");
  expect(words.length).toBeGreaterThan(3);
  const orphans = words.filter((w) => /^[ऀ-ःऺ-ॏ॑-ॗॢॣ]/.test(w.text));
  expect(orphans.map((o) => o.text), "a painted word starts with a combining mark").toEqual([]);
});

test("Punjabi search finds a word spelled without the dot a reader cannot type", async ({ page }) => {
  await reader(page, EN);
  await pick(page, EN, "pa");

  await page.getByLabel(PA["common.openSearch"]).click();
  const box = page.getByRole("searchbox");
  await expect(box).toBeVisible();
  await box.fill("ਫਿਲਿਪੁੱਸ");

  const results = page.locator('[data-surface="search results"]');
  await expect(results).toBeVisible({ timeout: 60_000 });
  await expect(results.locator("p.hint"), "the results box is still an empty state").toHaveCount(0, {
    timeout: 60_000,
  });
  await expect(
    results.getByText(PA["book.Acts"]).first(),
    "the undotted spelling did not find Philip in Acts",
  ).toBeVisible({ timeout: 60_000 });
});

test.describe("a Punjabi device, cold", () => {
  test.use({ locale: "pa-IN" });

  test("opens its own Bible, in Punjabi, with nobody having chosen anything", async ({ page }) => {
    await reader(page, PA);
    await expect(page.locator("html")).toHaveAttribute("lang", "pa");
    await expect(page.locator("html")).toHaveAttribute("dir", "ltr");

    const words = (await boxes(page)).filter((b) => b.kind === "word");
    expect(words.length, "no words on the paint probe").toBeGreaterThan(5);
    expect(
      words.some((w) => GURMUKHI.test(w.text)),
      `a Punjabi device is reading ${JSON.stringify(words.slice(0, 8).map((w) => w.text))} — that is not its Bible`,
    ).toBe(true);
    expect(words.slice(0, 6).map((w) => w.text).join(" ")).not.toContain("There was a man");
  });
});
