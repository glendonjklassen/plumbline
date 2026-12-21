import { expect, test, type Page } from "@playwright/test";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

function policy(): string {
  const src = readFileSync(new URL("../../../ops/hetzner/cloud-init.yaml", import.meta.url), "utf8");
  const line = /^\s*Content-Security-Policy "([^"]+)"$/m.exec(src);
  if (!line) throw new Error("ops/hetzner/cloud-init.yaml has no Content-Security-Policy line");
  return line[1];
}

function directive(name: string): string[] {
  const d = policy()
    .split(";")
    .map((s) => s.trim())
    .find((s) => s.startsWith(`${name} `));
  if (!d) throw new Error(`the policy has no ${name} directive`);
  return d.split(/\s+/).slice(1);
}

function inlineScriptHashes(file: string): string[] {
  const html = readFileSync(new URL(`../dist/${file}`, import.meta.url), "utf8");
  return [...html.matchAll(/<script(?![^>]*\bsrc=)[^>]*>([\s\S]*?)<\/script>/g)].map(
    (m) => `'sha256-${createHash("sha256").update(m[1]).digest("base64")}'`,
  );
}

test("the policy's script hashes are exactly the build's inline scripts", () => {
  const allowed = directive("script-src")
    .filter((t) => t.startsWith("'sha256-"))
    .sort();
  const built = [...inlineScriptHashes("index.html"), ...inlineScriptHashes("404.html")].sort();
  expect(allowed, "the policy's hashes are not the build's inline scripts — update cloud-init.yaml").toEqual(built);
});

test("nothing in the policy reaches off the origin, and nothing can frame it", () => {
  for (const d of policy().split(";").map((s) => s.trim())) {
    const tokens = d.split(/\s+/).slice(1);
    for (const t of tokens) expect(t, `${d}: ${t} is not 'self' or a keyword`).toMatch(/^'/);
  }
  expect(directive("frame-ancestors")).toEqual(["'none'"]);
  expect(directive("object-src")).toEqual(["'none'"]);
});

async function violationsDuringBoot(page: Page): Promise<string[]> {
  const fromConsole: string[] = [];
  const note = (text: string) => {
    if (/Content.Security.Policy/i.test(text)) fromConsole.push(text);
  };
  page.on("console", (msg) => note(msg.text()));
  page.on("worker", (w) => w.on("console", (msg) => note(`[worker] ${msg.text()}`)));
  await page.addInitScript(() => {
    const log: string[] = ((window as unknown as { __csp?: string[] }).__csp ??= []);
    document.addEventListener("securitypolicyviolation", (e) => {
      log.push(`${e.violatedDirective} blocked ${e.blockedURI} (${e.sourceFile}:${e.lineNumber})`);
    });
  });
  const response = await page.goto("/");
  expect(
    response?.headers()["content-security-policy"],
    "the preview is not serving the production policy — restart `npm run preview`",
  ).toBe(policy());
  await expect(page.locator('.pane .mirror p[data-verse="16"]')).toHaveCount(1, { timeout: 90_000 });
  const inPage = await page.evaluate(() => (window as unknown as { __csp?: string[] }).__csp ?? []);
  return [...fromConsole, ...inPage];
}

test("the app boots to scripture under the production policy without a violation", async ({ page }) => {
  expect(await violationsDuringBoot(page)).toEqual([]);
});
