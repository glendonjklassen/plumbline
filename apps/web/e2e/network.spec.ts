import { expect, test, type Page } from "@playwright/test";
import http from "node:http";
import { readFileSync } from "node:fs";
import type { AddressInfo } from "node:net";

const UPSTREAM = "http://127.0.0.1:4173";

function stallableOrigin(opts: { redirectIndex?: boolean } = {}): Promise<{
  url: string;
  stall: (match: string | null) => void;
  close: () => Promise<void>;
}> {
  let stalled: string | null = null;
  const held: http.ServerResponse[] = [];
  const server = http.createServer((req, res) => {
    if (stalled && req.url?.includes(stalled)) {
      held.push(res);
      return;
    }
    if (opts.redirectIndex && req.url?.split("?")[0] === "/index.html") {
      res.writeHead(307, { location: "/" });
      res.end();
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
        stall: (match) => (stalled = match),
        close: () =>
          new Promise((done) => {
            for (const r of held) r.destroy();
            server.closeAllConnections();
            server.close(() => done());
          }),
      });
    });
  });
}

async function timedReload(page: Page): Promise<number> {
  const t0 = Date.now();
  await page.reload({ timeout: 45_000 });
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 45_000 });
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/);
  return Date.now() - t0;
}

async function firstVisit(page: Page, url: string, settle = true): Promise<void> {
  await page.goto(url);
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
  await page.waitForTimeout(1_500);
  if (settle) await settleDepot(page);
}

async function settleDepot(page: Page): Promise<void> {
  await expect
    .poll(
      async () =>
        page.evaluate(async () => {
          const hit = await caches.match(new URL("__depot/pack-pin.json", location.href).href, {
            ignoreVary: true,
          });
          if (!hit) return -1;
          const pin = await hit.json();
          let missing = 0;
          for (const f of pin.files ?? []) {
            if (!f.url) continue;
            const url = new URL(f.url, location.href).href;
            if (!(await caches.match(url, { ignoreVary: true }))) missing++;
          }
          return missing;
        }),
      { timeout: 120_000, message: "the device never finished downloading what its pin names" },
    )
    .toBe(0);
}

test("a stalled network cannot hang the boot (service-worker timebox)", async ({ page }) => {
  const origin = await stallableOrigin();
  try {
    await firstVisit(page, origin.url);

    const baseline = await timedReload(page);

    origin.stall("fonts.css");
    const stalled = await timedReload(page);

    const TIMEBOX = 3500;
    expect(
      stalled - baseline,
      `a stalled fonts.css cost ${stalled - baseline}ms over a ${baseline}ms baseline — ` +
        `the service worker's ${TIMEBOX}ms timebox is not bounding it`,
    ).toBeLessThan(TIMEBOX * 3);
  } finally {
    await origin.close();
  }
});

test("a stalled navigation still reaches the reader (app shell from cache)", async ({ page }) => {
  const origin = await stallableOrigin();
  try {
    await firstVisit(page, origin.url);
    origin.stall("/");
    await page.reload();
    await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 45_000 });
  } finally {
    await origin.close();
  }
});

test("boots offline after ONE visit — the whole promise of the thing", async ({ page }) => {
  const origin = await stallableOrigin();
  let dead = false;
  try {
    await firstVisit(page, origin.url);
    await expect
      .poll(async () => page.evaluate(() => !!navigator.serviceWorker.controller), { timeout: 30_000 })
      .toBe(true);
    await expect
      .poll(
        async () =>
          page.evaluate(async () => {
            const m = await (await fetch("shell-manifest.json")).json();
            const cache = await caches.open("plumbline-v1");
            for (const f of m.files)
              if (!(await cache.match(new URL(f, location.href).href, { ignoreVary: true }))) return f;
            return null;
          }),
        { timeout: 60_000, message: "the shell precache never finished, so going offline proves nothing yet" },
      )
      .toBeNull();

    await origin.close();
    dead = true;
    await timedReload(page);
  } finally {
    if (!dead) await origin.close();
  }
});

async function shellStored(page: Page): Promise<void> {
  await expect
    .poll(async () => page.evaluate(() => !!navigator.serviceWorker.controller), { timeout: 30_000 })
    .toBe(true);
  await expect
    .poll(
      async () =>
        page.evaluate(async () => {
          const m = await (await fetch("shell-manifest.json")).json();
          const cache = await caches.open("plumbline-v1");
          for (const f of m.files)
            if (!(await cache.match(new URL(f, location.href).href, { ignoreVary: true }))) return f;
          return null;
        }),
      { timeout: 60_000, message: "the shell precache never finished, so going offline proves nothing yet" },
    )
    .toBeNull();
}

