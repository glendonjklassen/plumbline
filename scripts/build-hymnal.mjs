#!/usr/bin/env node
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const repo = dirname(dirname(fileURLToPath(import.meta.url)));
const src = join(repo, "data-prep/hymnal");
const out = join(repo, "data/hymnal.json");
const checkOnly = process.argv.includes("--check");

const QUALITIES = [
  "mmaj7", "7sus4", "add11", "add13", "m7b5", "maj7", "dim7", "aug7", "sus2", "sus4",
  "add9", "add2", "maj", "min", "dim", "aug", "m7", "11", "13", "m", "6", "7", "9",
];

function parseRoot(s) {
  if (!/^[A-G]/.test(s)) return null;
  let rest = s.slice(1);
  if (rest[0] === "#" || rest[0] === "b") rest = rest.slice(1);
  return rest;
}

function validQuality(q) {
  outer: while (q.length) {
    for (const t of QUALITIES) {
      if (q.startsWith(t)) {
        q = q.slice(t.length);
        continue outer;
      }
    }
    return false;
  }
  return true;
}

function isChord(s) {
  const rest = parseRoot(s);
  if (rest === null) return false;
  const slash = rest.indexOf("/");
  const quality = slash < 0 ? rest : rest.slice(0, slash);
  const bass = slash < 0 ? null : rest.slice(slash + 1);
  if (!validQuality(quality)) return false;
  return bass === null ? true : parseRoot(bass) === "";
}

const problems = [];
const warnings = [];
const hymns = [];
const seenIds = new Set();
const seenNumbers = new Map();

const names = readdirSync(src)
  .filter((n) => n.endsWith(".json") && n !== "WORKLIST.json")
  .sort();

for (const name of names) {
  const where = `hymnal/${name}`;
  let doc;
  try {
    doc = JSON.parse(readFileSync(join(src, name), "utf8"));
  } catch (e) {
    problems.push(`${where}: not valid JSON — ${e.message}`);
    continue;
  }
  for (const field of ["id", "number", "tune", "meter", "key", "texts"]) {
    if (doc[field] === undefined || doc[field] === null) problems.push(`${where}: missing "${field}"`);
  }
  if (problems.length && doc.id === undefined) continue;

  if (seenIds.has(doc.id)) problems.push(`${where}: duplicate id "${doc.id}"`);
  seenIds.add(doc.id);
  if (seenNumbers.has(doc.number))
    problems.push(`${where}: number ${doc.number} already used by ${seenNumbers.get(doc.number)}`);
  seenNumbers.set(doc.number, doc.id);
  if (!isChord(doc.key) && !/^[A-G](#|b)?m?$/.test(doc.key ?? ""))
    problems.push(`${where}: key "${doc.key}" is not a key`);

  const texts = [];
  if (!Array.isArray(doc.texts)) problems.push(`${where}: "texts" is not a list`);
  for (const t of Array.isArray(doc.texts) ? doc.texts : []) {
    const lang = t?.lang;
    if (typeof lang !== "string" || !lang) {
      problems.push(`${where}: a text has no "lang"`);
      continue;
    }
    if (texts.some((x) => x.lang === lang)) {
      problems.push(`${where}: ${lang} appears twice`);
      continue;
    }
    if (!t.title) problems.push(`${where}: ${lang} has no title`);
    if (!t.author) problems.push(`${where}: ${lang} has no author`);
    if (!Array.isArray(t.stanzas) || t.stanzas.length === 0) {
      problems.push(`${where}: ${lang} has no stanzas`);
      continue;
    }
    const bodies = [...t.stanzas, ...(t.chorus ? [t.chorus] : [])];
    for (const body of bodies) {
      if (typeof body !== "string") {
        problems.push(`${where}: ${lang} has a non-string stanza`);
        continue;
      }
      for (const m of body.matchAll(/\[([^\]]*)\]/g)) {
        if (!isChord(m[1])) problems.push(`${where}: ${lang} has "[${m[1]}]", which is not a chord`);
      }
      if (body.includes("’")) {
        problems.push(`${where}: ${lang} uses a curly apostrophe (’) — FORMAT.md requires '`);
      }
    }
    const anyChords = bodies.some((b) => typeof b === "string" && /\[/.test(b));
    if (anyChords && !/\[/.test(t.stanzas[0])) warnings.push(`${where}: ${lang} stanza 1 has no chords`);
    if (!anyChords) warnings.push(`${where}: ${lang} has no chords at all`);

    texts.push({
      lang,
      title: t.title,
      author: t.author,
      translator: t.translator ?? null,
      year: t.year ?? null,
      stanzas: t.stanzas,
      chorus: t.chorus ?? null,
    });
  }
  if (texts.length === 0) problems.push(`${where}: no language ships`);

  hymns.push({
    id: doc.id,
    number: doc.number,
    tune: doc.tune,
    meter: doc.meter,
    key: doc.key,
    texts,
  });
}

hymns.sort((a, b) => a.number - b.number);

for (const w of warnings) console.warn(`  warn: ${w}`);
if (problems.length) {
  for (const p of problems) console.error(`  ERROR: ${p}`);
  console.error(`\nhymnal: ${problems.length} problem(s); refusing to write.`);
  process.exit(1);
}

const worklistPath = join(src, "WORKLIST.json");
if (existsSync(worklistPath)) {
  const wanted = JSON.parse(readFileSync(worklistPath, "utf8")).hymns ?? [];
  const missing = wanted.filter((w) => !seenIds.has(w.id));
  if (missing.length)
    console.warn(`  warn: ${missing.length} hymn(s) in the work list have no file: ${missing.map((m) => m.id).join(", ")}`);
}

const langs = {};
for (const h of hymns) for (const t of h.texts) langs[t.lang] = (langs[t.lang] ?? 0) + 1;
const body = JSON.stringify({ format: "hymnal-v2", hymns });
const summary = `${hymns.length} hymns (${Object.entries(langs).map(([l, n]) => `${l} ${n}`).join(", ")}), ${(body.length / 1024).toFixed(0)} KB`;

if (checkOnly) {
  console.log(`hymnal ok: ${summary} (not written)`);
} else {
  writeFileSync(out, body);
  console.log(`hymnal ok: ${summary} → data/hymnal.json`);
}
