import { expect, test, type Page } from "@playwright/test";

// Settings › Advanced, 2026-12-13: a theme that glows lights the reader's
// page and none of the app's own text; a tagged verse and a verse with a note
// can be lit in the reader; each kind of glow has its own colour; and the
// weave dots can be turned off.
//
// Can each fail? The app's text carried a `text-shadow` on `body` under
// `data-glow`, so the menu, the toast and Settings all read something other
// than "none" before. The lit verse, its colour and the dots are read from
// what the painter draws, through a canvas whose shadowed fills are counted
// and their colours kept: with `glowTagged` off no word of an ordinary verse
// is filled under a shadow on Nord, and under the old painter none was
// whatever the setting said. A colour kept for the wrong kind, or one colour
// for every kind, leaves the tagged verse's teal out of what was drawn or
// puts it on the note's verse too.

async function boot(page: Page): Promise<void> {
  await page.goto("/");
  await expect(page.locator(".subtitle")).toHaveText(/\w+ \d+/, { timeout: 90_000 });
}

const set = (page: Page, patch: Record<string, unknown>): Promise<void> =>
  page.evaluate((patch) => {
    const s = (window as any).__plumbline;
    Object.assign(s.config, patch);
    s.saveConfig();
  }, patch);

test("the app's own text is not lit by a theme that glows", async ({ page }) => {
  await boot(page);
  await set(page, { theme: "revelation" });
  await expect(page.locator("html")).toHaveAttribute("data-glow");
  const shadow = (sel: string) => page.locator(sel).first().evaluate((el) => getComputedStyle(el).textShadow);

  expect(await shadow("body")).toBe("none");
  await page.evaluate(() => ((window as any).__plumbline.menuOpen = true));
  await expect(page.locator('[role="menu"] button').first()).toBeVisible();
  expect(await shadow('[role="menu"] button')).toBe("none");
  await page.evaluate(() => (window as any).__plumbline.showToast("Saved"));
  await expect(page.locator(".toast.brief")).toBeVisible();
  expect(await shadow(".toast.brief")).toBe("none");
  await page.evaluate(() => {
    const s = (window as any).__plumbline;
    s.menuOpen = false;
    s.showSettings = true;
    s.settingsPage = "appearance";
  });
  await expect(page.locator(".toggle .name").first()).toBeAttached();
  expect(await shadow(".toggle .name")).toBe("none");
});

