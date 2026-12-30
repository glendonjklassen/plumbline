#!/usr/bin/env node

import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const web = join(here, "..");
const outDir = join(web, "public/fonts");
const srcDir = join(web, "fonts-src");

const UNICODES = [
  "U+0020-007E",
  "U+00A0-00FF",
  "U+0100-017F",
  "U+02B0-02FF",
  "U+0300-036F",
  "U+0370-03FF",
  "U+1D00-1D7F",
  "U+1E00-1EFF",
  "U+1F00-1FFF",
  "U+2000-206F",
  "U+2070-209F",
  "U+20A0-20BF",
  "U+2190-21FF",
  "U+2200-22FF",
  "U+2500-257F",
  "U+25A0-25FF",
  "U+2700-27BF",
  "U+FFFD",
].join(",");

const FAMILIES = [
  {
    token: "eb-garamond",
    script: "latin",
    css: "EB Garamond",
    fallback: "Georgia, serif",
    scale: 1.0,
    faces: [
      { src: "EBGaramond.ttf", style: "normal" },
      { src: "EBGaramond-Italic.ttf", style: "italic" },
    ],
  },
  {
    token: "literata",
    script: "latin",
    css: "Literata",
    fallback: "Georgia, serif",
    scale: 0.89,
    faces: [
      { src: "Literata.ttf", style: "normal" },
      { src: "Literata-Italic.ttf", style: "italic" },
    ],
  },
  {
    token: "inter",
    script: "latin",
    css: "Inter",
    fallback: "system-ui, sans-serif",
    scale: 0.87,
    faces: [
      { src: "Inter.ttf", style: "normal" },
      { src: "Inter-Italic.ttf", style: "italic" },
    ],
  },
  {
    token: "fira-code",
    script: "latin",
    css: "Fira Code",
    fallback: "ui-monospace, monospace",
    scale: 0.88,
    faces: [{ src: "FiraCode.ttf", style: "normal" }],
  },
  {
    token: "atkinson-hyperlegible",
    script: "latin",
    css: "Atkinson Hyperlegible",
    fallback: "system-ui, sans-serif",
    scale: 0.9,
    faces: [
      { src: "AtkinsonHyperlegible-Regular.ttf", style: "normal", weight: "400" },
      { src: "AtkinsonHyperlegible-Italic.ttf", style: "italic", weight: "400" },
      { src: "AtkinsonHyperlegible-Bold.ttf", style: "normal", weight: "700", chromeOnly: true },
      { src: "AtkinsonHyperlegible-BoldItalic.ttf", style: "italic", weight: "700", chromeOnly: true },
    ],
  },
  {
    token: "amiri",
    script: "arabic",
    css: "Amiri",
    fallback: "serif",
    scale: 1.06,
    unicodes: ["U+0020-007E", "U+00A0-00FF", "U+0600-06FF", "U+200F", "U+2000-206F", "U+FB50-FDFF", "U+FE70-FEFF"].join(
      ",",
    ),
    layoutFeatures: "*",
    faces: [{ src: "Amiri-Regular.ttf", style: "normal", weight: "400" }],
  },
  {
    token: "noto-serif-gurmukhi",
    script: "gurmukhi",
    css: "Noto Serif Gurmukhi",
    fallback: "serif",
    scale: 0.82,
    unicodes: ["U+0020-007E", "U+00A0-00FF", "U+0964-0965", "U+0A00-0A7F", "U+2000-206F"].join(","),
    layoutFeatures: "*",
    faces: [{ src: "NotoSerifGurmukhi.ttf", style: "normal" }],
  },
  {
    token: "noto-serif-devanagari",
    script: "devanagari",
    css: "Noto Serif Devanagari",
    fallback: "serif",
    scale: 0.82,
    pinAxes: { wdth: 100 },
    unicodes: ["U+0020-007E", "U+00A0-00FF", "U+0900-097F", "U+0964-0965", "U+200C-200D", "U+2000-206F"].join(","),
    layoutFeatures: "*",
    faces: [{ src: "NotoSerifDevanagari.ttf", style: "normal" }],
  },
  {
    token: "noto-serif-tc",
    script: "han",
    css: "Noto Serif TC",
    fallback: "serif",
    scale: 0.95,
    layoutFeatures: "",
    cjkFiles: {
      strict: ["data/cuv1919t.jsonl", "data/cuv1919s.jsonl"],
      lenient: ["crates/core/src/i18n/zht.json", "crates/core/src/i18n/zhs.json"],
    },
    extraSubsetArgs: ["--no-hinting", "--drop-tables+=vhea,vmtx", "--no-ignore-missing-unicodes"],
    download: {
      url: "https://github.com/notofonts/noto-cjk/raw/main/Serif/OTF/TraditionalChinese/NotoSerifCJKtc-Regular.otf",
      sha256: "234301038e76e7c35c43113785024700c4e4fe7bdce1d1fbbc42fca7e6683798",
    },
    faces: [{ src: "NotoSerifCJKtc-Regular.otf", out: "NotoSerifTC", style: "normal", weight: "400" }],
  },
  {
    token: "frank-ruhl-libre",
    script: "hebrew",
    css: "Frank Ruhl Libre",
    fallback: "serif",
    scale: 1.0,
    unicodes: ["U+0020-007E", "U+00A0-00FF", "U+0590-05FF", "U+200E-200F", "U+2000-206F", "U+25CC", "U+FB1D-FB4F"].join(","),
    layoutFeatures: "*",
    faces: [{ src: "FrankRuhlLibre.ttf", style: "normal" }],
  },
];

