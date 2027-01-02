import { expect, test, type Page } from "@playwright/test";
import { settleBackground } from "./settle";
import { topBar } from "./chrome-helpers";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await topBar(page);
  await expect(page).toHaveTitle("Plumbline Bible");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

async function settleDepot(page: Page): Promise<void> {
  await expect
    .poll(
      async () =>
        page.evaluate(async () => {
          const hit = await caches.match(new URL("__depot/pack-pin.json", location.href).href, {
            ignoreVary: true,
          });
          if (!hit) return -1;
          const pin = await hit.json();
          let missing = 0;
          for (const f of pin.files ?? []) {
            if (!f.url) continue;
            const url = new URL(f.url, location.href).href;
            if (!(await caches.match(url, { ignoreVary: true }))) missing++;
          }
          return missing;
        }),
      { timeout: 120_000, message: "the device never finished downloading what its pin names" },
    )
    .toBe(0);
}

test("boots to the reader with the stock set seeded", async ({ page }) => {
  await boot(page);
  await expect(page.locator("canvas").first()).toBeVisible();
  const counts = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const [weaves, threads, tags] = await Promise.all([
      s.engine.weaves(),
      s.engine.threads(),
      s.engine.tags(),
    ]);
    return {
      weaves: weaves?.weaves?.length ?? 0,
      threads: threads?.threads?.length ?? 0,
      tags: tags?.tags?.length ?? 0,
    };
  });
  expect(counts.weaves).toBeGreaterThan(20);
  expect(counts.threads).toBeGreaterThanOrEqual(1);
  expect(counts.tags).toBe(2);
});

test("a shared link carries the church, and says so", async ({ page }) => {
  await page.goto("/?church=Grace+Bible+Church&churchService=600&churchUrl=https%3A%2F%2Fexample.org");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(page.getByText("Grace Bible Church")).toBeVisible();

  expect(await page.evaluate(() => location.search)).toBe("");

  const church = await page.evaluate(() => (window as any).__plumbline.church);
  expect(church).toEqual({ name: "Grace Bible Church", service: 600, url: "https://example.org" });

  await page.evaluate(() => (window as any).__plumbline.rpc.flush());
  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  const after = await page.evaluate(() => (window as any).__plumbline.church.name);
  expect(after).toBe("Grace Bible Church");
});

test("a study that cannot answer yet says so, and never looks frozen", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.panel = { kind: "wordStudy", refKey: null, tokenIndex: 0 };
  });
  await page.waitForTimeout(1200);
  await expect(page.locator(".loading")).toBeVisible();

  await expect(page.getByText(/takes a few seconds/i)).toHaveCount(0);
  await expect(page.getByText(/every look after this/i)).toHaveCount(0);
});

test("after a relaunch, the first word study is already warm", { tag: "@perf" }, async ({ page }) => {
  test.fail();
  await boot(page);
  await settleBackground(page);

  const settled = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const t = performance.now();
    const b = await s.engine.wordStudyBlocks("John 3:16", 1);
    return { ms: performance.now() - t, blocks: b?.blocks?.length ?? 0, study: JSON.stringify(b?.blocks ?? []) };
  });
  expect(settled.blocks, "the settled engine answers a word study at all").toBeGreaterThan(0);

  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });

  const relaunch = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const t = performance.now();
    const b = await s.engine.wordStudyBlocks("John 3:16", 1);
    return { ms: performance.now() - t, blocks: b?.blocks?.length ?? 0, study: JSON.stringify(b?.blocks ?? []) };
  });

  const budget = Math.max(250, settled.ms * 5);
  expect(
    relaunch.ms,
    `a relaunch spent ${Math.round(relaunch.ms)}ms answering the reader's first word study ` +
      `(a settled engine answers the same call in ${Math.round(settled.ms)}ms). Nothing was ` +
      `downloaded — this is the engine rebuilding indexes it already built last launch.`,
  ).toBeLessThan(budget);
  expect(
    relaunch.study,
    "the relaunched engine answered FAST but with a thinner study than the settled one — " +
      "it replied before its data was in, which is not the same thing as being warm",
  ).toBe(settled.study);
});

test("the AKJV overlay re-words the reader, and only the reader", async ({ page }) => {
  await boot(page);
  await page.waitForFunction(() => (window as any).__plumbline.akjvAvailable === true, null, {
    timeout: 90_000,
  });

  expect(await page.evaluate(() => (window as any).__plumbline.config.akjvOverlay)).toBeFalsy();

  await page.evaluate(() => (window as any).__plumbline.setAkjvOverlay(true));

  const spans = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const out: any[] = [];
    for (const i of [4, 6, 7]) out.push(await s.engine.akjvToken("John 3:3", i));
    return out;
  });
  expect(spans[0]).toEqual({ akjv: "to", kjv: "unto" });
  expect(spans[1]).toEqual({ akjv: "Truly, truly", kjv: "Verily, verily," });
  expect(spans[2]).toEqual(spans[1]);
  expect(await page.evaluate(() => (window as any).__plumbline.engine.akjvToken("John 3:3", 0))).toBeNull();

  const kept = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    return {
      verse: (await s.engine.verse("John 3:3"))?.body,
      copied: await s.engine.copyText("John 3:3", "verse"),
      drill: (await s.engine.memoryDrill("John 3:3", 0))?.text,
    };
  });
  expect(kept.verse).toContain("Verily, verily");
  expect(kept.verse).not.toContain("Truly");
  expect(kept.copied).toContain("Verily, verily");
  expect(kept.copied).not.toContain("Truly");
  expect(kept.drill).toContain("Verily, verily");

  await page.evaluate(() => (window as any).__plumbline.setAkjvOverlay(false));
  expect(await page.evaluate(() => (window as any).__plumbline.config.akjvOverlay)).toBe(false);
});