test("boots offline after one visit to a host that redirects index.html", async ({ page }) => {
  const origin = await stallableOrigin({ redirectIndex: true });
  let dead = false;
  try {
    await firstVisit(page, origin.url);
    await shellStored(page);
    const redirected = await page.evaluate(async () => {
      const cache = await caches.open("plumbline-v1");
      const keys = [new URL("./", location.href).href, new URL("./index.html", location.href).href];
      const hits = await Promise.all(keys.map((k) => cache.match(k, { ignoreVary: true })));
      return hits.map((h) => (h ? h.redirected : null));
    });
    expect(redirected, "a stored shell page that came through a redirect cannot load a page").toEqual([
      false,
      false,
    ]);

    await origin.close();
    dead = true;
    await timedReload(page);
  } finally {
    if (!dead) await origin.close();
  }
});

test("a shell page already stored through a redirect still boots offline", async ({ page }) => {
  const origin = await stallableOrigin({ redirectIndex: true });
  let dead = false;
  try {
    await firstVisit(page, origin.url);
    await shellStored(page);
    const stored = await page.evaluate(async () => {
      const cache = await caches.open("plumbline-v1");
      const res = await fetch("index.html?stored-through-a-redirect", { cache: "no-store" });
      for (const key of [new URL("./", location.href).href, new URL("./index.html", location.href).href])
        await cache.put(key, res.clone());
      return res.redirected;
    });
    expect(stored, "the origin did not redirect index.html, so this proves nothing").toBe(true);

    await origin.close();
    dead = true;
    await timedReload(page);
  } finally {
    if (!dead) await origin.close();
  }
});

function rewritingOrigin(opts: { manifestCacheControl?: string } = {}): Promise<{
  url: string;
  mutate: (f: ((m: any) => any) | null) => void;
  close: () => Promise<void>;
}> {
  let mutate: ((m: any) => any) | null = null;
  const manifestCache = opts.manifestCacheControl ?? "no-store";
  const server = http.createServer((req, res) => {
    const isManifest = req.url?.startsWith("/pack/manifest.json");
    const headers = { ...req.headers, host: "localhost:4173" };
    if (isManifest) {
      headers["accept-encoding"] = "identity";
      delete headers["if-none-match"];
      delete headers["if-modified-since"];
    }
    const up = http.request(
      UPSTREAM + req.url,
      { method: req.method, headers },
      (ur) => {
        if (!(isManifest && mutate)) {
          res.writeHead(
            ur.statusCode ?? 502,
            isManifest ? { ...ur.headers, "cache-control": manifestCache } : ur.headers,
          );
          ur.pipe(res);
          return;
        }
        const chunks: Buffer[] = [];
        ur.on("data", (c) => chunks.push(c));
        ur.on("end", () => {
          const upHeaders = { ...ur.headers };
          delete upHeaders["content-length"];
          delete upHeaders["content-encoding"];
          delete upHeaders["etag"];
          delete upHeaders["last-modified"];
          let body: string;
          try {
            body = JSON.stringify(mutate!(JSON.parse(Buffer.concat(chunks).toString("utf8"))));
          } catch {
            body = Buffer.concat(chunks).toString("utf8");
          }
          res.writeHead(ur.statusCode ?? 502, {
            ...upHeaders,
            "content-type": "application/json",
            "cache-control": manifestCache,
          });
          res.end(body);
        });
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
        mutate: (f) => (mutate = f),
        close: () => new Promise((done) => server.close(() => done())),
      });
    });
  });
}

test.setTimeout(240_000);
test("a data update re-pins without re-downloading what did not change", async ({ page }) => {
  const origin = await rewritingOrigin();
  try {
    await firstVisit(page, origin.url);
    await settleDepot(page);
    const before = await page.evaluate(async () => {
      const hit = await caches.match(new URL("__depot/pack-pin.json", location.href).href, {
        ignoreVary: true,
      });
      return (await hit!.json()).packVersion as string;
    });

    origin.mutate((m) => ({ ...m, version: "beefbeefbeefbeef" }));

    const packRequests: string[] = [];
    page.on("request", (r) => {
      const u = new URL(r.url());
      if (u.pathname.includes("/pack/") && !u.pathname.endsWith("manifest.json")) {
        packRequests.push(u.pathname);
      }
    });
    await page.reload();
    await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });

    await expect
      .poll(
        async () =>
          page.evaluate(async () => {
            const hit = await caches.match(new URL("__depot/pack-pin.json", location.href).href, {
              ignoreVary: true,
            });
            return hit ? ((await hit.json()).packVersion as string) : null;
          }),
        { timeout: 90_000 },
      )
      .toBe("beefbeefbeefbeef");

    expect(before).not.toBe("beefbeefbeefbeef");
    expect(
      packRequests,
      "a version bump with no content change re-downloaded pack files — per-file hashing is not working",
    ).toEqual([]);
  } finally {
    await origin.close();
  }
});

