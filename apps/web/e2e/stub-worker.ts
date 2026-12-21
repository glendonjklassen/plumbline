import type { Page } from "@playwright/test";

export const STUB_WORKER_PATH = "/__e2e__/stub-worker.js";

export async function serveStubWorkers(page: Page): Promise<void> {
  await page.route(`**${STUB_WORKER_PATH}?**`, (route) =>
    route.fulfill({
      status: 200,
      contentType: "text/javascript",
      body: new URL(route.request().url()).searchParams.get("src") ?? "",
    }),
  );
}

export const STUB_WORKER_URL_JS = `(src) => ${JSON.stringify(STUB_WORKER_PATH)} + "?src=" + encodeURIComponent(src)`;
