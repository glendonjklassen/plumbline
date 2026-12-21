import { expect, test } from "@playwright/test";
import { readFileSync } from "node:fs";

import { launchDestination } from "../src/shell/church";

const KNOWN_CATEGORIES = [
  "books",
  "business",
  "education",
  "entertainment",
  "finance",
  "fitness",
  "food",
  "games",
  "government",
  "health",
  "kids",
  "lifestyle",
  "magazines",
  "medical",
  "music",
  "navigation",
  "news",
  "personalization",
  "photo",
  "politics",
  "productivity",
  "security",
  "shopping",
  "social",
  "sports",
  "travel",
  "utilities",
  "weather",
];

function corePaper(theme: "Light" | "NordLight" | "Nord" | "Night"): string {
  const src = readFileSync(new URL("../../../crates/core/src/theme.rs", import.meta.url), "utf8");
  const arm = src.split(`Theme::${theme} => Palette {`)[1];
  if (!arm) throw new Error(`theme.rs has no Theme::${theme} palette arm — this test needs updating`);
  const hex = /paper:\s*"(#[0-9a-f]{6})"/.exec(arm);
  if (!hex) throw new Error(`theme.rs Theme::${theme} has no paper hex — this test needs updating`);
  return hex[1];
}

const LIGHT_PAPER = corePaper("Light");
const SYSTEM_LIGHT_PAPER = corePaper("NordLight");
const DARK_PAPER = corePaper("Nord");

type Manifest = {
  id?: string;
  name?: string;
  short_name?: string;
  description?: string;
  lang?: string;
  dir?: string;
  categories?: string[];
  start_url?: string;
  scope?: string;
  display?: string;
  orientation?: string;
  background_color?: string;
  theme_color?: string;
  icons?: { src: string; sizes?: string; type?: string; purpose?: string }[];
  screenshots?: { src: string; sizes?: string; type?: string; form_factor?: string }[];
  shortcuts?: {
    name?: string;
    short_name?: string;
    url?: string;
    icons?: { src: string; sizes?: string; type?: string }[];
  }[];
};

async function manifest(
  page: import("@playwright/test").Page,
): Promise<{ href: string; text: string; json: Manifest }> {
  const link = page.locator('link[rel="manifest"]').first();
  await expect(link, "the page links no webmanifest — nothing can be installed").toHaveCount(1);
  const href = await page.evaluate(
    (h) => new URL(h, location.href).href,
    (await link.getAttribute("href")) ?? "",
  );
  const res = await page.request.get(href);
  expect(res.status(), `the manifest href points at ${href}, which is not being served`).toBe(200);
  const text = await res.text();
  let json: Manifest;
  try {
    json = JSON.parse(text) as Manifest;
  } catch (e) {
    throw new Error(`the webmanifest is not valid JSON, so every field in it is dead: ${String(e)}`);
  }
  return { href, text, json };
}

