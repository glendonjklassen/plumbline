// Boot under a hostile network: a reload that sat forever on "preparing your study
// tools…" because the service worker's network-first fetch had no timeout, on a
// device that already held every byte it needed.
//
// These tests do NOT use page.route(): Playwright's interception bypasses service
// workers entirely, so a route-based "stall" tests nothing at all — the first
// attempt at this repro passed while the bug was live. A proxy origin forwards to
// the preview server and can hold a request open forever: a real stalled socket,
// below the browser.

import { expect, test, type Page } from "@playwright/test";
import http from "node:http";
import { readFileSync } from "node:fs";
import type { AddressInfo } from "node:net";

// 127.0.0.1 BY NUMBER, here and in `npm run preview`'s --host: this origin is Node
// dialling Node, and in a container the two runtimes can resolve `localhost` to
// different address families — vite bound to one, http.request trying the other,
// every proxied request answered with res.destroy(). Only this Node-to-Node hop
// needs the family pinned; the browser's own happy-eyeballs falls back.
const UPSTREAM = "http://127.0.0.1:4173";

/** A forwarding origin whose `stall` predicate holds matching requests open (no
 *  response, no error) for as long as the test needs.
 *
 *  `close()` also kills the origin mid-test — the port stops listening and every
 *  socket is dropped, so the next request is refused rather than answered. That is
 *  the only "offline" WebKit can be tested with (see the offline test below). */
function stallableOrigin(): Promise<{
  url: string;
  stall: (match: string | null) => void;
  close: () => Promise<void>;
}> {
  let stalled: string | null = null;
  const held: http.ServerResponse[] = [];
  const server = http.createServer((req, res) => {
    if (stalled && req.url?.includes(stalled)) {
      held.push(res); // never answered; released on close()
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
            // closeAllConnections before close's callback is waited on: the browser
            // holds keep-alive sockets here, and server.close() resolves only once
            // every connection has ended — without this the await never returns.
            server.closeAllConnections();
            server.close(() => done());
          }),
      });
    });
  });
}

/** Reload and return how long it took to get text on screen. */
async function timedReload(page: Page): Promise<number> {
  const t0 = Date.now();
  // An explicit navigation timeout. Tests here get 240 s, so a navigation that
  // never resolves spends the whole budget and is then reported as the TEST timing
  // out, which names nothing. 45 s matches the canvas budget below, so a navigation
  // that cannot land fails as itself.
  await page.reload({ timeout: 45_000 });
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 45_000 });
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/);
  return Date.now() - t0;
}

/** First visit through the given origin, reader up, and the device actually
 *  holding what its pin names.
 *
 *  The `settleDepot` is not belt-and-braces. These tests read the pin as a
 *  description of the disk, and the fixed 1.5s that used to stand in for that
 *  was calibrated when a first-run welcome sat between boot and the assertion —
 *  clicking through it was the wait. With the welcome gone the reader arrives at
 *  once, the background downloads have not landed, and three of these went red
 *  against a device that was still fetching. Waiting on the pin itself is the
 *  deterministic form of the same wait, and it is what the suite already had. */
async function firstVisit(page: Page, url: string, settle = true): Promise<void> {
  await page.goto(url);
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
  // The shell precache runs at the first idle after boot.
  await page.waitForTimeout(1_500);
  // `settle: false` for the tests whose SUBJECT is a device that cannot finish —
  // one that aborts the other Bibles' downloads never reaches a settled depot,
  // and waiting for one would be waiting for the thing it is proving impossible.
  if (settle) await settleDepot(page);
}

/// Wait until the device actually holds every file its pin names. A test that
/// treats the pin as a description of the disk has to wait for the other languages'
/// ~9 MB of corpora, which arrive after the reader is served. Expressed against the
/// pin rather than filenames, so the next language is covered by having been added.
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

    // The radio dozes: the request is accepted and then never answered, with
    // everything needed already cached. Stalls `fonts.css`, NOT the pack manifest —
    // the manifest is no longer in the service worker's path (the depot owns /pack/)
    // nor on the boot path (the pin replaced it), so stalling it would prove nothing
    // while the timebox rotted. fonts.css is the remaining render-blocking
    // unversioned file and stalls exactly the same way.
    //
    // Measure this machine first: the budget below is derived from an unstalled
    // reload, not a constant. Under load the baseline and the stalled boot inflate
    // together, so their DIFFERENCE is the stable quantity — and the difference is
    // what the timebox governs. A fixed ceiling passed for weeks, then failed inside
    // a loaded full run.
    const baseline = await timedReload(page);

    origin.stall("fonts.css");
    const stalled = await timedReload(page);

    // The stall may cost the timebox plus generous slack for the extra paint. What
    // it must not cost is forever — the bug, on which the reload above would already
    // have failed by never showing the canvas.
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
  // The document itself is network-first too — the same hang, one layer up.
  const origin = await stallableOrigin();
  try {
    await firstVisit(page, origin.url);
    origin.stall("/"); // the navigation AND everything else unversioned
    await page.reload();
    await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 45_000 });
  } finally {
    await origin.close();
  }
});

