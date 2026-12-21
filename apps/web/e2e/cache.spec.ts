import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page).toHaveTitle("Plumbline Bible");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

async function settleBackground(page: Page): Promise<void> {
  const traceLen = () =>
    page.evaluate(async () => ((await (window as any).__plumbline.rpc.bootTrace()) ?? []).length);
  const deadline = Date.now() + 120_000;
  let prev = -1;
  for (;;) {
    const n = await traceLen();
    if (n === prev && n > 10) return;
    if (Date.now() > deadline) {
      throw new Error(`the background pipeline never stopped appending boot-trace entries (${n})`);
    }
    prev = n;
    await new Promise((r) => setTimeout(r, 1500));
  }
}

test("invalidate keeps the corpus immutables and drops the derived reads", async ({ page }) => {
  await boot(page);

  const primed = () =>
    page.evaluate(() => {
      const s = (window as any).__plumbline;
      return {
        toc: s.q("toc") !== null,
        canon: s.q("canonSegments") !== null,
        threads: s.q("threads") !== null,
      };
    });
  await expect.poll(async () => (await primed()).toc, { timeout: 30_000 }).toBe(true);
  await expect.poll(async () => (await primed()).canon, { timeout: 30_000 }).toBe(true);
  await expect.poll(async () => (await primed()).threads, { timeout: 30_000 }).toBe(true);

  const after = await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.invalidate();
    return {
      toc: s.q("toc") !== null,
      canon: s.q("canonSegments") !== null,
      threads: s.q("threads") !== null,
    };
  });

  expect(after.toc, "the TOC must survive an invalidate — navigation clamps against it").toBe(true);
  expect(after.canon, "the canon segments must survive — the strip and the maps read them").toBe(true);
  expect(after.threads, "a study read is dropped and will refetch").toBe(false);
});

test("the cache stays bounded under sustained use", async ({ page }) => {
  await boot(page);
  await settleBackground(page);

  const flood = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    const refs: string[] = [];
    for (const b of s.q("toc").books) for (let c = 1; c <= Number(b.chapters); c++) refs.push(`${b.id} ${c}:1`);
    let peak = 0;
    let run = 0;
    let maxRun = 0;
    let prev = s.cacheSize;
    for (const r of refs) {
      await s.fetchQ("verse", r);
      const size = s.cacheSize;
      run = size < prev - 1 ? 0 : run + 1;
      if (run > maxRun) maxRun = run;
      if (size > peak) peak = size;
      prev = size;
    }
    return {
      asked: refs.length,
      peak,
      maxRun,
      cap: s.constructor.CACHE_CAP as number,
      newestKept: s.q("verse", refs[refs.length - 1]) !== null,
      oldestEvicted: s.q("verse", refs[0]) === null,
      tocKept: s.q("toc") !== null,
    };
  });

  expect(flood.asked, "one verse per chapter should be the whole canon").toBeGreaterThan(1000);
  expect(flood.maxRun, "the flood must ask for more distinct keys than the bound, uninterrupted").toBeGreaterThan(
    flood.cap,
  );
  expect(flood.peak, "the cache must stay inside its own bound").toBeLessThanOrEqual(flood.cap);
  expect(flood.newestKept, "the most recent read must survive eviction").toBe(true);
  expect(flood.oldestEvicted, "the least recently read must be the one evicted").toBe(true);
  expect(flood.tocKept, "eviction must not take the pinned TOC either").toBe(true);
});

test("a no-op epoch bump does not re-mint the gutter marks", async ({ page }) => {
  await boot(page);

  await expect
    .poll(async () => page.evaluate(() => ((window as any).__plumbline.q("linkPairs")?.pairs ?? []).length), {
      timeout: 60_000,
      message: "the stock weaves should give this profile some link pairs",
    })
    .toBeGreaterThan(0);

  const target = await page.evaluate(() => {
    const p = (window as any).__plumbline.q("linkPairs").pairs[0];
    return { book: p.aBook as string, chapter: p.aChapter as number };
  });

  const dots = await page.evaluate((t) => {
    const s = (window as any).__plumbline;
    const first = s.weaveDots(t.book, t.chapter);
    (window as any).__dots = first;
    s.studyEpoch++;
    const afterBump = s.weaveDots(t.book, t.chapter);
    s.invalidate();
    s.studyEpoch++;
    const whileRefetching = s.weaveDots(t.book, t.chapter);
    return {
      size: first.size,
      afterBump: afterBump === first,
      whileRefetching: whileRefetching === first,
    };
  }, target);

  expect(dots.size, "the sample chapter should have dots to hold on to").toBeGreaterThan(0);
  expect(dots.afterBump, "an epoch bump that changed nothing must not hand back a different Set").toBe(true);
  expect(dots.whileRefetching, "the marks must be held through the refetch, not blinked off").toBe(true);

  await expect
    .poll(
      async () =>
        page.evaluate((t) => {
          const s = (window as any).__plumbline;
          return s.q("linkPairs") !== null && s.weaveDots(t.book, t.chapter) === (window as any).__dots;
        }, target),
      { timeout: 30_000, message: "a refetch with the same content must not re-mint the dots" },
    )
    .toBe(true);

  const ref = `${target.book} ${target.chapter}:1`;
  expect(
    await page.evaluate((r) => (window as any).__plumbline.author("userNoteAdd", r, "test", "2026-07-29T12:00:00Z"), ref),
    "the note should save",
  ).toBeNull();
  await expect
    .poll(
      async () =>
        page.evaluate((t) => (window as any).__plumbline.noteVerses(t.book, t.chapter).size, target),
      { timeout: 30_000, message: "the authored note should reach the mark set" },
    )
    .toBeGreaterThan(0);

  const notes = await page.evaluate((t) => {
    const s = (window as any).__plumbline;
    const first = s.noteVerses(t.book, t.chapter);
    s.studyEpoch++;
    const afterBump = s.noteVerses(t.book, t.chapter);
    s.invalidate();
    s.studyEpoch++;
    return { afterBump: afterBump === first, whileRefetching: s.noteVerses(t.book, t.chapter) === first };
  }, target);
  expect(notes.afterBump, "the note marks must survive a no-op epoch bump too").toBe(true);
  expect(notes.whileRefetching, "and be held through their refetch").toBe(true);
});
