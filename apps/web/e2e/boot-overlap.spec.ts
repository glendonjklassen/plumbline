import { expect, test, type Page } from "@playwright/test";
import http from "node:http";
import type { AddressInfo } from "node:net";

interface Hit {
  url: string;
  start: number;
  end: number;
}

function recordingOrigin(upstream: string): Promise<{
  url: string;
  hits: Hit[];
  refuse: (match: string, status: number) => void;
  delay: (match: string, ms: number) => void;
  close: () => Promise<void>;
}> {
  const up = new URL(upstream);
  if (up.hostname === "localhost") up.hostname = "127.0.0.1";
  const hits: Hit[] = [];
  let refused: { match: string; status: number } | null = null;
  let delayed: { match: string; ms: number } | null = null;
  const timers = new Set<ReturnType<typeof setTimeout>>();
  const forward = (req: http.IncomingMessage, res: http.ServerResponse): void => {
    const fwd = http.request(
      `${up.origin}${req.url}`,
      { method: req.method, headers: { ...req.headers, host: up.host } },
      (ur) => {
        res.writeHead(ur.statusCode ?? 502, ur.headers);
        ur.pipe(res);
      },
    );
    fwd.on("error", () => res.destroy());
    if (req.readableEnded) fwd.end();
    else req.pipe(fwd);
  };
  const server = http.createServer((req, res) => {
    const hit: Hit = { url: req.url ?? "", start: performance.now(), end: 0 };
    hits.push(hit);
    res.on("finish", () => (hit.end = performance.now()));
    if (refused && hit.url.includes(refused.match)) {
      res.writeHead(refused.status, { "content-type": "text/plain" });
      res.end("refused by the test origin");
      return;
    }
    if (delayed && hit.url.includes(delayed.match)) {
      const t = setTimeout(() => {
        timers.delete(t);
        if (!res.destroyed) forward(req, res);
      }, delayed.ms);
      timers.add(t);
      return;
    }
    forward(req, res);
  });
  return new Promise((resolve) => {
    server.listen(0, () => {
      const { port } = server.address() as AddressInfo;
      resolve({
        url: `http://localhost:${port}/`,
        hits,
        refuse: (match, status) => (refused = { match, status }),
        delay: (match, ms) => (delayed = { match, ms }),
        close: () =>
          new Promise((done) => {
            for (const t of timers) clearTimeout(t);
            timers.clear();
            server.closeAllConnections();
            server.close(() => done());
          }),
      });
    });
  });
}

async function firstVisit(page: Page, url: string): Promise<void> {
  await page.goto(url);
  const canvas = page.locator(".pane canvas").first();
  await expect(canvas).toBeVisible({ timeout: 120_000 });
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 120_000 });
}

const CORPUS_HOLD_MS = 3_000;

test("the engine binary is fetched beside the text, not after it", { tag: "@perf" }, async ({ page, baseURL }) => {
  const origin = await recordingOrigin(baseURL!);
  try {
    origin.delay("kjv.jsonl.idxcache", CORPUS_HOLD_MS);
    await firstVisit(page, origin.url);
    const hits = [...origin.hits];

    const engine = hits.filter((h) => h.url.includes("plumbline_ffi.wasm"));
    const corpus = hits.filter((h) => h.url.includes("kjv.jsonl.idxcache"));
    console.log(
      "boot-overlap:",
      JSON.stringify({ engine: engine.map((h) => [Math.round(h.start), Math.round(h.end)]), corpus: corpus.map((h) => [Math.round(h.start), Math.round(h.end)]) }),
    );
    expect(corpus.length, "stage 1's corpus cache should be fetched once on a first visit").toBe(1);

    expect(
      engine.length,
      `the engine binary was requested ${engine.length}× — the prefetch and the ` +
        `instantiate must agree on its URL, or the overlap costs a whole extra download`,
    ).toBe(1);

    expect(corpus[0].end).toBeGreaterThan(0);
    expect(
      engine[0].start,
      `the engine fetch started ${Math.round(engine[0].start - corpus[0].end)}ms AFTER the ` +
        `corpus read finished — the two boot waits are serialised again, and that ` +
        `gap is dead time before first text`,
    ).toBeLessThan(corpus[0].end);
  } finally {
    await origin.close();
  }
});

const FONT_HOLD_MS = 8_000;

test("the reader faces load beside the boot, not in front of it", { tag: "@perf" }, async ({ page, baseURL }) => {
  const origin = await recordingOrigin(baseURL!);
  try {
    origin.delay("EBGaramond", FONT_HOLD_MS);
    await firstVisit(page, origin.url);
    const hits = [...origin.hits];

    const fonts = hits.filter((h) => /EBGaramond.*\.woff2/.test(h.url) && h.end > 0);
    const corpus = hits.filter((h) => h.url.includes("kjv.jsonl.idxcache"));
    console.log(
      "font-overlap:",
      JSON.stringify({
        fonts: fonts.map((h) => [Math.round(h.start), Math.round(h.end)]),
        corpus: corpus.map((h) => [Math.round(h.start), Math.round(h.end)]),
      }),
    );
    expect(
      fonts.length,
      "no reader face was requested at all — the filename hash moved and this test is measuring nothing",
    ).toBeGreaterThan(0);
    expect(corpus.length, "stage 1's corpus cache should be fetched once on a first visit").toBe(1);

    const firstFontEnd = Math.min(...fonts.map((h) => h.end));
    expect(
      corpus[0].start,
      `the corpus read began ${Math.round(corpus[0].start - firstFontEnd)}ms AFTER the first ` +
        `reader face had finished downloading — the fonts are awaited in front of the boot ` +
        `again, so the whole font wait is dead time before the splash moves at all`,
    ).toBeLessThan(firstFontEnd);
  } finally {
    await origin.close();
  }
});

test("an engine binary that will not download reaches the reader, not an unhandled rejection", async ({
  page,
  baseURL,
}) => {
  const origin = await recordingOrigin(baseURL!);
  const runtimeErrors: string[] = [];
  page.on("pageerror", (e) => runtimeErrors.push(String(e)));
  try {
    origin.refuse("plumbline_ffi.wasm", 503);
    await page.goto(origin.url);

    const shown = page.locator(".splash .error");
    await expect(shown).toBeVisible({ timeout: 120_000 });
    await expect(page.getByRole("button", { name: "Retry" })).toBeVisible();

    expect(
      await shown.textContent(),
      "the reader was shown the raw exception instead of a sentence they can act on",
    ).not.toContain("HTTP 503");
    const raw = page.locator(".splash details pre");
    await expect(raw, "the raw string is not reachable anywhere on the error screen").toContainText(
      "plumbline_ffi.wasm",
    );
    await expect(raw).toContainText("HTTP 503");

    expect(
      runtimeErrors,
      `the un-awaited engine fetch left its rejection to the runtime: ${runtimeErrors.join(" | ")}`,
    ).toEqual([]);
  } finally {
    await origin.close();
  }
});