test("flipping the overlay re-lays the page immediately", async ({ page }) => {
  await boot(page);
  await page.waitForFunction(() => (window as any).__plumbline.akjvAvailable === true, null, {
    timeout: 90_000,
  });
  const wordsOnScreen = async () =>
    page.evaluate(async () => {
      const s = (window as any).__plumbline;
      const raw = await s.rpc.layout("John", 3, { font: 18, width: 700, lineSpacing: 1.35, versePerLine: false });
      return (raw?.items ?? []).filter((i: any) => i.kind === "word").map((i: any) => i.text).join(" ");
    });

  const before = await wordsOnScreen();
  expect(before).toContain("Verily");

  await page.evaluate(() => (window as any).__plumbline.setAkjvOverlay(true));
  const after = await wordsOnScreen();
  expect(after).toContain("Truly");
  expect(after).not.toContain("Verily");

  await page.evaluate(() => (window as any).__plumbline.setAkjvOverlay(false));
  expect(await wordsOnScreen()).toContain("Verily");

  const layouts = await page.evaluate(() => {
    const s = (window as any).__plumbline;
    (window as any).__layoutCalls = 0;
    const real = s.rpc.layout.bind(s.rpc);
    s.rpc.layout = (...a: unknown[]) => {
      (window as any).__layoutCalls++;
      return real(...a);
    };
    return (window as any).__layoutCalls;
  });
  expect(layouts).toBe(0);
  await page.evaluate(() => (window as any).__plumbline.setAkjvOverlay(true));
  await expect
    .poll(() => page.evaluate(() => (window as any).__layoutCalls), { timeout: 10_000 })
    .toBeGreaterThan(0);
});

test("menus open promptly after boot (freeze regression)", { tag: "@perf" }, async ({ page }) => {
  await boot(page);
  const t0 = Date.now();
  await page.getByLabel("Menu").click();
  await expect(page.getByRole("button", { name: "Settings" })).toBeVisible({ timeout: 2_000 });
  expect(Date.now() - t0).toBeLessThan(2_000);
});

test("destinations are exclusive (memorize does not linger)", async ({ page }) => {
  await boot(page);
  await page.getByRole("button", { name: "Study", exact: true }).click();
  await page.locator('[data-lead="memorize"]').click();
  await expect(page.getByText("Review due")).toBeVisible();
  await page.getByRole("button", { name: "Study", exact: true }).click();
  await expect(page.getByText("Review due")).toBeHidden();
  await expect(page.getByText("Visualizations")).toBeVisible();
});

test("word study opens from a single click", async ({ page }) => {
  await boot(page);
  const canvas = page.locator("canvas").first();
  const box = (await canvas.boundingBox())!;
  for (const x of [0.3, 0.35, 0.4, 0.45, 0.5]) {
    await canvas.click({ position: { x: box.width * x, y: 46 } });
    if (await page.locator("aside.panel").isVisible().catch(() => false)) break;
  }
  await expect(page.locator("aside.panel")).toBeVisible();
  const panel = page.locator("aside.panel");
  await expect(panel.getByText("＋ add note", { exact: true }).first()).toBeVisible();
  await expect(panel.getByText("＋ add to a topic", { exact: true }).first()).toBeVisible();
});

test("live search shows results, and Escape steps back out", async ({ page }) => {
  await boot(page);
  await page.getByLabel("Open search").click();
  await page.getByRole("searchbox").fill("in the beginning");
  await expect(page.locator('[data-surface="search results"]')).toContainText("result");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("searchbox")).toHaveValue("");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("searchbox")).toHaveCount(0);
  await expect(page.locator(".pane canvas").first()).toBeVisible();
});

test("settings switch the theme", async ({ page }) => {
  await boot(page);
  await page.getByLabel("Menu").click();
  await page.getByRole("button", { name: "Settings" }).click();
  await page.locator('[data-settings-open="appearance"]').click();
  await page.locator('[data-surface="theme-open"]').click();
  const night = page.getByRole("radio", { name: "Night (true black)" });
  await expect(night).toHaveCSS("color", "rgb(216, 210, 198)");
  await expect(night.locator(".num").first()).toHaveCSS("color", "rgb(201, 162, 78)");
  await night.click();
  await expect(night).toHaveAttribute("aria-checked", "true");
  const paper = await page.evaluate(() =>
    getComputedStyle(document.documentElement).getPropertyValue("--paper").trim(),
  );
  expect(paper.toLowerCase()).toContain("#0");
});

