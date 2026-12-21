import { expect, test, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import { bootErrorCopy } from "../src/engine/bootError";
import { BOOT_STRINGS } from "../src/lib/i18n.generated";
import { serveStubWorkers, STUB_WORKER_URL_JS } from "./stub-worker";

function coreHex(theme: "NordLight" | "Nord", role: string): string {
  const src = readFileSync(new URL("../../../crates/core/src/theme.rs", import.meta.url), "utf8");
  const arm = src.split(`Theme::${theme} => Palette {`)[1];
  if (!arm) throw new Error(`theme.rs has no Theme::${theme} palette arm — this test needs updating`);
  const hex = new RegExp(`\\b${role}:\\s*"(#[0-9a-f]{6})"`).exec(arm);
  if (!hex) throw new Error(`theme.rs Theme::${theme} has no ${role} hex — this test needs updating`);
  return hex[1];
}

function rgb(hex: string): string {
  const n = parseInt(hex.slice(1), 16);
  return `rgb(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255})`;
}

const ROLES = ["paper", "ink", "faded", "gold", "rule", "tier_research"] as const;
const cssName = (role: string) => role.replace(/_(.)/g, (_, c: string) => c.toUpperCase());

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

async function stubEngine(page: Page, raw: string | null): Promise<void> {
  await serveStubWorkers(page);
  await page.addInitScript(([message, urlOf]: [string | null, string]) => {
    const stubUrl = (0, eval)(urlOf) as (src: string) => string;
    const Real = window.Worker;
    const src =
      message === null
        ? "self.onmessage = () => {};"
        : "self.onmessage = (e) => { if (e.data && e.data.op === 'boot') " +
          "self.postMessage({ id: e.data.id, error: " +
          JSON.stringify(message) +
          " }); };";
    class Stub extends Real {
      constructor(_url: string | URL, opts?: WorkerOptions) {
        super(stubUrl(src), opts);
      }
    }
    (window as any).Worker = Stub;
  }, [raw, STUB_WORKER_URL_JS] as [string | null, string]);
}

const noEngine = (page: Page) => stubEngine(page, null);

test.describe("with the engine stubbed", () => {
  test.use({ serviceWorkers: "block" });

test("the splash paints last session's palette, before any engine exists", async ({ page }) => {
  await boot(page);

  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.config.theme = "dark";
    s.applyTheme();
    s.saveConfig();
  });
  await expect
    .poll(() => page.evaluate(() => localStorage.getItem("plumbline:palette")), { timeout: 15_000 })
    .toContain(coreHex("Nord", "paper"));

  await noEngine(page);
  await page.goto("/");
  await expect(page.locator(".splash")).toBeVisible({ timeout: 30_000 });
  await expect(page.locator(".splash .error"), "the silent stub did not run").toHaveCount(0);

  expect(
    await page.evaluate(() => (window as any).__plumbline === undefined),
    "a session was created, so this measured applyTheme() and not the pre-paint read",
  ).toBe(true);

  await expect(page.locator(".splash")).toHaveCSS("background-color", rgb(coreHex("Nord", "paper")));
});
});

test.describe("a first-ever visit on a dark device", () => {
  test.use({ colorScheme: "dark", serviceWorkers: "block" });

  test("opens in the scheme it asked for, with nothing stored yet", async ({ page }) => {
    await noEngine(page);
    await page.goto("/");
    await expect(page.locator(".splash")).toBeVisible({ timeout: 30_000 });
    await expect(page.locator(".splash .error"), "the silent stub did not run").toHaveCount(0);
    expect(
      await page.evaluate(() => localStorage.getItem("plumbline:palette")),
      "this device already had a stored palette, so it is not testing a first visit",
    ).toBeNull();
    await expect(page.locator(".splash")).toHaveCSS("background-color", rgb(coreHex("Nord", "paper")));
  });
});

test("the pre-paint defaults in index.html are the core's own palette", () => {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  const style = /<style>([\s\S]*?)<\/style>/.exec(html)?.[1];
  if (!style) throw new Error("index.html has no head <style> — this test needs updating");
  const [light, dark] = style.split("@media (prefers-color-scheme: dark)");
  expect(dark, "index.html's pre-paint defaults no longer honour a dark device").toBeTruthy();

  for (const [theme, block] of [
    ["NordLight", light],
    ["Nord", dark],
  ] as const) {
    for (const role of ROLES) {
      const want = coreHex(theme, role);
      const got = new RegExp(`--${cssName(role)}:\\s*(#[0-9a-f]{6})`).exec(block!)?.[1];
      expect(
        got,
        `index.html's ${theme.toLowerCase()} --${cssName(role)} is ${got}, but theme.rs Theme::${theme} says ${want} — ` +
          `the page would paint a shade off the app it becomes`,
      ).toBe(want);
    }
  }
});

async function watchSplash(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const seen = new Set<string>();
    const w = window as any;
    w.__splashSaid = [];
    const sample = () => {
      for (const sel of [".splash .detail", ".splash .once", ".splash .error"]) {
        const t = document.querySelector(sel)?.textContent?.trim();
        if (t && !seen.has(t)) {
          seen.add(t);
          w.__splashSaid.push(t);
        }
      }
    };
    const start = () => {
      sample();
      new MutationObserver(sample).observe(document.documentElement, {
        subtree: true,
        childList: true,
        characterData: true,
      });
    };
    if (document.documentElement) start();
    else document.addEventListener("readystatechange", start, { once: true });
  });
}

