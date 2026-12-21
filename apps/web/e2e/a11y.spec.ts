import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(page.locator('.pane .mirror p[data-verse="16"]')).toHaveCount(1, { timeout: 90_000 });
}

interface AxNode {
  role: string;
  name: string;
  value: string;
  valuetext: string;
  live: string;
}

async function axTree(page: Page): Promise<AxNode[]> {
  const cdp = await page.context().newCDPSession(page);
  const { nodes } = (await cdp.send("Accessibility.getFullAXTree" as any)) as any;
  await cdp.detach();
  return (nodes as any[])
    .filter((n) => !n.ignored && n.role?.value !== "InlineTextBox")
    .map((n) => ({
      role: String(n.role?.value ?? ""),
      name: String(n.name?.value ?? ""),
      value: String(n.value?.value ?? ""),
      valuetext: String(
        (n.properties ?? []).find((p: any) => p.name === "valuetext")?.value?.value ?? "",
      ),
      live: String((n.properties ?? []).find((p: any) => p.name === "live")?.value?.value ?? ""),
    }));
}

async function axLiveRegions(page: Page): Promise<{ role: string; live: string; text: string }[]> {
  const cdp = await page.context().newCDPSession(page);
  const { nodes } = (await cdp.send("Accessibility.getFullAXTree" as any)) as any;
  await cdp.detach();
  const kept = (nodes as any[]).filter((n) => !n.ignored && n.role?.value !== "InlineTextBox");
  const byId = new Map(kept.map((n) => [n.nodeId, n]));
  const text = (n: any): string =>
    [
      String(n.name?.value ?? "") || String(n.value?.value ?? ""),
      ...(n.childIds ?? []).map((id: string) => byId.get(id)).filter(Boolean).map(text),
    ]
      .join(" ")
      .trim();
  return kept
    .filter((n) => (n.properties ?? []).some((p: any) => p.name === "live" && p.value?.value))
    .map((n) => ({
      role: String(n.role?.value ?? ""),
      live: String((n.properties ?? []).find((p: any) => p.name === "live").value.value),
      text: text(n),
    }));
}

async function settleBackground(page: Page): Promise<void> {
  let seen = -1;
  await expect
    .poll(
      async () => {
        const n = await page.evaluate(
          async () => (((await (window as any).__plumbline.rpc.bootTrace()) ?? []) as unknown[]).length,
        );
        const settled = n === seen && n > 10;
        seen = n;
        return settled;
      },
      { timeout: 120_000, intervals: [1500] },
    )
    .toBe(true);
}

async function verseBody(page: Page, refKey: string): Promise<string> {
  return await page.evaluate(
    async (r) => (await (window as any).__plumbline.engine.verse(r))?.body as string,
    refKey,
  );
}

test("the chapter's words are in the accessibility tree, verse by verse", async ({ page }) => {
  await boot(page);
  const body = await verseBody(page, "John 3:16");
  expect(body).toContain("For God so loved the world");

  await expect(page.locator('.pane .mirror p[data-verse="16"]')).toHaveText(`16 ${body}`);

  const tree = await axTree(page);
  const said = tree.filter((n) => n.name.includes(body) || n.value.includes(body));
  expect(said.length, `the accessibility tree has no John 3:16 — ${tree.length} nodes`).toBeGreaterThan(0);
  expect(said.length, "John 3:16 is reported more than once").toBe(1);

  const verses = await page.evaluate(
    async () => (await (window as any).__plumbline.engine.chapterVerseCount("John", 3)) as number,
  );
  expect(verses).toBe(36);
  await expect(page.locator(".pane .mirror p")).toHaveCount(verses);
});

test("the canvas itself does not report to a screen reader", async ({ page }) => {
  await boot(page);
  const tree = await axTree(page);
  expect(tree.filter((n) => n.role === "Canvas").map((n) => n.role)).toEqual([]);
});

test("the reader can find a phrase on the chapter with their own browser", async ({ page }) => {
  await boot(page);
  const phrase = "For God so loved the world";

  const scroller = page.locator(".pane .scroll");
  await scroller.evaluate((el) => (el.scrollTop = 600));
  const before = await scroller.evaluate((el) => el.scrollTop);
  expect(before).toBeGreaterThan(0);

  const found = await page.evaluate((q) => {
    const mirror = document.querySelector(".pane .mirror");
    if (!mirror) return { reached: false as const, why: "no mirror" };
    const walker = document.createTreeWalker(mirror, NodeFilter.SHOW_TEXT);
    let node: Text | null = null;
    let at = -1;
    while (walker.nextNode()) {
      const t = walker.currentNode as Text;
      const i = t.data.indexOf(q);
      if (i >= 0) {
        node = t;
        at = i;
        break;
      }
    }
    if (!node) return { reached: false as const, why: "phrase is not in the mirror's text" };

    const holder = node.parentElement as HTMLElement;
    const range = document.createRange();
    range.setStart(node, at);
    range.setEnd(node, at + q.length);

    const sel = getSelection()!;
    sel.removeAllRanges();
    sel.addRange(range);
    const selected = String(sel);
    holder.scrollIntoView({ block: "center" });

    return {
      reached: true as const,
      findable: holder.checkVisibility({ checkVisibilityCSS: true }),
      rects: range.getClientRects().length,
      selected,
      inAriaHidden: !!holder.closest("[aria-hidden='true']"),
    };
  }, phrase);

  expect(found.reached, found.reached ? "" : found.why).toBe(true);
  if (!found.reached) return;
  expect(found.findable, "the browser's find-in-page cannot reach the chapter text").toBe(true);
  expect(found.rects, "the phrase paints no boxes, so nothing can be found there").toBeGreaterThan(0);
  expect(found.selected).toContain(phrase);
  expect(found.inAriaHidden).toBe(false);
  expect(await scroller.evaluate((el) => el.scrollTop), "finding a phrase moved the reader").toBe(
    before,
  );
});