test("phones keep ONE pane (no split; weaves navigate instead)", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await boot(page);
  await expect(page.locator(".nav button[title='Split pane']")).toHaveCount(0);
  await page.locator(".bottom-nav").getByRole("button", { name: "Study", exact: true }).click();
  await page.locator(".ex-card", { hasText: /^Linked passages/ }).click();
  await page.locator(".ex-card", { hasText: /^Browse linked passages/ }).click();
  await page.locator("aside.panel button.link").first().click();
  await expect(page.locator(".pane canvas")).toHaveCount(1);
  const panes = await page.evaluate(() => (window as any).__plumbline.panes.length);
  expect(panes).toBe(1);
});

test("phones clamp a restored multi-pane session to one pane", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    s.addPane(0);
    s.flushConfig();
    await s.engine.toc();
  });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.reload();
  await topBar(page);
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
  const panes = await page.evaluate(() => (window as any).__plumbline.panes.length);
  expect(panes).toBe(1);
  await expect(page.locator(".pane canvas")).toHaveCount(1);
});

test("passage navigator is two taps, book then chapter, with no waiting", async ({ page }) => {
  await boot(page);
  await page.locator(".nav .passage").first().click();
  await page.locator('.dialog [data-testament="ot"]').click();
  await page.getByRole("button", { name: "Joel", exact: true }).click();
  await expect(page.locator(".grid.nums button")).toHaveCount(3, { timeout: 1_000 });
  await page.getByRole("button", { name: "3", exact: true }).click();
  await expect(page.locator(".subtitle")).toContainText("Joel 3");
});

test("opening a weave splits to its passages; verse clicks stay responsive (freeze regression)", { tag: "@perf" }, async ({
  page,
}) => {
  await boot(page);
  await page.getByRole("button", { name: "Study", exact: true }).click();
  await page.locator(".ex-card", { hasText: /^Linked passages/ }).click();
  await page.locator(".ex-card", { hasText: /^Browse linked passages/ }).click();
  await expect(page.locator("aside.panel")).toBeVisible();
  await page.locator("aside.panel button.link").first().click();
  await expect(page.locator(".pane canvas")).toHaveCount(2);
  const targets = await page.evaluate(() =>
    (window as any).__plumbline.panes.map((p: any) => ({
      book: p.book,
      chapter: p.chapter,
      verse: p.targetVerse,
    })),
  );
  expect(targets).toHaveLength(2);
  expect(targets[0].verse).not.toBeNull();
  expect(targets[1].verse).not.toBeNull();
  expect(`${targets[0].book} ${targets[0].chapter}`).not.toBe(`${targets[1].book} ${targets[1].chapter}`);

  const verseLink = page.locator("aside.panel button.link", { hasText: /\d+:\d+/ });
  for (const i of [0, 1]) {
    const t0 = Date.now();
    await verseLink.nth(i).click();
    await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 2_000 });
    expect(Date.now() - t0).toBeLessThan(2_000);
  }
  for (const paneIdx of [0, 1]) {
    const canvas = page.locator(".pane canvas").nth(paneIdx);
    const box = (await canvas.boundingBox())!;
    const before = await page.evaluate(
      (i) => (window as any).__plumbline.panes[i].scrollY,
      paneIdx,
    );
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.wheel(0, before > 0 ? -160 : 160);
    await expect
      .poll(() => page.evaluate((i) => (window as any).__plumbline.panes[i].scrollY, paneIdx))
      .not.toBe(before);
  }
});

test("backup round-trips through a zip", async ({ page, browser }, testInfo) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.engine.userNoteAdd("John 3:16", "backup probe", "2026-07-25T00:00:00Z");
  });
  await page.getByLabel("Menu").click();
  await page.getByRole("button", { name: "Backup", exact: true }).click();
  await page.locator('[data-surface="backup"]').getByRole("button", { name: "Backup without a passphrase", exact: true }).click();
  const [download] = await Promise.all([
    page.waitForEvent("download"),
    page.locator('[data-surface="confirm"]').getByRole("button", { name: "Back up", exact: true }).click(),
  ]);
  const zipPath = testInfo.outputPath("backup.zip");
  await download.saveAs(zipPath);

  const ctx = await browser.newContext({ baseURL: (testInfo.project.use as any).baseURL });
  const other = await ctx.newPage();
  await boot(other);
  await other.getByLabel("Menu").click();
  await other.getByRole("button", { name: "Backup", exact: true }).click();
  await other.evaluate(() => ((window as any).__preRestore = true));
  await other.locator('input[type="file"]').setInputFiles(zipPath);
  await expect
    .poll(
      async () => other.evaluate(() => (window as any).__preRestore ?? null).catch(() => "navigating"),
      {
        timeout: 30_000,
      },
    )
    .toBeNull();
  await expect(other.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
  const texts = await other.evaluate(async () =>
    (((await (window as any).__plumbline.engine.userNotes())?.notes ?? []) as any[])
      .filter((n) => n.verse === "John 3:16")
      .map((n) => n.text),
  );
  expect(texts).toEqual(["backup probe"]);
  await ctx.close();
});

