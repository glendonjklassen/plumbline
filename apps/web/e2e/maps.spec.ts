import { expect, test, type Page } from "@playwright/test";

const VIEWPORT = { width: 1280, height: 900 };

const COLUMNS = 64;

function watchPage(page: Page): string[] {
  const problems: string[] = [];
  page.on("pageerror", (e) => problems.push(`uncaught: ${String(e.message).split("\n")[0]}`));
  page.on("console", (m) => {
    const text = m.text().split("\n")[0];
    if (m.type() === "error" || (m.type() === "warning" && text.includes("[plumbline]")))
      problems.push(`${m.type()}: ${text}`);
  });
  return problems;
}

async function boot(page: Page): Promise<void> {
  await page.setViewportSize(VIEWPORT);
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

async function settleBackground(page: Page): Promise<void> {
  let previous = -1;
  let sawWarm = false;
  await expect
    .poll(
      async () => {
        const trace: [string, number][] = await page.evaluate(() =>
          (window as any).__plumbline.rpc.bootTrace(),
        );
        sawWarm ||= trace.some(([label]) => label.startsWith("warm step"));
        const quiet = trace.length === previous && sawWarm;
        previous = trace.length;
        return quiet;
      },
      { timeout: 180_000, intervals: [1000], message: "the background pipeline should go quiet" },
    )
    .toBe(true);
}

function mapCanvas(page: Page) {
  return page.locator(".popup .host canvas");
}

async function openedMap(page: Page, title: string | RegExp): Promise<void> {
  await expect(page.locator(".popup"), "exactly one popup should be on screen").toHaveCount(1);
  await expect(page.locator(".popup .bar .title")).toHaveText(title);
  await expect(mapCanvas(page)).toBeVisible();
  await expect(
    page.locator(".popup .wait"),
    `"${title}" never stopped saying "— building —": its model never arrived`,
  ).toHaveCount(0, { timeout: 30_000 });
}

interface InkProfile {
  size: string;
  ink: number;
  unpainted: number;
  columns: number;
  bands: Record<string, number>;
}

async function inkProfile(page: Page, bands: Record<string, [number, number, number, number]> = {}): Promise<InkProfile> {
  return page.evaluate(
    ({ bands, COLUMNS }) => {
      const canvas = document.querySelector(".popup .host canvas") as HTMLCanvasElement;
      const { width: W, height: H } = canvas;
      const data = canvas.getContext("2d")!.getImageData(0, 0, W, H).data;
      const kind = (i: number): "unpainted" | "paper" | "ink" =>
        data[i + 3] < 255
          ? "unpainted"
          : Math.abs(data[i] - 242) + Math.abs(data[i + 1] - 238) + Math.abs(data[i + 2] - 230) > 8
            ? "ink"
            : "paper";
      let ink = 0;
      let unpainted = 0;
      let total = 0;
      const columns = new Set<number>();
      for (let y = 0; y < H; y += 2)
        for (let x = 0; x < W; x += 2) {
          total++;
          const k = kind((y * W + x) * 4);
          if (k === "ink") {
            ink++;
            columns.add(Math.floor((x / W) * COLUMNS));
          } else if (k === "unpainted") unpainted++;
        }
      const band = ([x0, y0, x1, y1]: [number, number, number, number]): number => {
        let n = 0;
        let seen = 0;
        for (let y = Math.floor(y0 * H); y < Math.floor(y1 * H); y += 2)
          for (let x = Math.floor(x0 * W); x < Math.floor(x1 * W); x += 2) {
            seen++;
            if (kind((y * W + x) * 4) === "ink") n++;
          }
        return seen ? n / seen : 0;
      };
      const out: any = {
        size: `${canvas.clientWidth}×${canvas.clientHeight} css, ${W}×${H} device`,
        ink: ink / total,
        unpainted: unpainted / total,
        columns: columns.size,
        bands: {},
      };
      for (const [name, rect] of Object.entries(bands)) out.bands[name] = band(rect as any);
      return out;
    },
    { bands, COLUMNS },
  );
}

async function drawnProfile(
  page: Page,
  bands: Record<string, [number, number, number, number]>,
  problems: string[] = [],
): Promise<InkProfile> {
  await expect
    .poll(async () => (await inkProfile(page)).ink, {
      timeout: 15_000,
      message:
        "the map put no ink on its canvas at all — it drew nothing" +
        (problems.length ? `\n  the page logged: ${distinct(problems).join("; ")}` : ""),
    })
    .toBeGreaterThan(0);
  return inkProfile(page, bands);
}

async function pointAt(page: Page, x: number, y: number, W: number, H: number): Promise<[number, number]> {
  const box = (await mapCanvas(page).boundingBox())!;
  return [box.x + (x / W) * box.width, box.y + (y / H) * box.height];
}

async function openFromExplore(page: Page, card: RegExp): Promise<void> {
  await page.locator("nav.browse").getByRole("button", { name: "Study" }).click();
  await page.getByRole("button", { name: /^Visualizations/ }).click();
  await page.getByRole("button", { name: card }).click();
}

const distinct = (xs: string[]): string[] => [...new Set(xs)];

test("the weave map draws the canon and its ribbons", async ({ page }) => {
  const problems = watchPage(page);
  await boot(page);
  await settleBackground(page);

  await page.evaluate(() => (window as any).__plumbline.fetchQ("chordMap"));
  await openFromExplore(page, /^Map of linked passages/);
  await openedMap(page, "Map of linked passages");

  const p = await drawnProfile(
    page,
    {
      ribbons: [0, 0.4, 1, 0.8],
      foot: [0, 0.8, 1, 1],
      oldTestament: [0, 0, 0.5, 1],
      newTestament: [0.5, 0, 1, 1],
    },
    problems,
  );
  expect(p.unpainted, `the weave map's canvas was never drawn on (${p.size})`).toBe(0);
  expect(p.columns, `the canon axis spans the whole width, so every column should carry ink (${p.size})`).toBe(COLUMNS);
  expect(p.ink, "the weave map should be substantially drawn").toBeGreaterThan(0.02);
  expect(p.bands.ribbons, "ribbons should arc above the axis").toBeGreaterThan(0.01);
  expect(p.bands.foot, "the canon axis, its section bands and their labels sit at the foot").toBeGreaterThan(0.05);
  expect(p.bands.oldTestament, "the OT half should be drawn").toBeGreaterThan(0.02);
  expect(p.bands.newTestament, "the NT half should be drawn").toBeGreaterThan(0.02);

  expect(distinct(problems), "the weave map should not log anything broken").toEqual([]);
});

test("a tap on the weave map opens that book", async ({ page }) => {
  await boot(page);
  await settleBackground(page);

  await openFromExplore(page, /^Map of linked passages/);
  await openedMap(page, "Map of linked passages");
  let box = (await mapCanvas(page).boundingBox())!;
  await page.mouse.click(box.x + 4, box.y + box.height * 0.6);
  await expect(page.locator(".popup")).toHaveCount(0);
  expect(await pane(page)).toMatchObject({ book: "Gen", chapter: 1 });
  expect(await page.evaluate(() => (window as any).__plumbline.screen)).toBe("read");

  await openFromExplore(page, /^Map of linked passages/);
  await openedMap(page, "Map of linked passages");
  box = (await mapCanvas(page).boundingBox())!;
  await page.mouse.click(box.x + box.width - 4, box.y + box.height * 0.6);
  await expect(page.locator(".popup")).toHaveCount(0);
  expect(await pane(page)).toMatchObject({ book: "Rev", chapter: 1 });
});

test("the constellation draws its lanes, names a star, pages and pins", async ({ page }) => {
  const problems = watchPage(page);
  await boot(page);
  await settleBackground(page);

  await openFromExplore(page, /^Constellation/);
  await openedMap(page, "Constellation");

  const p = await drawnProfile(page, { gutter: [0, 0, 0.125, 1], plot: [0.135, 0, 1, 1] }, problems);
  expect(p.unpainted, `the constellation's canvas was never drawn on (${p.size})`).toBe(0);
  expect(p.columns, `stars run the width of the canon, so every column should carry ink (${p.size})`).toBe(COLUMNS);
  expect(p.bands.gutter, "lane names and pin markers are drawn in the left gutter").toBeGreaterThan(0.01);
  expect(p.bands.plot, "the lanes themselves are drawn across the plot").toBeGreaterThan(0.01);

  const star = await page.evaluate(() => {
    const m = (window as any).__plumbline.q("constellation", 0, []);
    const W = 1200;
    const H = 640;
    const PLOT_LEFT = 162;
    const TOP_PAD = 18;
    const laneH = (H - TOP_PAD - 10) / m.laneCapacity;
    let best: any = null;
    m.lanes.forEach((lane: any, li: number) => {
      for (const nd of lane.nodes ?? []) if (!best || nd.size > best.node.size) best = { node: nd, lane, li };
    });
    return {
      x: PLOT_LEFT + best.node.x * (W - PLOT_LEFT),
      y: TOP_PAD + (best.li + best.node.laneFrac) * laneH,
      gutterY: TOP_PAD + 0.5 * laneH,
      display: best.node.display,
      lane: best.lane.name,
      book: best.node.book,
      chapter: best.node.chapter,
      verse: best.node.verse,
      firstLane: m.lanes[0].name,
      W,
      H,
    };
  });

  const caption = page.locator(".popup .bar .caption");
  const resting = (await caption.textContent()) ?? "";
  expect(resting, "the frame's caption carries the engine's paging summary").toMatch(/weaves 1–\d+ of \d+/);

  await page.mouse.move(...(await pointAt(page, star.x, star.y, star.W, star.H)));
  await expect(caption, `hovering ${star.display} should name it`).toHaveText(`${star.display} · ${star.lane}`);
  expect(
    await mapCanvas(page).evaluate((c) => c.style.cursor),
    "a hit node should offer a pointer",
  ).toBe("pointer");

  const box = (await mapCanvas(page).boundingBox())!;
  await page.mouse.move(box.x + box.width - 5, box.y + box.height - 5);
  await expect(caption).toHaveText(resting);

  await page.mouse.click(...(await pointAt(page, star.x, star.y, star.W, star.H)));
  expect(await pane(page)).toMatchObject({
    book: star.book,
    chapter: star.chapter,
    targetVerse: star.verse ?? null,
  });
  await expect(mapCanvas(page), "a star navigates without closing the map").toBeVisible();

  const pageCount = page.locator(".popup .pager > span");
  await expect(pageCount).toHaveText(/^1 \/ \d+$/);
  await page.locator('.popup .pager button[aria-label="Next page"]').click();
  await expect(pageCount).toHaveText(/^2 \/ \d+$/);
  await expect(caption).toHaveText(/weaves 19–\d+ of \d+/);
  const p2 = await drawnProfile(page, { plot: [0.135, 0, 1, 1] });
  expect(p2.columns, "page two should be drawn across the canon too").toBe(COLUMNS);
  expect(p2.bands.plot, "page two should have lanes on it").toBeGreaterThan(0.005);

  await page.locator('.popup .pager button[aria-label="Previous page"]').click();
  await expect(pageCount).toHaveText(/^1 \/ \d+$/);
  await page.mouse.click(...(await pointAt(page, 14, star.gutterY, star.W, star.H)));
  await expect(caption, "pinning a lane should be counted in the caption").toHaveText(/^1 pinned · /);

  expect(distinct(problems), "the constellation should not log anything broken").toEqual([]);
});

test("every way out of a map leaves the reader exactly where it was", async ({ page }) => {
  await boot(page);
  await settleBackground(page);

  const before = await pane(page);
  const ways: { name: string; open: string; out: (p: Page) => Promise<void> }[] = [
    {
      name: "chord ✕",
      open: `s.mapPopup = { kind: "chord" }`,
      out: async (p) => p.locator('.popup .bar button[aria-label="Close"]').click(),
    },
    {
      name: "constellation Escape",
      open: `s.mapPopup = { kind: "constellation" }`,
      out: async (p) => p.keyboard.press("Escape"),
    },
    {
      name: "chord backdrop",
      open: `s.mapPopup = { kind: "chord" }`,
      out: async (p) => {
        await expect(p.locator(".backdrop")).toHaveCount(1);
        const popup = (await p.locator(".popup").boundingBox())!;
        await p.mouse.click(popup.x / 2, popup.y + popup.height / 2);
      },
    },
  ];

  for (const way of ways) {
    await page.evaluate(`(() => { const s = window.__plumbline; ${way.open}; })()`);
    await expect(mapCanvas(page), `${way.name} should open`).toBeVisible({ timeout: 30_000 });
    await way.out(page);
    await expect(page.locator(".popup"), `${way.name} should close`).toHaveCount(0);
    expect(await page.evaluate(() => (window as any).__plumbline.mapPopup), `${way.name} should be forgotten`).toBeNull();
    await expect(page.locator(".pane canvas").first(), "the reader should still be there").toBeVisible();
    expect(await pane(page), `${way.name} should not have moved the reader`).toMatchObject({
      book: before.book,
      chapter: before.chapter,
    });
  }

  await page.keyboard.press("]");
  expect((await pane(page)).chapter, "the reader should still take keys").toBe(before.chapter + 1);
});

async function pane(page: Page): Promise<{ book: string; chapter: number; targetVerse: number | null }> {
  return page.evaluate(() => {
    const s = (window as any).__plumbline;
    const p = s.panes[s.activePane];
    return { book: p.book, chapter: p.chapter, targetVerse: p.targetVerse };
  });
}
