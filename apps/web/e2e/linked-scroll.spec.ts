import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

async function splitPane(page: Page): Promise<void> {
  await page.locator(".pane").first().locator('button[title="Split pane"]').click();
  await expect(page.locator(".pane")).toHaveCount(2);
  await expect
    .poll(
      () =>
        page.evaluate(() => {
          const s = (window as any).__plumbline;
          return Math.min(s.paneVerseGeom[0]?.size ?? 0, s.paneVerseGeom[1]?.size ?? 0);
        }),
      { timeout: 60_000 },
    )
    .toBeGreaterThan(3);
}

const chain = (page: Page) => page.locator('button[title="Scroll together"]').first();

async function scrollPane(page: Page, idx: number, top: number): Promise<void> {
  await page.evaluate(
    ([i, y]) => {
      const el = document.querySelectorAll(".pane .scroll")[i as number] as HTMLElement;
      el.scrollTop = y as number;
    },
    [idx, top],
  );
}

const paneTop = (page: Page, idx: number) =>
  page.evaluate((i) => (document.querySelectorAll(".pane .scroll")[i] as HTMLElement).scrollTop, idx);

test("chained panes scroll together, and unchained panes do not", async ({ page }) => {
  await boot(page);
  await splitPane(page);

  await expect(chain(page)).toBeVisible();

  await scrollPane(page, 0, 400);
  await page.waitForTimeout(250);
  expect(await paneTop(page, 1), "unchained, the partner holds still").toBe(0);

  await chain(page).click();
  await scrollPane(page, 0, 800);
  await expect.poll(() => paneTop(page, 1), { timeout: 10_000 }).toBeGreaterThan(700);

  await scrollPane(page, 1, 200);
  await expect.poll(() => paneTop(page, 0), { timeout: 10_000 }).toBeLessThan(400);

  await chain(page).click();
  const held = await paneTop(page, 1);
  await scrollPane(page, 0, 1000);
  await page.waitForTimeout(250);
  expect(await paneTop(page, 1), "unchained again, the partner holds still").toBe(held);
});

test("a German pane aligns by VERSE, not by copied offset", async ({ page }) => {
  test.setTimeout(300_000);
  await boot(page);
  await splitPane(page);

  const pane1 = page.locator(".pane").nth(1);
  await pane1.locator("button.lang").click();
  await pane1.getByRole("menuitem").filter({ hasText: "Luther" }).click();
  await expect
    .poll(async () => await page.evaluate(() => (window as any).__plumbline.panes[1]?.lang ?? ""), {
      timeout: 180_000,
    })
    .toBe("de");
  await expect
    .poll(
      () =>
        page.evaluate(() => {
          const s = (window as any).__plumbline;
          return s.paneVerseGeom[1]?.size ?? 0;
        }),
      { timeout: 60_000 },
    )
    .toBeGreaterThan(3);

  const verse = await page.evaluate(() => {
    const s = (window as any).__plumbline;
    const a = s.paneVerseGeom[0] as Map<number, { y: number; h: number }>;
    const b = s.paneVerseGeom[1] as Map<number, { y: number; h: number }>;
    let best: number | null = null;
    for (const [v, g] of a) {
      const gb = b.get(v);
      if (gb && Math.abs(gb.y - g.y) > 40 && g.y > 200) best = best === null || v < best ? v : best;
    }
    return best;
  });
  expect(verse, "the two layouts must actually differ somewhere").not.toBeNull();

  await chain(page).click();
  const targets = await page.evaluate((v) => {
    const s = (window as any).__plumbline;
    return { en: s.paneVerseGeom[0].get(v), de: s.paneVerseGeom[1].get(v) };
  }, verse!);
  await scrollPane(page, 0, targets.en!.y + 1);

  await expect
    .poll(() => paneTop(page, 1), { timeout: 10_000 })
    .toBeGreaterThan(targets.de!.y - 30);
  expect(await paneTop(page, 1)).toBeLessThan(targets.de!.y + targets.de!.h + 30);
  expect(Math.abs((await paneTop(page, 1)) - (targets.en!.y + 1))).toBeGreaterThan(30);
});
