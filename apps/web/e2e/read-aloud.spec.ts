import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const spoken: any[] = [];
    (window as any).__spoken = spoken;
    (window as any).__cancels = 0;
    Object.defineProperty(window, "speechSynthesis", {
      configurable: true,
      value: {
        cancel: () => ((window as any).__cancels += 1),
        speak: (u: any) => spoken.push({ text: u.text, lang: u.lang }),
      },
    });
    (window as any).SpeechSynthesisUtterance = class {
      text: string;
      lang = "";
      onend: (() => void) | null = null;
      onerror: (() => void) | null = null;
      constructor(t: string) {
        this.text = t;
      }
    };
  });
  await page.setViewportSize({ width: 1100, height: 800 });
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

const openMenuAt = (page: Page, refKey: string): Promise<void> =>
  page.evaluate((ref) => {
    (window as any).__plumbline.contextMenu = { x: 40, y: 120, refKey: ref };
  }, refKey);

test("read from here queues this verse to the chapter's end, and ✕ stops it", async ({ page }) => {
  await boot(page);

  await openMenuAt(page, "John 3:34");
  await page.getByRole("button", { name: "Read aloud from here" }).click();

  await expect.poll(() => page.evaluate(() => (window as any).__spoken.length)).toBe(3);
  const first = await page.evaluate(() => (window as any).__spoken[0]);
  expect(first.text).toContain("For he whom God hath sent");
  expect(first.lang).toBe("en");

  const chip = page.locator(".toast", { hasText: "Reading aloud" });
  await expect(chip).toBeVisible();
  await expect(chip).toContainText("John 3:34");
  const cancelsBefore = await page.evaluate(() => (window as any).__cancels);
  await chip.getByRole("button", { name: "Stop reading" }).click();
  await expect(chip).toHaveCount(0);
  expect(await page.evaluate(() => (window as any).__cancels)).toBeGreaterThan(cancelsBefore);
});

test("read chapter aloud queues every verse from the first", async ({ page }) => {
  await boot(page);

  await openMenuAt(page, "John 3:34");
  await page.getByRole("button", { name: "Read chapter aloud" }).click();

  await expect.poll(() => page.evaluate(() => (window as any).__spoken.length)).toBe(36);
  const first = await page.evaluate(() => (window as any).__spoken[0]);
  expect(first.text).toContain("Nicodemus");
  await expect(page.locator(".toast", { hasText: "Reading aloud" })).toContainText("John 3");
});
