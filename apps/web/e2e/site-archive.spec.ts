import { expect, test } from "@playwright/test";

test.describe("with a release's archive", () => {
  test.use({ serviceWorkers: "block" });

  test("the backup dialog offers the whole site as one download", async ({
    page,
  }) => {
    await page.route("**/archive.json", (route) =>
      route.fulfill({
        status: 200,
        contentType: "application/json",
        body: JSON.stringify({
          path: "plumbline-site.tar.gz",
          bytes: 35_050_755,
        }),
      }),
    );
    await page.goto("/");
    await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, {
      timeout: 90_000,
    });

    await page.evaluate(() => ((window as any).__plumbline.showBackup = true));
    const surface = page.locator('[data-surface="backup"]');
    await expect(surface).toBeVisible();

    const row = surface.getByRole("link", {
      name: "Download the site to keep or host yourself (35 MB)",
    });
    await expect(row).toBeVisible();
    await expect(row).toHaveAttribute("href", "plumbline-site.tar.gz");
    await expect(row).toHaveAttribute("download", "");
  });
});

test("without a release's archive the row is not shown", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, {
    timeout: 90_000,
  });
  await page.evaluate(() => ((window as any).__plumbline.showBackup = true));
  const surface = page.locator('[data-surface="backup"]');
  await expect(surface).toBeVisible();
  await expect(
    surface.getByRole("button", { name: "Show passphrase" }),
  ).toBeVisible();
  await expect(surface.getByRole("link")).toHaveCount(0);
});
