import { readFileSync, readdirSync, statSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join, relative } from "node:path";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const WEB = join(root, "apps/web/src");

const words = (s) => s.replace(/\$\{[^}]*\}|\$\w+/g, "");
const NOT_WORDS = (s) => /^[^\p{L}]*$/u.test(words(s));

const NAMES = new Set(["Plumbline", "KJV", "AKJV", "QR", "OK", "Aa", "plumblinebible.org", "OSIS"]);

const LABEL_PROPS = ["label", "desc", "hint", "placeholder", "heading", "caption", "tooltip"];

const SPEAKING_ATTRS = ["aria-label", "placeholder", "title", "alt", "aria-valuetext", "aria-description"];

const files = [];
(function walk(dir) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) walk(p);
    else if (name.endsWith(".svelte")) files.push(p);
  }
})(WEB);

const findings = [];

const EN = JSON.parse(readFileSync(join(root, "crates/core/src/i18n/en.json"), "utf8"));
const unknown = [];

const sources = [...files];
(function walkTs(dir) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) walkTs(p);
    else if (name.endsWith(".ts") && !name.endsWith(".generated.ts")) sources.push(p);
  }
})(WEB);

for (const file of sources) {
  const src = readFileSync(file, "utf8");
  const re = /\bt\(\s*"([^"]+)"/g;
  let m;
  while ((m = re.exec(src))) {
    if (!(m[1] in EN)) unknown.push({ file, id: m[1], line: src.slice(0, m.index).split("\n").length });
  }
}

for (const file of files) {
  const src = readFileSync(file, "utf8");
  const lines = src.split("\n");
  const styleAt = src.lastIndexOf("\n<style");
  const scriptEnd = src.lastIndexOf("</script>");

  const blocked = new Set();
  let inBlock = false;
  lines.forEach((l, i) => {
    if (/i18n-ignore-end/.test(l)) inBlock = false;
    else if (/i18n-ignore-start/.test(l)) inBlock = true;
    else if (inBlock) blocked.add(i);
  });

  const exempt = (lineIdx) => {
    if (blocked.has(lineIdx)) return true;
    for (let i = lineIdx; i >= 0 && i >= lineIdx - 2; i--) {
      if (/i18n-ignore(?!-)/.test(lines[i])) return true;
    }
    return false;
  };

  const markupFrom = scriptEnd < 0 ? 0 : scriptEnd + "</script>".length;
  const markupTo = styleAt < 0 ? src.length : styleAt;
  const stripped = src
    .slice(markupFrom, markupTo)
    .replace(/<!--[\s\S]*?-->/g, (s) => s.replace(/[^\n]/g, " "));

  for (const attr of SPEAKING_ATTRS) {
    const re = new RegExp(`\\b${attr}="([^"{}]*)"`, "g");
    let m;
    while ((m = re.exec(stripped))) {
      const value = m[1].trim();
      if (!value || NOT_WORDS(value) || NAMES.has(value)) continue;
      const line = src.slice(0, markupFrom + m.index).split("\n").length - 1;
      if (exempt(line)) continue;
      findings.push({ file, line: line + 1, what: `${attr}="${value}"` });
    }
  }

  const script = scriptEnd < 0 ? "" : src.slice(0, scriptEnd);
  for (const prop of LABEL_PROPS) {
    const re = new RegExp(`\\b${prop}\\s*:\\s*"([^"]*)"`, "g");
    let hit;
    while ((hit = re.exec(script))) {
      const value = hit[1].trim();
      if (!value || NOT_WORDS(value) || NAMES.has(value)) continue;
      const line = script.slice(0, hit.index).split("\n").length - 1;
      if (exempt(line)) continue;
      findings.push({ file, line: line + 1, what: `${prop}: "${value}"` });
    }
  }

  if (/\bt\(\s*"/.test(src)) {
    const shadows = [
      /\{#each\s+[^}]*\bas\s+t\b/g,
      /\bconst\s+t\s*=/g,
      /\blet\s+t\s*=/g,
      /\{#snippet\s+\w+\(\s*t\b/g,
    ];
    for (const re of shadows) {
      re.lastIndex = 0;
      let hit;
      while ((hit = re.exec(src))) {
        const line = src.slice(0, hit.index).split("\n").length - 1;
        if (exempt(line)) continue;
        findings.push({
          file,
          line: line + 1,
          what: `\`${hit[0].trim()}\` shadows the catalogue lookup t() — rename the binding`,
        });
      }
    }
  }

  const nodes = /(^|>)([^<>{}]+)(?=<)/g;
  let m;
  while ((m = nodes.exec(stripped))) {
    const text = m[2].replace(/\s+/g, " ").trim();
    if (!text || NOT_WORDS(text) || NAMES.has(text)) continue;
    const line = src.slice(0, markupFrom + m.index).split("\n").length - 1;
    if (exempt(line)) continue;
    findings.push({ file, line: line + 2, what: text.slice(0, 60) });
  }
}

const seen = new Set();
const unique = findings.filter((f) => {
  const k = `${f.file}:${f.line}:${f.what}`;
  if (seen.has(k)) return false;
  seen.add(k);
  return true;
});
findings.length = 0;
findings.push(...unique);

if (unknown.length) {
  console.error(`\ni18n: ${unknown.length} id${unknown.length === 1 ? "" : "s"} the catalogue does not define.\n`);
  for (const u of unknown) console.error(`  ${relative(root, u.file)}:${u.line}  t("${u.id}")`);
  console.error(`\nEach would render as its own id on screen. Define it in crates/core/src/i18n/en.json.\n`);
  process.exit(1);
}

if (findings.length) {
  console.error(`\ni18n: ${findings.length} user-visible string${findings.length === 1 ? "" : "s"} outside the catalogue.\n`);
  for (const f of findings) {
    console.error(`  ${relative(root, f.file)}:${f.line}  ${f.what}`);
  }
  console.error(
    `\nAdd the string to crates/core/src/i18n/en.json and render it with t("id").\n` +
      `If it genuinely is not copy — a name, a symbol, a developer-only diagnostic —\n` +
      `put "i18n-ignore: <why>" in a comment on the line above it.\n`,
  );
  process.exit(1);
}

console.log(`i18n: ${files.length} components, no stray user-visible strings, every id defined.`);
