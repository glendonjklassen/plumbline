import { expect, test, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";

const cat = (code: string): Record<string, string> =>
  JSON.parse(readFileSync(new URL(`../../../crates/core/src/i18n/${code}.json`, import.meta.url), "utf8"));

const EN = cat("en");
const FR = cat("fr");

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

test("the picker offers the three new languages, endonym first", async ({ page }) => {
  await reader(page, EN);
  const dialog = await settings(page, EN, "language");
  const rows = await dialog.getByLabel(EN["settings.language"], { exact: true }).locator("option").allTextContents();
  for (const want of [
    `Français (French) · ${EN["settings.languagePreview"]}`,
    `中文（繁體） (Traditional Chinese) · ${EN["settings.languagePreview"]}`,
    `中文（简体） (Simplified Chinese) · ${EN["settings.languagePreview"]}`,
  ]) {
    expect(rows, `the English picker does not offer "${want}"`).toContain(want);
  }
});

test("fr: its own Bible, with the Latin font pickers still offered", async ({ page }) => {
  await reader(page, EN);
  await pick(page, EN, "fr");
  await expect(page.locator("html")).toHaveAttribute("lang", "fr");
  await expect(page.locator("html")).toHaveAttribute("dir", "ltr");

  const words = (await boxes(page)).filter((b) => b.kind === "word");
  expect(words.length).toBeGreaterThan(3);
  const line = words.map((w) => w.text).join(" ");
  expect(line, `a French reader is reading ${JSON.stringify(line.slice(0, 60))}`).not.toContain("There was a man");
  expect(/[àâçèéêëîïôùû]|qu'|l'|d'/.test(line), `no French in the reader: ${line.slice(0, 60)}`).toBe(true);

  const dialog = await settings(page, FR, "appearance");
  await expect(dialog.getByLabel(FR["settings.textFont"], { exact: true })).toHaveCount(1);
  await expect(dialog.getByLabel(FR["settings.chromeFont"], { exact: true })).toHaveCount(1);
});

test("French search finds the word inside an elision", async ({ page }) => {
  await reader(page, EN);
  await pick(page, EN, "fr");

  await page.getByLabel(FR["common.openSearch"]).click();
  const box = page.getByRole("searchbox");
  await expect(box).toBeVisible();
  await box.fill("homme");

  const results = page.locator('[data-surface="search results"]');
  await expect(results).toBeVisible({ timeout: 60_000 });
  await expect(results.locator("p.hint"), "the results box is still an empty state").toHaveCount(0, {
    timeout: 60_000,
  });
  await expect(
    results.getByText(FR["book.Gen"]).first(),
    "the elided word did not find Genesis",
  ).toBeVisible({ timeout: 60_000 });
});

test.describe("a French device, cold", () => {
  test.use({ locale: "fr-FR" });

  test("opens the Ostervald with nobody having chosen anything", async ({ page }) => {
    await reader(page, FR);
    await expect(page.locator("html")).toHaveAttribute("lang", "fr");
    await expect(page.locator("html")).toHaveAttribute("dir", "ltr");

    const words = (await boxes(page)).filter((b) => b.kind === "word");
    expect(words.length, "no words on the paint probe").toBeGreaterThan(5);
    const line = words.slice(0, 12).map((w) => w.text).join(" ");
    expect(line, `a French device is reading ${JSON.stringify(line)} — that is not its Bible`).not.toContain(
      "There was a man",
    );
    expect(/[àâçèéêëîïôùû]|qu'|l'|d'/.test(words.map((w) => w.text).join(" "))).toBe(true);
  });
});