const SCRIPT_FALLBACK_TOKENS = FAMILIES.filter((f) => f.script !== "latin").map((f) => f.token);
const SCRIPT_FALLBACK_CSS = FAMILIES.filter((f) => f.script !== "latin").map((f) => `"${f.css}"`).join(", ");

const DEFAULT_TOKEN = "eb-garamond";

if (!existsSync(srcDir)) {
  console.error(
    `no font sources at ${srcDir}\n` +
      `The full TTFs live there (they are the build input, not a shipped asset).`,
  );
  process.exit(2);
}

const SUBSET = (() => {
  try {
    execFileSync("pyftsubset", ["--help"], { stdio: "ignore" });
    return { cmd: "pyftsubset", pre: [] };
  } catch {
    return { cmd: "python3", pre: ["-m", "fontTools.subset"] };
  }
})();

const INSTANCER = ["-m", "fontTools.varLib.instancer"];

mkdirSync(outDir, { recursive: true });

for (const n of readdirSync(outDir)) {
  if (n.endsWith(".woff2")) rmSync(join(outDir, n));
}

const repo = join(web, "../..");

function deriveCjkUnicodes(cjkFiles) {
  const cps = new Set();
  for (let cp = 0x20; cp < 0x7f; cp++) cps.add(cp);
  for (const rel of cjkFiles.strict) {
    for (const ch of readFileSync(join(repo, rel), "utf8")) {
      const cp = ch.codePointAt(0);
      if (cp >= 0x20) cps.add(cp);
    }
  }
  for (const rel of cjkFiles.lenient) {
    for (const ch of readFileSync(join(repo, rel), "utf8")) {
      const cp = ch.codePointAt(0);
      if (cp >= 0x2e80 || (cp >= 0x2000 && cp <= 0x206f) || (cp >= 0xa0 && cp <= 0xff)) cps.add(cp);
    }
  }
  return [...cps]
    .sort((a, b) => a - b)
    .map((cp) => cp.toString(16).toUpperCase().padStart(4, "0"))
    .join("\n");
}

function ensureDownloaded(family, src) {
  if (existsSync(src)) return;
  console.log(`fetching ${family.download.url}`);
  execFileSync("curl", ["-sfLo", src, family.download.url], { stdio: ["ignore", "inherit", "inherit"] });
  const got = createHash("sha256").update(readFileSync(src)).digest("hex");
  if (got !== family.download.sha256) {
    rmSync(src, { force: true });
    console.error(`${src}: sha256 ${got}, pinned ${family.download.sha256}`);
    process.exit(2);
  }
}

