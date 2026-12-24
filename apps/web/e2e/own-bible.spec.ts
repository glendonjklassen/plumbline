import { expect, test, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";

const EN: Record<string, string> = JSON.parse(
  readFileSync(new URL("../../../crates/core/src/i18n/en.json", import.meta.url), "utf8"),
);
const DE: Record<string, string> = JSON.parse(
  readFileSync(new URL("../../../crates/core/src/i18n/de.json", import.meta.url), "utf8"),
);

const TR: Record<string, string> = JSON.parse(
  readFileSync(new URL("../../../crates/core/src/i18n/tr.json", import.meta.url), "utf8"),
);

const CRC = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});

function crc32(bytes: Uint8Array): number {
  let c = 0xffffffff;
  for (const b of bytes) c = CRC[(c ^ b) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function storedZip(files: [string, Uint8Array][]): Buffer {
  const parts: Buffer[] = [];
  const central: Buffer[] = [];
  let offset = 0;
  for (const [name, body] of files) {
    const path = Buffer.from(name, "utf8");
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(20, 4);
    local.writeUInt32LE(crc32(body), 14);
    local.writeUInt32LE(body.length, 18);
    local.writeUInt32LE(body.length, 22);
    local.writeUInt16LE(path.length, 26);
    const entry = Buffer.alloc(46);
    entry.writeUInt32LE(0x02014b50, 0);
    entry.writeUInt16LE(20, 4);
    entry.writeUInt16LE(20, 6);
    entry.writeUInt32LE(crc32(body), 16);
    entry.writeUInt32LE(body.length, 20);
    entry.writeUInt32LE(body.length, 24);
    entry.writeUInt16LE(path.length, 28);
    entry.writeUInt32LE(offset, 42);
    parts.push(local, path, Buffer.from(body));
    central.push(entry, path);
    offset += local.length + path.length + body.length;
  }
  const directory = Buffer.concat(central);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(files.length, 8);
  end.writeUInt16LE(files.length, 10);
  end.writeUInt32LE(directory.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...parts, directory, end]);
}

const MATTHEW_ONE_VERSES = 25;
const FIRST_VERSE_SLOT = 4;

function testament(verse: (n: number) => string): { index: Uint8Array; text: Uint8Array } {
  const slots = ["", "", "", "", ...Array.from({ length: MATTHEW_ONE_VERSES }, (_, i) => verse(i + 1))];
  expect(slots.length).toBe(FIRST_VERSE_SLOT + MATTHEW_ONE_VERSES);
  const index = Buffer.alloc(slots.length * 6);
  const bodies: Buffer[] = [];
  let at = 0;
  slots.forEach((s, i) => {
    const body = Buffer.from(s, "utf8");
    index.writeUInt32LE(at, i * 6);
    index.writeUInt16LE(body.length, i * 6 + 4);
    bodies.push(body);
    at += body.length;
  });
  return { index, text: Buffer.concat(bodies) };
}

function swordModule(testamentFile: "nt" | "ot"): Buffer {
  const conf = [
    "[TestNT]",
    "DataPath=./modules/texts/rawtext/testnt/",
    "ModDrv=RawText",
    "Encoding=UTF-8",
    "SourceType=Plain",
    "Lang=en",
    "Versification=KJV",
    "Description=A Test New Testament",
    "",
  ].join("\n");
  const { index, text } = testament((n) => `Quillfeather writes verse ${n} of the test module.`);
  return storedZip([
    ["mods.d/testnt.conf", Buffer.from(conf, "utf8")],
    [`modules/texts/rawtext/testnt/${testamentFile}.vss`, index],
    [`modules/texts/rawtext/testnt/${testamentFile}`, text],
  ]);
}

async function reader(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

async function languagePage(page: Page, now: Record<string, string>) {
  await page.getByLabel(now["common.menu"]).click();
  await page.locator(".menu").getByRole("button", { name: now["shell.settings"] }).click();
  const dialog = page.locator('[data-surface="settings"]');
  await expect(dialog).toBeVisible();
  await dialog.locator('[data-settings-open="language"]').click();
  return dialog;
}

async function reloaded(page: Page, act: () => Promise<void>): Promise<void> {
  await page.evaluate(() => ((globalThis as any).__beforeSwitch = true));
  await act();
  await page.waitForFunction(
    () => !(globalThis as any).__beforeSwitch && !!(globalThis as any).__plumbline,
    undefined,
    { timeout: 120_000 },
  );
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 120_000 });
}

