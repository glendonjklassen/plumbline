import { expect, test, type Page } from "@playwright/test";

test.setTimeout(180_000);

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

test("a backup that cannot be written tells the reader instead of doing nothing", async ({
  page,
}) => {
  await page.addInitScript(() => {
    localStorage.setItem("plumbline:backupPhrase", "harbor pencil olive drum acid");
    const post = Worker.prototype.postMessage;
    Worker.prototype.postMessage = function (this: Worker, ...args: unknown[]) {
      const msg = args[0] as { op?: string } | null;
      if ((window as any).__failExport && msg?.op === "export")
        throw new DOMException("the study data could not be cloned (injected)", "DataCloneError");
      return (post as any).apply(this, args);
    } as typeof post;
    const makeUrl = URL.createObjectURL;
    URL.createObjectURL = function (obj: Blob | MediaSource) {
      if ((window as any).__failSave)
        throw new DOMException("no room for the backup file (injected)", "QuotaExceededError");
      return makeUrl.call(URL, obj);
    } as typeof URL.createObjectURL;
  });

  const saved: string[] = [];
  page.on("download", (d) => saved.push(d.suggestedFilename()));

  await boot(page);
  await page.evaluate(() => ((window as any).__plumbline.showBackup = true));
  const surface = page.locator('[data-surface="backup"]');
  await expect(surface).toBeVisible();
  const backUp = surface.getByRole("button", { name: "Backup with a passphrase" });

  await page.evaluate(() => ((window as any).__failExport = true));
  await backUp.click();
  const exportFailed = page.locator(".toast", { hasText: "Couldn't make the backup" });
  await expect(
    exportFailed,
    "a backup the export refused must tell the reader, not do nothing at all",
  ).toBeVisible({ timeout: 15_000 });
  await expect(exportFailed, "the toast must carry the browser's own words").toContainText(
    "could not be cloned (injected)",
  );
  expect(saved, "a backup that failed must not also have saved a file").toEqual([]);

  await page.evaluate(() => {
    (window as any).__failExport = false;
    (window as any).__failSave = true;
  });
  await backUp.click();
  const saveFailed = page.locator(".toast", { hasText: "no room for the backup file (injected)" });
  await expect(
    saveFailed,
    "a backup the browser refused to save must be reported too — the guard covers the whole of backup(), not just the export",
  ).toBeVisible({ timeout: 15_000 });
  expect(saved, "the refused save must not have produced a file").toEqual([]);

  await page.evaluate(() => ((window as any).__failSave = false));
  const [download] = await Promise.all([page.waitForEvent("download"), backUp.click()]);
  expect(download.suggestedFilename()).toMatch(/^plumbline-backup-\d{4}-\d\d-\d\d\.age$/);
  await expect(
    page.locator(".toast", { hasText: download.suggestedFilename() }),
    "a backup that worked must say so, and name the file it wrote",
  ).toBeVisible({ timeout: 15_000 });
});
