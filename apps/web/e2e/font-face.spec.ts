import { expect, test, type Page } from "@playwright/test";

const DESKTOP = { width: 1100, height: 800 };

async function boot(page: Page, vp = DESKTOP): Promise<void> {
  await page.setViewportSize(vp);
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

interface Snap {
  bodyFont: string;
  px: number;
  lastY: number;
  sampleW: number;
  paintedW: number;
}

async function snap(page: Page): Promise<Snap | null> {
  return await page.evaluate(() => {
    const probe = (window as any).__plumblinePaint;
    const items = probe?.items?.deref?.() ?? null;
    if (!probe?.bodyFont || !items?.length) return null;
    const it = items.find((i: any) => i.kind === "word" && i.text.length >= 6);
    if (!it) return null;
    const c = document.createElement("canvas").getContext("2d")!;
    c.font = probe.bodyFont;
    return {
      bodyFont: probe.bodyFont as string,
      px: parseFloat(probe.bodyFont),
      lastY: items[items.length - 1].y as number,
      sampleW: it.w as number,
      paintedW: c.measureText(it.text).width,
    };
  });
}

function agreement(s: Snap): number {
  return Math.abs(s.paintedW - s.sampleW);
}
const AGREE_TOL = 1.5;

const FIRA_SCALE = 0.88;

async function defaultPx(page: Page): Promise<number> {
  return await page.evaluate(() => Number((window as any).__plumbline.config.bodySize));
}

test("the chosen face survives a reload, still at its optical size", async ({ page }) => {
  await boot(page);
  const size = await defaultPx(page);
  await page.evaluate(() => (window as any).__plumbline.setTextFont("fira-code"));
  await expect
    .poll(async () => (await snap(page))?.bodyFont ?? "", { timeout: 20_000 })
    .toContain("Fira Code");
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    s.flushConfig();
    await s.rpc.flush();
  });

  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect
    .poll(async () => (await snap(page))?.bodyFont ?? "", { timeout: 20_000 })
    .toContain("Fira Code");
  const s = (await snap(page))!;
  expect(s.px).toBeCloseTo(size * FIRA_SCALE, 2);
  expect(agreement(s), "measured and painted widths disagree after a reload").toBeLessThan(AGREE_TOL);
});
