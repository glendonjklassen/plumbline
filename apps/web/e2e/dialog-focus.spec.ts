import { expect, test, type Page } from "@playwright/test";
import { topBar } from "./chrome-helpers";

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await topBar(page);
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
}

async function onSession(page: Page, body: string): Promise<void> {
  await page.evaluate(`(async () => { const s = window.__plumbline; ${body}; })()`);
}

async function focusInside(page: Page, sel: string): Promise<boolean> {
  return await page.evaluate((s) => {
    const box = document.querySelector(s);
    const a = document.activeElement;
    return !!box && !!a && (box === a || box.contains(a));
  }, sel);
}

async function focusName(page: Page): Promise<string> {
  return await page.evaluate(() => {
    const a = document.activeElement as HTMLElement | null;
    if (!a) return "<nothing>";
    const label = a.getAttribute("aria-label") || (a.textContent ?? "").trim().slice(0, 30);
    return `${a.tagName.toLowerCase()}${a.className ? "." + String(a.className).split(" ")[0] : ""}${
      label ? ` "${label}"` : ""
    }`;
  });
}

const DIALOGS: { name: string; open: string; sel: string }[] = [
  { name: "keyboard shortcuts", open: `s.showShortcuts = true`, sel: `[aria-label="Keyboard shortcuts"]` },
  { name: "the passage navigator", open: `s.bookNavFor = 0`, sel: `[aria-label="Go to a passage"]` },
  { name: "history", open: `s.showHistory = true`, sel: `[data-surface="history"]` },
  { name: "settings", open: `s.showSettings = true`, sel: `[data-surface="settings"]` },
  { name: "backup", open: `s.showBackup = true`, sel: `[data-surface="backup"]` },
  { name: "mark chapter read", open: `s.markReadFor = { book: "Gen", chapter: 1 }`, sel: `[data-surface="mark read"]` },
  { name: "the tag picker", open: `s.tagPickFor = "John 3:16"`, sel: `[data-surface="tag picker"]` },
  { name: "the thread picker", open: `s.threadPickFor = "John 3:16"`, sel: `[data-surface="thread picker"]` },
  { name: "the passage picker", open: `s.memorizePassageFrom = "John 3:16"`, sel: `[data-surface="passage picker"]` },
  { name: "the text prompt", open: `void s.askText("Note", "", true)`, sel: `[aria-label="Note"]` },
  {
    name: "the confirmation",
    open: `void s.askConfirm("Delete this?", "Body", "Delete")`,
    sel: `[data-surface="confirm"]`,
  },
  {
    name: "the tag weave sheet",
    open:
      `await s.author("tagAdd", "Focus sweep", "verse", "John 3:16", null, new Date().toISOString());` +
      `s.tagWeaveFor = 0`,
    sel: `[data-surface="tag weave"]`,
  },
];

