import { expect, test } from "@playwright/test";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const ENGINE_DIR = fileURLToPath(new URL("../src/engine", import.meta.url));

const OWNERS: Record<string, string> = {
  onAuthored: "engine.worker.ts",
  onReadingWrite: "engine.worker.ts",
};

function assignmentSites(hook: string): string[] {
  const assigns = new RegExp(`\\.${hook}\\s*=(?!=)`);
  const sites: string[] = [];
  for (const name of readdirSync(ENGINE_DIR).sort()) {
    if (!name.endsWith(".ts")) continue;
    readFileSync(join(ENGINE_DIR, name), "utf8")
      .split("\n")
      .forEach((line, i) => {
        const code = line.trim();
        if (code.startsWith("//") || code.startsWith("*") || code.startsWith("/*")) return;
        if (assigns.test(code)) sites.push(`${name}:${i + 1}`);
      });
  }
  return sites;
}

for (const [hook, owner] of Object.entries(OWNERS)) {
  test(`engine.${hook} is wired in exactly one place`, () => {
    const sites = assignmentSites(hook);
    const where = sites.length ? `assigned at ${sites.join(", ")}` : "assigned nowhere";
    expect(
      sites,
      `engine.${hook} is a single slot: the last assignment wins and every earlier one is dead code — ${where}. Only ${owner} may wire it.`,
    ).toHaveLength(1);
    expect(sites[0]?.split(":")[0], `engine.${hook} must be wired in ${owner}`).toBe(owner);
  });
}
