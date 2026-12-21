#!/usr/bin/env node

import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const repo = dirname(dirname(fileURLToPath(import.meta.url)));
const arg = (name, fallback) => {
  const i = process.argv.indexOf(name);
  return i >= 0 && process.argv[i + 1] ? process.argv[i + 1] : fallback;
};
const akjvPath = arg("--akjv", null);
const outPath = arg("--out", join(repo, "data/akjv.jsonl"));
if (!akjvPath) {
  console.error("need --akjv <AKJV.json> (scrollmapper/bible_databases formats/json/AKJV.json)");
  process.exit(2);
}

const clean = (t) => t.replace(/¶/g, " ");

const norm = (w) => w.toLowerCase().replace(/[^a-z0-9]/g, "");
const surface = (w) => w.replace(/^[^\p{L}\p{N}]+/u, "").replace(/[^\p{L}\p{N}]+$/u, "");
const phrase = (ws) => {
  const kept = ws.filter((w) => surface(w));
  if (!kept.length) return "";
  const joined = kept.join(" ");
  return joined.replace(/^[^\p{L}\p{N}]+/u, "").replace(/[^\p{L}\p{N}]+$/u, "");
};

const kjvLines = readFileSync(join(repo, "data/kjv.jsonl"), "utf8").split("\n").filter(Boolean);
const kjvHeader = JSON.parse(kjvLines[0]);
const kjvVerses = kjvLines.slice(1).map((l) => JSON.parse(l));

const akjv = JSON.parse(readFileSync(akjvPath, "utf8"));
const kjvBookOrder = [];
for (const v of kjvVerses) if (kjvBookOrder.at(-1) !== v.b) kjvBookOrder.push(v.b);
if (kjvBookOrder.length !== akjv.books.length) {
  console.error(`book count differs: KJV ${kjvBookOrder.length}, AKJV ${akjv.books.length}`);
  process.exit(1);
}
const akjvText = new Map();
akjv.books.forEach((b, i) => {
  const id = kjvBookOrder[i];
  for (const c of b.chapters) {
    for (const v of c.verses) akjvText.set(`${id} ${c.chapter}:${v.verse}`, v.text);
  }
});

function lcsPairs(a, b) {
  const n = a.length;
  const m = b.length;
  const dp = Array.from({ length: n + 1 }, () => new Uint16Array(m + 1));
  for (let i = n - 1; i >= 0; i--) {
    for (let j = m - 1; j >= 0; j--) {
      dp[i][j] = a[i] === b[j] ? dp[i + 1][j + 1] + 1 : Math.max(dp[i + 1][j], dp[i][j + 1]);
    }
  }
  const pairs = [];
  let i = 0;
  let j = 0;
  while (i < n && j < m) {
    if (a[i] === b[j]) {
      pairs.push([i, j]);
      i++;
      j++;
    } else if (dp[i + 1][j] >= dp[i][j + 1]) i++;
    else j++;
  }
  return pairs;
}

function deltaFor(kjvWords, akjvWords) {
  const pairs = lcsPairs(kjvWords.map(norm), akjvWords.map(norm));
  const out = [];
  let i = 0;
  let j = 0;
  const emit = (i0, i1, j0, j1) => {
    if (i0 === i1 && j0 === j1) return;
    const text = phrase(akjvWords.slice(j0, j1));
    if (i0 === i1) {
      if (!text) return;
      const at = i0 > 0 ? i0 - 1 : 0;
      const host = surface(kjvWords[at] ?? "");
      const merged = i0 > 0 ? `${host} ${text}` : `${text} ${host}`;
      const prev = out.at(-1);
      if (prev && prev[1] === at) prev[2] = `${prev[2]} ${text}`.trim();
      else out.push([at, at, merged.trim()]);
      return;
    }
    const wasNorm = kjvWords.slice(i0, i1).map(norm).join(" ");
    if (wasNorm === akjvWords.slice(j0, j1).map(norm).join(" ")) return;
    out.push([i0, i1 - 1, text]);
  };
  for (const [pi, pj] of pairs) {
    emit(i, pi, j, pj);
    i = pi + 1;
    j = pj + 1;
  }
  emit(i, kjvWords.length, j, akjvWords.length);
  return out;
}

const lines = [];
let missing = 0;
let totalTokens = 0;
let changedTokens = 0;
let versesWithDelta = 0;
const sample = [];

for (const v of kjvVerses) {
  const key = `${v.b} ${v.c}:${v.v}`;
  const text = akjvText.get(key);
  const kjvWords = v.t.map((t) => t[1]);
  totalTokens += kjvWords.length;
  if (text === undefined) {
    missing++;
    continue;
  }
  const akjvWords = clean(text).split(/\s+/).filter(Boolean);
  const d = deltaFor(kjvWords, akjvWords);
  if (!d.length) continue;
  versesWithDelta++;
  for (const [s, e] of d) changedTokens += e - s + 1;
  lines.push(JSON.stringify({ b: v.b, c: v.c, v: v.v, d }));
  if (sample.length < 6 && d.length) sample.push({ key, d, kjv: kjvWords });
}

const header = {
  format: "overlay-akjv-v1",
  source: "American King James Version (Michael Peter Engelbrite, 1999) — public domain",
  tokenization: kjvHeader.tokenization,
  verses: versesWithDelta,
};
writeFileSync(outPath, [JSON.stringify(header), ...lines].join("\n") + "\n");

const pct = (a, b) => ((a / b) * 100).toFixed(1);
console.log(`wrote ${outPath}`);
console.log(`  verses with a re-rendering: ${versesWithDelta} / ${kjvVerses.length} (${pct(versesWithDelta, kjvVerses.length)}%)`);
console.log(`  KJV tokens re-rendered:     ${changedTokens} / ${totalTokens} (${pct(changedTokens, totalTokens)}%)`);
if (missing) console.log(`  verses with no AKJV text:   ${missing}`);
console.log("\n  samples:");
for (const s of sample) {
  for (const [a, b, t] of s.d) {
    const was = s.kjv.slice(a, b + 1).join(" ");
    console.log(`    ${s.key.padEnd(12)} "${was}" -> "${t}"`);
  }
}
