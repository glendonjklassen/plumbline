import { readFileSync, writeFileSync, readdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
const src = join(here, "../../../crates/core/src/i18n");
const out = join(here, "../src/lib/i18n.generated.ts");

const PREFIX = "boot.";

const langs = readdirSync(src)
  .filter((f) => f.endsWith(".json"))
  .map((f) => f.slice(0, -5))
  .sort();

const picked = {};
for (const lang of langs) {
  const all = JSON.parse(readFileSync(join(src, `${lang}.json`), "utf8"));
  const mine = {};
  for (const k of Object.keys(all).sort()) if (k.startsWith(PREFIX)) mine[k] = all[k];
  picked[lang] = mine;
}

if (Object.keys(picked.en ?? {}).length === 0) {
  throw new Error(`no ${PREFIX}* keys in ${src}/en.json — the splash would have nothing to say`);
}

const body = Object.entries(picked)
  .map(([lang, strings]) => `  ${lang}: ${JSON.stringify(strings, null, 2).replace(/\n/g, "\n  ")},`)
  .join("\n");

writeFileSync(
  out,
  `export const BOOT_STRINGS: Record<string, Record<string, string>> = {
${body}
};
`,
);

console.log(`i18n: ${langs.length} languages × ${Object.keys(picked.en).length} boot keys → src/lib/i18n.generated.ts`);
