#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";

const repo = dirname(dirname(fileURLToPath(import.meta.url)));
const outRoot = join(repo, "apps/web/public/pack");
const STOCK = join(repo, "stock");

const STAGE = {
  "data/kjv.jsonl.idxcache": "text",
  "data/devotional.json": "text",
};

const SEED_ONCE_DIRS = new Set(["threads", "tags", "weaves", "prayers", "memory"]);

const AKJV_TEXT = "akjv.jsonl";
const AKJV_PACKED = "akjv.akjvb";

const KJV_TEXT = "kjv.jsonl";

const TABLES = JSON.parse(
  execFileSync("cargo", ["run", "--release", "--locked", "-q", "-p", "plumbline-hydrate", "--", "languages"], {
    cwd: repo,
    encoding: "utf8",
  }),
);
const REGISTRY = TABLES.languages;
const BASE_LANG = REGISTRY.find((l) => l.code === "en");
const EXTRA_LANGS = [...REGISTRY.filter((l) => l.code !== BASE_LANG.code && l.corpus), ...(TABLES.originals ?? [])];
const LANG_FILES = new Set(EXTRA_LANGS.map((l) => l.corpus));
const ALIGNED = (TABLES.originals ?? []).flatMap((o) => (o.alignments ?? []).map((file) => ({ file, role: o.alignmentRole })));
const ALIGNMENT_FILES = new Set(ALIGNED.map((a) => a.file));

const DATA_EXTS = new Set(["json", "jsonl", "akjvb"]);

const SOURCES = [
  [
    join(repo, "data"),
    "data",
    (n) =>
      DATA_EXTS.has(n.split(".").pop()) &&
      !n.endsWith(".idxcache") &&
      n !== KJV_TEXT &&
      !LANG_FILES.has(n) &&
      !ALIGNMENT_FILES.has(n) &&
      n !== AKJV_TEXT &&
      n !== AKJV_PACKED,
    false,
  ],
  [join(STOCK, "threads"), "threads", () => true, true],
  [join(STOCK, "tags"), "tags", () => true, true],
  [join(STOCK, "weaves"), "weaves", () => true, true],
  [join(STOCK, "prayers"), "prayers", () => true, true],
  [join(STOCK, "memory"), "memory", () => true, true],
];

rmSync(outRoot, { recursive: true, force: true });
const files = [];
const hash = createHash("sha256");

function fold(dir, name, raw) {
  hash.update(`${dir.length}:${dir}${name.length}:${name}${raw.length}:`).update(raw);
}

const contentHash = (raw) => createHash("sha256").update(raw).digest("hex").slice(0, 16);

function emit(dir, name, raw, { stage, seedOnce = false, role } = {}) {
  const gz = gzipSync(raw, { level: 9 });
  mkdirSync(join(outRoot, dir), { recursive: true });
  writeFileSync(join(outRoot, dir, `${name}.gz`), gz);
  fold(dir, name, raw);
  const path = `${dir}/${name}`;
  const entry = {
    path,
    bytes: raw.length,
    gzBytes: gz.length,
    hash: contentHash(raw),
    stage: stage ?? STAGE[path] ?? "study",
  };
  if (seedOnce) entry.seedOnce = true;
  if (role) entry.role = role;
  files.push(entry);
  return entry;
}

for (const [src, dir, keep, seedOnce] of SOURCES) {
  if (!existsSync(src)) continue;
  const names = readdirSync(src, { withFileTypes: true })
    .filter((d) => d.isFile() && keep(d.name))
    .map((d) => d.name)
    .sort();
  for (const name of names) {
    const stage = seedOnce || SEED_ONCE_DIRS.has(dir) ? "text" : undefined;
    emit(dir, name, readFileSync(join(src, name)), { stage, seedOnce });
  }
}
const cacheTmp = join(tmpdir(), `plumbline-idxcache-${process.pid}`);
execFileSync(
  "cargo",
  ["run", "--release", "--locked", "-q", "-p", "plumbline-hydrate", "--", "web-cache",
   "--data", join(repo, "data/kjv.jsonl"), "--out", cacheTmp],
  { cwd: repo, stdio: ["ignore", "inherit", "inherit"] },
);
const cacheRaw = readFileSync(cacheTmp);
rmSync(cacheTmp, { force: true });
emit("data", "kjv.jsonl.idxcache", cacheRaw, { stage: "text", role: BASE_LANG.corpusRole });

for (const lang of EXTRA_LANGS) {
  const src = join(repo, "data", lang.corpus);
  if (!existsSync(src)) continue;
  const tmp = join(tmpdir(), `plumbline-idxcache-${lang.code}-${process.pid}`);
  execFileSync(
    "cargo",
    ["run", "--release", "--locked", "-q", "-p", "plumbline-hydrate", "--", "web-cache",
     "--data", src, "--out", tmp],
    { cwd: repo, stdio: ["ignore", "inherit", "inherit"] },
  );
  const raw = readFileSync(tmp);
  rmSync(tmp, { force: true });
  emit("data", lang.corpusCache, raw, { stage: "corpus", role: lang.corpusRole });
}

for (const aligned of ALIGNED) {
  const src = join(repo, "data", aligned.file);
  if (!existsSync(src)) continue;
  emit("data", aligned.file, readFileSync(src), { stage: "corpus", role: aligned.role });
}

const suggestedDir = join(STOCK, "weaves", "suggested");
if (existsSync(suggestedDir)) {
  const bundle = {};
  for (const name of readdirSync(suggestedDir).filter((n) => n.endsWith(".json")).sort()) {
    bundle[name] = readFileSync(join(suggestedDir, name), "utf8");
  }
  emit("weaves", "suggested.bundle.json", Buffer.from(JSON.stringify(bundle)), {
    stage: "optional",
    role: "suggestedWeaves",
  });
}

const akjvTmp = join(tmpdir(), `plumbline-akjvb-${process.pid}`);
execFileSync(
  "cargo",
  ["run", "--release", "--locked", "-q", "-p", "plumbline-hydrate", "--", "akjvb",
   "--from", join(repo, "data", AKJV_TEXT), "--out", akjvTmp],
  { cwd: repo, stdio: ["ignore", "inherit", "inherit"] },
);
const akjvRaw = readFileSync(akjvTmp);
rmSync(akjvTmp, { force: true });
emit("data", AKJV_PACKED, akjvRaw);

files.sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0));
const manifest = {
  formatVersion: 2,
  version: hash.digest("hex").slice(0, 16),
  files,
};
writeFileSync(join(outRoot, "manifest.json"), JSON.stringify(manifest, null, 2));
const mb = (n) => (n / 1048576).toFixed(1);
const total = files.reduce((s, f) => s + f.bytes, 0);
const totalGz = files.reduce((s, f) => s + f.gzBytes, 0);
const byStage = (st) => files.filter((f) => f.stage === st);
const stageLine = ["text", "study", "corpus", "optional"]
  .map((st) => `${st} ${byStage(st).length}/${mb(byStage(st).reduce((s, f) => s + f.gzBytes, 0))}MB`)
  .join(", ");
console.log(`pack ${manifest.version}: ${files.length} files, ${mb(total)}MB raw -> ${mb(totalGz)}MB gzipped`);
console.log(`  stages: ${stageLine}`);
