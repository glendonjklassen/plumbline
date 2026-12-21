import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(page.locator(".pane .nav button.passage").first()).toHaveText(/John\s+3/);
}

async function openNav(page: Page): Promise<void> {
  await page.locator(".pane .nav button.passage").first().click();
  await expect(page.locator(".dialog")).toBeVisible();
}

const ot = (page: Page) => page.locator('.dialog [data-testament="ot"]');
const nt = (page: Page) => page.locator('.dialog [data-testament="nt"]');
const tile = (page: Page, id: string) => page.locator(`.dialog [data-book="${id}"]`);

async function grid(page: Page) {
  return page.evaluate(() => {
    const ids = [...document.querySelectorAll(".dialog [data-book]")].map((e) =>
      e.getAttribute("data-book"),
    );
    return {
      tab:
        document
          .querySelector('.dialog [data-testament][aria-pressed="true"]')
          ?.getAttribute("data-testament") ?? null,
      count: ids.length,
      hasGen: ids.includes("Gen"),
      hasJohn: ids.includes("John"),
      marked: [...document.querySelectorAll('.dialog [data-book][aria-current="page"]')].map((e) =>
        e.getAttribute("data-book"),
      ),
    };
  });
}

const NT_ONLY = { tab: "nt", count: 27, hasGen: false, hasJohn: true };
const OT_ONLY = { tab: "ot", count: 39, hasGen: true, hasJohn: false };

test("the testament toggle switches which books are listed, by mouse and by key", async ({ page }) => {
  await boot(page);
  await openNav(page);

  await expect
    .poll(() => grid(page), {
      message: "the navigator should open on the testament the reader is in",
      timeout: 15_000,
    })
    .toEqual({ ...NT_ONLY, marked: ["John"] });
  await expect(tile(page, "Rev")).toBeVisible();

  await ot(page).click();
  await expect
    .poll(() => grid(page), { message: "Old Testament should list the OT, and only the OT" })
    .toEqual({ ...OT_ONLY, marked: [] });
  await expect(tile(page, "Mal")).toBeVisible();

  await nt(page).focus();
  await page.keyboard.press("Enter");
  await expect
    .poll(() => grid(page), { message: "the toggle should work from the keyboard" })
    .toEqual({ ...NT_ONLY, marked: ["John"] });

  await ot(page).click();
  await tile(page, "Gen").click();
  await expect(page.locator(".grid.nums button")).toHaveCount(50);
  await page.locator(".dialog button.crumb").click();
  await expect
    .poll(() => grid(page), { message: "stepping back should return to the tab the reader chose" })
    .toEqual({ ...OT_ONLY, marked: [] });
});

test("the book the reader is in is marked, and only that one", async ({ page }) => {
  await boot(page);
  await openNav(page);

  await expect
    .poll(() => grid(page), {
      message: "exactly one tile should say where the reader is",
      timeout: 15_000,
    })
    .toEqual({ ...NT_ONLY, marked: ["John"] });

  await ot(page).click();
  await expect
    .poll(() => grid(page), { message: "the Old Testament is not where the reader stands" })
    .toEqual({ ...OT_ONLY, marked: [] });

  await tile(page, "Gen").click();
  await page.locator(".grid.nums button").first().click();
  await expect(page.locator(".dialog")).toHaveCount(0);
  await expect(page.locator(".pane .nav button.passage").first()).toHaveText(/Genesis\s+1/);
  await openNav(page);
  await expect
    .poll(() => grid(page), { message: "the navigator should follow the reader into the OT" })
    .toEqual({ ...OT_ONLY, marked: ["Gen"] });
});

test("the navigator is the grid, with no colour legend above it", async ({ page }) => {
  await boot(page);
  await openNav(page);

  await expect(page.locator("[data-tint-legend]")).toHaveCount(0);
  const shown = await page.locator(".dialog").innerText();
  expect(shown, "the tint copy came back into the navigator").not.toMatch(/not read yet|partway|read through/i);

  await ot(page).click();
  await expect(tile(page, "Ps")).toHaveAttribute("title", /.+/);

  await tile(page, "Ps").click();
  await expect(page.locator(".grid.nums button")).toHaveCount(150);
  await page.locator(".dialog .content").evaluate((el) => (el.scrollTop = el.scrollHeight));
  await expect(page.locator(".grid.nums button").last()).toBeInViewport();
});

test("a chapter is marked read from the navigator", async ({ page }) => {
  await boot(page);
  await openNav(page);
  await tile(page, "John").click();
  await expect(page.locator(".grid.nums")).toBeVisible();

  const standingOf = (ch: number) =>
    page.evaluate(async (c) => {
      const r = await (window as any).__plumbline.rpc.call(
        "readingChapters",
        "John",
        new Date().toISOString(),
      );
      return r.chapters.find((x: any) => x.chapter === c)?.standing ?? null;
    }, ch);

  expect(await standingOf(5)).not.toBe("read");

  const ch5 = page.locator(".grid.nums button").filter({ hasText: /^5$/ });
  await ch5.click({ button: "right" });
  await expect(page.locator(".tilemenu")).toBeVisible();
  await page.getByRole("menuitem", { name: "Mark read", exact: true }).click();

  await expect.poll(() => standingOf(5), { timeout: 15_000 }).toBe("read");
});
