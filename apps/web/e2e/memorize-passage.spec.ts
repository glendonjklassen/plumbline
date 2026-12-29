import { expect, test, type Page } from "@playwright/test";

const PSALM = {
  one: "The LORD is my shepherd",
  two: "green pastures",
  three: "He restoreth my soul",
};

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

async function openHub(page: Page): Promise<void> {
  await page.getByRole("button", { name: "Study", exact: true }).click();
  await page.locator('[data-lead="memorize"]').click();
  await expect(page.locator('section[aria-label="Memorize"]')).toBeVisible();
}

async function home(page: Page): Promise<{ cards: string[]; tombstones: string }> {
  await page.evaluate(() => (window as any).__plumbline.rpc.flush());
  const files: Record<string, string> = await page.evaluate(async () => {
    const out: Record<string, string> = {};
    for (const [path, bytes] of await (window as any).__plumbline.rpc.exportUserData()) {
      out[path] = new TextDecoder().decode(bytes);
    }
    return out;
  });
  return {
    cards: Object.keys(files)
      .filter((p) => p.startsWith("memory/"))
      .sort(),
    tombstones: files["deleted/tombstones.json"] ?? "",
  };
}

const verse = (page: Page) => page.locator('[data-surface="memorize-verse"]');
const button = (page: Page, name: "Again" | "Hard" | "Good" | "Easy") =>
  page.locator(`[data-grade="${name.toLowerCase()}"]`);
const grade = (page: Page, name: "Again" | "Hard" | "Good" | "Easy") => button(page, name).click();

test("a passage is one row, drilled a verse at a time in order", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const err = await s.author("memoryAddPassage", "Ps 23:1", "Ps 23:6", new Date().toISOString());
    if (err) throw new Error(err);
  });

  await expect(page.locator(".plan-chip-row [data-memory]")).toHaveAttribute("data-memory", "1", { timeout: 30_000 });

  await openHub(page);
  const rows = page.locator(".card");
  await expect(rows).toHaveCount(1);
  await expect(rows.first().locator(".ref")).toHaveText("Ps 23:1–6");
  await expect(rows.first().locator(".progress")).toHaveText("0 of 6 verses");
  await page.getByRole("button", { name: "Review due (1)" }).click();

  await expect(verse(page)).toHaveAttribute("data-ref", "Ps 23:1");
  await expect(page.locator('[data-surface="memorize-passage"]')).toHaveText("Ps 23:1–6");
  await expect(verse(page).locator(".fresh")).toHaveText("New verse");
  await expect(verse(page).locator(".pos")).toHaveText("1 / 1");
  await expect(page.locator('[data-surface="memorize-leadin"]')).toHaveCount(0);
  await page.locator(".reveal summary").click();
  const shown = page.locator(".reveal .drilltext");
  await expect(shown).toContainText(PSALM.one);
  await expect(shown).not.toContainText(PSALM.two);

  await page.getByRole("button", { name: "Type it" }).click();
  await page.locator("textarea").fill((await shown.textContent()) ?? "");
  await page.getByRole("button", { name: "Check" }).click();
  await expect(page.locator(".accuracy")).toHaveText("100% recalled");

  await expect(page.locator(".grades .how")).toHaveText(["None", "Some", "Most", "All"]);
  await expect(page.locator(".grades .when")).toHaveText([
    "Repeat now",
    "Repeat tomorrow",
    "Repeat in 2 days",
    "Repeat in 4 days",
  ]);

  await grade(page, "Good");
  await expect(verse(page)).toHaveAttribute("data-ref", "Ps 23:2");
  const leadIn = page.locator('[data-surface="memorize-leadin"]');
  await expect(leadIn).toContainText(PSALM.one);
  await expect(leadIn).not.toContainText(PSALM.two);
  await page.locator(".reveal summary").click();
  await expect(shown).toContainText(PSALM.two);
  await expect(shown).not.toContainText(PSALM.one);

  await grade(page, "Again");
  await expect(verse(page)).toHaveAttribute("data-ref", "Ps 23:2");
  await expect(verse(page).locator(".fresh")).toBeVisible();
  await grade(page, "Hard");
  await expect(verse(page)).toHaveAttribute("data-ref", "Ps 23:3");
  await expect(leadIn).toContainText(PSALM.two);

  await page.getByRole("button", { name: "Stop here" }).click();

  await expect(rows).toHaveCount(1);
  await expect(rows.first().locator(".progress")).toHaveText("2 of 6 verses", { timeout: 30_000 });
  await expect(page.getByRole("button", { name: "Review due (0)" })).toBeDisabled();
  expect((await home(page)).cards).toEqual(["memory/ps-23-1.json", "memory/ps-23-2.json"]);

  await rows.first().locator(".drill").click();
  await expect(verse(page)).toHaveAttribute("data-ref", "Ps 23:3");
  await page.locator(".reveal summary").click();
  await expect(shown).toContainText(PSALM.three);
});

