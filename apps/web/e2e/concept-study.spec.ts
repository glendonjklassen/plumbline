import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

const st = (page: Page): Promise<{ conceptStudy: string; panelKind: string | null }> =>
  page.evaluate(() => {
    const s = (window as any).__plumbline;
    return { conceptStudy: s?.config?.conceptStudy ?? "", panelKind: s?.panel?.kind ?? null };
  });

const tagCount = (page: Page, tag: string): Promise<number> =>
  page.evaluate(async (t) => {
    const tags = await (window as any).__plumbline.engine.tags();
    return tags?.tags?.find((x: any) => x.name === t)?.members?.length ?? 0;
  }, tag);

test("a concept study tags on tap, suspends the tracker, and its tag outlives the run", async ({ page }) => {
  await boot(page);

  await page.evaluate(async () => {
    await (window as any).__plumbline.startConceptStudy("grace");
  });

  expect(await st(page)).toMatchObject({ conceptStudy: "run-grace" });
  await expect(page.locator(".concept-study-banner")).toBeVisible();

  const canvas = page.locator(".pane canvas").first();
  const box = (await canvas.boundingBox())!;
  await canvas.click({ position: { x: box.width / 2, y: 40 } });

  const confirm = page.getByRole("button", { name: /^Tag / });
  await expect(confirm).toBeVisible({ timeout: 10_000 });
  await confirm.click();

  expect((await st(page)).panelKind).toBeNull();

  await expect
    .poll(() => tagCount(page, "grace"), { message: "the tap did not file a verse under the preset tag", timeout: 10_000 })
    .toBeGreaterThan(0);

  await page.getByRole("button", { name: "Exit Concept Study" }).click();
  expect((await st(page)).conceptStudy).toBe("");
  await expect(page.locator(".concept-study-banner")).toHaveCount(0);
  expect(await tagCount(page, "grace")).toBeGreaterThan(0);
});

test.describe("touch", () => {
  test.use({ hasTouch: true });

  test("a touch tap asks exactly once, and the confirm survives its ghost click", async ({ page }) => {
    await boot(page);
    await page.evaluate(async () => {
      await (window as any).__plumbline.startConceptStudy("mercy");
    });
    await page.evaluate(() => (window as any).__plumbline.fetchQ("plans", ""));
    await page.evaluate(() => {
      const s = (window as any).__plumbline;
      (window as any).__tagCalls = 0;
      const orig = s.conceptStudyTagVerse.bind(s);
      s.conceptStudyTagVerse = (r: string) => {
        (window as any).__tagCalls++;
        return orig(r);
      };
    });

    const canvas = page.locator(".pane canvas").first();
    const box = (await canvas.boundingBox())!;
    await canvas.tap({ position: { x: box.width / 2, y: 40 } });

    const confirm = page.getByRole("button", { name: /^Tag / });
    await expect(confirm).toBeVisible({ timeout: 10_000 });
    await page.waitForTimeout(400);
    await expect(confirm).toBeVisible();

    expect(await page.evaluate(() => (window as any).__tagCalls)).toBe(1);

    await confirm.click();
    await expect(page.locator('[data-surface="confirm"]')).toHaveCount(0);
    await expect
      .poll(() => tagCount(page, "mercy"), { message: "the touch tap did not file the verse", timeout: 10_000 })
      .toBe(1);
    await page.waitForTimeout(300);
    await expect(page.locator('[data-surface="confirm"]')).toHaveCount(0);
  });
});

test("the mode shows sweep progress — the banner counts and the navigator paints coverage", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    await (window as any).__plumbline.startConceptStudy("hope");
  });

  await expect(page.locator(".concept-study-banner .prog")).toHaveText(/^1 \/ \d+/, { timeout: 10_000 });

  await page.locator(".pane .nav .passage").first().click();
  const current = page.locator(".grid.books button.current");
  await expect(current).toBeVisible();
  await expect(current).toHaveAttribute("title", / chapters studied$/);
  await current.click();
  const chapter = await page.evaluate(() => (window as any).__plumbline.panes[0].chapter as number);
  const tiles = page.locator(".grid.nums button");
  const sweptTile = tiles.nth(chapter - 1);
  const neighbour = tiles.nth(chapter);
  await expect(sweptTile).toHaveAttribute("title", / — studied$/);
  await expect(sweptTile).toHaveAttribute("style", /background/);
  await expect(neighbour).not.toHaveAttribute("style", /background/);

  await neighbour.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Mark chapter studied" }).click();
  await expect(neighbour).toHaveAttribute("style", /background/, { timeout: 10_000 });
  await page.locator(".dialog .close").click();
  await expect(page.locator(".concept-study-banner .prog")).toHaveText(/^2 \/ \d+/);
});

test("the Study hub's Concept Study card opens a screen that launches a study and re-enters it", async ({ page }) => {
  await boot(page);

  await page.evaluate(() => (((window as any).__plumbline as any).screen = "explore"));
  await page.locator(".ex-card", { hasText: /^Concept Study/ }).click();
  await expect(page.getByRole("region", { name: "Concept Study" })).toBeVisible();
  await page.getByPlaceholder("Tag to add verses to (e.g. grace)").fill("faith");
  await page.getByRole("button", { name: "Start Concept Study" }).click();

  await expect(page.locator(".concept-study-banner")).toBeVisible();
  expect(await st(page)).toMatchObject({ conceptStudy: "run-faith" });

  await page.getByRole("button", { name: "Exit Concept Study" }).click();
  await expect(page.locator(".concept-study-banner")).toHaveCount(0);
  await page.evaluate(() => (((window as any).__plumbline as any).screen = "conceptStudy"));
  const card = page.locator(".plan-card.concept-study", { hasText: "faith" });
  await expect(card).toBeVisible();
  await card.getByRole("button", { name: "Resume" }).click();
  await expect(page.locator(".concept-study-banner")).toBeVisible();
  expect(await st(page)).toMatchObject({ conceptStudy: "run-faith" });
});
