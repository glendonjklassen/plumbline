import { expect, test } from "@playwright/test";
import { settleBackground } from "./settle";

// A surface open while the engine finishes loading keeps what it shows.
//
// After first text the worker lands the dictionary (`coreReady`) and then finishes its indexes
// (`warmReady`). Each used to empty the session's whole read cache, so a list on screen went back
// to its loading line and refilled: the hymn list and the navigator's reading map blinked two or
// three times in the first seconds of a visit. `Session.refresh()` re-asks instead and keeps each
// answer until its new one lands.
//
// It can fail against the bug, reasoned and not mutated: the hymnal's file arrives with
// `coreReady`, so the rows first appear after it and BEFORE `warmReady`, which is a second or
// more of sliced index building later. With the old `invalidate()` there, `q("hymnal")` answers
// null until the worker replies, `index` is `[]`, and the `{#each}` is replaced by the loading
// paragraph: the observer below sees the row count go from many to zero. The observer is
// installed only once rows exist, and `settleBackground` waits until the warm has finished, so
// `warmReady` always falls inside the watched window.

test.setTimeout(240_000);

test("the hymn list stays drawn while the engine finishes loading", async ({ page }) => {
  await page.goto("/");
  await expect(page.locator(".pane canvas").first()).toBeVisible({ timeout: 90_000 });
  await page.evaluate(() => ((window as any).__plumbline.screen = "hymnal"));
  await expect(page.locator(".row").first()).toBeVisible({ timeout: 60_000 });

  await page.evaluate(() => {
    const host = document.querySelector('section[aria-label="Hymnal"]')!;
    (window as any).__emptied = 0;
    new MutationObserver(() => {
      if (host.querySelectorAll(".row").length === 0) (window as any).__emptied++;
    }).observe(host, { childList: true, subtree: true });
  });
  await settleBackground(page);
  expect(await page.evaluate(() => (window as any).__emptied)).toBe(0);
  expect(await page.locator(".row").count()).toBeGreaterThan(5);
});