async function decode(
  page: import("@playwright/test").Page,
  src: string,
  paper: string,
): Promise<{
  status: number;
  decoded: boolean;
  width: number;
  height: number;
  transparentCorner: boolean;
  cornersArePaper: boolean;
  markPixels: number;
  markRadius: number;
}> {
  return await page.evaluate(
    async ([u, paperHex]) => {
      const res = await fetch(new URL(u, location.href).href);
      const blank = {
        status: res.status,
        decoded: false,
        width: 0,
        height: 0,
        transparentCorner: false,
        cornersArePaper: false,
        markPixels: 0,
        markRadius: 0,
      };
      if (!res.ok) return blank;
      let bmp: ImageBitmap;
      try {
        bmp = await createImageBitmap(await res.blob());
      } catch {
        return blank;
      }
      const c = new OffscreenCanvas(bmp.width, bmp.height);
      const ctx = c.getContext("2d")!;
      ctx.drawImage(bmp, 0, 0);
      const { data } = ctx.getImageData(0, 0, bmp.width, bmp.height);
      const pr = parseInt(paperHex.slice(1, 3), 16);
      const pg = parseInt(paperHex.slice(3, 5), 16);
      const pb = parseInt(paperHex.slice(5, 7), 16);
      const cx = (bmp.width - 1) / 2;
      const cy = (bmp.height - 1) / 2;
      let markPixels = 0;
      let markRadius = 0;
      for (let y = 0; y < bmp.height; y++) {
        for (let x = 0; x < bmp.width; x++) {
          const i = (y * bmp.width + x) * 4;
          const opaquePaper =
            data[i + 3] === 255 && data[i] === pr && data[i + 1] === pg && data[i + 2] === pb;
          if (opaquePaper) continue;
          markPixels++;
          markRadius = Math.max(markRadius, Math.hypot(x - cx, y - cy));
        }
      }
      const corners: [number, number][] = [
        [0, 0],
        [bmp.width - 1, 0],
        [0, bmp.height - 1],
        [bmp.width - 1, bmp.height - 1],
      ];
      const at = (x: number, y: number) => (y * bmp.width + x) * 4;
      return {
        status: res.status,
        decoded: true,
        width: bmp.width,
        height: bmp.height,
        transparentCorner: corners.some(([x, y]) => data[at(x, y) + 3] < 255),
        cornersArePaper: corners.every(([x, y]) => {
          const i = at(x, y);
          return data[i + 3] === 255 && data[i] === pr && data[i + 1] === pg && data[i + 2] === pb;
        }),
        markPixels,
        markRadius,
      };
    },
    [src, paper] as const,
  );
}

test("the webmanifest parses and declares a complete, permanent identity", async ({ page }) => {
  await page.goto("/");
  const { href, json } = await manifest(page);

  for (const key of [
    "id",
    "name",
    "short_name",
    "description",
    "lang",
    "categories",
    "start_url",
    "scope",
    "display",
    "orientation",
    "background_color",
    "icons",
  ] as const) {
    expect(json[key], `the webmanifest has no \`${key}\``).toBeTruthy();
  }

  const identity = await page.evaluate(
    ([id, startUrl, manifestHref]) => ({
      declared: new URL(id, location.origin).href,
      implied: new URL(startUrl, manifestHref).href,
    }),
    [json.id!, json.start_url!, href] as const,
  );
  expect(
    identity.declared,
    `\`id\` resolves to ${identity.declared} but this app's identity before \`id\` existed was ${identity.implied} (start_url). Changing it orphans every install that already exists`,
  ).toBe(identity.implied);

  expect(json.lang, "manifest lang must match <html lang>").toBe(
    await page.locator("html").getAttribute("lang"),
  );
  expect(["ltr", "rtl", "auto"]).toContain(json.dir ?? "auto");
  expect(json.display, "standalone is what makes it feel installed").toBe("standalone");
  expect(json.orientation, "the shells do not lock rotation").toBe("any");
  expect(json.categories!.length).toBeGreaterThan(0);
  for (const c of json.categories!) {
    expect(KNOWN_CATEGORIES, `"${c}" is not a registered manifest category, so it does nothing`).toContain(
      c,
    );
  }
  expect(json.background_color, "the splash background is the reader's paper").toBe(LIGHT_PAPER);

  expect(
    json.theme_color,
    "theme_color is back in the manifest — a foldable's activity re-creation falls back to this baked, " +
      "light-only value over the page's meta tags and sticks there until reinstall (Pixel Fold, 2026-08-28)",
  ).toBeUndefined();
});

