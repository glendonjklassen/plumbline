import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

test("a running plan rides the reader: the chip goes to today, the navigator leads with it", async ({ page }) => {
  await boot(page);

  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.author("planStart", "nt-90", new Date().toISOString());
  });

  const chip = page.locator(".plan-chip-row .plan-chip").first();
  await expect(chip).toBeVisible({ timeout: 10_000 });
  await expect(chip).toHaveAttribute("aria-label", /Day 1 · /);

  const first = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const plans = await s.fetchQ("plans", "");
    return plans.running.find((p: any) => p.id === "nt-90").today.chapters[0];
  });

  await chip.click();
  await expect(page.locator(".toast", { hasText: "New Testament in 90 days bookmark" })).toHaveText("New Testament in 90 days bookmark");
  expect(await page.evaluate(() => {
    const p = (window as any).__plumbline.panes[0];
    return { book: p.book, chapter: p.chapter };
  })).toEqual({ book: first.book, chapter: first.chapter });

  await page.locator(".pane .nav .passage").first().click();
  const card = page.locator('[data-surface="plan-today"]');
  await expect(card).toBeVisible();
  await expect(card).toContainText("Day 1");
  await expect(card).toContainText("New Testament in 90 days");
  await card.getByRole("button", { name: first.display, exact: false }).first().click();
  await expect(card).toHaveCount(0);
  expect(await page.evaluate(() => (window as any).__plumbline.panes[0].chapter)).toBe(first.chapter);

  await page.evaluate(async () => {
    await (window as any).__plumbline.startConceptStudy("grace");
  });
  await expect(page.locator(".plan-chip-row")).toHaveCount(0);
  await page.getByRole("button", { name: "Exit Concept Study" }).click();
  await expect(chip).toBeVisible();
});

test("the chronological plan is offered, starts, and day 1 begins at Genesis 1", async ({ page }) => {
  await boot(page);

  await page.evaluate(() => (((window as any).__plumbline as any).screen = "plans"));
  const row = page.getByRole("button", { name: /Chronological/ });
  await expect(row).toBeVisible();
  await row.click();

  const readToday = () =>
    page.evaluate(async () => {
      const s = (window as any).__plumbline;
      const plans = await s.fetchQ("plans", "");
      return plans.running.find((p: any) => p.id === "chronological")?.today ?? null;
    });
  await expect.poll(async () => (await readToday())?.day ?? 0, { timeout: 10_000 }).toBe(1);
  expect((await readToday()).chapters[0]).toMatchObject({ book: "Gen", chapter: 1 });

  await page.evaluate(() => (window as any).__plumbline.goRead());
  await expect(page.locator(".plan-chip-row .plan-chip").first()).toHaveAttribute("aria-label", /Day 1 · /);
});

test("Psalms and Proverbs in a month is offered once, and day 1 is five psalms and a proverb", async ({ page }) => {
  await boot(page);

  await page.evaluate(() => (((window as any).__plumbline as any).screen = "plans"));
  const row = page.getByRole("button", { name: /Psalms & Proverbs in a month/ });
  await expect(row).toHaveCount(1);
  await row.click();

  const readToday = () =>
    page.evaluate(async () => {
      const s = (window as any).__plumbline;
      const plans = await s.fetchQ("plans", "");
      return plans.running.find((p: any) => p.id === "psalms-proverbs-daily")?.today ?? null;
    });
  await expect.poll(async () => (await readToday())?.day ?? 0, { timeout: 10_000 }).toBe(1);
  expect((await readToday()).chapters).toMatchObject([
    { book: "Ps", chapter: 1 },
    { book: "Ps", chapter: 31 },
    { book: "Ps", chapter: 61 },
    { book: "Ps", chapter: 91 },
    { book: "Ps", chapter: 121 },
    { book: "Prov", chapter: 1 },
  ]);
});

