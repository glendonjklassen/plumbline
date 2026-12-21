import { readFileSync } from "node:fs";
import { execSync } from "node:child_process";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import winkNLP from "wink-nlp";
import model from "wink-eng-lite-web-model";
import compromise from "compromise";

const repo = resolve(process.argv[2] ?? join(dirname(fileURLToPath(import.meta.url)), "../../.."));
const nlp = winkNLP(model);
const its = nlp.its;

const ALLOWED = new Set([]);

const PARTICIPLE = new Set([
  "bound", "built", "chosen", "done", "drawn", "found", "frozen", "given", "gone", "held", "hidden", "kept", "known",
  "left", "lost", "made", "meant", "named", "paid", "seen", "sent", "shown", "spent", "taken", "told", "worn", "written",
]);

function blocks(text) {
  const out = [];
  let cur = null;
  let fence = false;
  const flush = () => {
    if (cur) out.push(cur);
    cur = null;
  };
  text.split("\n").forEach((raw, i) => {
    if (/^\s*(```|~~~)/.test(raw)) {
      fence = !fence;
      flush();
      return;
    }
    if (fence) return;
    if (/^\s*$/.test(raw) || /^\s*[#|<]/.test(raw) || /^\s*(-{3,}|\*{3,})\s*$/.test(raw)) {
      flush();
      return;
    }
    const item = raw.match(/^\s*(?:[-*+]|\d+\.)\s+(.*)$/);
    if (item) {
      flush();
      cur = { line: i + 1, text: item[1] };
    } else if (cur) cur.text += " " + raw.trim();
    else cur = { line: i + 1, text: raw.trim() };
  });
  flush();
  return out;
}

function plain(text) {
  return text
    .replace(/`[^`]*`/g, "it")
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/<[^>]+>/g, "it")
    .replace(/\*\*|__|\*|_/g, "")
    .replace(/(\w)\.(?=\w)/g, "$1·")
    .replace(/(\s)\.(?=\w)/g, "$1·")
    .replace(/\s+/g, " ")
    .trim();
}

function finiteByWink(sentence) {
  const tokens = nlp.readDoc(sentence).tokens();
  const pos = tokens.out(its.pos);
  const word = tokens.out(its.normal);
  for (let i = 0; i < pos.length; i++) {
    if (pos[i] === "AUX") return true;
    if (pos[i] !== "VERB" || /ing$/.test(word[i]) || word[i - 1] === "to") continue;
    if (/(ed|en)$/.test(word[i]) || PARTICIPLE.has(word[i])) {
      if (["NOUN", "PROPN", "PRON"].includes(pos[i - 1])) return true;
      continue;
    }
    return true;
  }
  return false;
}

function finiteByCompromise(sentence) {
  const terms = compromise(sentence)
    .json()
    .flatMap((part) => part.terms);
  for (let i = 0; i < terms.length; i++) {
    const tags = new Set(terms[i].tags);
    if (tags.has("Copula") || tags.has("Modal") || tags.has("Auxiliary")) return true;
    if (!tags.has("Verb") || tags.has("Gerund") || tags.has("Participle")) continue;
    if (tags.has("Infinitive") && terms[i - 1]?.normal === "to") continue;
    if (tags.has("PastTense") && (i === 0 || terms[i - 1].post.includes(","))) continue;
    return true;
  }
  return false;
}

function imperative(sentence) {
  if (!/^[A-Za-z]/.test(sentence)) return true;
  const probe = "You must " + sentence[0].toLowerCase() + sentence.slice(1);
  return nlp.readDoc(probe).tokens().out(its.pos)[2] === "VERB";
}

const complete = (sentence) => finiteByWink(sentence) || finiteByCompromise(sentence) || imperative(sentence);

const problems = [];
const seen = new Set();
const files = execSync("git -c safe.directory=* ls-files -z -- '*.md'", { cwd: repo, encoding: "utf8" }).split("\0").filter(Boolean);
for (const file of files) {
  let text;
  try {
    text = readFileSync(join(repo, file), "utf8");
  } catch {
    continue;
  }
  for (const block of blocks(text)) {
    for (const raw of nlp.readDoc(plain(block.text)).sentences().out()) {
      const sentence = raw.replace(/·/g, ".");
      if (!/[.!?]$/.test(sentence) || !sentence.includes(" ")) continue;
      if (ALLOWED.has(sentence)) {
        seen.add(sentence);
        continue;
      }
      if (!complete(sentence)) problems.push(`${file}:${block.line}: ${sentence}`);
    }
  }
}
for (const sentence of ALLOWED) if (!seen.has(sentence)) problems.push(`prose.mjs: allowed sentence no longer appears: ${sentence}`);

if (problems.length) {
  for (const p of problems) console.error(p);
  console.error(
    `\nprose: ${problems.length} sentence${problems.length === 1 ? "" : "s"} with no verb. Write a whole sentence, or add the exact text to ALLOWED in apps/web/scripts/prose.mjs.`,
  );
  process.exit(1);
}
console.log(`prose: ${files.length} Markdown files, every sentence has a verb.`);
