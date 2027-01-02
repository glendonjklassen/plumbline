import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import ts from "typescript";
import { parse as parseSvelte } from "svelte/compiler";

const repo = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const fix = process.argv.includes("--fix");
const dump = process.argv.find((a) => a.startsWith("--dump="))?.slice(7) ?? null;

const MARKDOWN = new Set([
  "BIBLIOGRAPHY.md",
  "CLAUDE.md",
  "README.md",
  "crates/ffi/README.md",
  "data-prep/README.md",
  "data-prep/hymnal/FORMAT.md",
  "docs/GUIDE.md",
  "ops/README.md",
]);

const MAX_LINES = 3000;

const DIRECTIVE = /^(\/\/\/\s*<reference\b|\/[/*]\s*(@ts-|eslint-|@vite-ignore|@__PURE__|#__PURE__|i18n-ignore)|<!--\s*(svelte-ignore\b|i18n-ignore)|#!|#cloud-config\b)/;

const SKIP = [/^data\//, /^apps\/web\/public\/(pack|fonts)\//, /^crates\/core\/src\/backup\/age-vectors\//, /^stock\//];

function tsComments(text, kind = ts.ScriptKind.TS) {
  const sf = ts.createSourceFile("x.ts", text, ts.ScriptTarget.ESNext, false, kind);
  const found = new Map();
  const take = (r) => found.set(r.pos, [r.pos, r.end]);
  const visit = (node) => {
    if (node.kind >= ts.SyntaxKind.FirstJSDocNode && node.kind <= ts.SyntaxKind.LastJSDocNode) return;
    const kids = node.getChildren(sf);
    if (kids.length === 0 || node.kind === ts.SyntaxKind.EndOfFileToken) {
      for (const r of ts.getLeadingCommentRanges(text, node.getFullStart()) ?? []) take(r);
      for (const r of ts.getTrailingCommentRanges(text, node.getEnd()) ?? []) take(r);
    }
    for (const k of kids) visit(k);
  };
  visit(sf);
  const shebang = ts.getShebang(text);
  return [...found.values()].filter(([a]) => !(shebang && a === 0));
}

function anyKeywords(text) {
  const scanner = ts.createScanner(ts.ScriptTarget.ESNext, true, ts.LanguageVariant.Standard, text);
  const lines = [];
  for (let token = scanner.scan(); token !== ts.SyntaxKind.EndOfFileToken; token = scanner.scan()) {
    if (token === ts.SyntaxKind.AnyKeyword) lines.push(text.slice(0, scanner.getTokenStart()).split("\n").length);
  }
  return lines;
}

function untyped(path, text) {
  if (!/^apps\/web\/src\//.test(path) || /\.generated\.ts$/.test(path)) return [];
  if (/\.ts$/.test(path)) return anyKeywords(text);
  if (!/\.svelte$/.test(path)) return [];
  const lines = [];
  let markup = text;
  for (const m of text.matchAll(/<script\b[^>]*>([\s\S]*?)<\/script>/g)) {
    const offset = text.slice(0, m.index + m[0].indexOf(m[1])).split("\n").length - 1;
    lines.push(...anyKeywords(m[1]).map((line) => line + offset));
    markup = markup.replace(m[0], m[0].replace(/[^\n]/g, " "));
  }
  markup.split("\n").forEach((line, i) => {
    if (/(:\s*any\b|\bas any\b|<any>)/.test(line)) lines.push(i + 1);
  });
  return lines;
}

function rustComments(text) {
  const out = [];
  const n = text.length;
  let i = 0;
  while (i < n) {
    const c = text[i];
    const d = text[i + 1];
    if (c === "/" && d === "/") {
      let j = text.indexOf("\n", i);
      if (j < 0) j = n;
      out.push([i, j]);
      i = j;
    } else if (c === "/" && d === "*") {
      let depth = 1;
      let j = i + 2;
      while (j < n && depth > 0) {
        if (text[j] === "/" && text[j + 1] === "*") {
          depth++;
          j += 2;
        } else if (text[j] === "*" && text[j + 1] === "/") {
          depth--;
          j += 2;
        } else j++;
      }
      out.push([i, j]);
      i = j;
    } else if (c === '"') {
      i = skipQuoted(text, i, '"');
    } else if ((c === "r" || (c === "b" && d === "r")) && !isWord(text[i - 1])) {
      let j = i + (c === "b" ? 2 : 1);
      let hashes = 0;
      while (text[j] === "#") {
        hashes++;
        j++;
      }
      if (text[j] === '"') {
        const close = '"' + "#".repeat(hashes);
        const end = text.indexOf(close, j + 1);
        i = end < 0 ? n : end + close.length;
      } else i++;
    } else if (c === "'") {
      if (d === "\\") {
        i = skipQuoted(text, i, "'");
      } else {
        const cp = text.codePointAt(i + 1);
        const w = cp !== undefined && cp > 0xffff ? 2 : 1;
        i = text[i + 1 + w] === "'" ? i + 2 + w : i + 1;
      }
    } else i++;
  }
  return out;
}

const isWord = (c) => c !== undefined && /[A-Za-z0-9_]/.test(c);

function skipQuoted(text, i, q) {
  let j = i + 1;
  while (j < text.length && text[j] !== q) j += text[j] === "\\" ? 2 : 1;
  return j + 1;
}

function cssComments(text, from = 0, to = text.length) {
  const out = [];
  let i = from;
  while (i < to) {
    const c = text[i];
    if (c === '"' || c === "'") i = skipQuoted(text, i, c);
    else if (c === "/" && text[i + 1] === "*") {
      let j = text.indexOf("*/", i + 2);
      j = j < 0 ? to : j + 2;
      out.push([i, j]);
      i = j;
    } else i++;
  }
  return out;
}