test("a running plan takes its class off the picker", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.author("planStart", "bible-365", new Date().toISOString());
  });
  await page.evaluate(() => (((window as any).__plumbline as any).screen = "plans"));

  await expect(page.locator(".plan-card", { hasText: "Bible in a year" })).toBeVisible();
  await page.locator('[data-surface="plans-tabs"] [data-tab="start"]').click();
  await expect(page.locator(".plan-builtin", { hasText: "New Testament in 90 days" })).toBeVisible();
  for (const rival of ["Bible in 180 days", "Bible in 90 days", "Chronological"]) {
    await expect(page.locator(".plan-builtin", { hasText: rival })).toHaveCount(0);
  }
});

test("finishing a chapter advances the chip and its label", async ({ page }) => {
  await boot(page);
  const first = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.author("planStart", "bible-365", new Date().toISOString());
    const plans = await s.fetchQ("plans", "");
    return plans.running.find((p: any) => p.id === "bible-365").today.chapters[0];
  });
  const chip = page.locator(".plan-chip-row .plan-chip").first();
  await expect(chip).toHaveAttribute("aria-label", new RegExp(first.display.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")));
  const labelBefore = await chip.getAttribute("aria-label");

  await page.evaluate(async (c) => {
    const s = (window as any).__plumbline;
    const t0 = Date.now();
    for (let i = 0; i < 1200; i++) {
      const out = await s.rpc.call(
        "readingTick", c.book, c.chapter, 31, 1, true, new Date(t0 + i * 1000).toISOString());
      if (out?.completed) { await s.rpc.call("readingTick", null, 0, 0, 0, false, new Date(t0 + (i + 1) * 1000).toISOString()); return; }
    }
    throw new Error("dwell never completed the chapter");
  }, first);

  await expect(chip).not.toHaveAttribute("aria-label", labelBefore!);
  const landed = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    document.querySelector<HTMLButtonElement>(".plan-chip-row .plan-chip")!.click();
    await new Promise((r) => setTimeout(r, 300));
    const p = s.panes[0];
    return { book: p.book, chapter: p.chapter };
  });
  expect(landed, "the chip still sent the reader back to the chapter they finished").not.toEqual({
    book: first.book,
    chapter: first.chapter,
  });
});

test("reading the day's worth retires the chip for the day", async ({ page }) => {
  await boot(page);
  const today = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.author("planStart", "nt-90", new Date().toISOString());
    const plans = await s.fetchQ("plans", "");
    return plans.running.find((p: any) => p.id === "nt-90").today.chapters;
  });
  const chip = page.locator(".plan-chip-row .plan-chip").first();
  await expect(chip).toBeVisible({ timeout: 10_000 });

  await page.evaluate(async (chapters) => {
    const s = (window as any).__plumbline;
    for (const c of chapters) {
      const out = await s.rpc.call("readingRecord", c.book, c.chapter, 999, 3600, new Date().toISOString());
      if (!out?.completed) throw new Error(`chapter did not complete: ${c.book} ${c.chapter}`);
    }
  }, today);

  await expect
    .poll(async () =>
      page.evaluate(async () => {
        const plans = await (window as any).__plumbline.fetchQ("plans", "");
        return plans.running.find((p: any) => p.id === "nt-90").doneToday;
      }),
    )
    .toBe(true);
  await expect(chip, "the chip must stand down once the day's worth is banked").not.toBeVisible();
});

