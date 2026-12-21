import { test, expect } from "@playwright/test";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import {
  PWA_URL,
  cleanChurch,
  clockLabel,
  churchTitle,
  safeChurchUrl,
  shareUrl,
  sharedDevotional,
  sharedLang,
  sharedThread,
  type Church,
} from "../src/shell/church";

interface Row {
  name: string;
  church: Partial<Church>;
  at: string | null;
  lang?: string | null;
  thread?: string | null;
  devotional?: string | null;
  cleaned: Church;
  url: string;
  title: string;
  safeUrl: string | null;
}

const VECTORS = fileURLToPath(new URL("../../../crates/core/src/church_vectors.json", import.meta.url));
const rows: Row[] = JSON.parse(readFileSync(VECTORS, "utf8"));
const EN: Record<string, string> = JSON.parse(
  readFileSync(new URL("../../../crates/core/src/i18n/en.json", import.meta.url), "utf8"),
);

test("the web builds the same share link the core does", () => {
  expect(rows.length, "the table is the parity contract; it should not shrink").toBeGreaterThanOrEqual(8);
  for (const row of rows) {
    const where = `[${row.name}]`;
    expect(cleanChurch(row.church), `cleaned ${where}`).toEqual(row.cleaned);
    expect(
      shareUrl(PWA_URL, row.church as Church, {
        at: row.at,
        lang: row.lang,
        thread: row.thread,
        devotional: row.devotional,
      }),
      `url ${where}`,
    ).toBe(row.url);
    const meets =
      row.church.service == null
        ? ""
        : EN["church.meets"].replace("{time}", clockLabel(row.church.service, "en"));
    expect(churchTitle(row.church as Church, EN["shell.churchFallback"], meets), `title ${where}`).toBe(row.title);
    expect(safeChurchUrl(row.cleaned.url), `safeUrl ${where}`).toBe(row.safeUrl);
  }
});

test("clamping a church name never cuts a character in half", () => {
  const name = "\u{1F600}".repeat(85);
  const cut = cleanChurch({ name }).name;
  expect([...cut]).toHaveLength(80);
  expect(cut).toBe("\u{1F600}".repeat(80));
  expect(cut, "a lone surrogate reaches the recipient as U+FFFD").not.toContain("�");
});

test("only http(s) links are offered as links", () => {
  expect(safeChurchUrl("https://gracebible.org")).toBe("https://gracebible.org");
  expect(safeChurchUrl("  http://gracebible.org/x?y#z  ")).toBe("http://gracebible.org/x?y#z");
  expect(safeChurchUrl("HTTPS://GRACE.ORG")).toBe("HTTPS://GRACE.ORG");

  expect(safeChurchUrl("gracebible.org")).toBe("https://gracebible.org");
  expect(safeChurchUrl("www.gracebible.org")).toBe("https://www.gracebible.org");
  expect(safeChurchUrl("  gracebible.org/welcome  ")).toBe("https://gracebible.org/welcome");
  expect(safeChurchUrl("grace.org:8080/x"), "a port is not a scheme").toBe("https://grace.org:8080/x");

  for (const bad of [
    "javascript:alert(1)",
    "JavaScript:alert(1)",
    "javascript://grace.org/%0aalert(1)",
    "JAVASCRIPT://grace.org/\nalert(1)",
    "data:text/html,<script>",
    "ftp://files.grace.org",
    "mailto:pastor@grace.org",
    "https://",
    "https://@",
    "",
    "   ",
    null,
    "https://grace.org\njavascript:alert(1)",
    "Grace Bible Church",
    "gracebible",
    "javascript:void(0)",
  ]) {
    expect(safeChurchUrl(bad), `${JSON.stringify(bad)} must not be offered as a link`).toBeNull();
  }
});

test("the web reads back every parameter the table says the link carries", () => {
  for (const row of rows) {
    const where = `[${row.name}]`;
    const q = new URL(row.url).search;
    expect(sharedLang(q), `lang ${where}`).toBe(row.lang ?? null);
    expect(sharedThread(q), `thread ${where}`).toBe(row.thread ?? null);
    expect(sharedDevotional(q), `devotional ${where}`).toBe(row.devotional ?? null);
  }
});

test("a stranger's palette parameters are refused", () => {
  expect(sharedLang("?lang=")).toBeNull();
  expect(sharedLang("?lang=not-a-language-code")).toBeNull();
  expect(sharedLang("?church=Grace")).toBeNull();
  expect(sharedLang("?lang=pa")).toBe("pa");
  expect(sharedLang("?lang=pa-IN")).toBe("pa-IN");

  expect(sharedThread("?thread=%20%20")).toBeNull();
  expect(sharedThread(`?thread=${"t".repeat(121)}`)).toBeNull();
  expect(sharedThread(`?thread=${"t".repeat(120)}`)).toHaveLength(120);
  expect(sharedDevotional("?devotional=")).toBeNull();
  expect(sharedThread(`?thread=${encodeURIComponent("\u{1F600}".repeat(120))}`)).not.toBeNull();
});
