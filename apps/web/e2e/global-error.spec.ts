import { expect, test, type Page } from "@playwright/test";
import { serveStubWorkers, STUB_WORKER_URL_JS } from "./stub-worker";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

async function throwLoose(page: Page, message: string, times = 1): Promise<void> {
  await page.evaluate(
    ([m, n]) => {
      for (let i = 0; i < (n as number); i++) setTimeout(() => { throw new Error(`${m} #${i}`); }, 0);
    },
    [message, times] as const,
  );
}

const bar = (page: Page) => page.locator(".mishap");

test("an exception nobody caught raises a bar the reader can act on", async ({ page }) => {
  await boot(page);
  await throwLoose(page, "boom (test)");

  await expect(bar(page)).toBeVisible({ timeout: 15_000 });
  await expect(bar(page).locator(".what")).toHaveText("Something went wrong — reload");
  await expect(bar(page).getByRole("button", { name: "Reload" })).toBeVisible();
  await expect(bar(page).locator("pre")).toContainText("boom (test)");
});

test("a rejected promise nobody awaited raises it too", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => {
    void Promise.reject(new Error("nope (test)"));
  });

  await expect(bar(page)).toBeVisible({ timeout: 15_000 });
  await expect(bar(page).locator("pre")).toContainText("nope (test)");
});

test("the ResizeObserver loop notice is not a fault, and is not reported as one", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => {
    dispatchEvent(
      new ErrorEvent("error", {
        message: "ResizeObserver loop completed with undelivered notifications.",
      }),
    );
  });
  await page.waitForTimeout(500);
  await expect(
    bar(page),
    "a window resize raised the failure bar — this notice means an observer ran out of passes, not that anything broke",
  ).toHaveCount(0);

  await throwLoose(page, "real fault (test)");
  await expect(bar(page)).toBeVisible({ timeout: 15_000 });
});

test("a storm of faults is one bar, and dismissing it is final", async ({ page }) => {
  await boot(page);
  await throwLoose(page, "storm (test)", 25);

  await expect(bar(page)).toBeVisible({ timeout: 15_000 });
  await expect(bar(page), "a storm of faults stacked up a wall of bars").toHaveCount(1);
  await expect(bar(page).locator("pre")).toContainText("storm (test) #0");

  await bar(page).getByRole("button", { name: "Dismiss" }).click();
  await expect(bar(page)).toHaveCount(0);

  await throwLoose(page, "after dismissal (test)", 10);
  await page.waitForTimeout(1_000);
  await expect(
    bar(page),
    "the reader dismissed the bar and the next fault put it straight back — reloading is the only " +
      "remedy on offer, so asking again is only harassment",
  ).toHaveCount(0);
});

test.describe("with the engine stubbed", () => {
  test.use({ serviceWorkers: "block" });

test("the splash's own boot error is not repeated by the bar", async ({ page }) => {
  await serveStubWorkers(page);
  await page.addInitScript((urlOf: string) => {
    const stubUrl = (0, eval)(urlOf) as (src: string) => string;
    const Real = window.Worker;
    const src =
      "self.onmessage = (e) => { if (e.data && e.data.op === 'boot') " +
      "self.postMessage({ id: e.data.id, error: 'engine open failed' }); };";
    class Stub extends Real {
      constructor(_url: string | URL, opts?: WorkerOptions) {
        super(stubUrl(src), opts);
      }
    }
    (window as any).Worker = Stub;
  }, STUB_WORKER_URL_JS);
  await page.goto("/");
  await expect(page.locator(".splash .error")).toBeVisible({ timeout: 30_000 });
  await expect(
    page.locator(".splash details pre"),
    "the stub never ran — the splash is showing some other boot failure, so this test proves nothing",
  ).toContainText("engine open failed");

  await throwLoose(page, "during boot (test)", 3);
  await page.waitForTimeout(1_000);
  await expect(
    bar(page),
    "the boot error screen already says what happened and offers a Retry; the bar is a second, vaguer copy of it",
  ).toHaveCount(0);
  await expect(page.locator(".splash .error")).toBeVisible();
});
});