test("boots offline after ONE visit — the whole promise of the thing", async ({ page }) => {
  // A first visit must leave the device self-sufficient: someone opens a shared link
  // once, then reads on a plane. The service worker cannot manage this alone — it is
  // not controlling the page while the shell loads and it claims the engine worker
  // mid-boot — so the page and the worker stash their own downloads.
  //
  // Offline here is a DEAD ORIGIN, not context.setOffline(true). Playwright's
  // offline emulation makes WebKit stop consulting the service worker at all (a
  // minimal cache-first worker on a throwaway origin fails there identically, while
  // chromium serves it from cache), so this could not run on the one engine where
  // the Cache API, eviction and the storage budget actually differ — and on iOS is
  // the only engine there is. A closed port sits below the browser where no
  // emulation can intervene, which is what a plane is.
  const origin = await stallableOrigin();
  let dead = false;
  try {
    await firstVisit(page, origin.url);
    // The document can only come out of storage if the worker is controlling: it
    // claims clients somewhere mid-boot, and a reload started before that reaches
    // the network with nothing in its path to answer for it.
    await expect
      .poll(async () => page.evaluate(() => !!navigator.serviceWorker.controller), { timeout: 30_000 })
      .toBe(true);
    // And the shell has to be complete before the network goes away. Polling beats
    // firstVisit's 1.5 s sleep: a reload missing one lazily-imported bundle
    // white-screens for a reason that has nothing to do with this test.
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

    // Kill it. From here every request is refused at the socket, so anything the
    // boot still needs from the network is a failure and not a slow pass.
    await origin.close();
    dead = true;
    await timedReload(page);
  } finally {
    if (!dead) await origin.close();
  }
});

/** A forwarding origin that rewrites `pack/manifest.json` on the way past —
 *  `mutate` receives the parsed manifest and returns the one to serve; everything
 *  else is proxied verbatim. This is how a "new deploy" is simulated without a
 *  second server: page.route() would bypass the service worker. */
