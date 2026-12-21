import { expect, test, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";

const EN: Record<string, string> = JSON.parse(
  readFileSync(new URL("../../../crates/core/src/i18n/en.json", import.meta.url), "utf8"),
);
const AR: Record<string, string> = JSON.parse(
  readFileSync(new URL("../../../crates/core/src/i18n/ar.json", import.meta.url), "utf8"),
);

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
  await page.waitForFunction(
    () => !(globalThis as any).__beforeSwitch && !!(globalThis as any).__plumbline,
    undefined,
    { timeout: 180_000 },
  );
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 180_000 });
}

async function boxes(page: Page): Promise<Box[]> {
  const read = () =>
    page.evaluate(() => {
      const items = (globalThis as any).__plumblinePaint?.items?.deref() ?? [];
      return items.map((i: any) => ({ x: i.x, y: i.y, w: i.w, text: i.text, kind: i.kind }));
    });
  await expect
    .poll(async () => (await read()).length, {
      timeout: 60_000,
      message: "no display list ever reached the painter",
    })
    .toBeGreaterThan(5);
  return await read();
}

test("the Arabic reader runs right to left, in the chrome and in the text", async ({ page }) => {
  await reader(page, EN);
  await pick(page, EN, "ar");

  await expect(page.locator("html")).toHaveAttribute("dir", "rtl");
  await expect(page.locator("html")).toHaveAttribute("lang", "ar");

  const list = await boxes(page);
  expect(list.length, "no display list on the paint probe").toBeGreaterThan(5);
  const words = list.filter((b) => b.kind === "word");
  expect(words.length).toBeGreaterThan(3);
  expect(words.some((w) => /[\u0600-\u06FF]/.test(w.text)), "no Arabic in the reader").toBe(true);

  const firstY = Math.min(...words.map((w) => w.y));
  const line = words.filter((w) => w.y === firstY).sort((a, b) => list.indexOf(a) - list.indexOf(b));
  expect(line.length, "the first line has too few words to order").toBeGreaterThan(2);
  for (let i = 1; i < line.length; i++) {
    expect(
      line[i].x,
      `word ${i} ("${line[i].text}") is not left of word ${i - 1} ("${line[i - 1].text}") — the line reads left to right`,
    ).toBeLessThan(line[i - 1].x);
  }

  const num = list.find((b) => b.kind === "verseNumber" && b.y === firstY);
  expect(num, "no verse number on the first line").toBeTruthy();
  expect(num!.x).toBeGreaterThan(line[0].x);
  const rightmost = Math.max(...list.filter((b) => b.y === firstY).map((b) => b.x + b.w));
  expect(num!.x + num!.w).toBeCloseTo(rightmost, 0);
});

test.describe("an Arabic device, cold", () => {
  test.use({ locale: "ar-EG" });

  test("opens the Van Dyck, in Arabic, with nobody having chosen anything", async ({ page }) => {
    await reader(page, AR);

    await expect(page.locator("html")).toHaveAttribute("lang", "ar");
    await expect(page.locator("html")).toHaveAttribute("dir", "rtl");

    const words = (await boxes(page)).filter((b) => b.kind === "word");
    expect(words.length, "no words on the paint probe").toBeGreaterThan(5);
    expect(
      words.some((w) => /[\u0600-\u06FF]/.test(w.text)),
      `an Arabic device is reading ${JSON.stringify(words.slice(0, 8).map((w) => w.text))} — that is not its Bible`,
    ).toBe(true);
    expect(words.slice(0, 6).map((w) => w.text).join(" ")).not.toContain("There was a man");
  });
});

test("Arabic search finds a word the reader can actually type", async ({ page }) => {
  await reader(page, EN);
  await pick(page, EN, "ar");

  await page.getByLabel(AR["common.openSearch"]).click();
  const box = page.getByRole("searchbox");
  await expect(box).toBeVisible();
  await box.fill("البدء");

  const results = page.locator('[data-surface="search results"]');
  await expect(results).toBeVisible({ timeout: 60_000 });
  await expect(results.locator("p.hint"), "the results box is still an empty state").toHaveCount(0, {
    timeout: 60_000,
  });
  await expect(
    results.getByText(AR["book.Gen"]).first(),
    "searching for the unvowelled spelling did not find Genesis 1:1",
  ).toBeVisible({ timeout: 60_000 });
});

test("a language one face can render gets that face, not a font menu", async ({ page }) => {
  await reader(page, EN);

  await page.getByLabel(EN["common.menu"]).click();
  await page.locator(".menu").getByRole("button", { name: EN["shell.settings"] }).click();
  let dialog = page.locator('[data-surface="settings"]');
  await expect(dialog).toBeVisible();
  await dialog.locator('[data-settings-open="appearance"]').click();
  await expect(dialog).toHaveAttribute("data-page", "appearance");
  const enFonts = await dialog
    .getByLabel(EN["settings.textFont"], { exact: true })
    .locator("option")
    .allTextContents();
  expect(enFonts.length, "an English reader has a real choice to make").toBeGreaterThan(1);
  expect(enFonts).toContain("EB Garamond");
  expect(enFonts, "a naskh face is offered to an English reader").not.toContain("Amiri");
  await page.keyboard.press("Escape");

  await pick(page, EN, "ar");
  await page.getByLabel(AR["common.menu"]).click();
  await page.locator(".menu").getByRole("button", { name: AR["shell.settings"] }).click();
  dialog = page.locator('[data-surface="settings"]');
  await expect(dialog).toBeVisible();
  await dialog.locator('[data-settings-open="appearance"]').click();
  await expect(dialog).toHaveAttribute("data-page", "appearance");
  await expect(dialog.getByLabel(AR["settings.textFont"], { exact: true })).toHaveCount(0);
  await expect(dialog.getByLabel(AR["settings.chromeFont"], { exact: true })).toHaveCount(0);
  await page.keyboard.press("Escape");

  await expect
    .poll(async () => page.evaluate(() => (globalThis as any).__plumblinePaint?.bodyFont ?? ""), {
      timeout: 30_000,
      message: "no frame painted after the switch",
    })
    .toContain("Amiri");

  await pick(page, AR, "en");
  await page.getByLabel(EN["common.menu"]).click();
  await page.locator(".menu").getByRole("button", { name: EN["shell.settings"] }).click();
  dialog = page.locator('[data-surface="settings"]');
  await expect(dialog).toBeVisible();
  await dialog.locator('[data-settings-open="appearance"]').click();
  await expect(dialog).toHaveAttribute("data-page", "appearance");
  const selected = await dialog
    .getByLabel(EN["settings.textFont"], { exact: true })
    .locator("option:checked")
    .allTextContents();
  expect(selected.length, "the English font select shows a BLANK selection").toBe(1);
  expect(selected[0].trim().length).toBeGreaterThan(0);
});