test("the reading pane is a named region a screen reader can jump to", async ({ page }) => {
  await boot(page);
  await settleBackground(page);
  const region = page.getByRole("region", { name: "John 3" });
  await expect(region).toBeVisible();
  await expect(region.locator(".mirror p")).toHaveCount(36);
  const tree = await axTree(page);
  expect(tree.filter((n) => n.role === "region" && n.name === "John 3")).toHaveLength(1);

  await page.evaluate(() => (window as any).__plumbline.navigate(0, "Gen", 1));
  await expect(page.getByRole("region", { name: "Genesis 1" })).toBeVisible();
  const gen11 = await verseBody(page, "Gen 1:1");
  await expect(page.locator('.pane .mirror p[data-verse="1"]')).toHaveText(`1 ${gen11}`);
  await expect(page.getByRole("region", { name: "John 3" })).toHaveCount(0);
});

test("scrolling does not rebuild the mirror", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => {
    const el = document.querySelector(".pane .mirror")!;
    (window as any).__mut = 0;
    new MutationObserver((recs) => ((window as any).__mut += recs.length)).observe(el, {
      subtree: true,
      childList: true,
      characterData: true,
      attributes: true,
    });
  });
  const scroller = page.locator(".pane .scroll");
  for (const top of [120, 260, 400, 540, 680, 820]) {
    await scroller.evaluate((el, t) => (el.scrollTop = t), top);
    await page.waitForTimeout(60);
  }
  expect(await scroller.evaluate((el) => el.scrollTop)).toBeGreaterThan(0);
  expect(
    await page.evaluate(() => (window as any).__mut as number),
    "the mirror was rebuilt while scrolling",
  ).toBe(0);
});

test("the canon strip is reachable and operable by keyboard", async ({ page }) => {
  await boot(page);
  await settleBackground(page);
  const strip = page.getByRole("slider", { name: "Jump to a book" });
  await expect(strip).toHaveAttribute("aria-valuetext", "John");

  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  let reached = false;
  for (let i = 0; i < 40 && !reached; i++) {
    await page.keyboard.press("Tab");
    reached = await page.evaluate(() => document.activeElement === document.querySelector(".strip canvas"));
  }
  expect(reached, "the canon strip is not reachable by keyboard").toBe(true);

  await page.keyboard.press("ArrowRight");
  await expect(strip).toHaveAttribute("aria-valuetext", "Acts");
  await expect(page.locator(".pane .nav .passage")).toHaveText("Acts 1 ▾");
  await page.keyboard.press("ArrowLeft");
  await expect(page.locator(".pane .nav .passage")).toHaveText("John 1 ▾");

  await page.keyboard.press("Home");
  await expect(strip).toHaveAttribute("aria-valuetext", "Genesis");
  await page.keyboard.press("End");
  await expect(strip).toHaveAttribute("aria-valuetext", "Revelation");
  await expect(page.locator(".pane .nav .passage")).toHaveText("Revelation 1 ▾");

  const tree = await axTree(page);
  const sliders = tree.filter((n) => n.role === "slider" && n.name === "Jump to a book");
  expect(sliders, "the canon strip is not one named slider in the tree").toHaveLength(1);
  const now = await strip.getAttribute("aria-valuenow");
  expect(sliders[0].value, "the tree's position disagrees with aria-valuenow").toBe(String(now));
  expect(await strip.getAttribute("aria-valuetext")).toBe("Revelation");
  expect(
    sliders[0].valuetext,
    "Chromium is computing valuetext for a canvas slider again — the live region below may no longer be needed",
  ).toBe("");
});

test("the canon strip announces the book it lands on", async ({ page }) => {
  await boot(page);
  await settleBackground(page);

  const announce = page.locator(".strip [aria-live]");
  await expect(announce).toHaveAttribute("aria-live", "polite");
  await expect(announce).toHaveText("");

  const strip = page.getByRole("slider", { name: "Jump to a book" });
  await strip.focus();
  await page.keyboard.press("ArrowRight");
  await expect(announce, "the canon strip announced nothing when it moved").toHaveText("Acts");

  const spoken = await axLiveRegions(page);
  const withBook = spoken.filter((r) => r.text.includes("Acts"));
  expect(
    withBook.map((r) => r.live),
    "the announcement is not in the accessibility tree, so nothing will speak it",
  ).toEqual(["polite"]);

  await page.keyboard.press("End");
  await expect(announce).toHaveText("Revelation");

  await page.evaluate(() => (window as any).__plumbline.stepChapter(0, 1));
  await expect(page.locator(".pane .nav .passage")).toHaveText("Revelation 2 ▾");
  await expect(announce, "a chapter step is not a move along the canon").toHaveText("Revelation");
  await page.evaluate(() => (window as any).__plumbline.navigate(0, "Gen", 1));
  await expect(page.getByRole("region", { name: "Genesis 1" })).toBeVisible();
  await expect(
    announce,
    "navigating from somewhere else made the strip speak over whatever took the reader there",
  ).toHaveText("Revelation");
});