const verse = (page: Page, ref: string): Promise<string> =>
  page.evaluate(async (r) => {
    const s = (window as any).__plumbline;
    return (await s.rpc.call("verse", r))?.body ?? "";
  }, ref);

test.describe("a reader bringing their own Bible", () => {
  test.use({ locale: "en-US" });

  test("picks a menu language, reads the steps in it, and reads the Bible they chose", async ({ page }) => {
    await reader(page);
    const dialog = await languagePage(page, EN);

    await dialog.locator("[data-own-start]").click();
    await expect(dialog).toContainText(EN["own.pickLanguage"]);
    await dialog.locator('[data-own-language="de"]').click();
    await expect(dialog).toContainText(DE["own.stepGet"]);
    await expect(dialog).toContainText(DE["own.rule"]);
    await expect(dialog).not.toContainText(EN["own.stepGet"]);

    await dialog.locator("[data-own-file]").setInputFiles({
      name: "notes.zip",
      mimeType: "application/zip",
      buffer: Buffer.from("this is not a zip file at all"),
    });
    await expect(dialog.locator("[data-own-error]")).toHaveText(DE["own.error.notZip"], { timeout: 60_000 });

    await dialog.locator("[data-own-file]").setInputFiles({
      name: "old.zip",
      mimeType: "application/zip",
      buffer: swordModule("ot"),
    });
    await expect(dialog.locator("[data-own-error]")).toHaveText(DE["own.error.oldTestamentOnly"], {
      timeout: 60_000,
    });

    await dialog.locator("[data-own-file]").setInputFiles({
      name: "TestNT.zip",
      mimeType: "application/zip",
      buffer: swordModule("nt"),
    });
    await expect(dialog.locator("[data-own-found]")).toHaveText("A Test New Testament", { timeout: 60_000 });
    await expect(dialog).toContainText(DE["own.summaryPartial"]);

    await reloaded(page, () => dialog.locator("[data-own-use]").click());

    await expect(page.locator(".bottom-nav")).toContainText(DE["nav.read"]);
    await expect(page.locator(".pane .nav button.passage").first()).toHaveText(/Matthäus\s+1/);
    expect(await verse(page, "Matt 1:3")).toContain("Quillfeather writes verse 3");
    expect(await verse(page, "John 3:16")).toBe("");

    await page.locator(".pane .nav button.passage").first().click();
    const nav = page.getByRole("dialog", { name: DE["booknav.title"] });
    await expect(nav.locator("[data-book]")).toHaveCount(1);
    await expect(nav.locator('[data-book="Matt"]')).toBeVisible();
    await expect(nav.locator("[data-testament]")).toHaveCount(0);
    await nav.getByLabel(DE["common.close"]).click();

    await page.goto("about:blank");
    await reader(page);
    expect(await verse(page, "Matt 1:25"), "the Bible did not survive a relaunch").toContain(
      "Quillfeather writes verse 25",
    );

    expect(await page.evaluate(() => (window as any).__plumbline.config.language)).toBe("own:de");

    const again = await languagePage(page, DE);
    await expect(again.locator("[data-own-option]")).toHaveCount(1);
    await expect(again.locator("[data-own-stored]")).toHaveText("A Test New Testament");
    await reloaded(page, () => again.locator("[data-own-remove]").click());

    await expect(page.locator(".bottom-nav")).toContainText(DE["nav.read"]);
    expect(await verse(page, "John 3:16")).toContain("Gott");
    const after = await languagePage(page, DE);
    await expect(after.locator("[data-own-option]")).toHaveCount(0);
    await expect(after.locator("[data-own-stored]")).toHaveCount(0);
  });

  test("reads the King James Bible in a pane beside it", async ({ page }) => {
    await reader(page);
    const dialog = await languagePage(page, EN);
    await dialog.locator("[data-own-start]").click();
    await dialog.locator('[data-own-language="en"]').click();
    await dialog.locator("[data-own-file]").setInputFiles({
      name: "TestNT.zip",
      mimeType: "application/zip",
      buffer: swordModule("nt"),
    });
    await expect(dialog.locator("[data-own-found]")).toHaveText("A Test New Testament", { timeout: 60_000 });
    await reloaded(page, () => dialog.locator("[data-own-use]").click());
    expect(await page.evaluate(() => (window as any).__plumbline.config.language)).toBe("own:en");

    await page.evaluate(() => {
      const s = (window as any).__plumbline;
      if (s.panes.length < 2) s.addPane(0);
    });
    const panes = page.locator(".pane");
    await expect(panes).toHaveCount(2);
    const text = async (i: number) => ((await panes.nth(i).locator(".mirror").textContent()) ?? "").replace(/\s+/g, " ");
    await expect.poll(() => text(0), { timeout: 30_000 }).toContain("Quillfeather writes verse 2");

    await panes.nth(1).locator("button.lang").click();
    await panes.nth(1).getByRole("menuitem").filter({ hasText: "KJV" }).click();
    await expect.poll(() => text(1), { timeout: 120_000 }).toContain("Abraham begat Isaac");
    await expect(panes.nth(1).locator(".lang-status.error")).toHaveCount(0);
    expect(await page.evaluate(() => (window as any).__plumbline.panes[1]?.lang ?? "")).toBe("en");
    expect(await text(0), "the first pane still reads the reader's own Bible").toContain("Quillfeather writes verse 2");

    await page.evaluate(async () => {
      const s = (window as any).__plumbline;
      s.flushConfig();
      await s.rpc.flush();
    });
    await page.goto("about:blank");
    await reader(page);
    await expect(page.locator(".pane")).toHaveCount(2);
    await expect.poll(() => text(1), { timeout: 120_000 }).toContain("Abraham begat Isaac");
    await expect.poll(() => text(0), { timeout: 30_000 }).toContain("Quillfeather writes verse 2");
  });

  test("is asked for when they choose a language that has menus only", async ({ page }) => {
    await reader(page);
    const dialog = await languagePage(page, EN);
    const select = dialog.getByLabel(EN["settings.language"], { exact: true });

    await expect(select.locator('option[value="tr"]')).toContainText(EN["settings.languageMenusOnly"]);
    await expect(select.locator('option[value="af"]')).toContainText(EN["settings.languageMenusOnly"]);
    await expect(select.locator('option[value="de"]')).not.toContainText(EN["settings.languageMenusOnly"]);
    await expect(dialog).toContainText(EN["settings.languageMenusOnlyDesc"]);

    await select.selectOption("tr");
    await expect(dialog.locator("[data-own-needed]")).toHaveText(TR["own.needed"].replaceAll("{language}", "Türkçe"));
    await expect(dialog).toContainText(TR["own.stepGet"]);
    await expect(select).toHaveValue("");
    await expect(page.locator(".bottom-nav")).toContainText(EN["nav.read"]);
    expect(TR["nav.read"]).not.toBe(EN["nav.read"]);

    await dialog.locator("[data-own-file]").setInputFiles({
      name: "TestNT.zip",
      mimeType: "application/zip",
      buffer: swordModule("nt"),
    });
    await expect(dialog.locator("[data-own-found]")).toHaveText("A Test New Testament", { timeout: 60_000 });
    await reloaded(page, () => dialog.locator("[data-own-use]").click());

    await expect(page.locator(".bottom-nav")).toContainText(TR["nav.read"]);
    expect(await page.evaluate(() => (window as any).__plumbline.config.language)).toBe("own:tr");
    expect(await verse(page, "Matt 1:3")).toContain("Quillfeather writes verse 3");
  });

  test("can go on with the King James Bible under menus in their language", async ({ page }) => {
    await reader(page);
    const dialog = await languagePage(page, EN);
    await dialog.getByLabel(EN["settings.language"], { exact: true }).selectOption("af");
    const AF: Record<string, string> = JSON.parse(
      readFileSync(new URL("../../../crates/core/src/i18n/af.json", import.meta.url), "utf8"),
    );
    await expect(dialog.locator("[data-own-needed]")).toHaveText(
      AF["own.needed"].replaceAll("{language}", "Afrikaans"),
    );
    await reloaded(page, () => dialog.locator("[data-own-use-shipped]").click());

    await expect(page.locator(".bottom-nav")).toContainText(AF["nav.read"]);
    expect(await page.evaluate(() => (window as any).__plumbline.config.language)).toBe("af");
    expect(await verse(page, "John 3:16")).toContain("God so loved");
    await expect(page.locator(".pane .nav button.passage").first()).toHaveText(new RegExp(AF["book.John"]));
  });
});
