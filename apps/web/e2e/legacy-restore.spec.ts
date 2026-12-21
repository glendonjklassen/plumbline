import { expect, test, type Page } from "@playwright/test";
import { zipWrite } from "../src/engine/zip";

const enc = new TextEncoder();

const LEGACY_CONFIG = {
  studyMode: "full",
  bodySize: 33,
  theme: "night",
  copyStyle: "verseMarkdown",
  openPanes: [{ book: "Rev", chapter: 22 }],
  activePane: 0,
  sideMargin: 44,
  lineSpacing: 1.8,
  humanAnalysis: true,
  machineAnalysis: false,
};

const NOTE = {
  format: "pure-note-v1",
  ref: "John 3:16",
  text: "restored from a pre-rename backup",
  created: "2026-01-01T00:00:00Z",
};

function legacyBackup(): Buffer {
  const files = new Map<string, Uint8Array>([
    [".config/pure-study/config.json", enc.encode(JSON.stringify(LEGACY_CONFIG))],
    ["notes/john-3-16.json", enc.encode(JSON.stringify(NOTE))],
    ["plumbline-backup.json", enc.encode(JSON.stringify({ format: 1, app: "web", exported: "2026-01-01T00:00:00Z" }))],
  ]);
  return Buffer.from(zipWrite(files));
}

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

async function openSettings(page: Page): Promise<void> {
  await page.getByLabel("Menu").click();
  await page.getByRole("button", { name: "Settings" }).click();
  await expect(page.locator('[data-surface="settings"]')).toBeVisible();
}

async function openBackup(page: Page): Promise<void> {
  await page.getByLabel("Menu").click();
  await page.getByRole("button", { name: "Backup", exact: true }).click();
  await expect(page.locator('[data-surface="backup"]')).toBeVisible();
}

async function restore(page: Page, zip: Buffer): Promise<void> {
  await page.evaluate(() => ((window as any).__preRestore = true));
  await page.locator('input[type="file"]').setInputFiles({
    name: "plumbline-backup-2026-01-01.zip",
    mimeType: "application/zip",
    buffer: zip,
  });
  await expect
    .poll(
      async () => page.evaluate(() => (window as any).__preRestore ?? null).catch(() => "navigating"),
      { timeout: 30_000 },
    )
    .toBeNull();
}

test("a backup written before the rename restores the reader's settings, not the defaults", async ({
  page,
}) => {
  await boot(page);

  const before = await page.evaluate(() => {
    const s = (window as any).__plumbline;
    return { bodySize: Number(s.config.bodySize ?? 18), theme: s.config.theme ?? "system" };
  });
  expect(before.bodySize, "fixture: the live text size must differ from the backup's").not.toBe(33);
  expect(before.theme, "fixture: the live theme must differ from the backup's").not.toBe("night");

  await openBackup(page);
  await restore(page, legacyBackup());
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });

  const after = await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    return {
      bodySize: Number(s.config.bodySize ?? 18),
      theme: s.config.theme ?? "system",
      lineSpacing: Number(s.config.lineSpacing ?? 1.35),
      sideMargin: Number(s.config.sideMargin ?? 28),
      copyStyle: s.config.copyStyle ?? "verseRef",
      pane: `${s.panes[0].book} ${s.panes[0].chapter}`,
      paper: getComputedStyle(document.documentElement).getPropertyValue("--paper").trim(),
      note:
        (((await s.engine.userNotes())?.notes ?? []) as any[]).find((n) => n.verse === "John 3:16")?.text ?? null,
    };
  });

  const lost =
    "the config from a pre-rename backup did not reach the engine — the reader was told the " +
    "restore worked and got their settings back as defaults";
  expect(after.bodySize, lost).toBe(33);
  expect(after.theme, lost).toBe("night");
  expect(after.lineSpacing, lost).toBe(1.8);
  expect(after.sideMargin, lost).toBe(44);
  expect(after.copyStyle, lost).toBe("verseMarkdown");

  expect(after.pane, "the restored session opened somewhere else entirely").toBe("Rev 22");
  await expect(page.locator(".subtitle")).toHaveText("Revelation 22", { timeout: 30_000 });
  expect(after.paper.toLowerCase(), "the restored night theme is not on the page").toContain("#0");

  await openSettings(page);
  await page.locator('[data-settings-open="appearance"]').click();
  const aa = await page.locator('[data-surface="settings"] .aa').evaluate((el) => getComputedStyle(el).fontSize);
  expect(aa, "Settings is not showing the restored text size").toBe("33px");

  expect(after.note, "a modern entry beside the legacy one did not restore").toBe(
    "restored from a pre-rename backup",
  );
});

test("the legacy prefix is remapped under .config only, not wherever it appears", async ({ page }) => {
  await boot(page);
  await openBackup(page);
  await page.evaluate(() => ((window as any).__preRestore = true));
  await page.locator('input[type="file"]').setInputFiles({
    name: "plumbline-backup-rootlevel.zip",
    mimeType: "application/zip",
    buffer: Buffer.from(
      zipWrite(new Map([["pure-study/config.json", enc.encode(JSON.stringify(LEGACY_CONFIG))]])),
    ),
  });
  await page.waitForTimeout(2_000);
  expect(
    await page.evaluate(() => (window as any).__preRestore ?? null),
    "a root-level pure-study/ entry was restored — the remap has become a general prefix rewrite",
  ).toBe(true);
  expect(await page.evaluate(() => Number((window as any).__plumbline.config.bodySize ?? 18))).not.toBe(33);
});
