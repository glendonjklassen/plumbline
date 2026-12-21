import { expect, test, type Page } from "@playwright/test";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page).toHaveTitle("Plumbline Bible");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

async function settleBackground(page: Page): Promise<void> {
  const traceLen = () =>
    page.evaluate(async () => ((await (window as any).__plumbline.rpc.bootTrace()) ?? []).length);
  const deadline = Date.now() + 120_000;
  let prev = -1;
  for (;;) {
    const n = await traceLen();
    if (n === prev && n > 10) return;
    if (Date.now() > deadline) throw new Error(`the background pipeline never settled (${n})`);
    prev = n;
    await new Promise((r) => setTimeout(r, 1500));
  }
}

async function bandCached(page: Page): Promise<Record<string, boolean>> {
  return await page.evaluate(() => {
    const s = (window as any).__plumbline;
    const day = ((d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`)(new Date());
    return {
      plans: s.q("plans", "") !== null,
      memoryDue: s.q("memoryDue", day) !== null,
      suggestedWeaves: s.q("suggestedWeaves") !== null,
      readingBooks: s.q("readingBooks", day) !== null,
    };
  });
}

test("the Study hub's progress is already loaded before you open it", async ({ page }) => {
  await boot(page);
  await settleBackground(page);
  await page.evaluate(() => ((window as any).__plumbline.screen = "share"));
  await page.waitForTimeout(1500);

  await expect
    .poll(async () => Object.values(await bandCached(page)).every(Boolean), { timeout: 60_000 })
    .toBe(true);

  const asked: string[] = await page.evaluate(() => {
    const s = (window as any).__plumbline;
    const seen: string[] = [];
    (window as any).__asked = seen;
    const call = s.rpc.call.bind(s.rpc);
    s.rpc.call = (method: string, ...args: unknown[]) => {
      seen.push(method);
      return call(method, ...args);
    };
    return seen;
  });
  await page.getByRole("button", { name: "Study" }).first().click();
  await expect(page.locator("section.band").first()).toBeVisible({ timeout: 30_000 });

  const band = ["plans", "memoryDue", "suggestedWeaves", "readingBooks"];
  const refetched = (await page.evaluate(() => (window as any).__asked as string[])).filter((m) =>
    band.includes(m),
  );
  expect(refetched, `the hub re-asked for ${JSON.stringify(refetched)}`).toEqual([]);
  void asked;

  await expect(page.locator("section.band .skeleton")).toHaveCount(0);
  await expect(page.locator("section.band .settled").first()).toBeVisible();
});

test("a write re-warms the hub instead of leaving it cold", async ({ page }) => {
  await boot(page);
  await settleBackground(page);
  await expect
    .poll(async () => Object.values(await bandCached(page)).every(Boolean), { timeout: 60_000 })
    .toBe(true);

  await page.evaluate(() => ((window as any).__plumbline.screen = "share"));
  await page.waitForTimeout(1500);

  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    const seen: string[] = [];
    (window as any).__afterWrite = seen;
    const call = s.rpc.call.bind(s.rpc);
    s.rpc.call = (method: string, ...args: unknown[]) => {
      seen.push(method);
      return call(method, ...args);
    };
  });

  await page.evaluate(async () => {
    const s = (window as any).__plumbline;
    await s.author("tagAdd", "warm-test", "verse", "John 3:16", null, new Date().toISOString());
  });

  await expect
    .poll(
      async () => {
        const seen: string[] = await page.evaluate(() => (window as any).__afterWrite);
        return ["suggestedWeaves", "readingBooks", "tags"].every((m) => seen.includes(m));
      },
      { timeout: 60_000 },
    )
    .toBe(true);

  await expect
    .poll(
      async () =>
        await page.evaluate(() =>
          ((window as any).__plumbline.q("tags")?.tags ?? []).map((t: any) => String(t.name)),
        ),
      { timeout: 30_000 },
    )
    .toContain("warm-test");
});