test("a warm boot never asks the network for the pack or the engine", async ({ page }) => {
  await boot(page);
  await expect
    .poll(
      async () =>
        page.evaluate(async () =>
          ((await (window as any).__plumbline?.rpc?.bootTrace()) ?? []).some(([l]: [string]) =>
            l.startsWith("stage2 load"),
          ),
        ),
      { timeout: 90_000 },
    )
    .toBe(true);
  await page.waitForTimeout(1_500);

  const asked: string[] = [];
  const listener = (r: { url: () => string }) => {
    const u = new URL(r.url());
    if (u.pathname.includes("/pack/") || u.pathname.endsWith(".wasm")) asked.push(u.pathname);
  };
  page.on("request", listener);
  let untilText: string[] = [];
  try {
    await page.reload();
    await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 60_000 });
    await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/);
    untilText = [...asked];
    await expect
      .poll(
        async () =>
          page.evaluate(async () =>
            ((await (window as any).__plumbline?.rpc?.bootTrace()) ?? []).some(([l]: [string]) =>
              l.startsWith("stage2 load"),
            ),
          ),
        { timeout: 90_000 },
      )
      .toBe(true);
  } finally {
    page.off("request", listener);
  }

  expect(
    untilText,
    "a warm boot asked the network for something before it could show text — including the manifest, " +
      "which the pin exists to remove from the boot path",
  ).toEqual([]);

  expect(
    asked,
    "a warm boot re-requested pack bytes or the wasm — the depot is not serving them, so this boot " +
      "depends on the service worker winning a race it does not always win",
  ).toEqual([]);
});

test("read pack files are freed, and the reader can still author afterwards", async ({ page }) => {
  await boot(page);
  await expect
    .poll(
      async () =>
        page.evaluate(async () =>
          ((await (window as any).__plumbline.rpc.bootTrace()) ?? []).some(([l]: [string]) =>
            l.startsWith("home evict after stage 2"),
          ),
        ),
      { timeout: 90_000 },
    )
    .toBe(true);

  const freedKb = await page.evaluate(async () => {
    const trace: [string, number][] = await (window as any).__plumbline.rpc.bootTrace();
    return trace.filter(([l]) => l.startsWith("home evict")).reduce((s, [, kb]) => s + kb, 0);
  });
  expect(freedKb, "eviction freed suspiciously little — is it finding the nodes at all?").toBeGreaterThan(
    30_000,
  );

  const after = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.engine.userNoteAdd("Gen 1:1", "eviction probe", "2026-07-28T00:00:00Z");
    const [weaves, threads, mine, margin] = await Promise.all([
      s.engine.weaves(),
      s.engine.threads(),
      s.engine.userNotes(),
      s.engine.verseNotes("Gen 1:4"),
    ]);
    return {
      weaves: weaves?.weaves?.length ?? 0,
      threads: threads?.threads?.length ?? 0,
      mine: JSON.stringify(mine ?? null),
      margin: JSON.stringify(margin ?? null),
    };
  });
  expect(after.weaves, "the stock weaves vanished — eviction reached a user directory").toBeGreaterThan(20);
  expect(after.threads).toBeGreaterThanOrEqual(1);
  expect(after.mine, "the reader's own note did not survive the study reload").toContain("eviction probe");
  expect(after.margin, "the 1769 margin notes are gone — data/kjv-notes.jsonl was evicted").toContain("Heb.");

  await page.evaluate(() => (window as any).__plumbline.navigate(0, "Rev", 22));
  await expect(page.locator(".subtitle")).toHaveText(/Revelation 22/, { timeout: 30_000 });
});

test("checking for an update cannot poison the cached shell", async ({ page }) => {
  await boot(page);
  await expect
    .poll(async () => page.evaluate(() => !!navigator.serviceWorker.controller), { timeout: 30_000 })
    .toBe(true);

  const { controlMs, noStoreCached, dataDocCached } = await page.evaluate(async () => {
    const cache = await caches.open("plumbline-v1");
    const seen = (u: string) => cache.match(u, { ignoreVary: true }).then((h) => !!h);
    const settle = async (u: string, ms: number): Promise<number | null> => {
      const t0 = performance.now();
      for (;;) {
        if (await seen(u)) return performance.now() - t0;
        if (performance.now() - t0 >= ms) return null;
        await new Promise((r) => setTimeout(r, 25));
      }
    };

    const control = new URL("icon.svg?control-probe", location.href).href;
    await fetch(control).catch(() => {});
    const controlMs = await settle(control, 20_000);
    const grace = Math.max(1_000, (controlMs ?? 1_000) * 10);

    const probe = new URL("icon.svg?no-store-probe", location.href).href;
    await fetch(probe, { cache: "no-store" }).catch(() => {});
    const asData = new URL("index.html?as-data-probe", location.href).href;
    await fetch(asData).catch(() => {});
    return {
      controlMs,
      noStoreCached: (await settle(probe, grace)) !== null,
      dataDocCached: (await settle(asData, grace)) !== null,
    };
  });
  expect(
    controlMs,
    "the control response never reached the cache, so this worker cached nothing at all and the two " +
      "refusals below would pass for the wrong reason",
  ).not.toBeNull();
  expect(noStoreCached, "a no-store response was cached — the request asked not to be answered from cache").toBe(
    false,
  );
  expect(dataDocCached, "index.html fetched as data was cached — this is the white-screen vector").toBe(false);
});

