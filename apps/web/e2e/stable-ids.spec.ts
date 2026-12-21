import { expect, test, type Page } from "@playwright/test";

test.setTimeout(120_000);

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page).toHaveTitle("Plumbline Bible");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

async function authoredFile(page: Page, path: string): Promise<string> {
  const text = await page.evaluate(async (want) => {
    const files = new Map<string, Uint8Array>(await (window as any).__plumbline.rpc.exportUserData());
    const bytes = files.get(want);
    return bytes ? new TextDecoder().decode(bytes) : null;
  }, path);
  expect(text, `${path} is not in the exported tree`).not.toBeNull();
  return text as string;
}

const HEX32 = /^[0-9a-f]{32}$/;

test("an authored tag carries an id and a stamp the browser's own clock agrees with", async ({ page }) => {
  await boot(page);

  const sent = "2026-08-01T00:00:00Z";
  const err = await page.evaluate(
    async (added) => await (window as any).__plumbline.engine.tagAdd("Clockwork", "verse", "John 3:16", null, added),
    sent,
  );
  expect(err, "tagAdd failed").toBeNull();

  const tag = JSON.parse(await authoredFile(page, "tags/clockwork.json"));
  expect(tag.id, `id is not 32 lowercase hex: ${tag.id}`).toMatch(HEX32);
  expect(tag.updated).toBe(sent);
  expect(tag.created).toBe(sent);

  const before = await page.evaluate(() => new Date().toISOString());
  const removed = await page.evaluate(
    async () => await (window as any).__plumbline.engine.tagRemove("Clockwork", "verse", "John 3:16"),
  );
  expect(removed, "tagRemove failed").toBeNull();
  const after = await page.evaluate(() => new Date().toISOString());

  const mutated = JSON.parse(await authoredFile(page, "tags/clockwork.json"));
  expect(mutated.members, "the removal itself did not land").toEqual([]);
  expect(mutated.id, "the identity changed under a mutation").toBe(tag.id);

  const sec = (iso: string) => iso.slice(0, 19);
  expect(
    mutated.updated,
    `updated ${mutated.updated} is outside the window ${before}…${after} — a dead clock reads 1970-01-01T00:00:00Z`,
  ).toMatch(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}Z$/);
  expect(sec(mutated.updated) >= sec(before)).toBe(true);
  expect(sec(mutated.updated) <= sec(after)).toBe(true);
});

test("two objects authored in one session get different ids", async ({ page }) => {
  await boot(page);

  const stamp = "2026-08-02T00:00:00Z";
  const errs = await page.evaluate(async (added) => {
    const e = (window as any).__plumbline.engine;
    return [
      await e.tagAdd("Alpha ids", "verse", "John 1:1", null, added),
      await e.tagAdd("Omega ids", "verse", "Rev 22:13", null, added),
      await e.threadAdd("Thread ids", "Rom 3:23", null, added),
    ];
  }, stamp);
  expect(errs, "an authoring call failed").toEqual([null, null, null]);

  const ids: string[] = [];
  for (const path of ["tags/alpha-ids.json", "tags/omega-ids.json", "threads/thread-ids.json"]) {
    const id = JSON.parse(await authoredFile(page, path)).id;
    expect(id, `${path}: id is not 32 lowercase hex: ${id}`).toMatch(HEX32);
    ids.push(id);
  }
  expect(new Set(ids).size, `ids collided within one session: ${ids.join(", ")}`).toBe(3);
});
