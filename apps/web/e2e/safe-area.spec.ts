import { expect, test, type Page } from "@playwright/test";
import { topBar } from "./chrome-helpers";

const PHONE = { width: 390, height: 844 };

const INSET = { top: 44, right: 48, bottom: 34, left: 47 };

async function boot(page: Page): Promise<void> {
  await page.setViewportSize(PHONE);
  await page.goto("/");
  await topBar(page);
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

async function notch(page: Page, on: boolean): Promise<void> {
  await page.evaluate(
    ({ on, i }) => {
      const r = document.documentElement.style;
      for (const [name, px] of [
        ["--safeTop", i.top],
        ["--safeRight", i.right],
        ["--safeBottom", i.bottom],
        ["--safeLeft", i.left],
      ] as const) {
        if (on) r.setProperty(name, `${px}px`);
        else r.removeProperty(name);
      }
    },
    { on, i: INSET },
  );
}

async function pad(page: Page, selector: string, side: string): Promise<number> {
  return await page.locator(selector).evaluate(
    (el, side) => parseFloat(getComputedStyle(el).getPropertyValue(`padding-${side}`)),
    side,
  );
}

async function foot(page: Page): Promise<{ display: string; height: string; bg: string }> {
  return await page.evaluate(() => {
    const cs = getComputedStyle(document.querySelector(".frame")!, "::after");
    const [r, g, b] = cs.backgroundColor.match(/\d+/g)!.map(Number);
    return {
      display: cs.display,
      height: cs.height,
      bg: "#" + [r, g, b].map((n) => n.toString(16).padStart(2, "0")).join(""),
    };
  });
}

const LANDSCAPE = { width: PHONE.height, height: PHONE.width };

test("the chrome clears the notch, the cutout and the home indicator", async ({ page }) => {
  await boot(page);

  expect(await pad(page, "header", "top"), "the header's own padding").toBe(10);
  expect(await pad(page, ".frame", "left")).toBe(0);
  expect(await pad(page, ".frame", "right")).toBe(0);
  expect(await pad(page, "nav.bottom-nav", "bottom")).toBe(0);
  const flush = (await page.locator(".pane").first().boundingBox())!;
  expect(flush.x).toBe(0);

  await notch(page, true);

  expect(await pad(page, "header", "top"), "the header is under the status bar").toBe(
    10 + INSET.top,
  );

  expect(await pad(page, ".frame", "left")).toBe(INSET.left);
  expect(await pad(page, ".frame", "right")).toBe(INSET.right);
  const inset = (await page.locator(".pane").first().boundingBox())!;
  expect(inset.x, "the reader runs under the camera cutout in landscape").toBeGreaterThanOrEqual(
    INSET.left,
  );
  expect(
    inset.x + inset.width,
    "the reader runs under the cutout on the other side",
  ).toBeLessThanOrEqual(PHONE.width - INSET.right + 0.5);

  expect(await pad(page, "nav.bottom-nav", "bottom"), "the destination bar").toBe(INSET.bottom);

  await notch(page, false);
  expect(await pad(page, "header", "top")).toBe(10);
  expect((await page.locator(".pane").first().boundingBox())!.x).toBe(0);
});

test("Present clears the notch on all four sides", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => ((window as any).__plumbline.showPresent = true));
  await expect(page.locator(".present")).toBeVisible({ timeout: 20_000 });

  await notch(page, true);
  expect(await pad(page, ".present", "top"), "Present is under the status bar").toBe(INSET.top);
  expect(await pad(page, ".present", "left")).toBe(INSET.left);
  expect(await pad(page, ".present", "right")).toBe(INSET.right);

  await expect
    .poll(
      async () => {
        const bar = (await page.locator("nav.bottom-nav").boundingBox())!;
        const pres = (await page.locator(".present").boundingBox())!;
        return Math.round(pres.y + pres.height) - Math.round(bar.y);
      },
      { message: "Present double-counted the home indicator: it stops short of the bar" },
    )
    .toBe(0);
  expect(await pad(page, ".present", "bottom"), "the bar carries the inset in portrait").toBe(0);

  await page.setViewportSize(LANDSCAPE);
  await expect(page.locator("nav.bottom-nav")).toBeHidden();
  await expect
    .poll(async () =>
      page.evaluate(() =>
        getComputedStyle(document.documentElement).getPropertyValue("--bottomNavH").trim(),
      ),
    )
    .toBe("0px");
  const land = (await page.locator(".present").boundingBox())!;
  expect(Math.round(land.y + land.height), "Present runs to the bottom edge").toBe(PHONE.width);
  expect(await pad(page, ".present", "bottom"), "and pads by the inset").toBe(INSET.bottom);
});

test("the wide layout paints the destination bar's surface under the home indicator", async ({ page }) => {
  await page.setViewportSize(LANDSCAPE);
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(page.locator("nav.bottom-nav")).toBeHidden();

  expect((await foot(page)).height).toBe("0px");

  await notch(page, true);
  const strip = await foot(page);
  expect(strip.display, "the strip exists where the bar does not").not.toBe("none");
  expect(strip.height).toBe(`${INSET.bottom}px`);
  expect(strip.bg).toBe(
    await page.evaluate(() => (window as any).__plumbline.palette.paneNavBg.toLowerCase()),
  );
  const body = (await page.locator(".frame > .body").boundingBox())!;
  expect(Math.round(body.y + body.height)).toBeLessThanOrEqual(PHONE.width - INSET.bottom);

  await page.locator(".browse").getByRole("button", { name: "Study" }).click();
  await expect(page.locator(".frame")).toHaveAttribute("data-screen", "study");
  expect((await foot(page)).height).toBe(`${INSET.bottom}px`);

  await page.setViewportSize(PHONE);
  await expect(page.locator("nav.bottom-nav")).toBeVisible();
  expect((await foot(page)).display).toBe("none");
});

test("Sing carries the inset where no bar does", async ({ page }) => {
  await page.setViewportSize(LANDSCAPE);
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await page.locator(".browse").getByRole("button", { name: "Sing" }).click();
  await page.locator(".content button.row").first().click();
  await page.locator("button.sing").click();
  await expect(page.locator(".sing-host")).toBeVisible();

  await notch(page, true);
  const sing = (await page.locator(".sing-host").boundingBox())!;
  expect(Math.round(sing.y + sing.height), "Sing runs to the bottom edge").toBe(PHONE.width);
  expect(await pad(page, ".sing-host", "bottom")).toBe(INSET.bottom);
  expect(await pad(page, ".sing-host", "top")).toBe(INSET.top);
});