test("a shared deep link does not strand its own copy of the shell", async ({ page }) => {
  await boot(page);
  await expect
    .poll(async () => page.evaluate(() => !!navigator.serviceWorker.controller), { timeout: 30_000 })
    .toBe(true);

  await page.goto("/?at=Ps+23:1");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await page.waitForTimeout(1_500);

  const queried = await page.evaluate(async () => {
    const cache = await caches.open("plumbline-v1");
    return (await cache.keys()).map((r) => r.url).filter((u) => u.includes("at=") || u.includes("church="));
  });
  expect(queried, "a deep link stored its own shell copy under its query string").toEqual([]);
});

test("the whole shell is stored after one visit, not just what this page loaded", async ({ page }) => {
  await boot(page);

  const total = await page.evaluate(
    async () => ((await (await fetch("shell-manifest.json")).json()).files as string[]).length,
  );
  expect(total, "the shell manifest should list the bundles, the fonts and the icons").toBeGreaterThan(8);
  const missing = () =>
    page.evaluate(async () => {
      const manifest = await (await fetch("shell-manifest.json")).json();
      const cache = await caches.open("plumbline-v1");
      const missing: string[] = [];
      for (const f of manifest.files as string[]) {
        if (!(await cache.match(new URL(f, location.href).href, { ignoreVary: true }))) missing.push(f);
      }
      return missing;
    });
  await expect
    .poll(missing, {
      timeout: 30_000,
      message: "these shell files are not on the device — an offline launch would white-screen",
    })
    .toEqual([]);
});

test("the engine worker measures with the real reader font, not a fallback", async ({ page }) => {
  await boot(page);
  const faces = await page.evaluate(async () => {
    const trace: [string, number][] = await (window as any).__plumbline.rpc.bootTrace();
    return trace.find(([l]) => l === "worker font faces")?.[1];
  });
  expect(faces, "the worker must load BOTH reader faces (roman + italic)").toBe(2);
});

test("a first visit never parses the corpus — the pack ships the cache", async ({ page }) => {
  await boot(page);
  const label = await page.evaluate(async () => {
    const trace: [string, number][] = await (window as any).__plumbline.rpc.bootTrace();
    return trace.find(([stage]) => stage.startsWith("engine open"))?.[0];
  });
  expect(label).toBe("engine open (idxcache fast path)");
});

test("background loading never starves the reader (worker-thread scheduling)", { tag: "@perf" }, async ({ page }) => {
  await boot(page);
  const { worst, chunk } = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    let worst = 0;
    for (let i = 0; i < 24; i++) {
      const t0 = performance.now();
      await s.rpc.layout("John", 3, { font: 18, width: 600 + (i % 5), lineSpacing: 1.35, versePerLine: false });
      worst = Math.max(worst, performance.now() - t0);
      await new Promise((r) => setTimeout(r, 120));
    }
    const trace: [string, number][] = await s.rpc.bootTrace();
    const steps = trace.filter(([label]) => label.startsWith("warm step")).map(([, ms]) => ms);
    return { worst, chunk: Math.max(0, ...steps) };
  });
  expect(worst).toBeLessThan(Math.max(400, chunk * 2.5));
});

test("no single background chunk may monopolise the engine worker", { tag: "@perf" }, async ({ page }) => {
  await boot(page);
  await settleBackground(page);

  const { worst, worstLabel, median, count } = await page.evaluate(async () => {
    const trace: [string, number][] = await (window as any).__plumbline.rpc.bootTrace();
    const chunks = trace.filter(
      ([l]) => l.startsWith("warm step"),
    );
    const sorted = chunks.map(([, ms]) => ms).sort((a, b) => a - b);
    let worst = -1;
    let worstLabel = "";
    for (const [l, ms] of chunks) if (ms > worst) ((worst = ms), (worstLabel = l));
    return {
      worst,
      worstLabel,
      median: sorted.length ? sorted[Math.floor(sorted.length / 2)] : 0,
      count: chunks.length,
    };
  });

  expect(count, "no sliced background stages ran at all — this test measured nothing").toBeGreaterThan(5);
  const budget = Math.max(400, median * 6);
  expect(
    worst,
    `"${worstLabel}" held the engine worker for ${worst}ms against a ${median}ms median chunk ` +
      `(${count} chunks). A warm phase that is not sliced blocks every layout and tap RPC ` +
      `queued behind it for its whole duration.`,
  ).toBeLessThan(budget);
});

