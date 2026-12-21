import { expect, test, type Page } from "@playwright/test";

async function countOps(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const post = Worker.prototype.postMessage;
    (window as any).__ops = [];
    Worker.prototype.postMessage = function (this: Worker, ...args: any[]) {
      const m = args[0];
      if (m && typeof m === "object" && typeof m.op === "string") {
        (window as any).__ops.push(
          m.op === "call" ? `call:${m.method}` : m.op === "static" ? `static:${m.fn}` : m.op,
        );
      }
      return (post as any).apply(this, args);
    };
  });
}

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

test("the boot reply carries the palettes and the TOC, so nothing asks for them", async ({ page }) => {
  await countOps(page);
  await boot(page);

  const ops: string[] = await page.evaluate(() => (window as any).__ops);
  const count = (op: string) => ops.filter((o) => o === op).length;

  expect(count("boot"), "the op counter never saw the boot message — the seam is not patched").toBe(1);
  expect(
    ops.some((o) => o === "layout"),
    "the op counter never saw a layout — this did not reach first text",
  ).toBe(true);

  expect(
    count("static:themePalette"),
    `${count("static:themePalette")} themePalette round trips before the reader could read anything — ` +
      "they are compiled-in colour tables and the boot reply carries them",
  ).toBe(0);
  expect(
    count("call:toc"),
    `${count("call:toc")} toc round trips — the boot reply carries the TOC, and it cannot change ` +
      "while a session runs",
  ).toBe(0);
});

test("a canon-segments read that never answers cannot hold up the text", async ({ page }) => {
  await page.addInitScript(() => {
    const post = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (this: Worker, ...args: any[]) {
      const m = args[0];
      if (m && m.op === "call" && m.method === "canonSegments") return;
      return (post as any).apply(this, args);
    };
  });

  await boot(page);
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 30_000 });
  await expect(page.getByRole("slider", { name: "Jump to a book" })).toBeVisible();
});