function pythonComments(text) {
  const out = [];
  const n = text.length;
  let i = 0;
  let depth = 0;
  const alone = (from, to) => {
    const before = text.slice(text.lastIndexOf("\n", from - 1) + 1, from);
    let end = text.indexOf("\n", to);
    if (end < 0) end = n;
    return /^\s*[rRbBuU]{0,2}$/.test(before) && /^\s*$/.test(text.slice(to, end));
  };
  while (i < n) {
    const c = text[i];
    if (c === '"' || c === "'") {
      const from = i;
      if (text.startsWith(c.repeat(3), i)) {
        let j = i + 3;
        while (j < n && !text.startsWith(c.repeat(3), j)) j += text[j] === "\\" ? 2 : 1;
        i = j + 3;
      } else {
        let j = i + 1;
        while (j < n && text[j] !== c && text[j] !== "\n") j += text[j] === "\\" ? 2 : 1;
        i = j + 1;
      }
      if (depth === 0 && alone(from, i)) out.push([from, i]);
    } else if (c === "#") {
      let j = text.indexOf("\n", i);
      if (j < 0) j = n;
      out.push([i, j]);
      i = j;
    } else {
      if (c === "(" || c === "[" || c === "{") depth++;
      else if (c === ")" || c === "]" || c === "}") depth = Math.max(0, depth - 1);
      i++;
    }
  }
  return out;
}

function hashComments(text) {
  const out = [];
  let pos = 0;
  for (const line of text.split("\n")) {
    let quote = null;
    for (let k = 0; k < line.length; k++) {
      const c = line[k];
      if (quote) {
        if (c === "\\" && quote === '"') k++;
        else if (c === quote) quote = null;
      } else if ((c === '"' || c === "'") && !isWord(line[k - 1])) quote = c;
      else if (c === "#" && (k === 0 || /\s/.test(line[k - 1]))) {
        out.push([pos + k, pos + line.length]);
        break;
      }
    }
    pos += line.length + 1;
  }
  return out;
}

function htmlComments(text) {
  const out = [];
  const blocks = [];
  for (const m of text.matchAll(/<(script|style)\b[^>]*>([\s\S]*?)<\/\1>/g)) {
    const start = m.index + m[0].indexOf(">") + 1;
    blocks.push([m[1], start, start + m[2].length]);
  }
  for (const m of text.matchAll(/<!--[\s\S]*?-->/g)) {
    if (!blocks.some(([, a, b]) => m.index >= a && m.index < b)) out.push([m.index, m.index + m[0].length]);
  }
  for (const [kind, a, b] of blocks) if (kind === "style") out.push(...cssComments(text, a, b));
  return out;
}

function svelteComments(text) {
  const ast = parseSvelte(text, { modern: true });
  const out = (ast.comments ?? []).map((c) => [c.start, c.end]);
  const walk = (node) => {
    if (!node || typeof node !== "object") return;
    if (Array.isArray(node)) return node.forEach(walk);
    if (node.type === "Comment" && typeof node.start === "number") out.push([node.start, node.end]);
    for (const k of Object.keys(node)) if (k !== "parent") walk(node[k]);
  };
  walk(ast.fragment);
  if (ast.css) out.push(...cssComments(text, ast.css.content.start, ast.css.content.end));
  return out;
}