test("every icon the manifest declares exists at exactly the size it claims", async ({ page }) => {
  await page.goto("/");
  const { json } = await manifest(page);
  const icons = json.icons!;

  const purposes = icons.map((i) => i.purpose ?? "any");
  const anySizes = icons.filter((_, n) => purposes[n].split(/\s+/).includes("any")).map((i) => i.sizes);
  expect(anySizes, "the install icons must include 192x192 (launcher)").toContain("192x192");
  expect(anySizes, "the install icons must include 512x512 (splash screen)").toContain("512x512");
  expect(
    purposes.filter((p) => p.split(/\s+/).includes("maskable")).length,
    "exactly one maskable icon: none means Android shaves the mark, two is ambiguous",
  ).toBe(1);

  for (const icon of icons) {
    expect(icon.sizes, `${icon.src} declares no sizes, so a launcher has to guess`).toMatch(
      /^\d+x\d+$/,
    );
    expect(icon.type).toBe("image/png");
    const [w, h] = icon.sizes!.split("x").map(Number);
    const got = await decode(page, icon.src, LIGHT_PAPER);
    expect(got.status, `the manifest names ${icon.src}, which is not being served`).toBe(200);
    expect(
      got.decoded,
      `the manifest names ${icon.src}, and what the server returns for it is not a decodable image`,
    ).toBe(true);
    expect(
      { width: got.width, height: got.height },
      `${icon.src} is really ${got.width}×${got.height} but the manifest claims ${icon.sizes} — the launcher believes the manifest`,
    ).toEqual({ width: w, height: h });
    expect(
      got.markPixels,
      `${icon.src} is nearly empty — only ${got.markPixels} of its ${w * h} pixels differ from the paper colour, so whatever it draws is not the mark`,
    ).toBeGreaterThan(0.02 * w * h);
  }
});

test("the maskable icon survives being cropped to a circle", async ({ page }) => {
  await page.goto("/");
  const { json } = await manifest(page);
  const maskable = json.icons!.find((i) => (i.purpose ?? "").split(/\s+/).includes("maskable"))!;
  const [w] = maskable.sizes!.split("x").map(Number);
  const got = await decode(page, maskable.src, LIGHT_PAPER);

  expect(
    got.transparentCorner,
    `${maskable.src} has transparent corners; a launcher composites those on its own colour, not on paper`,
  ).toBe(false);
  expect(
    got.cornersArePaper,
    `${maskable.src} does not bleed the paper colour ${LIGHT_PAPER} to its corners — a maskable icon's background must fill the whole square`,
  ).toBe(true);

  const safe = 0.4 * w;
  expect(
    got.markRadius,
    `${maskable.src}'s mark reaches ${got.markRadius.toFixed(1)}px from the centre, past the ${safe}px safe radius (40% of ${w}) — Android's circle/squircle crop will cut it`,
  ).toBeLessThanOrEqual(safe);
  expect(
    got.markRadius,
    `${maskable.src}'s mark only reaches ${got.markRadius.toFixed(1)}px of ${w} — it will look lost inside the launcher's crop`,
  ).toBeGreaterThan(0.2 * w);
});

test("the browser chrome follows the reader's colour scheme", async ({ page }) => {
  const html = await (await page.request.get("/")).text();
  const tags = [...html.matchAll(/<meta\s+name="theme-color"[^>]*>/g)].map((m) => m[0]);
  expect(
    tags.length,
    "one theme-color is one colour: a dark-mode reader gets a cream address bar above a candlelit page",
  ).toBe(2);
  expect(tags[0], "the first theme-color must be scoped to the light scheme").toContain(
    'media="(prefers-color-scheme: light)"',
  );
  expect(
    tags[0],
    `the light theme-color is not theme.rs's Theme::NordLight paper (${SYSTEM_LIGHT_PAPER}) — the browser chrome would sit a shade off the page it frames`,
  ).toContain(`content="${SYSTEM_LIGHT_PAPER}"`);
  expect(tags[1], "the second theme-color must be scoped to the dark scheme").toContain(
    'media="(prefers-color-scheme: dark)"',
  );
  expect(
    tags[1],
    `the dark theme-color is not theme.rs's Theme::Nord paper (${DARK_PAPER}) — that is what ThemeChoice::System resolves a dark device to`,
  ).toContain(`content="${DARK_PAPER}"`);

  await page.addInitScript(() => {
    try {
      localStorage.setItem("plumbline:themeChoice", "system");
    } catch {
    }
  });
  for (const scheme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme: scheme });
    await page.goto("/");
    await expect
      .poll(
        () =>
          page.evaluate(() => {
            const s = (window as any).__plumbline;
            if (!s) return null;
            let tag: string | null = null;
            for (const m of document.querySelectorAll<HTMLMetaElement>('meta[name="theme-color"]')) {
              const media = m.getAttribute("media");
              if (!media || matchMedia(media).matches) {
                tag = m.getAttribute("content");
                break;
              }
            }
            return {
              agrees: (tag ?? "").toLowerCase() === (s.chrome.color as string).toLowerCase(),
              dark: s.chrome.dark as boolean,
            };
          }),
        {
          timeout: 60_000,
          message: `the tag a ${scheme}-scheme UA reads has to be the colour this session resolved, at the polarity this device asked for`,
        },
      )
      .toEqual({ agrees: true, dark: scheme === "dark" });
  }
});

