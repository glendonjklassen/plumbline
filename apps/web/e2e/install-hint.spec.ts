import { devices, expect, test, type Page } from "@playwright/test";

const KEY = "plumbline:installHintSeen";

function dayAgo(n: number): string {
  const t = new Date();
  t.setDate(t.getDate() - n);
  const p = (v: number) => String(v).padStart(2, "0");
  return `${t.getFullYear()}-${p(t.getMonth() + 1)}-${p(t.getDate())}`;
}

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await expect(page.locator(".spot-chip[data-spotlight]")).toBeVisible({ timeout: 30_000 });
}

test.describe("on an iPhone", () => {
  test.use({ userAgent: devices["iPhone 13"].userAgent, viewport: { width: 390, height: 844 } });

  test("the home screen chip gives the steps, and Done hides it for two days", async ({ page }) => {
    await boot(page);
    const chip = page.locator(".spot-chip[data-install]");
    await expect(chip).toHaveText("Add to Home Screen");

    await chip.click();
    const card = page.locator('[data-surface="spotlight"]');
    await expect(card).toContainText("Tap the Share button, then tap Add to Home Screen.");
    await expect(card.getByRole("button", { name: "Install" })).toHaveCount(0);
    await expect(card.getByRole("button", { name: "Open" })).toHaveCount(0);
    await card.getByRole("button", { name: "Done" }).click();
    await expect(chip).toHaveCount(0);
    await expect(page.locator(".spot-chip[data-spotlight]")).toBeVisible();
    expect(await page.evaluate((k) => localStorage.getItem(k), KEY)).toBe(dayAgo(0));

    await page.evaluate(([k, v]) => localStorage.setItem(k, v), [KEY, dayAgo(1)]);
    await page.reload();
    await boot(page);
    await expect(chip).toHaveCount(0);

    await page.evaluate(([k, v]) => localStorage.setItem(k, v), [KEY, dayAgo(2)]);
    await page.reload();
    await boot(page);
    await expect(chip).toBeVisible();
  });

  test("the chip is not shown once the app is on the home screen", async ({ page }) => {
    await page.addInitScript(() => Object.defineProperty(navigator, "standalone", { value: true }));
    await boot(page);
    await expect(page.locator(".spot-chip[data-install]")).toHaveCount(0);
  });
});

test("a browser that cannot install is not asked to", async ({ page }) => {
  await boot(page);
  await expect(page.locator(".spot-chip[data-install]")).toHaveCount(0);
});

test("a browser that offers to install gets an Install button", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => {
    const e = new Event("beforeinstallprompt", { cancelable: true });
    (e as unknown as { prompt: () => Promise<void> }).prompt = async () => {
      (window as unknown as { prompted: boolean }).prompted = true;
    };
    window.dispatchEvent(e);
  });
  const chip = page.locator(".spot-chip[data-install]");
  await chip.click();
  const card = page.locator('[data-surface="spotlight"]');
  await expect(card).toContainText("Press Install.");
  await card.getByRole("button", { name: "Install" }).click();
  await expect.poll(() => page.evaluate(() => (window as unknown as { prompted?: boolean }).prompted)).toBe(true);
  await expect(chip).toHaveCount(0);
});