test.setTimeout(240_000);
test("a deploy lands even where the host marks the manifest immutable", async ({ page }) => {
  const origin = await rewritingOrigin({ manifestCacheControl: "public, max-age=31536000, immutable" });
  try {
    await firstVisit(page, origin.url);
    const before = await page.evaluate(async () => {
      const hit = await caches.match(new URL("__depot/pack-pin.json", location.href).href, {
        ignoreVary: true,
      });
      return (await hit!.json()).packVersion as string;
    });
    expect(before).not.toBe("1mmutab1edeploy0");

    origin.mutate((m) => ({ ...m, version: "1mmutab1edeploy0" }));
    await page.goto(origin.url);
    await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });

    await expect
      .poll(
        async () =>
          page.evaluate(async () => {
            const hit = await caches.match(new URL("__depot/pack-pin.json", location.href).href, {
              ignoreVary: true,
            });
            return hit ? ((await hit.json()).packVersion as string) : null;
          }),
        {
          timeout: 90_000,
          message: "the pin never advanced: the manifest fetch was answered from the browser's HTTP cache",
        },
      )
      .toBe("1mmutab1edeploy0");
  } finally {
    await origin.close();
  }
});

test.setTimeout(240_000);
test("a deploy does not push the optional bundle onto a device that declined it", async ({ page }) => {
  const origin = await rewritingOrigin();
  try {
    await firstVisit(page, origin.url);
    const offered = await page.evaluate(async () => {
      const hit = await caches.match(new URL("__depot/pack-pin.json", location.href).href, {
        ignoreVary: true,
      });
      const pin = await hit!.json();
      const f = (pin.files as { path: string; url?: string }[]).find(
        (x) => x.path === "weaves/suggested.bundle.json",
      );
      return { listed: !!f, url: f?.url ?? null };
    });
    expect(offered.listed, "this pack has no optional bundle to decline").toBe(true);
    expect(offered.url, "the pin claims a bundle this device never downloaded").toBe(null);

    origin.mutate((m) => ({ ...m, version: "0pt10na1deploy00" }));

    const fetched: string[] = [];
    page.on("request", (r) => {
      const u = new URL(r.url());
      if (u.pathname.includes("/pack/")) fetched.push(u.pathname);
    });
    await page.reload();
    await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });

    await expect
      .poll(
        async () =>
          page.evaluate(async () => {
            const hit = await caches.match(new URL("__depot/pack-pin.json", location.href).href, {
              ignoreVary: true,
            });
            return hit ? ((await hit.json()).packVersion as string) : null;
          }),
        { timeout: 90_000 },
      )
      .toBe("0pt10na1deploy00");

    expect(
      fetched.filter((p) => p.includes("suggested.bundle.json")),
      "the update sweep downloaded the optional bundle onto a device that never asked for it",
    ).toEqual([]);
  } finally {
    await origin.close();
  }
});

test.setTimeout(240_000);
test("a release that ADDS a file reaches the session that discovers it", async ({ page }) => {
  const origin = await rewritingOrigin();
  try {
    origin.mutate((m) => ({
      ...m,
      version: "0ldrelease00000",
      files: (m.files as { path: string }[]).filter((f) => f.path !== "data/hymnal.json"),
    }));
    await firstVisit(page, origin.url);
    await expect
      .poll(
        () =>
          page.evaluate(async () => {
            const ix = await (window as any).__plumbline.rpc.call("hymnal");
            return (ix?.hymns ?? []).length;
          }),
        { timeout: 60_000 },
      )
      .toBe(0);

    await page.evaluate(async () => {
      const url = new URL("__depot/pack-pin.json", location.href).href;
      const hit = await caches.match(url, { ignoreVary: true });
      const pin = await hit!.json();
      pin.buildId = "an-older-build";
      const c = await caches.open("plumbline-v1");
      await c.put(url, new Response(JSON.stringify(pin), { headers: { "content-type": "application/json" } }));
    });

    origin.mutate((m) => m);
    await page.reload();
    await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });

    await expect
      .poll(
        () =>
          page.evaluate(async () => {
            const ix = await (window as any).__plumbline.rpc.call("hymnal");
            return (ix?.hymns ?? []).length;
          }),
        { timeout: 90_000 },
      )
      .toBeGreaterThan(50);

    await page.evaluate(() => ((window as any).__plumbline.screen = "hymnal"));
    await expect(page.locator(".row").first()).toBeVisible({ timeout: 30_000 });
    await expect(page.getByText("The hymnal has not finished loading yet.")).toHaveCount(0);
  } finally {
    await origin.close();
  }
});