test("a paused plan asks nothing until it is resumed", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.author("planStart", "bible-365", new Date().toISOString());
  });
  const chip = page.locator(".plan-chip-row .plan-chip").first();
  await expect(chip).toBeVisible({ timeout: 10_000 });

  await page.evaluate(() => (((window as any).__plumbline as any).screen = "plans"));
  const card = page.locator(".plan-card", { hasText: "Bible in a year" });
  await card.getByRole("button", { name: "Pause" }).click();
  await expect(card).toContainText("paused");
  await expect(card).toContainText(/Started /);
  await expect(card.getByRole("button", { name: "Pause" })).toHaveCount(0);

  await page.evaluate(() => (window as any).__plumbline.goRead());
  await expect(page.locator(".plan-chip-row .plan-chip")).toHaveCount(0);

  await page.evaluate(() => (((window as any).__plumbline as any).screen = "plans"));
  await card.getByRole("button", { name: "Resume" }).click();
  await expect(card.getByRole("button", { name: "Pause" })).toBeVisible();
  await page.evaluate(() => (window as any).__plumbline.goRead());
  await expect(page.locator(".plan-chip-row .plan-chip").first()).toHaveAttribute("aria-label", /Day 1 · /);
});

test("no Explore card spills its text past its border, at any text scale", async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 740 });
  await boot(page);
  for (const scale of [1, 1.4]) {
    await page.evaluate((z) => {
      (window as any).__plumbline.config.uiScale = z;
      document.documentElement.style.setProperty("--uiScale", String(z));
    }, scale);
    await page.evaluate(() => (((window as any).__plumbline as any).screen = "explore"));
    await expect(page.locator(".ex-card").first()).toBeVisible();
    const spills = await page.evaluate(() =>
      [...document.querySelectorAll<HTMLButtonElement>(".ex-card")]
        .filter((b) => b.scrollHeight > b.clientHeight + 1)
        .map((b) => ({ text: (b.textContent || "").replace(/\s+/g, " ").slice(0, 40), client: b.clientHeight, scroll: b.scrollHeight })),
    );
    expect(spills, `cards overflow at uiScale ${scale}`).toEqual([]);
  }
});

test("a custom plan is built from parts and a range, named by the engine, and rides the reader", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => (((window as any).__plumbline as any).screen = "plans"));
  await page.getByRole("button", { name: "Custom plan" }).click();
  const builder = page.locator('[data-surface="custom-plan"]');
  await expect(builder).toBeVisible();
  const start = builder.getByRole("button", { name: "Start plan" });
  await expect(start).toBeDisabled();

  await builder.locator(".chip", { hasText: "Gospels" }).click();
  await builder.getByLabel("From").first().selectOption("Gen");
  await builder.getByLabel("From").nth(1).fill("1");
  await builder.getByLabel("To").first().selectOption("Gen");
  await builder.getByLabel("To").nth(1).fill("5");
  await builder.getByRole("button", { name: "Add range" }).click();
  await expect(builder.locator(".chosen li")).toHaveCount(2);
  await expect(builder.locator(".chosen")).toContainText("Genesis 1–5");
  await builder.getByLabel("Days").fill("10");
  await expect(builder.locator(".summary")).toContainText("122 chapters");
  await expect(start).toBeEnabled();
  await start.click();

  const card = page.locator(".plan-card", { hasText: "Genesis 1–5 · Matthew–Acts · 10 days" });
  await expect(card).toBeVisible({ timeout: 10_000 });
  await expect(card).toContainText("0 / 10 days");
  const run = await page.evaluate(async () => {
    const plans = await (window as any).__plumbline.fetchQ("plans", "");
    return plans.running.find((p: any) => p.id.startsWith("custom-"));
  });
  expect(run.class).toBeUndefined();
  expect(run.today.chapters[0]).toMatchObject({ book: "Gen", chapter: 1 });
  await page.locator('[data-surface="plans-tabs"] [data-tab="start"]').click();
  await expect(page.getByRole("button", { name: /Bible in a year/ })).toBeVisible();

  await page.evaluate(() => (((window as any).__plumbline as any).screen = "read"));
  const chip = page.locator(".plan-chip-row .plan-chip").first();
  await expect(chip).toBeVisible({ timeout: 10_000 });
  await expect(chip).toHaveAttribute("aria-label", /Day 1 · /);
});

