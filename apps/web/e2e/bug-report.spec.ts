import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

function settings(page: Page) {
  return page.locator('[data-surface="settings"]');
}

async function openSettings(page: Page): Promise<void> {
  await page.getByLabel("Menu").click();
  await page.getByRole("button", { name: "Settings" }).click();
  await expect(settings(page)).toBeVisible();
  await settings(page).locator('[data-settings-open="report"]').click();
}

async function reportText(page: Page): Promise<string> {
  const report = settings(page).locator("pre.report");
  await expect(report, "there should be exactly one bug report on screen").toHaveCount(1);
  const disclosure = settings(page).locator("details.diag:has(pre.report)");
  if (!(await disclosure.evaluate((d) => (d as HTMLDetailsElement).open))) {
    await disclosure.locator("summary").click();
  }
  await expect(report).toBeVisible();
  await expect
    .poll(async () => (await report.textContent()) ?? "", { timeout: 60_000, intervals: [500] })
    .toMatch(/pack files\s+\d+ · missing \d+/);
  return (await report.textContent()) ?? "";
}

test("the bug report names the build, the pack and the device, in a build that measures nothing", async ({
  page,
}) => {
  await boot(page);
  await openSettings(page);

  await expect(settings(page).getByRole("button", { name: "Copy bug report" })).toBeVisible();

  const lines = (await reportText(page)).split("\n");
  expect(lines[0], "the report must open with the build stamp").toMatch(
    /^Plumbline \S+ · build \S+ · engine \S+/,
  );
  expect(lines[1], "the report must name the data pack this session booted on").toMatch(
    /^data pack [^?\s]{4,}/,
  );

  const text = lines.join("\n");
  expect(text, "a report with no device facts cannot be acted on").toContain("DEVICE");
  for (const field of [
    /\n {2}ua\s+Mozilla\S/,
    /\n {2}cpu threads\s+\d+/,
    /\n {2}screen\s+\d+x\d+ @\d/,
    /\n {2}storage used\s+\d/,
  ]) {
    expect(text, `the device section is missing a value for ${field}`).toMatch(field);
  }
});

test("a release build ships with self-measurement off", async ({ page }) => {
  await boot(page);
  await openSettings(page);

  await expect(
    settings(page).getByText("Boot diagnostics"),
    "a build that measures itself on every reader's phone is about to ship",
  ).toHaveCount(0);

  const text = await reportText(page);
  expect(text, "the report must say why it carries no numbers").toContain(
    "this build is not measuring itself",
  );
  expect(text, "a zeroed stall meter is worse than none").not.toContain("ENGINE THREAD UNAVAILABLE");
});
