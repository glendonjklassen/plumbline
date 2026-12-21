import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(page.locator('.pane .mirror p[data-verse="16"]')).toHaveCount(1, { timeout: 90_000 });
}

async function psalm119(page: Page): Promise<void> {
  await page.evaluate(() => (window as any).__plumbline.navigate(0, "Ps", 119));
  await expect(page.locator(".pane .mirror p")).toHaveCount(176, { timeout: 90_000 });
  await expect
    .poll(async () => page.evaluate(() => (window as any).__plumblinePaint.items?.deref()?.length ?? 0), {
      timeout: 30_000,
      message: "Psalm 119's display list never reached the painter",
    })
    .toBeGreaterThan(2000);
}

interface Counters {
  paints: number;
  layouts: number;
  extentsCalls: number;
  extentsComputed: number;
  items: number;
}

async function counters(page: Page): Promise<Counters> {
  return await page.evaluate(() => {
    const p = (window as any).__plumblinePaint;
    return {
      paints: p.paints,
      layouts: p.layouts,
      extentsCalls: p.extentsCalls,
      extentsComputed: p.extentsComputed,
      items: p.items?.deref()?.length ?? 0,
    };
  });
}

async function scrollSteps(page: Page, steps: number): Promise<void> {
  const box = (await page.locator(".pane .scroll").boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  for (let i = 0; i < steps; i++) {
    const before = (await counters(page)).paints;
    await page.mouse.wheel(0, 320);
    await expect
      .poll(async () => (await counters(page)).paints, {
        timeout: 10_000,
        message: `scroll step ${i + 1} never reached the painter`,
      })
      .toBeGreaterThan(before);
  }
}

test("scrolling Psalm 119 does not recompute the verse extents", async ({ page }) => {
  await boot(page);
  await psalm119(page);

  await page.evaluate(() => (window as any).__plumblinePaint.reset());
  await scrollSteps(page, 8);
  const c = await counters(page);

  expect(await page.locator(".pane .scroll").evaluate((el) => el.scrollTop)).toBeGreaterThan(0);
  expect(c.paints, "scrolling painted no frames").toBeGreaterThanOrEqual(8);
  expect(c.extentsCalls, "the frame path did not ask for the verse extents at all").toBeGreaterThanOrEqual(
    c.paints,
  );
  const recomputed =
    `verseExtents was recomputed on the frame path: ${c.extentsComputed} computations ` +
    `across ${c.paints} paints of ${c.layouts} new layout(s)`;
  expect(c.extentsComputed, recomputed).toBeLessThanOrEqual(c.layouts);
  expect(c.paints, "not enough frames shared a layout for the budget to mean anything").toBeGreaterThan(
    c.layouts + 1,
  );
});

test("the memoized verse extents are the extents of the chapter on screen", async ({ page }) => {
  await boot(page);
  await psalm119(page);

  const before = await counters(page);
  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.setZoom(Number(s.config.bodySize ?? 18) + 5);
  });
  await expect
    .poll(async () => (await counters(page)).layouts, {
      timeout: 30_000,
      message: "the zoom never produced a new display list",
    })
    .toBeGreaterThan(before.layouts);

  const cmp = await page.evaluate(() => {
    const p = (window as any).__plumblinePaint;
    const items = p.items.deref();
    const used = p.extents as Map<number, { top: number; bottom: number; firstY: number }>;
    const fresh = new Map<number, { top: number; bottom: number; firstY: number }>();
    for (const it of items) {
      const v =
        it.verseNumber !== null
          ? it.verseNumber
          : it.verse
            ? Number(it.verse.slice(it.verse.lastIndexOf(":") + 1)) || null
            : null;
      if (v === null) continue;
      const e = fresh.get(v);
      if (!e) fresh.set(v, { top: it.y, bottom: it.y + it.h, firstY: it.y });
      else {
        e.top = Math.min(e.top, it.y);
        e.bottom = Math.max(e.bottom, it.y + it.h);
        e.firstY = Math.min(e.firstY, it.y);
      }
    }
    const disagree: number[] = [];
    for (const [v, f] of fresh) {
      const u = used.get(v);
      if (!u || u.top !== f.top || u.bottom !== f.bottom || u.firstY !== f.firstY) disagree.push(v);
    }
    return { verses: fresh.size, used: used.size, disagree: disagree.length, first: disagree.slice(0, 4) };
  });

  expect(cmp.verses, "Psalm 119 is 176 verses").toBe(176);
  expect(cmp.used, "the paint had extents for a different number of verses").toBe(cmp.verses);
  const stale =
    `the extents the paint used are not the extents of the list on screen: ` +
    `${cmp.disagree} of ${cmp.verses} verses disagree` +
    (cmp.first.length ? ` (first: ${cmp.first.join(", ")})` : "");
  expect(cmp.disagree, stale).toBe(0);
});

test("the display list is not deep reactive state", async ({ page }) => {
  await boot(page);
  await psalm119(page);

  const r = await page.evaluate(() => {
    const refuses = (o: unknown): boolean => {
      try {
        Object.setPrototypeOf(o as object, Object.getPrototypeOf(o as object));
        return false;
      } catch {
        return true;
      }
    };
    const control = {
      plain: refuses({}),
      guarded: refuses(
        new Proxy(
          {},
          {
            setPrototypeOf() {
              throw new Error("fixed");
            },
          },
        ),
      ),
    };
    const items = (window as any).__plumblinePaint.items.deref();
    let reactive = 0;
    for (const it of items) if (refuses(it)) reactive++;
    return {
      control,
      total: items.length,
      reactive,
      list: refuses(items),
      fields: Object.keys(items[0] ?? {}).length,
    };
  });

  expect(r.control.plain, "the proxy detector reports a plain object as reactive").toBe(false);
  expect(r.control.guarded, "the proxy detector cannot see a proxy at all").toBe(true);
  expect(r.total, "this is not Psalm 119's display list").toBeGreaterThan(2000);
  expect(r.fields, "a display-list item is more than a couple of fields").toBeGreaterThan(5);
  const deep =
    `the display list is deep reactive state: ${r.reactive} of ${r.total} items are reactive proxies` +
    (r.list ? ", plus the list itself" : "");
  expect(r.reactive, deep).toBe(0);
  expect(r.list, "the display list array is itself a reactive proxy").toBe(false);
});
