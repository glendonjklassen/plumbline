import { expect, test, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";

const EN: Record<string, string> = JSON.parse(
  readFileSync(new URL("../../../crates/core/src/i18n/en.json", import.meta.url), "utf8"),
);
const DE: Record<string, string> = JSON.parse(
  readFileSync(new URL("../../../crates/core/src/i18n/de.json", import.meta.url), "utf8"),
);
const ES: Record<string, string> = JSON.parse(
  readFileSync(new URL("../../../crates/core/src/i18n/es.json", import.meta.url), "utf8"),
);

async function reader(page: Page, lang: Record<string, string>): Promise<void> {
  await page.goto("/");
  const canvas = page.locator(".pane canvas").first();
  await expect(canvas).toBeVisible({ timeout: 90_000 });
}

const destinations = (page: Page) => page.locator(".bottom-nav");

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
    { timeout: 120_000 },
  );
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 120_000 });
}

test.describe("a German device", () => {
  test.use({ locale: "de-DE" });

  test("opens in German with nobody having chosen anything", async ({ page }) => {
    await reader(page, DE);

    await expect(destinations(page)).toContainText(DE["nav.read"]);
    await expect(destinations(page)).toContainText(DE["nav.sing"]);
    expect(DE["nav.read"]).not.toBe(EN["nav.read"]);
    for (const v of Object.entries(DE).filter(([k]) => k.startsWith("nav.")).map(([, v]) => v))
      expect(v).not.toContain(EN["nav.read"]);
    await expect(destinations(page)).not.toContainText(EN["nav.read"]);
  });

  test("a reader who picks English keeps it, device notwithstanding", async ({ page }) => {
    await reader(page, DE);
    await pick(page, DE, "en");

    await expect(destinations(page)).toContainText(EN["nav.sing"]);
    await expect(destinations(page)).not.toContainText(DE["nav.sing"]);
  });
});

const SCRIPTURE: Record<string, RegExp> = {
  ar: /[\u0600-\u06FF]/,
  de: /^(Es|war|aber|ein|Mensch)$/,
  es: /^(HABÍA|Había|hombre|fariseos)$/,
};

for (const [code, endonym, cat] of [
  ["de", "Deutsch", DE],
  ["es", "Español", ES],
] as const) {
  test.describe(`a ${endonym} device, cold`, () => {
    test.use({ locale: code === "de" ? "de-DE" : "es-ES" });

    test("opens its own Bible without the reader visiting Settings", async ({ page }) => {
      await reader(page, cat);

      const read = (): Promise<string[]> =>
        page.evaluate(() =>
          ((globalThis as any).__plumblinePaint?.items?.deref() ?? [])
            .filter((i: any) => i.kind === "word")
            .map((i: any) => String(i.text)),
        );
      await expect
        .poll(async () => (await read()).length, { timeout: 60_000, message: "no words ever reached the painter" })
        .toBeGreaterThan(5);
      const words = await read();
      expect(
        words.some((w) => SCRIPTURE[code].test(w)),
        `the ${code} device is reading ${JSON.stringify(words.slice(0, 8))} — that is not its Bible`,
      ).toBe(true);
      expect(words.slice(0, 6).join(" ")).not.toContain("There was a man");
    });
  });
}

