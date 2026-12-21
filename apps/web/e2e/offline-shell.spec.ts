import { expect, test, type Page } from "@playwright/test";
import http from "node:http";
import type { AddressInfo } from "node:net";

const UPSTREAM = "http://127.0.0.1:4173";

function deployableOrigin(): Promise<{
  url: string;
  deploy: (renames: Array<[from: string, to: string]>) => void;
  refuse: (match: string | null) => void;
  close: () => Promise<void>;
}> {
  let renames: Array<[string, string]> = [];
  let refused: string | null = null;

  const fetchUpstream = (path: string): Promise<{ status: number; headers: http.IncomingHttpHeaders; body: Buffer }> =>
    new Promise((resolve, reject) => {
      const up = http.request(UPSTREAM + path, { headers: { host: "localhost:4173" } }, (ur) => {
        const chunks: Buffer[] = [];
        ur.on("data", (c) => chunks.push(c));
        ur.on("end", () => resolve({ status: ur.statusCode ?? 502, headers: ur.headers, body: Buffer.concat(chunks) }));
      });
      up.on("error", reject);
      up.end();
    });

  const server = http.createServer(async (req, res) => {
    const path = (req.url ?? "/").split("?")[0];
    if (refused && path.includes(refused)) {
      res.writeHead(404).end();
      return;
    }
    try {
      if (renames.length) {
        const hit = renames.find(([, t]) => path === `/${t}`);
        if (hit) {
          const real = await fetchUpstream(`/${hit[0]}`);
          res.writeHead(real.status, { "content-type": real.headers["content-type"] ?? "application/octet-stream" });
          res.end(real.body);
          return;
        }
        if (path === "/" || path === "/index.html" || path === "/shell-manifest.json") {
          const real = await fetchUpstream(path === "/" ? "/index.html" : path);
          let body = real.body.toString("utf8");
          for (const [f, t] of renames) body = body.split(f).join(t);
          if (path === "/shell-manifest.json") body = body.replace(/"buildId":\s*"[^"]*"/, '"buildId": "deployB"');
          res.writeHead(200, {
            "content-type": path.endsWith(".json") ? "application/json" : "text/html; charset=utf-8",
          });
          res.end(body);
          return;
        }
      }
    } catch {
      res.writeHead(502).end();
      return;
    }
    const up = http.request(
      UPSTREAM + req.url,
      { method: req.method, headers: { ...req.headers, host: "localhost:4173" } },
      (ur) => {
        res.writeHead(ur.statusCode ?? 502, ur.headers);
        ur.pipe(res);
      },
    );
    up.on("error", () => res.destroy());
    req.pipe(up);
  });
  return new Promise((resolve) => {
    server.listen(0, () => {
      const { port } = server.address() as AddressInfo;
      resolve({
        url: `http://localhost:${port}/`,
        deploy: (r) => (renames = r),
        refuse: (m) => (refused = m),
        close: () =>
          new Promise((done) => {
            server.closeAllConnections();
            server.close(() => done());
          }),
      });
    });
  });
}

async function firstVisit(page: Page, url: string): Promise<void> {
  await page.goto(url);
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
  await expect
    .poll(() => page.evaluate(() => !!navigator.serviceWorker.controller), { timeout: 30_000 })
    .toBe(true);
  await expect
    .poll(
      () =>
        page.evaluate(async () => {
          const m = await (await fetch("shell-manifest.json")).json();
          const cache = await caches.open("plumbline-v1");
          for (const f of m.files)
            if (!(await cache.match(new URL(f, location.href).href, { ignoreVary: true }))) return f;
          return null;
        }),
      { timeout: 60_000, message: "the shell was never fully stored, so the deploy below proves nothing" },
    )
    .toBe(null);
}

async function storedShell(page: Page) {
  return page.evaluate(async () => {
    const cache = await caches.open("plumbline-v1");
    const scriptsOf = async (rel: string) => {
      const hit = await cache.match(new URL(rel, location.href).href, { ignoreVary: true });
      if (!hit) return null;
      const html = await hit.text();
      return [...html.matchAll(/<script[^>]+src="([^"]+)"/g)].map((m) => m[1]);
    };
    const base = await scriptsOf("./");
    const index = await scriptsOf("./index.html");
    const missing: string[] = [];
    for (const src of [...new Set([...(base ?? []), ...(index ?? [])])]) {
      const hit = await cache.match(new URL(src, location.href).href, { ignoreVary: true });
      if (!hit || !hit.ok) missing.push(src);
    }
    return { base, index, missing };
  });
}

test.setTimeout(240_000);