const built = [];
for (const family of FAMILIES) {
  for (const face of family.faces) {
    const src = join(srcDir, face.src);
    if (!existsSync(src) && family.download) ensureDownloaded(family, src);
    if (!existsSync(src)) {
      console.error(`missing ${src}`);
      process.exit(2);
    }
    const base = face.out ?? basename(face.src, ".ttf");
    const subTtf = join(outDir, `${base}.subset.tmp.ttf`);
    let input = src;
    let pinnedTmp = null;
    if (family.pinAxes) {
      pinnedTmp = join(outDir, `${base}.pinned.tmp.ttf`);
      execFileSync(
        "python3",
        [...INSTANCER, src, ...Object.entries(family.pinAxes).map(([a, v]) => `${a}=${v}`), "-o", pinnedTmp, "-q"],
        { stdio: ["ignore", "inherit", "inherit"] },
      );
      input = pinnedTmp;
    }
    const args = [...SUBSET.pre, input, `--output-file=${subTtf}`];
    let unicodesTmp = null;
    if (family.cjkFiles) {
      unicodesTmp = join(outDir, `${base}.unicodes.tmp.txt`);
      writeFileSync(unicodesTmp, deriveCjkUnicodes(family.cjkFiles));
      args.push(`--unicodes-file=${unicodesTmp}`);
    } else {
      args.push(`--unicodes=${family.unicodes ?? UNICODES}`);
    }
    if (family.layoutFeatures != null) args.push(`--layout-features=${family.layoutFeatures}`);
    if (family.extraSubsetArgs) args.push(...family.extraSubsetArgs);
    execFileSync(SUBSET.cmd, args, { stdio: ["ignore", "inherit", "inherit"] });
    if (unicodesTmp) rmSync(unicodesTmp, { force: true });
    execFileSync("woff2_compress", [subTtf], { stdio: ["ignore", "inherit", "inherit"] });
    const woff2Tmp = subTtf.replace(/\.ttf$/, ".woff2");
    const bytes = readFileSync(woff2Tmp);
    const hash = createHash("sha256").update(bytes).digest("hex").slice(0, 8);
    const name = `${base}-${hash}.woff2`;
    writeFileSync(join(outDir, name), bytes);
    rmSync(subTtf, { force: true });
    rmSync(woff2Tmp, { force: true });
    if (pinnedTmp) rmSync(pinnedTmp, { force: true });
    built.push({ family, face, style: face.style, name, bytes: bytes.length, from: readFileSync(src).length });
  }
}

const cssPath = join(web, "public/fonts.css");
writeFileSync(
  cssPath,
  `/* GENERATED by scripts/subset-fonts.mjs — do not edit.
   Lives in public/ and uses RELATIVE urls: Vite does not rebase absolute
   url("/fonts/…") in bundled CSS, so under a subpath host (GitHub Pages) those
   would 404. Relative resolves against this file, so any base works.

   font-display: swap, not block. These faces are render-blocking, and with
   "block" the boot splash — whose whole job is to say "we are working on it" —
   painted nothing until the font arrived. The splash now asks for a system
   serif outright, so nothing swaps under the reader there; UI chrome swaps once,
   early. The reader itself is a canvas painted after document.fonts.load
   resolves, so it never renders in a fallback face.

   Every bundled family is declared; a browser downloads only the ones a
   selected face actually names, so the reader who keeps the default pays for
   one family. */
${built
  .map(
    (f) => `@font-face {
  font-family: "${f.family.css}";
  src: url("./fonts/${f.name}") format("woff2");
  font-weight: ${f.face.weight ?? "400 700"};
  font-style: ${f.style};
  font-display: swap;
}`,
  )
  .join("\n")}
`,
);