test("every dialog takes focus, holds Tab, and closes on Escape", async ({ page }) => {
  await boot(page);

  for (const d of DIALOGS) {
    await onSession(page, `s.dismissTransient()`);
    await onSession(page, d.open);
    const box = page.locator(d.sel);
    await expect(box, `${d.name} should open`).toBeVisible({ timeout: 20_000 });

    expect(
      await focusInside(page, d.sel),
      `opening ${d.name} left focus outside it — on ${await focusName(page)}`,
    ).toBe(true);

    for (let i = 0; i < 5; i++) {
      await page.keyboard.press("Tab");
      if (!(await focusInside(page, d.sel))) {
        throw new Error(
          `Tab walked out of ${d.name}, onto ${await focusName(page)} — ` +
            `the page behind a modal is not somewhere Tab may go`,
        );
      }
    }
    const count = await box.evaluate(
      (el) =>
        Array.from(
          el.querySelectorAll<HTMLElement>(
            "a[href],button:not([disabled]),input:not([disabled]),select:not([disabled])," +
              "textarea:not([disabled]),summary,[tabindex]:not([tabindex='-1'])",
          ),
        ).filter((c) => c.getClientRects().length > 0).length,
    );
    if (count > 0) {
      await box.evaluate((el) => {
        const items = Array.from(
          el.querySelectorAll<HTMLElement>(
            "a[href],button:not([disabled]),input:not([disabled]),select:not([disabled])," +
              "textarea:not([disabled]),summary,[tabindex]:not([tabindex='-1'])",
          ),
        ).filter((c) => c.getClientRects().length > 0);
        items[items.length - 1].focus();
      });
      await page.keyboard.press("Tab");
      if (!(await focusInside(page, d.sel))) {
        throw new Error(`Tab off the END of ${d.name} escaped onto ${await focusName(page)}`);
      }
      await box.evaluate((el) => {
        const items = Array.from(
          el.querySelectorAll<HTMLElement>(
            "a[href],button:not([disabled]),input:not([disabled]),select:not([disabled])," +
              "textarea:not([disabled]),summary,[tabindex]:not([tabindex='-1'])",
          ),
        ).filter((c) => c.getClientRects().length > 0);
        items[0].focus();
      });
      await page.keyboard.press("Shift+Tab");
      if (!(await focusInside(page, d.sel))) {
        throw new Error(`Shift+Tab off the FRONT of ${d.name} escaped onto ${await focusName(page)}`);
      }
    }

    await page.keyboard.press("Escape");
    await expect(box, `Escape did not close ${d.name}`).toHaveCount(0, { timeout: 5_000 });
  }

  await onSession(page, `s.dismissTransient()`);
});

test("Escape closes a dialog from inside a text field", async ({ page }) => {
  await boot(page);

  await onSession(page, `s.threadPickFor = "John 3:16"`);
  const sheet = page.locator('[data-surface="thread picker"]');
  await expect(sheet).toBeVisible({ timeout: 20_000 });
  const field = page.getByPlaceholder("New passage list…");
  await field.click();
  await field.fill("half a name");
  expect(await focusName(page)).toContain("input");
  await page.keyboard.press("Escape");
  await expect(sheet).toHaveCount(0, { timeout: 5_000 });

  await page.evaluate(() => {
    (window as any).__prompt = "pending";
    void (window as any).__plumbline
      .askText("Note", "", true)
      .then((v: string | null) => ((window as any).__prompt = v === null ? "null" : `text:${v}`));
  });
  const prompt = page.locator('[aria-label="Note"]');
  await expect(prompt).toBeVisible({ timeout: 20_000 });
  expect(await focusName(page), "the prompt did not put the caret in its own field").toContain(
    "textarea",
  );
  await page.keyboard.type("a sentence the reader was part-way through");
  await page.keyboard.press("Escape");
  await expect(prompt).toHaveCount(0, { timeout: 5_000 });
  expect(
    await page.evaluate(() => (window as any).__prompt),
    "Escape left the caller of askText awaiting a promise that never settled",
  ).toBe("null");
});

test("closing a dialog gives focus back to the control that opened it", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await boot(page);

  const passage = page.locator("header .chapter-nav .passage");
  await passage.focus();
  await passage.press("Enter");
  const dialog = page.locator('[role="dialog"][aria-label="Go to a passage"]');
  await expect(dialog).toBeVisible({ timeout: 20_000 });
  expect(await focusInside(page, '[role="dialog"][aria-label="Go to a passage"]')).toBe(true);

  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0, { timeout: 5_000 });
  expect(
    await page.evaluate(() => (document.activeElement as HTMLElement | null)?.className ?? ""),
    "closing the dialog dropped focus onto body instead of returning it to the control that opened it",
  ).toContain("passage");
});

test("Escape in a nested confirmation closes only the confirmation", async ({ page }) => {
  await boot(page);
  await onSession(
    page,
    `await s.author("threadAdd", "Nesting test", "John 3:16", null, new Date().toISOString());` +
      `s.threadPickFor = "John 3:16"`,
  );
  const sheet = page.locator('[data-surface="thread picker"]');
  await expect(sheet).toBeVisible({ timeout: 20_000 });
  await sheet.getByTitle("Delete this passage list").first().click();

  const confirm = page.locator('[data-surface="confirm"]');
  await expect(confirm).toBeVisible({ timeout: 20_000 });
  expect(
    await focusInside(page, '[data-surface="confirm"]'),
    "the confirmation did not take focus from the sheet that asked it",
  ).toBe(true);

  await page.keyboard.press("Escape");
  await expect(confirm).toHaveCount(0, { timeout: 5_000 });
  await expect(sheet, "Escape closed the sheet underneath as well").toBeVisible();
  await expect(sheet.getByText("Nesting test")).toBeVisible();

  await onSession(page, `s.dismissTransient()`);
});