test("the install icons are part of the offline shell", async ({ page }) => {
  await page.goto("/");
  const { json } = await manifest(page);
  const config = readFileSync(new URL("../vite.config.ts", import.meta.url), "utf8");
  for (const icon of json.icons!) {
    const name = icon.src.replace(/^\.?\//, "");
    expect(
      config,
      `the manifest names ${name} but vite.config.ts publicFiles does not — the depot sweep will delete it`,
    ).toContain(`"${name}"`);
  }
});

test("any screenshot the manifest names is real and the size it says", async ({ page }) => {
  await page.goto("/");
  const { json } = await manifest(page);
  for (const shot of json.screenshots ?? []) {
    expect(shot.sizes, `${shot.src} declares no sizes`).toMatch(/^\d+x\d+$/);
    expect(
      shot.form_factor,
      `${shot.src} declares no form_factor, so it is offered for every device shape`,
    ).toBeTruthy();
    const [w, h] = shot.sizes!.split("x").map(Number);
    const got = await decode(page, shot.src, LIGHT_PAPER);
    expect(got.status, `the manifest names screenshot ${shot.src}, which is not being served`).toBe(
      200,
    );
    expect(
      got.decoded,
      `the manifest names screenshot ${shot.src}, and what the server returns for it is not a decodable image`,
    ).toBe(true);
    expect(
      { width: got.width, height: got.height },
      `screenshot ${shot.src} is ${got.width}×${got.height}, not the ${shot.sizes} it claims`,
    ).toEqual({ width: w, height: h });
  }
});

test("every launcher shortcut names a destination the app itself routes", async ({ page }) => {
  await page.goto("/");
  const { href, json } = await manifest(page);
  const shortcuts = json.shortcuts ?? [];
  expect(shortcuts.length, "the manifest declares no shortcuts — the long-press menu is empty").toBeGreaterThan(0);

  for (const sc of shortcuts) {
    expect(sc.name, "a shortcut with no name renders as a blank menu row").toBeTruthy();
    expect(sc.url, `shortcut "${sc.name}" has no url`).toBeTruthy();

    const u = new URL(sc.url!, href);
    expect(u.origin, `${sc.url} leaves the app's origin`).toBe(new URL(href).origin);

    expect(
      launchDestination(u.search),
      `${sc.url} names a destination launchDestination() rejects — tapping it would boot to the reader`,
    ).not.toBeNull();

    for (const icon of sc.icons ?? []) {
      expect(icon.sizes, `shortcut icon ${icon.src} declares no sizes`).toMatch(/^\d+x\d+$/);
      const [w, h] = icon.sizes!.split("x").map(Number);
      const got = await decode(page, icon.src, LIGHT_PAPER);
      expect(got.status, `shortcut icon ${icon.src} is not being served`).toBe(200);
      expect(got.decoded, `shortcut icon ${icon.src} is not a decodable image`).toBe(true);
      expect(
        { width: got.width, height: got.height },
        `shortcut icon ${icon.src} is really ${got.width}×${got.height}, not the ${icon.sizes} it claims`,
      ).toEqual({ width: w, height: h });
    }
  }
});
