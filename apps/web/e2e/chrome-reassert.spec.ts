import { expect, test } from "@playwright/test";

import { bootDark, chromeFollows, chromeIsTheme, chromeState, settled } from "./chrome-helpers";

test("the chrome is re-asserted at each moment a UA can have re-derived it", async ({ page }) => {
  await bootDark(page);
  await chromeIsTheme(page);

  const want = await page.evaluate(() => {
    const s = (window as any).__plumbline;
    return {
      tags: [(s.chrome.color as string).toLowerCase(), (s.chrome.color as string).toLowerCase()],
      scheme: (s.chrome.dark ? "dark" : "light") as "dark" | "light",
    };
  });

  const derange = () =>
    page.evaluate(() => {
      for (const m of document.querySelectorAll('meta[name="theme-color"]'))
        m.setAttribute("content", "#fcf9f4");
      document.documentElement.style.colorScheme = "light";
    });

  await derange();
  await page.waitForTimeout(600);
  expect(await chromeState(page)).toEqual({ tags: ["#fcf9f4", "#fcf9f4"], scheme: "light" });

  await derange();
  await page.evaluate(() => dispatchEvent(new Event("pageshow")));
  await expect.poll(() => chromeState(page), { message: "pageshow" }).toEqual(want);

  await derange();
  await page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));
  await expect.poll(() => chromeState(page), { message: "visibilitychange" }).toEqual(want);

  await derange();
  await page.setViewportSize({ width: 380, height: 800 });
  await expect.poll(() => chromeState(page), { message: "resize" }).toEqual(want);
});

test("Present starts over when it is closed by a back-peel, chrome included", async ({ page }) => {
  await bootDark(page);
  await page.locator(".bottom-nav").getByRole("button", { name: "Share" }).click();
  await page.locator('[data-present="pick"]').click();
  await expect(page.locator(".present.picking")).toBeVisible();

  await page.locator(".present .pick").first().click();
  await expect(page.locator(".present.picking")).toBeHidden();
  await chromeFollows(page, ".present", "light");

  await page.evaluate(() => (window as any).__plumbline.popOneLayer());
  await expect(page.locator(".present")).toBeHidden();
  await chromeIsTheme(page);

  await page.locator('[data-present="pick"]').click();
  await expect(page.locator(".present.picking")).toBeVisible();
  await chromeFollows(page, ".present", "dark");
});

test("a theme token the palette table does not carry cannot reach the config or the chrome", async ({ page }) => {
  await bootDark(page);
  await page.emulateMedia({ colorScheme: "light" });
  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    s.config.theme = "nord";
    s.flushConfig();
    await s.rpc.flush();
  });

  await page.evaluate(() => localStorage.setItem("plumbline:themeChoice", "sparkle-pony"));
  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await settled(page);

  expect(
    await page.evaluate(() => (window as any).__plumbline.config.theme),
    "an unrecognised token was adopted into the config, which makes it permanent",
  ).toBe("nord");
  expect(
    await page.evaluate(() => !!(window as any).__plumbline.palette.paneNavBg),
    "the palette resolved to nothing, so every --* var on <html> is a leftover",
  ).toBe(true);
  await chromeFollows(page, "header", "dark");
  expect(await page.evaluate(() => localStorage.getItem("plumbline:themeChoice"))).toBe("nord");
});

test("a theme changed behind Sing is on the bar when Sing closes", async ({ page }) => {
  await bootDark(page);
  await page.locator(".bottom-nav").getByRole("button", { name: "Sing" }).click();
  await page.locator(".content button.row").first().click();
  await page.locator("button.sing").click();
  await expect(page.locator(".sing-host")).toBeVisible();
  await chromeFollows(page, ".sing-host", "light");

  await page.evaluate(() => ((window as any).__plumbline.config.theme = "light"));
  await page.keyboard.press("Escape");
  await expect(page.locator(".sing-host")).toBeHidden();
  await settled(page);
  await chromeFollows(page, "header", "light");
});

test("the edge-to-edge opt-in is re-sent while the home indicator has no inset, and left alone when it has one", async ({
  page,
}) => {
  await bootDark(page);
  await chromeIsTheme(page);

  const arm = () =>
    page.evaluate(() => {
      const meta = document.querySelector('meta[name="viewport"]')!;
      const w = window as any;
      w.__viewportWrites = [] as (string | null)[];
      w.__viewportObserver?.disconnect();
      w.__viewportObserver = new MutationObserver((records) => {
        for (const r of records) if (r.attributeName === "content") w.__viewportWrites.push(r.oldValue);
      });
      w.__viewportObserver.observe(meta, { attributes: true, attributeOldValue: true });
    });
  const writes = () => page.evaluate(() => (window as any).__viewportWrites as (string | null)[]);
  const viewport = () =>
    page.evaluate(() => document.querySelector('meta[name="viewport"]')!.getAttribute("content"));
  const COVER = "width=device-width, initial-scale=1.0, viewport-fit=cover";
  const AUTO = "width=device-width, initial-scale=1.0, viewport-fit=auto";

  await arm();
  await page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));
  await expect.poll(writes, { message: "the opt-in is flipped away and back" }).toEqual([COVER, AUTO]);
  expect(await viewport(), "and ends where index.html put it").toBe(COVER);
  await expect.poll(() => chromeState(page)).toEqual(
    await page.evaluate(() => {
      const s = (window as any).__plumbline;
      return {
        tags: [(s.chrome.color as string).toLowerCase(), (s.chrome.color as string).toLowerCase()],
        scheme: s.chrome.dark ? "dark" : "light",
      };
    }),
  );

  await page.evaluate(() => {
    const r = document.documentElement.style;
    r.setProperty("--safeTop", "44px");
    r.setProperty("--safeBottom", "34px");
  });
  await arm();
  await page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));
  await page.evaluate(() => dispatchEvent(new Event("pageshow")));
  await expect.poll(() => chromeState(page)).toBeTruthy();
  expect(await writes(), "a home-indicator inset means the page is already under it").toEqual([]);

  await page.evaluate(() => document.documentElement.style.removeProperty("--safeBottom"));
  await arm();
  await page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));
  await expect.poll(writes, { message: "a status-bar inset alone does not stand the re-send down" }).toEqual([
    COVER,
    AUTO,
  ]);
  expect(await viewport()).toBe(COVER);
  await page.evaluate(() => document.documentElement.style.removeProperty("--safeTop"));
});
