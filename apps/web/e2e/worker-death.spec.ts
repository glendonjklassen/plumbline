import { expect, test, type Page } from "@playwright/test";
import { serveStubWorkers, STUB_WORKER_URL_JS } from "./stub-worker";

test.use({ serviceWorkers: "block" });

const HARNESS = `
  // The class under test, reached through the shell's own instance — nothing
  // exports it to the page, and in a production build the module has a hashed
  // name.
  const Rpc = Object.getPrototypeOf(window.__plumbline.rpc).constructor;
  const workerOf = ${STUB_WORKER_URL_JS};
  // Never await a promise this test expects to hang: report the hang instead,
  // so a regression fails with a message rather than with a suite timeout.
  const settle = (p, ms) =>
    Promise.race([
      p.then(() => "resolved", (e) => "rejected: " + (e && e.message ? e.message : e)),
      new Promise((r) => setTimeout(() => r("HUNG — the promise never settled"), ms)),
    ]);
`;

async function bootedSession(page: Page): Promise<void> {
  await serveStubWorkers(page);
  await page.goto("/");
  await page.waitForFunction(() => !!(window as any).__plumbline?.rpc, null, { timeout: 90_000 });
}

test("an engine worker that cannot start shows an error, not an endless splash", async ({ page }) => {
  await page.route(/engine\.worker/, (route) => route.abort());
  await page.goto("/");
  await expect(page.locator(".splash .error")).toContainText(/engine stopped before Plumbline finished opening/, {
    timeout: 30_000,
  });
  await expect(page.locator(".splash details pre")).toContainText(/The study engine stopped unexpectedly/);
  await expect(page.getByRole("button", { name: "Retry" })).toBeVisible();
  await expect(page.locator(".splash .bar")).toHaveCount(0);
});

test("a dead or silent engine worker settles every call; a slow one is left alone", async ({ page }) => {
  await bootedSession(page);

  const died = await page.evaluate(`(async () => {
    ${HARNESS}
    const rpc = new Rpc({ workerUrl: workerOf("throw new Error('engine worker crashed (test)')") });
    const boot = await settle(rpc.boot(), 10_000);
    // Anything asked afterwards must fail at once, not join a queue nobody reads.
    const t0 = performance.now();
    const later = await settle(rpc.call("toc"), 10_000);
    return { boot, later, laterMs: performance.now() - t0 };
  })()`) as { boot: string; later: string; laterMs: number };

  expect(
    died.boot,
    "the engine worker died during boot and boot() never settled — this is the endless splash",
  ).toContain("The study engine stopped unexpectedly");
  expect(
    died.later,
    "a call made after the worker died never settled — it queued into a corpse",
  ).toContain("The study engine stopped unexpectedly");
  expect(died.laterMs, "a call to a dead worker should fail at once, not wait").toBeLessThan(1_000);

  const silent = await page.evaluate(`(async () => {
    ${HARNESS}
    const rpc = new Rpc({
      workerUrl: workerOf("self.onmessage = () => {};"),
      bootSilenceMs: 500,
    });
    return await settle(rpc.boot(), 10_000);
  })()`) as string;
  expect(
    silent,
    "the engine worker accepted the boot message and never answered; boot() never settled",
  ).toContain("went quiet");

  const slow = await page.evaluate(`(async () => {
    ${HARNESS}
    const rpc = new Rpc({
      workerUrl: workerOf(\`
        self.onmessage = (ev) => {
          const m = ev.data;
          if (m.op !== "boot") return;            // the visibility ping
          let n = 0;
          const t = setInterval(() => {
            if (++n <= 8) {
              self.postMessage({ type: "progress", phase: "download", fraction: n / 10 });
              return;
            }
            clearInterval(t);
            self.postMessage({ id: m.id, result: { packVersion: "test", version: "test" } });
          }, 120);
        };
      \`),
      bootSilenceMs: 500,
    });
    const t0 = performance.now();
    const boot = await settle(rpc.boot(), 15_000);
    return { boot, ms: performance.now() - t0 };
  })()`) as { boot: string; ms: number };
  expect(
    slow.boot,
    "a worker that was reporting progress the whole time was declared dead — the watchdog is " +
      "measuring elapsed time instead of silence, and it will kill cold boots on phones",
  ).toBe("resolved");
  expect(slow.ms, "the slow worker finished too quickly to have tested anything").toBeGreaterThan(1_000);
});