test("a deploy cannot leave the two stored documents disagreeing", async ({ page }) => {
  const origin = await deployableOrigin();
  let dead = false;
  try {
    await firstVisit(page, origin.url);
    const before = await storedShell(page);
    expect(before.base, "the bare-base key was never stored, so this proves nothing").not.toBeNull();
    expect(before.index, "the index.html key was never stored, so this proves nothing").not.toBeNull();

    const bundle = await page.evaluate(async () => {
      const m = await (await fetch("shell-manifest.json")).json();
      return m.files.find((f: string) => /^assets\/index-.*\.js$/.test(f)) as string;
    });
    expect(bundle, "no main bundle in the shell manifest — this test needs updating").toBeTruthy();
    origin.deploy([[bundle, "assets/index-DEPLOYB.js"]]);

    await page.goto(origin.url).catch(() => {});
    await page.waitForTimeout(1_500);

    const after = await storedShell(page);

    expect(
      after.index,
      `the two stored documents disagree — "./" names ${JSON.stringify(after.base)} while ` +
        `"./index.html" names ${JSON.stringify(after.index)}. An installed PWA opens "./", so ` +
        `whichever of the two is stale is the one the reader gets on a plane.`,
    ).toEqual(after.base);

    expect(
      after.missing,
      `the stored shell names scripts that are not cached, which offline is a blank page: ${JSON.stringify(after.missing)}`,
    ).toEqual([]);

    await origin.close();
    dead = true;
    await page.reload({ timeout: 45_000 });
    await expect(
      page.locator(".pane canvas").first(),
      "offline after a deploy the reader half-received, the app never reached the text",
    ).toBeVisible({ timeout: 45_000 });
  } finally {
    if (!dead) await origin.close();
  }
});

test("a deploy caught before the precache runs cannot split the two keys", async ({ page }) => {
  const origin = await deployableOrigin();
  let dead = false;
  try {
    await firstVisit(page, origin.url);
    const bundle = await page.evaluate(async () => {
      const m = await (await fetch("shell-manifest.json")).json();
      return m.files.find((f: string) => /^assets\/index-.*\.js$/.test(f)) as string;
    });
    origin.deploy([[bundle, "assets/index-WINDOW.js"]]);

    await page.goto(origin.url).catch(() => {});
    await origin.close();
    dead = true;

    const after = await storedShell(page);
    expect(
      after.index,
      `the two stored documents disagree after a deploy the reader did not stay for — ` +
        `"./" names ${JSON.stringify(after.base)} and "./index.html" names ${JSON.stringify(after.index)}. ` +
        `An installed PWA opens "./" and a tab opens "./index.html", so one of them is a blank page.`,
    ).toEqual(after.base);
    expect(
      after.missing,
      `the stored shell names scripts that are not cached: ${JSON.stringify(after.missing)}`,
    ).toEqual([]);

    await page.reload({ timeout: 45_000 });
    await expect(
      page.locator(".pane canvas").first(),
      "offline after a deploy the reader did not stay for, the app never reached the text",
    ).toBeVisible({ timeout: 45_000 });
  } finally {
    if (!dead) await origin.close();
  }
});

test("a deploy this device cannot fully receive changes nothing", async ({ page }) => {
  const origin = await deployableOrigin();
  let dead = false;
  try {
    await firstVisit(page, origin.url);
    const bundle = await page.evaluate(async () => {
      const m = await (await fetch("shell-manifest.json")).json();
      return m.files.find((f: string) => /^assets\/index-.*\.js$/.test(f)) as string;
    });
    origin.deploy([
      [bundle, "assets/index-PARTIAL.js"],
      ["icon-192.png", "icon-192-PARTIAL.png"],
    ]);
    origin.refuse("icon-192-PARTIAL.png");

    await page.goto(origin.url).catch(() => {});
    await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
    await page.waitForTimeout(2_500);

    const after = await storedShell(page);
    expect(after.index, "the two stored documents disagree").toEqual(after.base);
    expect(
      after.base?.join(),
      "an incomplete deploy was promoted to the offline shell anyway, so the stored " +
        "document now depends on a file this device could not get",
    ).toContain(bundle.replace("assets/", ""));
    expect(
      after.missing,
      `an unreceivable deploy reclaimed assets the stored document still needs: ${JSON.stringify(after.missing)}`,
    ).toEqual([]);

    await origin.close();
    dead = true;
    await page.reload({ timeout: 45_000 });
    await expect(
      page.locator(".pane canvas").first(),
      "offline after a deploy that could not be received, the app never reached the text",
    ).toBeVisible({ timeout: 45_000 });
  } finally {
    if (!dead) await origin.close();
  }
});