test.describe("an English device", () => {
  test.use({ locale: "en-US" });

  test("a reader who picks German gets German, and it survives a relaunch", async ({ page }) => {
    await reader(page, EN);
    await expect(destinations(page)).toContainText(EN["nav.sing"]);

    await pick(page, EN, "de");
    await expect(destinations(page)).toContainText(DE["nav.sing"]);

    await page.getByTitle(DE["pane.goTo"]).first().click();
    const nav = page.getByRole("dialog", { name: DE["booknav.title"] });
    await expect(nav).toContainText("Offenbarung");
    await expect(nav).not.toContainText("Revelation");
    await nav.getByLabel(DE["common.close"]).click();

    const verse = await page.evaluate(async () => {
      const s = (window as any).__plumbline;
      return (await s.rpc.call("verse", "John 3:16"))?.body ?? "";
    });
    expect(verse, `John 3:16 is not German: ${verse}`).toContain("Gott");
    expect(verse, "John 3:16 came back in English").not.toContain("God so loved");

    await page.goto("about:blank");
    await reader(page, DE);
    await expect(destinations(page)).toContainText(DE["nav.sing"]);
    const again = await page.evaluate(async () => {
      const s = (window as any).__plumbline;
      return (await s.rpc.call("verse", "John 3:16"))?.body ?? "";
    });
    expect(again, "the German text did not survive a relaunch").toContain("Gott");

    const study = await page.evaluate(async () => {
      const s = (window as any).__plumbline;
      for (let i = 0; i < 8; i++) {
        const tok = await s.rpc.call("token", "John 3:16", i);
        if (tok?.strongs?.length) {
          const blocks = await s.rpc.call("wordStudyBlocks", "John 3:16", i);
          return { code: tok.strongs[0], json: JSON.stringify(blocks) };
        }
      }
      return null;
    });
    expect(study, "no tagged token in German John 3:16 — the idxcache lost the tags").not.toBeNull();
    expect(study!.json, "the German study card has no concordance link").toContain("occ:");
  });
});

test.describe("a Spanish reader", () => {
  test.use({ locale: "en-US" });

  test("picking Español switches to the Reina-Valera and reads it", async ({ page }) => {
    await reader(page, EN);
    await pick(page, EN, "es");
    await expect(destinations(page)).toContainText(ES["nav.sing"]);

    await page.getByTitle(ES["pane.goTo"]).first().click();
    const nav = page.getByRole("dialog", { name: ES["booknav.title"] });
    await expect(nav).toContainText("Apocalipsis");
    await expect(nav).not.toContainText("Revelation");
    await nav.getByLabel(ES["common.close"]).click();

    const verse = await page.evaluate(async () => {
      const s = (window as any).__plumbline;
      return (await s.rpc.call("verse", "John 3:16"))?.body ?? "";
    });
    expect(verse, `John 3:16 is not Spanish: ${verse}`).toContain("Dios");
    expect(verse, "John 3:16 came back in English").not.toContain("God so loved");

    const study = await page.evaluate(async () => {
      const s = (window as any).__plumbline;
      for (let i = 0; i < 8; i++) {
        const tok = await s.rpc.call("token", "John 3:16", i);
        if (tok?.strongs?.length) {
          const blocks = await s.rpc.call("wordStudyBlocks", "John 3:16", i);
          return JSON.stringify(blocks);
        }
      }
      return null;
    });
    expect(study, "no tagged token in Spanish John 3:16 — the idxcache lost the tags").not.toBeNull();
    expect(study!, "the Spanish study card has no concordance link").toContain("occ:");
  });
});

async function traced(page: Page, prefix: string): Promise<number | null> {
  const trace = (await page.evaluate(() => (window as any).__plumbline.rpc.bootTrace())) as [string, number][];
  return trace.find(([k]) => k.startsWith(prefix))?.[1] ?? null;
}

test.describe("a German reader's boot", () => {
  test.use({ locale: "en-US" });

  test("inflates the corpus it reads and not the other one", async ({ page }) => {
    await reader(page, EN);
    const english = await traced(page, "home evict after open");
    expect(english, "no eviction figure in the boot trace").not.toBeNull();

    await pick(page, EN, "de");
    const german = await traced(page, "home evict after open");
    expect(german, "no eviction figure after the switch").not.toBeNull();

    expect(
      german!,
      `a German boot put ${german} KB in the home; English put ${english} KB. ` +
        `Anything near their sum means both corpora were inflated.`,
    ).toBeLessThan(english! * 1.4);

    const trace = (await page.evaluate(() => (window as any).__plumbline.rpc.bootTrace())) as [string, number][];
    const chose = trace.find(([k]) => k.startsWith("corpus loaded"))?.[0];
    expect(chose, `stage 1 chose ${chose}; trace: ${JSON.stringify(trace)}`).toBe("corpus loaded (corpus:de)");

    const open = trace.find(([k]) => k.startsWith("engine open"))?.[0];
    expect(open, `trace: ${JSON.stringify(trace)}`).toBe("engine open (idxcache fast path)");

    const verse = await page.evaluate(async () => {
      const s = (window as any).__plumbline;
      return (await s.rpc.call("verse", "John 3:16"))?.body ?? "";
    });
    expect(verse).toContain("Gott");
  });
});

