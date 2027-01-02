import { expect, test, type Locator, type Page } from "@playwright/test";
import { topBar } from "./chrome-helpers";

const field = (card: Locator, label: string) =>
  card.locator(`label.row:has(> span:text-is("${label}"))`).locator("select");

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

async function openShare(page: Page) {
  await page.getByRole("navigation").getByRole("button", { name: "Share", exact: true }).click();
  await page.getByRole("button", { name: "Link options" }).click();
  const card = page.locator('[data-surface="share custom"]');
  await expect(card).toBeVisible();
  return card;
}

const builtLink = (page: Page) => page.evaluate(() => (window as any).__plumbline.customShareLink as string);

test("the address row picks which of the app's hosts every share link names", async ({ page }) => {
  await boot(page);
  const card = await openShare(page);

  const address = field(card, "Address");
  await expect(address).toHaveValue("https://plumblinebible.org/");
  expect(await builtLink(page)).toMatch(/^https:\/\/plumblinebible\.org\//);

  await address.selectOption("https://plumblinebible.ch/");
  expect(await builtLink(page)).toMatch(/^https:\/\/plumblinebible\.ch\//);
  const everywhere = await page.evaluate(() => {
    const s = (window as any).__plumbline;
    return [s.shareLink, s.presentShareLink].map((u: string) => new URL(u).host);
  });
  expect(everywhere).toEqual(["plumblinebible.ch", "plumblinebible.ch"]);
  await expect(page.locator('[data-surface="share app"] p.sub', { hasText: "plumblinebible.ch" })).toBeVisible();

  await expect
    .poll(
      async () =>
        await page.evaluate(async () => (await (window as any).__plumbline.rpc.static("configLoad"))?.shareOrigin),
      { timeout: 20_000 },
    )
    .toBe("https://plumblinebible.ch/");
  await page.reload();
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  expect(await page.evaluate(() => (window as any).__plumbline.shareLink as string)).toMatch(
    /^https:\/\/plumblinebible\.ch\//,
  );
});

test("the palette offers every language and marks what is not written yet", async ({ page }) => {
  await boot(page);
  const card = await openShare(page);

  const langs = field(card, "Language");
  await expect(langs.locator("option")).toHaveCount(10);
  await expect(langs).toHaveValue("");
  await expect(langs.locator("option", { hasText: "Punjabi" })).toHaveCount(1);
  await expect(langs.locator("option", { hasText: "ਪੰਜਾਬੀ" })).toHaveCount(0);
  expect(await builtLink(page), "an untouched palette adds no parameters").not.toContain("lang=");

  await langs.selectOption("ar");

  const dest = field(card, "This link opens");
  await expect(dest.locator('option[value="devotional"]')).toHaveAttribute("disabled", /.*/);
  await expect(dest.locator('option[value="devotional"]')).toContainText("Coming soon");
  await expect(dest.locator('option[value="thread"]')).not.toHaveAttribute("disabled", /.*/);
  await dest.selectOption("thread");
  await expect(field(card, "Passage list")).toHaveValue("How to Be Saved");
  await langs.selectOption("pa");
  await expect(dest.locator('option[value="thread"]')).not.toHaveAttribute("disabled", /.*/);
  await expect(field(card, "Passage list")).toHaveValue("ਮੁਕਤੀ ਕਿਵੇਂ ਮਿਲਦੀ ਹੈ");
  const caption = page.locator("[data-target-caption]");
  await expect(caption).toContainText("ਮੁਕਤੀ ਕਿਵੇਂ ਮਿਲਦੀ ਹੈ");
  await expect(caption).toHaveAttribute("lang", "pa");
  await field(card, "Passage list").selectOption("Romans Road");
  await langs.selectOption("ar");
  await expect(field(card, "Passage list")).toHaveValue("Romans Road");
  await expect(caption).toHaveAttribute("dir", "rtl");

  await langs.selectOption("en");
  await expect(dest.locator('option[value="devotional"]')).not.toHaveAttribute("disabled", /.*/);
  await dest.selectOption("devotional");
  const booklets = field(card, "Devotional");
  await expect(booklets).not.toHaveValue("");
  await expect(booklets.locator('option[value=""]')).toHaveCount(0);
  expect(await builtLink(page), "a filled destination reaches the link").toContain("devotional=");

  await dest.selectOption("thread");
  const threads = field(card, "Passage list");
  await expect(threads).toHaveValue("Romans Road");
  await expect(threads.locator('option[value=""]')).toHaveCount(0);
});

test("a custom link carries the palette's choices and the recipient lands on them", async ({ page }) => {
  await boot(page);
  const card = await openShare(page);

  await page.evaluate(() =>
    (window as any).__plumbline.setChurch({ name: "Grace Bible Church", service: 600, url: "" }),
  );
  await field(card, "This link opens").selectOption("thread");
  await field(card, "Passage list").selectOption("Romans Road");
  await field(card, "Language").selectOption("pa");

  const link = await builtLink(page);
  expect(link).toContain("thread=Romans+Road");
  expect(link).toContain("lang=pa");
  expect(link).toContain("church=Grace+Bible+Church");

  const readout = page.locator(".preview");
  await expect(readout.getByText("Romans Road")).toBeVisible();
  await expect(readout.getByText("Punjabi")).toBeVisible();
  await expect(page.locator("[data-target-caption]")).toContainText("Romans Road ਖੋਲ੍ਹਣ ਲਈ ਸਕੈਨ ਕਰੋ");

  const recipient = await page.context().browser()!.newContext();
  const fresh = await recipient.newPage();
  await fresh.goto(`/${new URL(link).search}`);

  await expect(fresh.locator(".present .title")).toContainText("Romans Road", { timeout: 90_000 });

  const corpus = await fresh.evaluate(async () => {
    const trace = await (window as any).__plumbline.rpc.bootTrace();
    return (trace as [string, number][]).map(([s]) => s).find((s) => s.startsWith("corpus loaded"));
  });
  expect(corpus, "the Punjabi link must open the Punjabi Bible").toContain("pa");

  await expect.poll(() => fresh.evaluate(() => location.search)).toBe("");
  await recipient.close();
});

test("a shared language reaches BOTH the interface and the corpus", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/?lang=de");
  await topBar(page);

  await expect(page.getByRole("navigation").getByRole("button", { name: "Lesen", exact: true })).toBeVisible({
    timeout: 90_000,
  });
  const corpus = await page.evaluate(async () => {
    const t = await (window as any).__plumbline.rpc.bootTrace();
    return (t as [string, number][]).map(([s]) => s).find((s) => s.startsWith("corpus loaded"));
  });
  expect(corpus, "the German link must open the German Bible, not the KJV").toContain("de");
});

test("a preset saves, survives a reload, and restores in one click", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => (window as any).__plumbline.setChurch({ name: "Grace Bible Church", service: 600, url: "" }));
  const card = await openShare(page);

  await field(card, "This link opens").selectOption("thread");
  await field(card, "Passage list").selectOption("Romans Road");
  await field(card, "Language").selectOption("pa");
  const built = await builtLink(page);

  await card.getByRole("button", { name: "Save Preset" }).click();
  await page.locator(".dialog input[data-modal-focus]").fill("Tuesday outreach");
  await page.locator(".dialog button.primary").click();
  await expect(card.getByRole("button", { name: "Tuesday outreach" })).toBeVisible();
  await expect(page.getByText("Preset saved")).toBeVisible();

  await page.reload();
  await boot(page);
  const card2 = await openShare(page);
  const plain = await builtLink(page);
  expect(plain, "the palette opens plain, never on a preset").not.toContain("thread=");
  expect(plain).not.toContain("lang=");
  await expect(card2.getByRole("button", { name: "Tuesday outreach" })).toBeVisible();

  await card2.getByRole("button", { name: "Tuesday outreach" }).click();
  await expect.poll(() => builtLink(page)).toBe(built);

  await card2.getByRole("button", { name: "Delete preset" }).click();
  await page.locator(".dialog button.danger").click();
  await expect(card2.getByRole("button", { name: "Tuesday outreach" })).toHaveCount(0);
});

test("a preset stores the choices, not the finished link", async ({ page }) => {
  await boot(page);
  await page.evaluate(() => (window as any).__plumbline.setChurch({ name: "Old Name", service: null, url: "" }));
  const card = await openShare(page);
  await field(card, "This link opens").selectOption("thread");
  await field(card, "Passage list").selectOption("Romans Road");
  await card.getByRole("button", { name: "Save Preset" }).click();
  await page.locator(".dialog input[data-modal-focus]").fill("Outreach");
  await page.locator(".dialog button.primary").click();
  await expect(card.getByRole("button", { name: "Outreach" })).toBeVisible();

  await page.evaluate(() => (window as any).__plumbline.setChurch({ name: "New Name", service: null, url: "" }));
  await card.getByRole("button", { name: "Outreach" }).click();
  await expect.poll(() => builtLink(page)).toContain("church=New+Name");
  expect(await builtLink(page)).not.toContain("Old+Name");
});

test("Present is the first card on the Share screen", async ({ page }) => {
  await boot(page);
  await page.getByRole("navigation").getByRole("button", { name: "Share", exact: true }).click();
  const first = page.locator(".screen .content > .card").first();
  await expect(first).toHaveAttribute("data-surface", "share present");
});