function rewritingOrigin(opts: { manifestCacheControl?: string } = {}): Promise<{
  url: string;
  mutate: (f: ((m: any) => any) | null) => void;
  close: () => Promise<void>;
}> {
  let mutate: ((m: any) => any) | null = null;
  // What every manifest response says about caching, rewritten or not. The default
  // forbids the browser's HTTP cache, so a rewrite cannot be hidden by an earlier
  // copy; a test whose subject IS that cache passes the production header instead.
  const manifestCache = opts.manifestCacheControl ?? "no-store";
  const server = http.createServer((req, res) => {
    const isManifest = req.url?.startsWith("/pack/manifest.json");
    const headers = { ...req.headers, host: "localhost:4173" };
    if (isManifest) {
      // A body we intend to REWRITE has to arrive as plain, complete text. Two
      // things prevent that by default, and both made this fake silently serve the
      // ORIGINAL manifest while the test looked like it was testing the rewrite:
      //   - vite preview gzips JSON, so parsing the bytes as text fails;
      //   - a reload sends If-None-Match, upstream answers 304 with NO body, and
      //     the browser then serves its own cached copy.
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
            // By default, so the browser cannot answer a later request for this from
            // its own HTTP cache and hide the rewrite.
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

// Two full boots plus a background reconcile: more than the suite default.
test.setTimeout(240_000);
test("a data update re-pins without re-downloading what did not change", async ({ page }) => {
  // The whole point of per-file content hashes. A release rotates the pack
  // version, but every file whose bytes are unchanged keeps its `?h=` URL — so the
  // reconciler should find them all already on the device and download NOTHING,
  // then re-pin to the new version.
  //
  // Before this, one whole-pack `?v=` stamp meant a version bump invalidated all
  // 44 URLs and every reader re-downloaded 10 MB for a release that might have
  // changed one weave.
  const origin = await rewritingOrigin();
  try {
    await firstVisit(page, origin.url);
    // FULLY PROVISIONED FIRST. The question below is "does a version bump with
    // no content change download anything", and it can only be asked of a device
    // that already finished downloading. Every language's Bible ships now and
    // arrives after the reader is served, so without this the second visit picks
    // up the tail of the FIRST visit's work and reports it as a re-download.
    await settleDepot(page);
    const before = await page.evaluate(async () => {
      const hit = await caches.match(new URL("__depot/pack-pin.json", location.href).href, {
        ignoreVary: true,
      });
      return (await hit!.json()).packVersion as string;
    });

    // "Deploy": same files, new version stamp. Nothing's content changed.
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

    // The reconciler runs after the reader is served — the poll waits it out
    // rather than guessing a duration.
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
  // What plumblinebible.org served from 2026-10-18 to v0.81.0: Caddy gave everything
  // under /pack/ a one-year `immutable` header, because pack URLs are
  // content-addressed — and `pack/manifest.json`, the one pack file with no hash
  // in its URL, got the same header. The reconciler's "network first" fetch then
  // never reached the network: the browser answered it from its HTTP cache with
  // the manifest of the release the device first saw, whose file hashes the depot
  // already held, so no data release ever reached an installed device (the hymns
  // added in v0.81.0 were the one a reader noticed). The shell kept updating,
  // because its own manifest is served `no-cache`, which made it look like an app
  // that was current.
  //
  // The app cannot rely on the host's headers — the site tarball is for anyone
  // to host — so `fetchManifest` must ask the browser to revalidate regardless.
  //
  // This test can fail against the bug: the origin serves the manifest with the
  // production header on BOTH visits, so a plain fetch on the second visit is
  // answered from the HTTP cache with the first visit's manifest, and the pin
  // never reaches the rewritten version. `page.goto`, not `page.reload()`: a
  // reload revalidates the document's own requests, and whether that reaches a
  // worker's fetch is the browser's business — a fresh navigation is what a
  // relaunch is. The server strips If-None-Match for the manifest, so a
  // revalidating fetch always receives a full body and cannot pass by luck.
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
  // The `optional` stage exists so nobody downloads the 194 suggested weaves
  // without asking. The update sweep is where that promise is easiest to break:
  // `reconcilePack` walks the manifest and fetches whatever is missing, and a
  // file the reader deliberately does not have is missing on every device
  // forever. It would also have jammed the pin — the completeness gate refuses
  // to advance while a listed file is absent, so a device that never wanted the
  // bundle would have stopped re-pinning for good.
  //
  // Mutation-tested 2026-08-02: with `thisDevicesFiles` reduced to
  // `live.files`, this goes red on the download AND on the pin, which is the
  // pair of failures the fix addresses.
  const origin = await rewritingOrigin();
  try {
    await firstVisit(page, origin.url);
    // The pin LISTS the bundle (a warm boot rebuilds the manifest from it, and
    // Settings has to be able to offer a download) but gives it no url, which
    // is how it records "offered, not here". Both halves matter: without the
    // entry the row vanishes after the first visit, and with a url prune would
    // be told to keep bytes that were never fetched.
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

    // A release that changes the version and nothing else.
    origin.mutate((m) => ({ ...m, version: "0pt10na1deploy00" }));

    const fetched: string[] = [];
    page.on("request", (r) => {
      const u = new URL(r.url());
      if (u.pathname.includes("/pack/")) fetched.push(u.pathname);
    });
    await page.reload();
    await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });

    // The pin must still advance: an optional file nobody has is not a hole in
    // this device's pack, and treating it as one strands the reader on an old
    // pin release after release.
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
  // How v0.39.0 shipped a hymnal nobody could open. On a warm boot the PIN is
  // this device's manifest, and the pin predates the release — so stage 2
  // fetches the study files the OLD manifest listed and never hears of the new
  // one. Every existing reader tapped the hymn tab and got "The hymnal has not
  // finished loading yet."
  //
  // The whole hymnal e2e suite passed throughout, because every one of its
  // tests boots FRESH, which is the one case that always worked. This test is
  // the upgrade, and it is the shape that was missing.
  //
  // Mutation-tested 2026-08-02, against the mechanism as it stood then. What
  // holds it up TODAY is the manifest refresh in `backgroundLoad`'s
  // `staleManifest` block: without it stage 2 fetches the study files the OLD
  // manifest listed and the hymnal stays empty. (The `arrived` block the
  // original note named is long gone from reconcilePack — the comment outlived
  // the code it described, which is its own small lesson.)
  const origin = await rewritingOrigin();
  try {
    // FIRST VISIT ON THE OLD RELEASE: a pack with no hymnal in it at all.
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

    // Age the pin's build id. The refresh is deliberately gated on "my code is
    // newer than my pin" — a warm boot on an UNCHANGED release must ask the
    // network for nothing at all — and one Playwright run only ever has a single
    // build, so the upgrade has to be staged here.
    await page.evaluate(async () => {
      const url = new URL("__depot/pack-pin.json", location.href).href;
      const hit = await caches.match(url, { ignoreVary: true });
      const pin = await hit!.json();
      pin.buildId = "an-older-build";
      const c = await caches.open("plumbline-v1");
      await c.put(url, new Response(JSON.stringify(pin), { headers: { "content-type": "application/json" } }));
    });

    // THE UPGRADE: the real manifest, hymnal and all. Identity rather than
    // clearing the hook — passthrough there works only by throwing into the
    // catch, which would swallow a genuine mistake in this test too.
    origin.mutate((m) => m);
    await page.reload();
    await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });

    // Without leaving the page or reloading a second time, the book fills in —
    // reconcile downloads it, hands it to the engine, and the shell re-asks.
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

    // And the reader sees it: the empty state is gone from the hymnal screen.
    await page.evaluate(() => ((window as any).__plumbline.screen = "hymnal"));
    await expect(page.locator(".row").first()).toBeVisible({ timeout: 30_000 });
    await expect(page.getByText("The hymnal has not finished loading yet.")).toHaveCount(0);
  } finally {
    await origin.close();
  }
});

// The SAME shape one tier down, and the reason the fix above was not enough.
//
// `data/devotional.json` shipped in v0.62.0 at stage 1 (`text`), because the
// catalogue has to be there before first-run can offer the booklet. The
// stale-pin repair the test above pins filters on `stage === "study"`, so a
// text-stage file was structurally excluded from it: fresh profiles got the
// devotionals and every established reader got "No devotional running. Start one
// below." with nothing below to start. All four tests in devotional.spec.ts boot
// FRESH, which is once again the one case that always worked.
//
// CAN FAIL: with the stage-1 diff absent there is no path at all that hands a
// newly-added text file to a running home — warm boot builds its manifest from
// the pin, the pin does not name the file, and `devotional::load` answers
// `Ok(vec![])` for a file that is not there, which the ffi never caches as an
// empty result. So the same-session poll below can only ever time out.
test("a release that adds a TEXT-stage file reaches the session that discovers it", async ({ page }) => {
  const OLD = "0lddevotional000";
  const catalogue = () =>
    page.evaluate(async () => {
      const wire = await (window as any).__plumbline.rpc.call("devotionals", "en", "2026-08-26");
      return ((wire?.catalogue ?? []) as { id: string; name: string }[]).map((b) => b.name);
    });

  const origin = await rewritingOrigin();
  try {
    // FIRST VISIT ON THE OLD RELEASE: a pack with no devotional catalogue in it.
    origin.mutate((m) => ({
      ...m,
      version: OLD,
      files: (m.files as { path: string }[]).filter((f) => f.path !== "data/devotional.json"),
    }));
    await firstVisit(page, origin.url);
    await expect.poll(catalogue, { timeout: 60_000 }).toEqual([]);

    // Age the pin's build id — the refresh is gated on "my code is newer than my
    // pin" and one Playwright run only ever has a single build, so the upgrade
    // is staged here exactly as the hymnal test stages it.
    await page.evaluate(async () => {
      const url = new URL("__depot/pack-pin.json", location.href).href;
      const hit = await caches.match(url, { ignoreVary: true });
      const pin = await hit!.json();
      pin.buildId = "an-older-build";
      const c = await caches.open("plumbline-v1");
      await c.put(url, new Response(JSON.stringify(pin), { headers: { "content-type": "application/json" } }));
    });

    // THE UPGRADE: the real manifest, catalogue and all.
    origin.mutate((m) => m);
    await page.reload();
    await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });

    // Without leaving the page or reloading a second time.
    await expect.poll(catalogue, { timeout: 90_000 }).not.toEqual([]);

    // And the reader sees it: Plans offers the booklet by name. Taken from the
    // catalogue rather than written out, so renaming a booklet does not fail a
    // test about pack delivery.
    const name = (await catalogue())[0];
    await page.evaluate(() => ((window as any).__plumbline.screen = "plans"));
    await expect(page.locator(".plan-builtin", { hasText: name })).toBeVisible({ timeout: 30_000 });

    // THE RECURRENCE GUARD, and the durable half of this test: a release that
    // adds a file has to leave the device holding a pin that NAMES it and a
    // depot that really has every file the pin claims. Asserted at the storage
    // layer, so the next feature delivered this way fails here rather than in
    // whatever screen happens to read it.
    //
    // An entry with no `url` is not a hole: that is how the pin says "this pack
    // offers the file and this device does not have it", which only ever
    // happens to optional files — a language nobody installed, the suggested
    // weaves. The promise is about the ones it names a url for (pin.ts).
    //
    // `ignoreVary` because responses come back `Vary: Origin` and a plain
    // `caches.match` would miss entries stored for a request that carried one.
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


// ── the upgrade window: a pin that has never heard of the language ───────────
//
// THE MAINTAINER'S OWN PHONE, v0.63.0 launch day. Update lands, reader opens
// Settings, picks العربية within a minute — and gets the Arabic interface over
// the English KJV. The reload after the switch booted from the PIN, the pin
// described the release before Arabic existed, and `corpusRoleFor` answered
// honestly about a manifest with no `corpus:ar` in it: corpusCache. Nothing
// errored, which is this bug family's signature.
//
// Two fixes hold this door shut, and the test drives through both:
//   - `langPackState` / `installLangPack` refresh the manifest when the asked
//     language is missing from it (the stale-pin window), and answer
//     `installed` from the DEPOT, not the legacy opt-in marker;
//   - Settings gates the ensure on `hasOwnBible` (the corpus role), not on
//     `packFiles` — the download list emptied when the Bibles started shipping
//     with the app, which is exactly how Arabic skipped the ensure.
//
// CAN FAIL: with either regressed — the gate back on `packFiles`, or the state
// answered from the stale manifest — the switch skips (or refuses) the install,
// the reload boots from the old pin, and the paint probe reads Latin scripture.
test("switching to a language a stale pin has never heard of still opens its Bible", async ({ page }) => {
  const EN: Record<string, string> = JSON.parse(
    readFileSync(new URL("../../../crates/core/src/i18n/en.json", import.meta.url), "utf8"),
  );
  const origin = await rewritingOrigin();
  try {
    // The "previous release": the same pack with every trace of the Arabic
    // corpus removed from the manifest. The pin this visit writes is the pin a
    // v0.62.1 device carries into the upgrade.
    origin.mutate((m) => ({
      ...m,
      version: "0lderre1ease0000",
      files: (m.files as { role?: string }[]).filter((f) => f.role !== "corpus:ar"),
    }));
    await firstVisit(page, origin.url);

    // "The update deploys": the origin now serves the real manifest. The
    // running session still holds the old one.
    origin.mutate(null);

    // The reader switches, through the real picker.
    await page.getByLabel(EN["common.menu"]).click();
    await page.locator(".menu").getByRole("button", { name: EN["shell.settings"] }).click();
    const dialog = page.locator('[data-surface="settings"]');
    await expect(dialog).toBeVisible();
    await dialog.locator('[data-settings-open="language"]').click();
    await dialog.getByLabel(EN["settings.language"], { exact: true }).selectOption("ar");

    // Across the reload: the scripture — not the chrome, which was correct even
    // while this was broken — must be the Van Dyck.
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
            // The canvas check above can pass on the OLD document, and a poll tick
            // landing inside the switch's reload throws "context destroyed", which
            // fails the poll rather than retrying it. A destroyed context is
            // "still navigating", not a wrong answer.
            .catch(() => "navigating"),
        { timeout: 120_000, message: "the switch never produced Arabic scripture" },
      )
      .toBe("arabic");
  } finally {
    await origin.close();
  }
});

// ── the pin advances while the other Bibles are still on their way ───────────
//
// What CI caught on the v0.63.0 tag run (2026-08-28): bundling put the corpora
// into `devicePackFiles`, reconcilePack's completeness gate suddenly had ~9 MB
// of scripture in it, and on a slow machine the pin could not advance until all
// three Bibles were down and hash-verified — the deploy test timed out twice
// waiting. Worse than slow: OFFLINE mid-corpora would strand the pin on the old
// release for good, the exact failure the optional bundle taught that gate
// about one stage over.
//
// Deterministic where CI was load-dependent: the other Bibles are BLOCKED
// outright, so the old code cannot pass by being fast — its gate sees absent
// corpora and refuses to re-pin, and the poll times out. The fixed gate skips
// the corpus stage (fetchOtherCorpora is their path), so the pin advances with
// the Bibles still missing.
test("an update re-pins even while the other Bibles are still on their way", async ({ page }) => {
  const origin = await rewritingOrigin();
  // Playwright routing reaches a dedicated worker's fetches (the engine
  // worker's depot downloads) — it is SERVICE workers it cannot see, and the
  // depot deliberately bypasses those anyway.
  await page.route(/(luther1912|rv1909|svd1865)/, (r) => r.abort());
  try {
    // Un-settled on purpose: those aborts are the premise, so this device never
    // holds everything its pin names — which is the state the re-pin has to work in.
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