test.describe("the guide", () => {
  test.use({ locale: "en-US" });

  test("opens in the reader's language", async ({ page }) => {
    await reader(page, EN);
    await pick(page, EN, "de");

    await page.getByLabel(DE["common.menu"]).click();
    await page.locator(".menu").getByRole("button", { name: DE["shell.guide"], exact: true }).click();

    const card = page.locator('[data-surface="study panel"]').first();
    await expect(card).toContainText(DE["guide.title"], { timeout: 30_000 });
    await expect(card).toContainText(DE["guide.memorize.title"]);
    await expect(card).not.toContainText(EN["guide.title"]);
    await expect(card).not.toContainText("HIDE IT IN YOUR HEART");
    await expect(card).not.toContainText("MAKE IT YOURS");
  });
});

async function layoutCostAndFloor(page: Page, book: string, chapter: number, width: number): Promise<[number, number]> {
  return page.evaluate(
    async ([book, chapter, width]) => {
      const s = (window as any).__plumbline;
      const cfg = { font: 20, width: width as number, lineSpacing: 1.45, versePerLine: false };
      const t0 = performance.now();
      await s.rpc.layout(book, chapter as number, cfg);
      const t1 = performance.now();
      await s.rpc.layout(book, chapter as number, cfg);
      const t2 = performance.now();
      return [t1 - t0, Math.max(t2 - t1, 0.2)] as [number, number];
    },
    [book, chapter, width] as [string, number, number],
  );
}

test.describe("a German reader's chapter turn", () => {
  test.use({ locale: "en-US" });

  test("does not redo work per word", { tag: "@perf" }, async ({ page }) => {
    await reader(page, EN);
    await pick(page, EN, "de");
    await page.waitForTimeout(6000);
    const [cold, transport] = await layoutCostAndFloor(page, "Ps", 119, 902);

    expect(
      cold / transport,
      `Psalm 119 took ${cold.toFixed(0)} ms to lay out and ${transport.toFixed(1)} ms to hand over again ` +
        `(${(cold / transport).toFixed(0)}× the transport). A chapter is ~2,300 words; a ratio this large ` +
        `means per-word work that should have been done once.`,
    ).toBeLessThan(40);
  });
});

const OTHER_BIBLES = ["luther1912", "rv1909", "svd1865"];

test.describe("an English reader", () => {
  test.use({ locale: "en-US" });

  test("waits for text before fetching anyone else's Bible", async ({ page }) => {
    const early: string[] = [];
    let painted = false;
    page.on("request", (r) => {
      if (!painted && OTHER_BIBLES.some((n) => r.url().includes(n))) early.push(r.url());
    });
    await reader(page, EN);
    painted = true;
    expect(
      early,
      `these were fetched before the reader had a word on screen: ${early.join(", ")}`,
    ).toEqual([]);
  });

  test("puts every other Bible on the device in the background", async ({ page }) => {
    const got = new Set<string>();
    page.on("request", (r) => {
      for (const n of OTHER_BIBLES) if (r.url().includes(n)) got.add(n);
    });
    await reader(page, EN);
    await expect
      .poll(() => got.size, {
        timeout: 90_000,
        message: "the other Bibles never arrived — a language switch would be a download, and offline it would fail",
      })
      .toBe(OTHER_BIBLES.length);
  });
});