test("a cold boot says what it is downloading and why; a warm boot claims nothing", async ({ page }) => {
  await watchSplash(page);
  await boot(page);

  const cold: string[] = await page.evaluate(() => (window as any).__splashSaid);
  expect(
    cold.some((t) => t.startsWith("Fetching scripture data")),
    `the cold boot never reported a download — the watcher is not working. Saw: ${JSON.stringify(cold)}`,
  ).toBe(true);
  expect(
    cold,
    "a first visit never said what the wait costs or that it is one-time",
  ).toContain("3 MB download");

  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  const warm: string[] = await page.evaluate(() => (window as any).__splashSaid);

  expect(warm.length, "the warm boot's splash said nothing at all — the watcher is not working").toBeGreaterThan(0);
  expect(
    warm[0],
    `a warm boot opened by saying "${warm[0]}" — it downloads nothing, so it must not claim to be fetching`,
  ).toBe("Preparing the study engine…");
  expect(
    warm.filter((t) => t.startsWith("Fetching scripture data")),
    "a warm boot reported a download it never made",
  ).toEqual([]);
  expect(
    warm.filter((t) => t.startsWith("≈3 MB")),
    "a warm boot billed the reader for a download that already happened",
  ).toEqual([]);
});

const CASES: [raw: string, expect: RegExp][] = [
  ["The study engine stopped unexpectedly — no reason given.", /engine stopped before Plumbline finished/],
  ["The study engine went quiet for 60s and never finished starting.", /engine stopped before Plumbline finished/],
  ["data pack format 3 — this build understands 2. Rebuild the pack", /older than the scripture data/],
  ["QuotaExceededError: Failed to execute 'put' on 'Cache'", /no room left on this device/],
  ["SecurityError: The operation is insecure.", /not letting Plumbline store/],
  ["data pack file data/kjv.jsonl.idxcache: HTTP 503", /could not finish downloading/],
  ["plumbline_ffi.wasm: HTTP 503", /could not finish downloading what it needs to open/],
  ["plumbline_ffi.wasm: HTTP 503", /^(?!.*scripture data).*$/],
  ["TypeError: Failed to fetch", /could not finish downloading/],
  ["TypeError: Load failed", /could not finish downloading/],
  ["CompileError: WebAssembly.instantiate(): expected magic word", /engine would not start/],
  ["engine open failed", /could not read the scripture data/],
  ["something nobody has ever seen", /could not start\./],
  ["", /could not start\./],
];

test("every boot failure maps to something a reader can act on", () => {
  const say = (raw: string): string => BOOT_STRINGS.en[bootErrorCopy(raw)] ?? bootErrorCopy(raw);
  for (const [raw, want] of CASES) {
    expect(say(raw), `bootErrorCopy(${JSON.stringify(raw)})`).toMatch(want);
  }
  expect(say("TypeError: Failed to fetch")).not.toContain("TypeError");
  for (const [raw] of CASES) {
    expect(Object.keys(BOOT_STRINGS.en), `no English copy for ${bootErrorCopy(raw)}`).toContain(bootErrorCopy(raw));
  }
});

test.describe("a German device", () => {
  test.use({ locale: "de-DE", serviceWorkers: "block" });

  test("reads the boot-failure screen in German, with no engine to ask", async ({ page }) => {
    await stubEngine(page, "TypeError: Failed to fetch");
    await page.goto("/");

    const line = page.locator(".splash .error");
    await expect(line).toBeVisible({ timeout: 30_000 });
    await expect(line, "a German device was told what went wrong in English").toContainText(
      /konnte nicht vollständig herunterladen/,
    );
    await expect(page.getByRole("button", { name: "Erneut versuchen" })).toBeVisible();
    await expect(page.locator(".splash .sub")).toHaveText("Die Heilige Schrift");
    await expect(page.locator(".splash details pre")).toContainText("TypeError: Failed to fetch");
  });
});

test.describe("a stubbed boot failure", () => {
  test.use({ serviceWorkers: "block" });

test("a boot failure says something a reader can act on, and keeps the raw string", async ({ page }) => {
  const RAW = "data pack file data/kjv.jsonl.idxcache: HTTP 503";
  await stubEngine(page, RAW);
  await page.goto("/");

  const line = page.locator(".splash .error");
  await expect(line).toBeVisible({ timeout: 30_000 });
  await expect(line, "the boot error is not written for the reader").toContainText(
    /could not finish downloading what it needs to open/i,
  );
  expect(
    await line.textContent(),
    "the reader was shown the raw exception instead of something they can act on",
  ).not.toContain("HTTP 503");

  await expect(page.locator(".splash .bar")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Retry" })).toBeVisible();

  const raw = page.locator(".splash details pre");
  expect(
    (await raw.textContent()) ?? "",
    "the raw string is not reachable anywhere on the error screen — a bug report has nothing to paste",
  ).toContain(RAW);
  await page.locator(".splash details summary").click();
  await expect(raw).toBeVisible();
});
});