test("the reader scrolls natively, and the pane follows both ways", async ({ page }) => {
  await boot(page);
  const scroller = page.locator(".pane .scroll").first();
  await expect
    .poll(async () => scroller.evaluate((el) => el.scrollHeight - el.clientHeight))
    .toBeGreaterThan(100);

  await scroller.evaluate((el) => el.scrollTo(0, 320));
  await expect
    .poll(() => page.evaluate(() => Math.round((window as any).__plumbline.panes[0].scrollY)))
    .toBe(320);

  await page.evaluate(() => ((window as any).__plumbline.panes[0].scrollY = 40));
  await expect.poll(async () => scroller.evaluate((el) => Math.round(el.scrollTop))).toBe(40);
});

test("a chapter turn never shows the old text under the new name", async ({ page }) => {
  await boot(page);
  await expect
    .poll(() => page.evaluate(() => (window as any).__plumbline.paneVerseGeom[0]?.size ?? 0), {
      timeout: 30_000,
    })
    .toBeGreaterThan(0);

  const during = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const orig = s.rpc.layout.bind(s.rpc);
    s.rpc.layout = (...a: unknown[]) =>
      new Promise((res) => setTimeout(() => orig(...a).then(res), 1_500));
    s.navigate(0, "Rev", 7);
    await new Promise((r) => setTimeout(r, 500));
    const staleVerses = s.paneVerseGeom[0]?.size ?? 0;
    s.rpc.layout = orig;
    return { pane: `${s.panes[0].book} ${s.panes[0].chapter}`, staleVerses };
  });
  expect(during.pane).toBe("Rev 7");
  expect(during.staleVerses).toBe(0);
  await expect(page.locator(".subtitle")).toHaveText("Revelation 7", { timeout: 30_000 });
});

test("Settings can make the app completely offline, and says when it is", async ({ page }) => {
  await boot(page);
  await page.getByLabel("Menu").click();
  await page.getByRole("button", { name: "Settings" }).click();
  await page.locator('[data-settings-open="downloads"]').click();
  const download = page.getByRole("button", { name: "Download everything" });
  if (await download.isVisible().catch(() => false)) await download.click();
  await expect(page.getByText("Everything is on this device")).toBeVisible({ timeout: 120_000 });

  const { missing, declined, optional, rawJsonlShipped } = await page.evaluate(async () => {
    const manifest = await (await fetch("pack/manifest.json")).json();
    const cache = await caches.open("plumbline-v1");
    const key = (f: { path: string; hash: string }) => `pack/${f.path}.gz?h=${f.hash}`;
    const missing: string[] = [];
    const declined: string[] = [];
    const optional: string[] = [];
    for (const f of manifest.files) {
      const here = !!(await cache.match(new URL(key(f), location.href).href, { ignoreVary: true }));
      if (f.stage === "optional") {
        optional.push(f.path);
        if (!here) declined.push(f.path);
      } else if (!here) {
        missing.push(f.path);
      }
    }
    return {
      missing,
      declined,
      optional,
      rawJsonlShipped: manifest.files.some((f: { path: string }) => f.path === "data/kjv.jsonl"),
    };
  });
  expect(missing, "these pack files are not on the device").toEqual([]);
  expect(optional.length, "the pack ships optional files").toBeGreaterThan(0);
  expect(declined, "files this device never asked for were downloaded").toEqual(optional);
  expect(rawJsonlShipped, "data/kjv.jsonl is back in the pack").toBe(false);
});

test("the share QR encodes the church, not just the app", async ({ page }) => {
  await boot(page);
  await page.getByRole("navigation").getByRole("button", { name: "Share", exact: true }).click();
  const card = page.locator('[data-surface="share app"]');
  await expect(card).toBeVisible();
  const modulesFor = async () =>
    card.locator("svg").last().getAttribute("viewBox").then((v) => Number(v!.split(" ")[2]));
  const plain = await modulesFor();
  await expect(card).toContainText("plumblinebible.org");

  await page.evaluate(() =>
    (window as any).__plumbline.setChurch({
      name: "Grace Bible Church",
      service: 600,
      url: "https://example.org",
    }),
  );
  await expect(card).toContainText("Grace Bible Church");
  expect(await modulesFor()).toBeGreaterThan(plain);
});

test("Present shares the passage as a QR whose link opens at the first verse", async ({ page }) => {
  await boot(page);
  await page.getByRole("navigation").getByRole("button", { name: "Share", exact: true }).click();
  await page.getByRole("button", { name: "The Gospel", exact: true }).click();
  await expect(page.locator(".present .title")).toContainText("How to Be Saved");

  await page.evaluate(() => {
    (window as any).__copied = [];
    navigator.clipboard.writeText = async (t: string) => void (window as any).__copied.push(t);
  });

  await page.locator(".present .sharebtn").click();
  await expect(page.locator(".sharesheet svg")).toBeVisible();
  await page.getByRole("button", { name: "Copy the passages" }).click();

  const copied: string = await page.evaluate(() => (window as any).__copied[0]);
  expect(copied).toMatch(/[?&]at=Rom\+3%3A23/);
  expect(copied).toContain("For all have sinned");
});

test("a shared passage link opens the reader at its verse", async ({ page }) => {
  await page.goto("/?at=Ps+23%3A1");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });

  const where = await page.evaluate(() => {
    const s = (window as any).__plumbline;
    return s.panes.map((p: any) => ({ book: p.book, chapter: p.chapter, verse: p.targetVerse }));
  });
  expect(where[0].book).toBe("Ps");
  expect(where[0].chapter).toBe(23);
  expect(await page.evaluate(() => location.search)).toBe("");
});