test("Tab wraps around inside a dialog", async ({ page }) => {
  await boot(page);
  await onSession(page, `void s.askConfirm("Delete this?", "Body", "Delete")`);
  const confirm = page.locator('[data-surface="confirm"]');
  await expect(confirm).toBeVisible({ timeout: 20_000 });

  const active = () => page.evaluate(() => (document.activeElement?.textContent ?? "").trim());
  expect(await page.evaluate(() => document.activeElement === document.querySelector('[data-surface="confirm"]')))
    .toBe(true);

  await page.keyboard.press("Tab");
  expect(await active()).toBe("Cancel");
  await page.keyboard.press("Tab");
  expect(await active()).toBe("Delete");
  await page.keyboard.press("Tab");
  expect(await active(), "Tab past the last control should wrap to the first").toBe("Cancel");
  await page.keyboard.press("Shift+Tab");
  expect(await active(), "Shift+Tab off the front should wrap to the last").toBe("Delete");

  await page.keyboard.press("Escape");
  await expect(confirm).toHaveCount(0, { timeout: 5_000 });
});

test("a dialog with no focusable control still holds focus", async ({ page }) => {
  await boot(page);
  await onSession(page, `s.config.history = []; s.showHistory = true`);
  const sheet = page.locator('[data-surface="history"]');
  await expect(sheet).toBeVisible({ timeout: 20_000 });
  expect(
    await sheet.evaluate((el) => el.querySelectorAll("button, a[href], input").length),
    "this test needs a dialog with nothing focusable in it",
  ).toBe(0);

  expect(await page.evaluate(() => document.activeElement === document.querySelector('[data-surface="history"]')))
    .toBe(true);
  await page.keyboard.press("Tab");
  expect(await focusInside(page, '[data-surface="history"]'), "Tab escaped an empty dialog onto body").toBe(
    true,
  );
  await page.keyboard.press("Escape");
  await expect(sheet).toHaveCount(0, { timeout: 5_000 });
});

async function axLive(page: Page): Promise<{ live: string; text: string }[]> {
  const cdp = await page.context().newCDPSession(page);
  const { nodes } = (await cdp.send("Accessibility.getFullAXTree" as any)) as any;
  await cdp.detach();
  const kept = (nodes as any[]).filter((n) => !n.ignored && n.role?.value !== "InlineTextBox");
  const byId = new Map(kept.map((n) => [n.nodeId, n]));
  const text = (n: any): string =>
    [
      String(n.name?.value ?? "") || String(n.value?.value ?? ""),
      ...(n.childIds ?? []).map((id: string) => byId.get(id)).filter(Boolean).map(text),
    ]
      .join(" ")
      .trim();
  return kept
    .filter((n) => (n.properties ?? []).some((p: any) => p.name === "live" && p.value?.value))
    .map((n) => ({ live: String((n.properties ?? []).find((p: any) => p.name === "live").value.value), text: text(n) }));
}

test("the toast is announced", async ({ page }) => {
  await boot(page);
  await onSession(page, `s.showToast("Focus sweep toast")`);
  const toast = page.locator(".toast");
  await expect(toast).toHaveText("Focus sweep toast");
  await expect(toast).toHaveAttribute("role", "status");

  await expect
    .poll(
      async () => {
        await onSession(page, `s.showToast("Focus sweep toast")`);
        return (await axLive(page)).filter((r) => r.text.includes("Focus sweep toast")).map((r) => r.live);
      },
      { timeout: 15_000, message: "the toast is not a live region, so nothing will speak it" },
    )
    .toEqual(["polite"]);
});