function commentsOf(path, text) {
  if (/\.rs$/.test(path)) return rustComments(text);
  if (/\.(ts|mts)$/.test(path)) return tsComments(text, ts.ScriptKind.TS);
  if (/\.(js|mjs|cjs)$/.test(path)) return tsComments(text, ts.ScriptKind.JS);
  if (/\.svelte$/.test(path)) return svelteComments(text);
  if (/\.css$/.test(path)) return cssComments(text);
  if (/\.html$/.test(path)) return htmlComments(text);
  if (/\.py$/.test(path)) return pythonComments(text);
  if (/\.h$/.test(path)) return rustComments(text);
  if (/\.(sh|ya?ml|toml)$/.test(path) || /(^|\/)\.gitignore$/.test(path)) return hashComments(text);
  return null;
}

function strip(text, ranges) {
  ranges = [...ranges].sort((a, b) => a[0] - b[0]);
  let out = "";
  let at = 0;
  for (const [a, b] of ranges) {
    const lineStart = text.lastIndexOf("\n", a - 1) + 1;
    let lineEnd = text.indexOf("\n", b);
    if (lineEnd < 0) lineEnd = text.length;
    const before = text.slice(Math.max(lineStart, at), a);
    const after = text.slice(b, lineEnd);
    if (before.trim() === "" && after.trim() === "" && lineStart >= at) {
      out += text.slice(at, lineStart);
      at = Math.min(text.length, lineEnd + 1);
    } else if (after.trim() === "") {
      out += text.slice(at, a).replace(/[ \t]+$/, "");
      at = b;
    } else {
      out += text.slice(at, a);
      at = b;
      if (/\S$/.test(out) && /^\S/.test(after)) out += " ";
    }
  }
  out += text.slice(at);
  return out
    .replace(/[ \t]+$/gm, "")
    .replace(/\n{3,}/g, "\n\n")
    .replace(/^\n+/, "")
    .replace(/([{([]\n)\n+/g, "$1");
}

const tracked = execFileSync("git", ["-c", "safe.directory=*", "ls-files"], { cwd: repo, encoding: "utf8", maxBuffer: 1 << 26 })
  .split("\n")
  .filter(Boolean);
const problems = [];
const dumped = [];
let stripped = 0;

for (const path of tracked) {
  if (/\.md$/i.test(path) && !MARKDOWN.has(path)) problems.push(`${path}: a new Markdown file`);
  if (SKIP.some((re) => re.test(path))) continue;
  let text;
  try {
    text = readFileSync(join(repo, path), "utf8");
  } catch {
    continue;
  }
  let ranges;
  try {
    ranges = commentsOf(path, text);
  } catch (e) {
    problems.push(`${path}: could not be read for comments (${e.message})`);
    continue;
  }
  if (!ranges) continue;
  const lines = text.split("\n").length - 1;
  if (/\.(rs|ts|mts|js|mjs|cjs|svelte|py)$/.test(path) && lines > MAX_LINES) problems.push(`${path}: ${lines} lines, over ${MAX_LINES}`);
  for (const line of untyped(path, text)) problems.push(`${path}:${line}: an "any" type; use the generated wire types or a real one`);
  ranges = ranges.filter(([a, b]) => !DIRECTIVE.test(text.slice(a, b)));
  if (ranges.length === 0) continue;
  if (dump) dumped.push(`\n===== ${path}\n` + ranges.sort((x, y) => x[0] - y[0]).map(([a, b]) => text.slice(a, b)).join("\n"));
  if (fix) {
    let next = strip(text, ranges);
    if (/\.html$/.test(path)) {
      const scripts = (t) => [...t.matchAll(/<script\b[^>]*>[\s\S]*?<\/script>/g)].map((m) => m[0]);
      const before = scripts(text);
      let k = 0;
      next = next.replace(/<script\b[^>]*>[\s\S]*?<\/script>/g, () => before[k++]);
    }
    writeFileSync(join(repo, path), next);
    stripped += ranges.length;
  } else {
    const [a] = ranges.sort((x, y) => x[0] - y[0])[0];
    const line = text.slice(0, a).split("\n").length;
    problems.push(`${path}:${line}: ${ranges.length} comment${ranges.length === 1 ? "" : "s"}`);
  }
}

if (dump) writeFileSync(dump, dumped.join("\n"));
if (fix) console.log(`no-comments: removed ${stripped} comments`);
if (problems.length) {
  console.error(problems.join("\n"));
  console.error(`\nno-comments: ${problems.length} problem${problems.length === 1 ? "" : "s"}. Source carries no comments and no "any" type in the shell, no file runs past ${MAX_LINES} lines and there are no new Markdown files; what must be known goes in CLAUDE.md. Run "node apps/web/scripts/no-comments.mjs --fix" to strip.`);
  process.exit(1);
}
if (!fix) console.log("no-comments: clean");
