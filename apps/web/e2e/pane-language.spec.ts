import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page).toHaveTitle("Plumbline Bible");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

async function paneText(page: Page, idx: number): Promise<string> {
  const raw = await page.locator(".pane").nth(idx).locator(".mirror").textContent();
  return (raw ?? "").replace(/\s+/g, " ").trim();
}

async function setPaneBible(page: Page, idx: number, bible: string, code: string): Promise<void> {
  const pane = page.locator(".pane").nth(idx);
  await pane.locator("button.lang").click();
  await pane.getByRole("menuitem").filter({ hasText: bible }).click();
  await expect
    .poll(async () => await page.evaluate((i) => (window as any).__plumbline.panes[i]?.lang ?? "", idx), {
      timeout: 180_000,
    })
    .toBe(code);
  await expect
    .poll(async () => (await paneText(page, idx)).length, { timeout: 60_000 })
    .toBeGreaterThan(20);
}

test("a pane reads German beside an English one, and the UI stays English", async ({ page }) => {
  await boot(page);

  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    if (s.panes.length < 2) s.addPane(0);
  });
  await expect(page.locator(".pane")).toHaveCount(2);
  await expect.poll(async () => (await paneText(page, 0)).length, { timeout: 30_000 }).toBeGreaterThan(20);
  const english = await paneText(page, 0);
  expect(english).toContain("Pharisees");

  await setPaneBible(page, 1, "Luther", "de");
  expect(await paneText(page, 1)).toMatch(/Pharisäern|Nikodemus|Gott/);

  const german = await paneText(page, 1);
  expect(german, "the two panes must not be the same text").not.toBe(english);
  expect(await paneText(page, 0)).toBe(english);
  await expect(page.getByRole("button", { name: "Study", exact: true })).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.lang)).not.toBe("de");
});

test("word study on a pane comes from that pane's own text", async ({ page }) => {
  await boot(page);
  await setPaneBible(page, 0, "Luther", "de");

  const canvas = page.locator(".pane canvas").first();
  const box = (await canvas.boundingBox())!;
  for (const x of [0.3, 0.35, 0.4, 0.45, 0.5, 0.55]) {
    await canvas.click({ position: { x: box.width * x, y: 46 } });
    if (await page.evaluate(() => (window as any).__plumbline.panel?.kind === "wordUsage")) break;
  }
  const view = await page.evaluate(() => (window as any).__plumbline.panel);
  expect(view?.kind, "a tap on a word opens its study").toBe("wordUsage");
  expect(view?.lang, "and the study belongs to the pane's own text").toBe("de");

  const answers = await page.evaluate(async (v: any) => {
    const s = (window as any).__plumbline;
    const de = await s.fetchQIn("de", "wordStudyBlocks", v.refKey, v.tokenIndex);
    const en = await s.fetchQIn(undefined, "wordStudyBlocks", v.refKey, v.tokenIndex);
    return { de: JSON.stringify(de), en: JSON.stringify(en) };
  }, view);
  expect(answers.de, "the German text must answer differently from the KJV").not.toBe(answers.en);

  const paint = async (lang: string | undefined): Promise<string> => {
    await page.evaluate(
      (v: any) => {
        (window as any).__plumbline.panel = v;
      },
      { kind: "wordStudy", refKey: view.refKey, tokenIndex: view.tokenIndex, lang },
    );
    const panel = page.locator("aside.panel, [data-surface='study panel']").first();
    await expect(panel).toBeVisible({ timeout: 30_000 });
    await expect.poll(async () => ((await panel.textContent()) ?? "").length, { timeout: 30_000 }).toBeGreaterThan(40);
    return ((await panel.textContent()) ?? "").replace(/\s+/g, " ").trim();
  };
  const paintedDe = await paint("de");
  const paintedEn = await paint(undefined);
  expect(paintedDe, "the panel must paint the pane's own text, not the KJV").not.toBe(paintedEn);
});

test("three languages at once, and what they cost @perf", async ({ page }) => {
  test.setTimeout(300_000);
  await boot(page);

  const mb = (b: number) => Math.round((b / 1048576) * 10) / 10;
  const heap = () => page.evaluate(() => (window as any).__plumbline.rpc.wasmMemoryBytes());

  const before = await heap();
  for (const [i, bible, code] of [
    [0, "Luther", "de"],
    [1, "Reina-Valera", "es"],
  ] as const) {
    await page.evaluate((n) => {
      const s = (window as any).__plumbline;
      while (s.panes.length <= n) s.addPane(0);
    }, i + 1);
    await setPaneBible(page, i + 1, bible, code);
  }
  const after = await heap();

  console.log(
    `three texts open: wasm heap ${mb(before)} MB → ${mb(after)} MB (+${mb(after - before)} MB for two more Bibles)`,
  );
  for (let i = 0; i < 3; i++) expect((await paneText(page, i)).length).toBeGreaterThan(20);
});

test("a language no pane reads is released", async ({ page }) => {
  await boot(page);
  await setPaneBible(page, 0, "Luther", "de");

  await page.evaluate(() => (window as any).__plumbline.setPaneLang(0, ""));
  await expect
    .poll(async () => await page.evaluate(() => (window as any).__plumbline.panes[0]?.lang ?? ""), { timeout: 30_000 })
    .toBe("");

  const refused = await page.evaluate(async () => {
    try {
      await (window as any).__plumbline.rpc.callIn("de", "tocJson");
      return null;
    } catch (e) {
      return e instanceof Error ? e.message : String(e);
    }
  });
  expect(refused, "the released engine must not answer").toBeTruthy();
  expect(refused).toMatch(/not open/i);

  await setPaneBible(page, 0, "Luther", "de");
  expect(await paneText(page, 0)).toMatch(/Pharisäern|Nikodemus|Gott/);
});

test("a restored language pane paints its text and answers study after a reload", async ({ page }) => {
  await boot(page);
  await setPaneBible(page, 0, "Luther", "de");

  await page.waitForTimeout(1500);
  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });

  expect(await page.evaluate(() => (window as any).__plumbline.panes[0]?.lang ?? "")).toBe("de");
  await expect
    .poll(async () => await paneText(page, 0), { timeout: 60_000 })
    .toMatch(/Pharisäern|Nikodemus|Gott/);

  const study = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    return JSON.stringify(await s.fetchQIn("de", "wordStudyBlocks", "John 3:16", 1));
  });
  expect(study.length).toBeGreaterThan(40);
});