test("a named plan is finished, then started again from day 1 under its name", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => (((window as any).__plumbline as any).screen = "plans"));
  await page.getByRole("button", { name: "Custom plan" }).click();
  const builder = page.locator('[data-surface="custom-plan"]');
  await builder.getByLabel("Name").fill("Creation week");
  await builder.getByLabel("To").first().selectOption("Gen");
  await builder.getByLabel("To").nth(1).fill("1");
  await builder.getByRole("button", { name: "Add range" }).click();
  await builder.getByLabel("Days").fill("1");
  await builder.getByRole("button", { name: "Start plan" }).click();

  const card = page.locator(".plan-card", { hasText: "Creation week" });
  await expect(card).toBeVisible({ timeout: 10_000 });
  await expect(card).toContainText("0 / 1 days");

  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.author("readingMarkRead", "Gen", 1, new Date(Date.now() - 2 * 24 * 3600 * 1000).toISOString());
  });
  await page.locator('[data-surface="plans-tabs"] [data-tab="finished"]').click();
  await expect(card).toBeVisible({ timeout: 10_000 });
  await expect(card).toContainText("Finished 1 time");

  await card.getByRole("button", { name: "Start again" }).click();
  await expect(page.locator('[data-surface="plans-tabs"] [data-tab="current"]')).toHaveAttribute("aria-pressed", "true");
  await expect(card).toContainText("0 / 1 days");
  await expect(card).toContainText("Today: Genesis 1");
  await expect(card).toContainText("Finished 1 time");
});

test("a plan wears the icon and colour the reader picks, and the built-ins each wear their own", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const now = new Date().toISOString();
    await s.author("planStart", "nt-90", now);
    await s.author("planStart", "psalms-proverbs-30", now);
  });
  const chips = page.locator(".plan-chip-row .plan-chip");
  await expect(chips).toHaveCount(2, { timeout: 10_000 });
  await expect(page.locator(".plan-chip-row .plan-chip[data-plan-icon='cross']")).toHaveCount(1);
  await expect(page.locator(".plan-chip-row .plan-chip[data-plan-icon='music']")).toHaveCount(1);

  await page.evaluate(() => (((window as any).__plumbline as any).screen = "plans"));
  const card = page.locator('.plan-card[data-plan="nt-90"]');
  await expect(card).toBeVisible();
  await card.getByRole("button", { name: "Icon and colour" }).click();
  const look = card.locator('[data-surface="plan-look"]');
  await expect(look).toBeVisible();
  await expect(look.getByRole("button", { name: "Cross", exact: true })).toHaveAttribute("aria-pressed", "true");
  await expect(look.getByRole("button", { name: "Default", exact: true })).toHaveAttribute("aria-pressed", "true");
  await look.getByRole("button", { name: "Star", exact: true }).click();
  await expect(look.getByRole("button", { name: "Star", exact: true })).toHaveAttribute("aria-pressed", "true");
  await look.getByRole("button", { name: "Rose", exact: true }).click();
  await expect(look.getByRole("button", { name: "Rose", exact: true })).toHaveAttribute("aria-pressed", "true");

  const run = await page.evaluate(async () => {
    const plans = await (window as any).__plumbline.fetchQ("plans", "");
    return plans.running.find((p: any) => p.id === "nt-90");
  });
  expect(run.icon).toBe("star");
  expect(run.color).toBe("rose");
  const rose = await page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--planRose").trim());
  expect(rose).toMatch(/^#[0-9a-f]{6}$/);

  await page.evaluate(() => (((window as any).__plumbline as any).screen = "read"));
  const star = page.locator(".plan-chip-row .plan-chip[data-plan-icon='star']");
  await expect(star).toBeVisible({ timeout: 10_000 });
  await expect(star).toHaveAttribute("data-plan-color", "rose");
  await expect(page.locator(".plan-chip-row .plan-chip[data-plan-icon='music']")).toHaveCount(1);
});