test("a tagged verse and a verse with a note are lit, and the weave dots can be turned off", async ({ page }) => {
  // Count what the reader's canvas draws: body words filled under a shadow,
  // and the small gutter discs.
  await page.addInitScript(() => {
    const probe = ((window as any).__paint = { lit: 0, dots: 0, colors: [] as string[], blur: 0 });
    const proto = CanvasRenderingContext2D.prototype;
    const fillText = proto.fillText;
    proto.fillText = function (this: CanvasRenderingContext2D, ...a: any[]) {
      if (this.shadowBlur > 0 && !/^bold /.test(this.font)) {
        probe.lit++;
        probe.blur = this.shadowBlur;
        if (!probe.colors.includes(this.shadowColor)) probe.colors.push(this.shadowColor);
      }
      return (fillText as any).apply(this, a);
    };
    const arc = proto.arc;
    proto.arc = function (this: CanvasRenderingContext2D, ...a: any[]) {
      if (a[2] < 3) probe.dots++;
      return (arc as any).apply(this, a);
    };
  });
  await boot(page);
  await set(page, { theme: "nord" });
  const s = () => page.evaluate(() => {
    const st = (window as any).__plumbline;
    return `${st.panes[0].book} ${st.panes[0].chapter}`;
  });
  const chapter = await s();
  // Whatever one more paint draws, with the counts started afresh.
  const painted = async (): Promise<{ lit: number; dots: number; colors: string[]; blur: number }> => {
    await page.evaluate(
      () =>
        new Promise<void>((done) => {
          const st = (window as any).__plumbline;
          requestAnimationFrame(() => {
            (window as any).__paint.lit = 0;
            (window as any).__paint.dots = 0;
            (window as any).__paint.colors = [];
            st.panes[0].scrollY = st.panes[0].scrollY === 0 ? 1 : 0;
            requestAnimationFrame(() => requestAnimationFrame(() => done()));
          });
        }),
    );
    return page.evaluate(() => ({ ...(window as any).__paint }));
  };

  await page.evaluate(async (chapter) => {
    const st = (window as any).__plumbline;
    await st.author("tagAdd", "Glow probe", "verse", `${chapter}:1`, null, "2026-12-13T00:00:00Z");
    await st.author("userNoteAdd", `${chapter}:2`, "glow probe", "2026-12-13T00:00:00Z");
  }, chapter);

  // A verse with a note is lit without being asked (2026-12-20). Can it fail?
  // The note's halo was off until switched on, and nothing was lit here.
  await expect.poll(async () => (await painted()).lit).toBeGreaterThan(0);
  await set(page, { glowNotesOff: true });
  await expect.poll(async () => (await painted()).lit).toBe(0);
  await set(page, { glowTagged: true });
  await expect.poll(async () => (await painted()).lit).toBeGreaterThan(0);
  const tagged = (await painted()).lit;
  await set(page, { glowNotesOff: undefined });
  await expect.poll(async () => (await painted()).lit).toBeGreaterThan(tagged);

  // A colour for the tagged verse alone: its words are haloed in the theme's
  // teal, and the note's verse keeps the default.
  const teal = await page.evaluate(() => (window as any).__plumbline.palette.planTeal as string);
  await page.evaluate(() => (window as any).__plumbline.setGlowColor("tagged", "teal"));
  await expect.poll(async () => (await painted()).colors).toContain(teal);
  expect((await painted()).colors.length).toBeGreaterThan(1);
  await set(page, { glowNotesOff: true });
  await expect.poll(async () => (await painted()).colors).toEqual([teal]);

  // The high strength: a wider halo, and each lit word filled twice.
  // Polled, both of them: one paint sampled alone can be the frame before the
  // setting landed.
  let normal = await painted();
  await expect.poll(async () => (normal = await painted()).lit).toBeGreaterThan(0);
  await set(page, { glowStrength: "high" });
  await expect.poll(async () => (await painted()).blur).toBeGreaterThan(normal.blur);
  await expect.poll(async () => (await painted()).lit).toBe(normal.lit * 2);
  await set(page, { glowStrength: undefined });
  await expect.poll(async () => (await painted()).blur).toBe(normal.blur);

  // A verse being memorized is lit by its own switch. Can it fail? There was
  // no such switch: with the other two off below, nothing on the page is lit.
  await set(page, { glowTagged: undefined, glowNotesOff: true, glowMemorizedOff: true });
  await expect.poll(async () => (await painted()).lit).toBe(0);
  await page.evaluate(
    (chapter) => (window as any).__plumbline.author("memoryAdd", `${chapter}:4`, new Date().toISOString()),
    chapter,
  );
  await set(page, { glowMemorizedOff: undefined });
  await expect.poll(async () => (await painted()).lit).toBeGreaterThan(0);
  await set(page, { glowMemorizedOff: true });

  await expect.poll(async () => (await painted()).lit).toBe(0);

  // The dots: a weave link from this chapter's third verse draws one, and the
  // switch takes every dot away.
  await page.evaluate(
    (chapter) => (window as any).__plumbline.author("weaveAddLink", "Glow probe", `${chapter}:3`, "Rom 5:8", "2026-12-13T00:00:00Z"),
    chapter,
  );
  await expect.poll(async () => (await painted()).dots).toBeGreaterThan(0);
  await set(page, { weaveDotsOff: true });
  await expect.poll(async () => (await painted()).dots).toBe(0);
  await expect
    .poll(async () => ((await page.evaluate(() => (window as any).__plumbline.rpc.static("configLoad"))) as any)?.weaveDotsOff, { timeout: 15_000 })
    .toBe(true);
});