test("a release that adds a TEXT-stage file reaches the session that discovers it", async ({ page }) => {
  const OLD = "0lddevotional000";
  const catalogue = () =>
    page.evaluate(async () => {
      const wire = await (window as any).__plumbline.rpc.call("devotionals", "en", "2026-08-26");
      return ((wire?.catalogue ?? []) as { id: string; name: string }[]).map((b) => b.name);
    });

  const origin = await rewritingOrigin();
  try {
    origin.mutate((m) => ({
      ...m,
      version: OLD,
      files: (m.files as { path: string }[]).filter((f) => f.path !== "data/devotional.json"),
    }));
    await firstVisit(page, origin.url);
    await expect.poll(catalogue, { timeout: 60_000 }).toEqual([]);

    await page.evaluate(async () => {
      const url = new URL("__depot/pack-pin.json", location.href).href;
      const hit = await caches.match(url, { ignoreVary: true });
      const pin = await hit!.json();
      pin.buildId = "an-older-build";
      const c = await caches.open("plumbline-v1");
      await c.put(url, new Response(JSON.stringify(pin), { headers: { "content-type": "application/json" } }));
    });

    origin.mutate((m) => m);
    await page.reload();
    await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });

    await expect.poll(catalogue, { timeout: 90_000 }).not.toEqual([]);

    const name = (await catalogue())[0];
    await page.evaluate(() => ((window as any).__plumbline.screen = "plans"));
    await page.locator('[data-tab="start"]').click();
    await expect(page.locator(".plan-builtin", { hasText: name })).toBeVisible({ timeout: 30_000 });

    await expect
      .poll(
        () =>
          page.evaluate(async (old) => {
            const hit = await caches.match(new URL("__depot/pack-pin.json", location.href).href, {
              ignoreVary: true,
            });
            if (!hit) return { advanced: false, pinsDevotional: false, missing: ["<no pin>"] };
            const pin = await hit.json();
            const files = pin.files as { path: string; url?: string }[];
            const missing: string[] = [];
            for (const f of files) {
              if (!f.url) continue;
              const at = new URL(f.url, location.href).href;
              if (!(await caches.match(at, { ignoreVary: true }))) missing.push(f.path);
            }
            return {
              advanced: pin.packVersion !== old,
              pinsDevotional: files.some((f) => f.path === "data/devotional.json" && !!f.url),
              missing,
            };
          }, OLD),
        { timeout: 120_000 },
      )
      .toEqual({ advanced: true, pinsDevotional: true, missing: [] });
  } finally {
    await origin.close();
  }
});

test("switching to a language a stale pin has never heard of still opens its Bible", async ({ page }) => {
  const EN: Record<string, string> = JSON.parse(
    readFileSync(new URL("../../../crates/core/src/i18n/en.json", import.meta.url), "utf8"),
  );
  const origin = await rewritingOrigin();
  try {
    origin.mutate((m) => ({
      ...m,
      version: "0lderre1ease0000",
      files: (m.files as { role?: string }[]).filter((f) => f.role !== "corpus:ar"),
    }));
    await firstVisit(page, origin.url);

    origin.mutate(null);

    await page.getByLabel(EN["common.menu"]).click();
    await page.locator(".menu").getByRole("button", { name: EN["shell.settings"] }).click();
    const dialog = page.locator('[data-surface="settings"]');
    await expect(dialog).toBeVisible();
    await dialog.locator('[data-settings-open="language"]').click();
    await dialog.getByLabel(EN["settings.language"], { exact: true }).selectOption("ar");

    await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 120_000 });
    await expect
      .poll(
        async () =>
          page
            .evaluate(() => {
              const items = (globalThis as any).__plumblinePaint?.items?.deref() ?? [];
              const words = items.filter((i: any) => i.kind === "word").map((i: any) => String(i.text));
              if (!words.length) return "no frame yet";
              return /[\u0600-\u06FF]/.test(words.join("")) ? "arabic" : `latin: ${words.slice(0, 5).join(" ")}`;
            })
            .catch(() => "navigating"),
        { timeout: 120_000, message: "the switch never produced Arabic scripture" },
      )
      .toBe("arabic");
  } finally {
    await origin.close();
  }
});

test("an update re-pins even while the other Bibles are still on their way", async ({ page }) => {
  const origin = await rewritingOrigin();
  await page.route(/(luther1912|rv1909|svd1865)/, (r) => r.abort());
  try {
    await firstVisit(page, origin.url, false);

    origin.mutate((m) => ({ ...m, version: "st1lln0b1bles000" }));
    await page.reload();
    await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });

    await expect
      .poll(
        async () =>
          page.evaluate(async () => {
            const hit = await caches.match(new URL("__depot/pack-pin.json", location.href).href, {
              ignoreVary: true,
            });
            return hit ? ((await hit.json()).packVersion as string) : null;
          }),
        {
          timeout: 90_000,
          message: "the pin is waiting on Bibles this device cannot fetch — the reader is stranded on the old release",
        },
      )
      .toBe("st1lln0b1bles000");
  } finally {
    await origin.close();
  }
});