test("updating sweeps the versions this build no longer uses", async ({ page }) => {
  await boot(page);
  await settleBackground(page);
  await settleDepot(page);
  await page.evaluate(() => (window as any).__plumbline.sweepCaches());

  const before = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const c = await caches.open("plumbline-v1");
    const put = (u: string) => c.put(new Request(u), new Response("x"));
    await put(location.origin + "/pack/data/kjv.jsonl.gz?v=OLDPACK");
    await put(location.origin + "/pack/manifest.json?v=OLDPACK");
    await put(location.origin + "/plumbline_ffi.wasm?v=OLDBUILD");
    await put(location.origin + "/assets/index-DEADBEEF.js");
    await put(location.origin + "/index.html");
    void s;
    return (await c.keys()).map((r: Request) => r.url.replace(location.origin, ""));
  });
  expect(before).toContain("/pack/data/kjv.jsonl.gz?v=OLDPACK");
  expect(before).toContain("/assets/index-DEADBEEF.js");

  await page.evaluate(() => (window as any).__plumbline.sweepCaches());

  const after = await page.evaluate(async () => {
    const c = await caches.open("plumbline-v1");
    return (await c.keys()).map((r: Request) => r.url.replace(location.origin, ""));
  });
  expect(after).not.toContain("/pack/data/kjv.jsonl.gz?v=OLDPACK");
  expect(after).not.toContain("/pack/manifest.json?v=OLDPACK");
  expect(after).not.toContain("/plumbline_ffi.wasm?v=OLDBUILD");
  expect(after).not.toContain("/assets/index-DEADBEEF.js");
  expect(after).toContain("/index.html");
  const pinned = await page.evaluate(async () => {
    const hit = await caches.match(new URL("__depot/pack-pin.json", location.href).href, {
      ignoreVary: true,
    });
    const pin = hit ? await hit.json() : null;
    return (pin?.files ?? [])
      .filter((f: { url?: string }) => f.url)
      .map((f: { url: string }) => "/" + f.url);
  });
  expect(pinned.length, "there should be a pin naming the pack after a boot").toBeGreaterThan(30);
  for (const u of pinned) expect(after, `prune deleted a pinned pack file: ${u}`).toContain(u);
  const running = await page.evaluate(
    () => document.querySelector<HTMLScriptElement>('script[type="module"][src*="/assets/"]')!.src,
  );
  expect(after).toContain(new URL(running).pathname);
});

test("a new deploy offers an update, and only when the build really changed", async ({ page }) => {
  await boot(page);
  const realFetch = "__realFetch";
  await page.evaluate((k) => {
    (window as any)[k] = window.fetch.bind(window);
  }, realFetch);

  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const live = await (await (window as any).__realFetch("shell-manifest.json")).json();
    window.fetch = async () => new Response(JSON.stringify(live));
    await s.checkForUpdate(true);
  });
  await expect(page.locator(".toast.update")).toHaveCount(0);

  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    window.fetch = async () => new Response(JSON.stringify({ buildId: "NEWBUILD", files: [] }));
    await s.checkForUpdate(true);
  });
  await expect(page.locator(".toast.update")).toBeVisible();
  await expect(page.locator(".toast.update")).toContainText("A new version is ready");
  const was = page.viewportSize()!;
  await page.setViewportSize({ width: 390, height: 844 });
  const words = page.locator(".toast.update span");
  const lineHeight = await words.evaluate((el) => Number.parseFloat(getComputedStyle(el).lineHeight) || Number.parseFloat(getComputedStyle(el).fontSize) * 1.5);
  expect((await words.boundingBox())!.height, "the sentence is on one line").toBeLessThan(lineHeight * 1.5);
  const box = (await page.locator(".toast.update").boundingBox())!;
  expect(Math.abs(box.x + box.width / 2 - 195), "and the toast is centred").toBeLessThan(2);
  await page.setViewportSize(was);

  await page.locator(".toast.update .dismiss").click();
  await expect(page.locator(".toast.update")).toHaveCount(0);

  await page.evaluate(() => (window as any).__plumbline.checkForUpdate(true));
  await expect(page.locator(".toast.update")).toBeVisible();
  await Promise.all([
    page.waitForEvent("framenavigated"),
    page.locator(".toast.update .upd").click(),
  ]);
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
});

test("a bogus at= parameter is rejected, not merely survived", async ({ page }) => {
  await page.goto("/?at=javascript%3Aalert(1)");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });

  const book = await page.evaluate(() => (window as any).__plumbline.panes[0].book);
  expect(book).toBe("John");
  expect(await page.evaluate(() => location.search)).toContain("at=");
});

