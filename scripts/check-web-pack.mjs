#!/usr/bin/env node

import { createHash } from "node:crypto";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join, dirname, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { gunzipSync } from "node:zlib";

const repo = dirname(dirname(fileURLToPath(import.meta.url)));
const packRoot = join(repo, "apps/web/public/pack");
const manifestPath = join(packRoot, "manifest.json");

const ROLE_OK = /^(corpusCache|suggestedWeaves|corpus:[a-z]{2,3}|align:[a-z]{2,3})$/;
const STAGES = new Set(["text", "study", "corpus", "optional"]);
const SEED_DIRS = new Set(["threads", "tags", "weaves", "prayers", "memory"]);
const problems = [];
const fail = (msg) => problems.push(msg);

if (!existsSync(manifestPath)) {
  console.error(`no pack at ${relative(repo, manifestPath)} — run \`npm run pack:data\` first`);
  process.exit(2);
}
const manifest = JSON.parse(readFileSync(manifestPath, "utf8"));

if (manifest.formatVersion !== 2) {
  fail(`formatVersion is ${JSON.stringify(manifest.formatVersion)}, expected 2`);
}
if (!/^[0-9a-f]{16}$/.test(manifest.version ?? "")) {
  fail(`version ${JSON.stringify(manifest.version)} is not 16 hex chars`);
}
if (!Array.isArray(manifest.files) || manifest.files.length === 0) {
  console.error("manifest.files is missing or empty");
  process.exit(2);
}

const seen = new Set();
for (const f of manifest.files) {
  const at = `${f.path ?? "<no path>"}`;
  if (typeof f.path !== "string" || !f.path.includes("/")) fail(`${at}: path is not a dir/name string`);
  if (seen.has(f.path)) fail(`${at}: duplicate entry`);
  seen.add(f.path);
  if (!Number.isInteger(f.bytes) || f.bytes < 0) fail(`${at}: bytes is not a non-negative integer`);
  if (!Number.isInteger(f.gzBytes) || f.gzBytes < 0) fail(`${at}: gzBytes is not a non-negative integer`);
  if (!/^[0-9a-f]{16}$/.test(f.hash ?? "")) fail(`${at}: hash ${JSON.stringify(f.hash)} is not 16 hex chars`);
  if (!STAGES.has(f.stage)) fail(`${at}: stage ${JSON.stringify(f.stage)} not in {${[...STAGES]}}`);
  if (f.seedOnce !== undefined && f.seedOnce !== true) fail(`${at}: seedOnce must be true or absent`);
  if (f.seedOnce && !SEED_DIRS.has(f.path.split("/")[0])) {
    fail(`${at}: seedOnce outside the stock dirs {${[...SEED_DIRS]}} — it would be treated as user-authored`);
  }
  if (f.role !== undefined && !ROLE_OK.test(f.role)) {
    fail(`${at}: unknown role ${JSON.stringify(f.role)}`);
  }
  for (const dead of ["stock", "rnd", "cache"]) {
    if (dead in f) fail(`${at}: carries retired v1 flag \`${dead}\` — use stage/seedOnce/role`);
  }
}

const byRole = new Map();
for (const f of manifest.files) {
  if (f.role && f.role.startsWith("corpus:")) {
    byRole.set(f.role, [...(byRole.get(f.role) ?? []), f]);
  }
}

const roles = manifest.files.filter((f) => f.role === "corpusCache");
if (roles.length !== 1) {
  fail(`expected exactly one role:"corpusCache" entry, found ${roles.length} — the fast open keys off it`);
} else if (roles[0].stage !== "text") {
  fail(`the corpusCache is stage ${roles[0].stage}; it must be "text" or the reader waits for it`);
}

for (const [role, entries] of byRole) {
  const code = role.slice(role.indexOf(":") + 1);
  if (entries.length > 1) {
    fail(`expected at most one role:"${role}" entry, found ${entries.length}`);
    continue;
  }
  if (entries[0].stage !== "corpus") {
    fail(
      `the ${code} corpus is stage ${entries[0].stage}; it must be "corpus" — on "optional" an ${code} device opens the English KJV, on "text" every reader waits for a Bible they did not open`,
    );
  }
}