test("the next day a passage starts from the beginning with what is due, then the new verse", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const yesterday = new Date(Date.now() - 24 * 3600 * 1000).toISOString().replace(/\.\d{3}Z$/, "Z");
    const run = async (...args: unknown[]) => {
      const err = await s.author(...args);
      if (err) throw new Error(err);
    };
    await run("memoryAddPassage", "Ps 23:1", "Ps 23:6", yesterday);
    await run("memoryGrade", "Ps 23:1", "hard", yesterday);
    await run("memoryGrade", "Ps 23:2", "good", yesterday);
    await run("memoryGrade", "Ps 23:3", "hard", yesterday);
    await run("memoryGrade", "Ps 23:4", "hard", yesterday);
  });

  await openHub(page);
  await expect(page.locator(".card")).toHaveCount(1);
  await expect(page.locator(".card .progress")).toHaveText("4 of 6 verses");
  await page.getByRole("button", { name: "Review due (1)" }).click();

  for (const ref of ["Ps 23:1", "Ps 23:3", "Ps 23:4"]) {
    await expect(verse(page)).toHaveAttribute("data-ref", ref);
    await expect(verse(page).locator(".fresh")).toHaveCount(0);
    await expect(page.getByRole("button", { name: "Stop here" })).toHaveCount(0);
    await expect(page.locator(".grades .when")).toHaveText([
      "Repeat tomorrow",
      "Repeat in 3 days",
      "Repeat in 6 days",
      "Repeat in 10 days",
    ]);
    const tops = await page.locator(".grades button").evaluateAll((els) => els.map((e) => e.getBoundingClientRect().top));
    expect(new Set(tops).size).toBe(1);
    await grade(page, "Good");
  }
  await expect(verse(page)).toHaveAttribute("data-ref", "Ps 23:5");
  await expect(verse(page).locator(".fresh")).toHaveText("New verse");
  await expect(page.locator('[data-surface="memorize-leadin"]')).toContainText("valley of the shadow of death");
  await grade(page, "Good");
  await expect(verse(page)).toHaveAttribute("data-ref", "Ps 23:6");
  await grade(page, "Good");
  await expect(page.locator(".card .progress")).toHaveText("6 of 6 verses", { timeout: 30_000 });
  expect((await home(page)).cards).toHaveLength(6);

  await page.locator(".card .remove").click();
  await page.locator('[data-surface="confirm"] button.danger').click();
  await expect(page.locator(".card")).toHaveCount(0, { timeout: 30_000 });
  const after = await home(page);
  expect(after.cards).toEqual([]);
  for (let v = 1; v <= 6; v++) {
    expect(after.tombstones, `verse ${v} has a deletion record`).toContain(`card:ps-23-${v}.json`);
  }
});

test("a single verse beside a passage is its own row, and each is one place in the queue", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const now = new Date().toISOString();
    for (const args of [
      ["memoryAddPassage", "Ps 23:1", "Ps 23:6", now],
      ["memoryAdd", "John 3:16", now],
    ]) {
      const err = await s.author(...args);
      if (err) throw new Error(err);
    }
  });
  await openHub(page);
  await expect(page.locator(".card .ref")).toHaveText(["Ps 23:1–6", "John 3:16"]);
  await expect(page.locator(".card").nth(1).locator(".progress")).toHaveCount(0);
  await page.getByRole("button", { name: "Review due (2)" }).click();

  await expect(verse(page)).toHaveAttribute("data-ref", "Ps 23:1");
  await expect(verse(page).locator(".pos")).toHaveText("1 / 2");
  await grade(page, "Good");
  await expect(verse(page)).toHaveAttribute("data-ref", "Ps 23:2");
  await expect(verse(page).locator(".pos")).toHaveText("1 / 2");
  await page.getByRole("button", { name: "Stop here" }).click();
  await expect(verse(page)).toHaveAttribute("data-ref", "John 3:16");
  await expect(verse(page).locator(".pos")).toHaveText("2 / 2");
  await expect(page.locator('[data-surface="memorize-passage"]')).toHaveCount(0);
  await expect(page.locator('[data-surface="memorize-leadin"]')).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Stop here" })).toHaveCount(0);
  await grade(page, "Good");
  await expect(page.locator(".card")).toHaveCount(2);
  await expect(page.getByRole("button", { name: "Review due (0)" })).toBeDisabled();
});

test("a list longer than a phone screen leaves the Memorize title whole above it", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 780 });
  await boot(page);
  const refs = [
    "Gen 1:1", "Ps 1:1", "Ps 1:2", "Ps 23:1", "John 1:1", "John 1:2", "John 3:16",
    "Rom 3:23", "Rom 6:23", "Rom 8:28", "Eph 2:8", "Eph 2:9", "Phil 4:13", "Heb 11:1",
  ];
  await page.evaluate(async (list) => {
    const s = (window as unknown as { __plumbline: { author: (...a: string[]) => Promise<unknown> } }).__plumbline;
    for (const r of list) await s.author("memoryAdd", r, new Date().toISOString());
  }, refs);
  for (const hidden of [false, true]) {
    await page.evaluate((hide) => {
      const s = (window as unknown as { __plumbline: Record<string, unknown> }).__plumbline;
      s.config = { ...(s.config as object), hideTopBar: hide };
      s.screen = "memorize";
      s.memorize = { view: "hub" };
    }, hidden);
    const screen = page.locator('section[aria-label="Memorize"]');
    await expect(screen.locator(".card")).toHaveCount(refs.length);
    const box = async (sel: string) => (await screen.locator(sel).first().boundingBox())!;
    const bar = await box(".bar");
    const title = await box(".bar h2");
    const list = await box(".content");
    const where = hidden ? "with the top bar hidden" : "with the top bar shown";
    expect(list.height, `the list must be the part that scrolls ${where}`).toBeLessThan(780);
    expect(title.y + title.height, `the bar must hold its whole title ${where}`).toBeLessThanOrEqual(bar.y + bar.height);
    expect(list.y, `the list must start under the title ${where}`).toBeGreaterThanOrEqual(title.y + title.height);
  }
});
