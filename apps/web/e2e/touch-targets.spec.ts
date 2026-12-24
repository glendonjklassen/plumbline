import { expect, test, type Page } from "@playwright/test";
import { settleBackground } from "./settle";
import { topBar } from "./chrome-helpers";

const PHONE = { width: 390, height: 844 };
const FLOOR = 44;

async function boot(page: Page): Promise<void> {
  await page.setViewportSize(PHONE);
  await page.goto("/");
  await topBar(page);
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

const EXEMPT: { selector: string; why: string }[] = [
  {
    selector: ".blocks .link",
    why: "a cross-reference inside a sentence of study text: aimed at as a word, and inflating it would set the paragraph's line height to 44px — BlockList.svelte turns the floor off there on purpose, and the second test below holds it off",
  },
  {
    selector: ".pane .nav button",
    why: "the reader's own chapter arrows, sized deliberately at 44 tall × 40 wide by ReaderPane's scoped rules, which out-specify the global floor",
  },
];

interface Small {
  where: string;
  label: string;
  w: number;
  h: number;
}

async function tooSmall(page: Page, where: string): Promise<Small[]> {
  return await page.evaluate(
    ({ where, floor, exempt }) => {
      const out: { where: string; label: string; w: number; h: number }[] = [];
      for (const el of Array.from(document.querySelectorAll("button"))) {
        if (exempt.some((sel) => el.matches(sel))) continue;
        const r = el.getBoundingClientRect();
        if (r.width === 0 && r.height === 0) continue;
        if (getComputedStyle(el).visibility === "hidden") continue;
        if (r.width >= floor - 0.5 && r.height >= floor - 0.5) continue;
        const label =
          el.getAttribute("aria-label") ||
          (el.textContent ?? "").trim().slice(0, 40) ||
          el.className ||
          "<unlabelled>";
        out.push({ where, label, w: Math.round(r.width), h: Math.round(r.height) });
      }
      return out;
    },
    { where, floor: FLOOR, exempt: EXEMPT.map((e) => e.selector) },
  );
}

const SURFACES: { name: string; open?: string; clicks?: string[]; settle: string }[] = [
  { name: "the header and the reader", settle: "header .glass" },
  { name: "the verse context menu", open: `s.contextMenu = { x: 40, y: 120, refKey: "John 3:16" }`, settle: ".menu .ref" },
  { name: "the study sheet", open: `s.panel = { kind: "guide" }`, settle: '[data-surface="study panel"] .close' },
  { name: "the tag picker", open: `s.tagPickFor = "John 3:16"`, settle: '[data-surface="tag picker"]' },
  { name: "the thread picker", open: `s.threadPickFor = "John 3:16"`, settle: '[data-surface="thread picker"]' },
  { name: "the passage picker", open: `s.memorizePassageFrom = "John 3:16"`, settle: '[data-surface="passage picker"] .grid button' },
  { name: "the passage navigator", open: `s.bookNavFor = 0`, settle: ".dialog .grid.books button" },
  { name: "mark chapter read", open: `s.markReadFor = { book: "Gen", chapter: 1 }`, settle: '[data-surface="mark read"]' },
  { name: "history", open: `s.showHistory = true`, settle: '[data-surface="history"]' },
  { name: "settings", open: `s.showSettings = true`, settle: '[data-surface="settings"] .done' },
  { name: "backup", open: `s.showBackup = true`, settle: '[data-surface="backup"] .done' },
  { name: "keyboard shortcuts", open: `s.showShortcuts = true`, settle: ".dialog .close" },
  { name: "explore", open: `s.screen = "explore"`, settle: ".ex-card" },
  { name: "the memorize hub", open: `s.memorize = { view: "hub" }; s.screen = "memorize"`, settle: ".screen .actions button" },
  {
    name: "the memorize drill",
    open:
      `await s.author("memoryAdd", "John 3:16", new Date().toISOString());` +
      `s.memorize = { view: "review", only: "John 3:16" }; s.screen = "memorize"`,
    settle: ".modes button",
  },
  { name: "Present, picking a thread", open: `s.showPresent = true`, settle: ".present .pick" },
  {
    name: "Present, a passage on screen",
    open: `s.showPresent = true`,
    clicks: [".present .pick", ".present .entry"],
    settle: ".present .stepbar button",
  },
  { name: "the ≡ menu", clicks: ['header [aria-label="Menu"]'], settle: '.menu[role="menu"] button' },
];

test("every control in the chrome clears the 44px tap floor", async ({ page }) => {
  await boot(page);

  const small: Small[] = [];
  for (const s of SURFACES) {
    await page.evaluate(() => (window as any).__plumbline.dismissTransient());
    if (s.open) await page.evaluate(`(async () => { const s = window.__plumbline; ${s.open}; })()`);
    for (const sel of s.clicks ?? []) await page.locator(sel).first().click();
    await expect(page.locator(s.settle).first(), `${s.name} should open`).toBeVisible({ timeout: 20_000 });
    small.push(...(await tooSmall(page, s.name)));
  }

  expect(
    small.length + (await page.evaluate(() => document.querySelectorAll("button").length)),
    "no buttons were measured at all",
  ).toBeGreaterThan(3);

  expect(
    small.map((s) => `${s.where} — "${s.label}" is ${s.w}×${s.h}`),
    "these controls are under the 44px tap floor",
  ).toEqual([]);
});

test("the floor does not inflate the links inside study prose", async ({ page }) => {
  await boot(page);
  await settleBackground(page);
  await page.evaluate(
    () => ((window as any).__plumbline.panel = { kind: "wordStudy", refKey: "John 3:16", tokenIndex: 0 }),
  );
  const link = page.locator('[data-surface="study panel"] .blocks .link').first();
  await expect(link).toBeVisible({ timeout: 20_000 });

  const box = await link.boundingBox();
  expect(box, "the study link left the page before it could be measured").not.toBeNull();
  expect(
    box!.height,
    "an in-sentence study link was inflated into a 44px tap target, so the paragraph around it is now 44px per line",
  ).toBeLessThan(30);

  const line = await link.evaluate((el) => {
    const p = el.closest("p")!;
    return p.getBoundingClientRect().height / Math.max(1, p.getClientRects().length);
  });
  expect(line, "the study paragraph's line height").toBeLessThan(30);
});