const byToken = new Map();
for (const f of built) {
  const e =
    byToken.get(f.family.token) ??
    {
      css: f.family.css,
      fallback: f.family.fallback,
      scale: f.family.scale ?? 1,
      script: f.family.script,
      files: {},
    };
  if (!f.face.chromeOnly) e.files[f.style] = `fonts/${f.name}`;
  byToken.set(f.family.token, e);
}

const tsPath = join(web, "src/engine/fonts.generated.ts");
writeFileSync(
  tsPath,
  `export type FontFiles = { readonly normal: string; readonly italic?: string };

export const FONT_FILES: Readonly<Record<string, FontFiles>> = {
${[...byToken]
  .map(
    ([token, e]) =>
      `  "${token}": { normal: "${e.files.normal}"${e.files.italic ? `, italic: "${e.files.italic}"` : ""} },`,
  )
  .join("\n")}
};

export const FONT_CSS_FAMILY: Readonly<Record<string, string>> = {
${[...byToken].map(([token, e]) => `  "${token}": ${JSON.stringify(e.css)},`).join("\n")}
};

export const DEFAULT_FONT = ${JSON.stringify(DEFAULT_TOKEN)};

export const FONT_FALLBACK: Readonly<Record<string, string>> = {
${[...byToken]
  .map(
    ([token, e]) =>
      `  "${token}": ${JSON.stringify(
        e.script !== "latin" ? e.fallback : `${SCRIPT_FALLBACK_CSS}, ${e.fallback}`,
      )},`,
  )
  .join("\n")}
};

export const FONT_SCRIPT: Readonly<Record<string, string>> = {
${[...byToken].map(([token, e]) => `  "${token}": ${JSON.stringify(e.script)},`).join("\n")}
};

export const SCRIPT_FACE: Readonly<Record<string, string>> = {
  latin: ${JSON.stringify(DEFAULT_TOKEN)},
${[...byToken]
  .filter(([, e]) => e.script !== "latin")
  .map(([token, e]) => `  ${JSON.stringify(e.script)}: ${JSON.stringify(token)},`)
  .join("\n")}
};

export const SCRIPT_FALLBACK_FILES: readonly string[] = ${JSON.stringify(
  built.filter((f) => f.family.script !== "latin" && !f.face.chromeOnly).map((f) => `fonts/${f.name}`),
)};

export const SCRIPT_FALLBACK_BY_TOKEN: Readonly<Record<string, readonly string[]>> = {
${SCRIPT_FALLBACK_TOKENS.map(
  (t) =>
    `  ${JSON.stringify(t)}: ${JSON.stringify(
      built.filter((f) => f.family.token === t && !f.face.chromeOnly).map((f) => `fonts/${f.name}`),
    )},`,
).join("\n")}
};

export const FONT_SCALE: Readonly<Record<string, number>> = {
${[...byToken].map(([token, e]) => `  "${token}": ${e.scale ?? 1},`).join("\n")}
};

export const FONT_ALL_FILES: readonly string[] = [
${built.map((f) => `  "fonts/${f.name}",`).join("\n")}
];
`,
);

const kb = (n) => (n / 1024).toFixed(0);
for (const f of built) console.log(`  ${f.name}  ${kb(f.from)} KB TTF -> ${kb(f.bytes)} KB woff2`);
for (const [token, e] of byToken) {
  const fam = built.filter((f) => f.family.token === token);
  const to = fam.reduce((s, f) => s + f.bytes, 0);
  console.log(`${token}: ${fam.length} face(s), ${kb(to)} KB woff2 — "${e.css}"`);
}
const totalFrom = built.reduce((s, f) => s + f.from, 0);
const totalTo = built.reduce((s, f) => s + f.bytes, 0);
console.log(
  `fonts: ${kb(totalFrom)} KB -> ${kb(totalTo)} KB woff2 ` +
    `(${(100 - (totalTo / totalFrom) * 100).toFixed(0)}% off, ${built.length} faces across ${byToken.size} families)`,
);