for (const f of manifest.files.filter((f) => f.role && f.role.startsWith("align:"))) {
  if (f.stage !== "corpus") {
    fail(`${f.path} is stage ${f.stage}; an alignment must be "corpus", fetched with the text it joins`);
  }
  if (!byRole.has(`corpus:${f.role.slice(f.role.indexOf(":") + 1)}`)) {
    fail(`${f.path} joins a text the pack does not hold`);
  }
}

const sugg = manifest.files.filter((f) => f.role === "suggestedWeaves");
if (sugg.length > 1) {
  fail(`expected at most one role:"suggestedWeaves" entry, found ${sugg.length}`);
} else if (sugg.length === 1) {
  if (sugg[0].stage !== "optional") {
    fail(`the suggested-weave bundle is stage ${sugg[0].stage}; it must be "optional" (the reader asks for it)`);
  }
  if (sugg[0].seedOnce) {
    fail(`the suggested-weave bundle carries seedOnce — it seeds when downloaded, not at open`);
  }
}

for (const raw of ["data/kjv.jsonl", "data/luther1912.jsonl"]) {
  if (seen.has(raw)) {
    fail(`${raw} is in the pack — it is superseded by its corpus cache and is unsafe in the home`);
  }
}

for (const p of seen) {
  if (p.startsWith("data/concept-vectors.")) {
    fail(`${p} is in the pack — the concept embedding was removed 2026-07-30 and has no reader`);
  }
}

for (const st of STAGES) {
  if (st === "corpus") continue;
  if (!manifest.files.some((f) => f.stage === st)) fail(`no files in stage "${st}"`);
}

function onDisk(dir = "") {
  const here = join(packRoot, dir);
  const out = [];
  for (const d of readdirSync(here, { withFileTypes: true })) {
    if (d.isDirectory()) out.push(...onDisk(join(dir, d.name)));
    else if (d.name.endsWith(".gz")) out.push(join(dir, d.name).replace(/\.gz$/, ""));
  }
  return out;
}
const disk = new Set(onDisk());
for (const p of disk) if (!seen.has(p)) fail(`${p}: on disk but not in the manifest — nothing will fetch it`);
for (const p of seen) if (!disk.has(p)) fail(`${p}: in the manifest but not on disk — the loader will 404`);

for (const f of manifest.files) {
  const gzPath = join(packRoot, `${f.path}.gz`);
  if (!existsSync(gzPath)) continue;
  const gz = readFileSync(gzPath);
  if (gz.length !== f.gzBytes) fail(`${f.path}: gzBytes says ${f.gzBytes}, file is ${gz.length}`);
  const raw = gunzipSync(gz);
  if (raw.length !== f.bytes) fail(`${f.path}: bytes says ${f.bytes}, decompresses to ${raw.length}`);
  const got = createHash("sha256").update(raw).digest("hex").slice(0, 16);
  if (got !== f.hash) fail(`${f.path}: hash says ${f.hash}, content is ${got}`);
}

if (problems.length) {
  console.error(`pack ${manifest.version} FAILED ${problems.length} check(s):`);
  for (const p of problems) console.error(`  - ${p}`);
  process.exit(1);
}
const mb = (n) => (n / 1048576).toFixed(1);
const gzTotal = manifest.files.reduce((s, f) => s + f.gzBytes, 0);
const stages = [...STAGES]
  .map((st) => {
    const fs = manifest.files.filter((f) => f.stage === st);
    return `${st} ${fs.length}/${mb(fs.reduce((s, f) => s + f.gzBytes, 0))}MB`;
  })
  .join(", ");
console.log(
  `pack ${manifest.version} ok: ${manifest.files.length} files, ${mb(gzTotal)}MB gzipped, hashes verified`,
);
console.log(`  stages: ${stages}`);