test("the phone top bar stays on one row, search behind a glass", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await boot(page);
  await page.evaluate(() =>
    (window as any).__plumbline.setChurch({ name: "Grace Bible Church", info: "", url: "https://example.org" }),
  );
  const oneRow = () =>
    page.locator("header").evaluate((h) => {
      const tops = [...h.children]
        .filter((c) => c.getBoundingClientRect().height > 0)
        .map((c) => c.getBoundingClientRect().top);
      return tops.length > 0 && Math.max(...tops) - Math.min(...tops) < 24;
    });
  await expect.poll(oneRow).toBe(true);

  await expect(page.locator("header").getByRole("searchbox")).toHaveCount(0);
  await page.getByLabel("Open search").click();
  await expect(page.getByRole("searchbox")).toBeFocused();
  await page.getByRole("searchbox").fill("in the beginning");
  await expect(page.locator('[data-surface="search results"]')).toContainText("result");
});

test("checking a typed recall scores it (a perfect copy is 100%)", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.engine.memoryAdd("John 3:16", new Date().toISOString());
  });
  await page.getByRole("button", { name: "Study", exact: true }).click();
  await page.locator('[data-lead="memorize"]').click();
  await page.getByRole("button", { name: "Review due", exact: false }).click();
  await page.getByRole("button", { name: "Type it" }).click();

  const drilled = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    return (await s.engine.memoryDrill("John 3:16", 0))?.text as string;
  });
  expect(drilled).toContain("For God so loved");
  await page.locator("textarea").fill(drilled);
  await page.getByRole("button", { name: "Check" }).click();
  await expect(page.locator(".accuracy")).toHaveText("100% recalled");

  await page.locator("textarea").fill("nothing like the verse at all");
  await page.getByRole("button", { name: "Check" }).click();
  await expect(page.locator(".accuracy")).toHaveText("4% recalled");
});

test("a typed recall survives a pause and a background study refresh", async ({ page }) => {
  await boot(page);
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.engine.memoryAdd("John 3:16", new Date().toISOString());
  });
  await page.getByRole("button", { name: "Study", exact: true }).click();
  await page.locator('[data-lead="memorize"]').click();
  await page.getByRole("button", { name: "Review due", exact: false }).click();
  await page.getByRole("button", { name: "Type it" }).click();

  const drilled = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    return (await s.engine.memoryDrill("John 3:16", 0))?.text as string;
  });
  await page.locator("textarea").fill(drilled);

  await page.waitForTimeout(2_500);
  await expect(page.locator("textarea")).toHaveValue(drilled);
  await expect(page.locator(".modes button", { hasText: "Type it" })).toHaveClass(/checked/);
  await expect(page.locator(".pos")).toHaveText("1 / 1");

  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.engine.memoryAdd("Ps 1:1", new Date().toISOString());
  });
  await expect(page.locator("textarea")).toHaveValue(drilled);
  await expect(page.locator(".pos")).toHaveText("1 / 1");

  await page.getByRole("button", { name: "Check" }).click();
  await expect(page.locator(".accuracy")).toHaveText("100% recalled");
});

test("the passage picker actually files the card it names", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => {
    (window as any).__plumbline.memorizePassageFrom = "Ps 23:1";
  });
  await expect(page.getByText("Tap the verse this passage ends on.")).toBeVisible();
  await page.locator(".sheet .grid button", { hasText: /^3$/ }).click();
  await page.getByRole("button", { name: "Memorize Psalms 23:1–3" }).click();

  await expect(page.locator(".toast")).toHaveText("Memorizing Psalms 23:1–3");
  const cards = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const cov = await s.engine.memoryCoverage(new Date().toISOString());
    return (cov?.cards ?? []).map((c: any) => c.label ?? c.ref);
  });
  expect(cards).toEqual(["Ps 23:1–3"]);
});

test("Copy passage… puts the run on the clipboard, with no edition after the reference", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => {
    (window as any).__copied = [];
    navigator.clipboard.writeText = async (t: string) => void (window as any).__copied.push(t);
    (window as any).__plumbline.contextMenu = { x: 40, y: 180, refKey: "Ps 23:1" };
  });
  await page.locator(".menu").getByRole("button", { name: "Copy passage…" }).click();
  await expect(page.getByText("Tap the verse this passage ends on.")).toBeVisible();
  await page.locator(".sheet .grid button", { hasText: /^3$/ }).click();
  await page.getByRole("button", { name: "Copy Psalms 23:1–3" }).click();
  await expect(page.locator(".toast")).toHaveText("Copied");

  const copies = () => page.evaluate(() => (window as any).__copied.length as number);
  await expect.poll(copies).toBe(1);
  const copied: string = await page.evaluate(() => (window as any).__copied[0]);
  expect(copied).toContain("The LORD is my shepherd");
  expect(copied).toContain("He restoreth my soul");
  expect(copied).toMatch(/ — Psalms 23:1–3$/);
  expect(copied).not.toContain("(KJV)");

  await page.evaluate(() => {
    (window as any).__plumbline.contextMenu = { x: 40, y: 180, refKey: "Ps 23:1" };
  });
  await page.locator(".menu").getByRole("button", { name: "Copy", exact: true }).click();
  await expect.poll(copies).toBe(2);
  const one: string = await page.evaluate(() => (window as any).__copied[1]);
  expect(one).toMatch(/ — Psalms 23:1$/);
});

