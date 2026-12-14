<script lang="ts">
  // One Settings dialog: theme, text size / margin /
  // line-spacing sliders, copy format, bundled stock set.
  import ThemePicker from "./ThemePicker.svelte";
  import { getSession } from "../state/session.svelte";
  import { shippedBase } from "../lib/locale";
  import { DEFAULT_FONT, FONT_CSS_FAMILY, FONT_SCRIPT } from "../engine/fonts.generated";
  import { fontStackFor } from "../reader/measure";
  import { tick } from "svelte";
  import { modal } from "../lib/modal";
  import { planColorStyle } from "./planLook";
  import { completeOffline, surveyOffline, type OfflineSurvey } from "../engine/offline";
  import { PERF } from "../engine/perf";
  import type { WorkerDiagnostics } from "../engine/worker-client";
  import {
    deviceLocale,
    fill,
    hasOwnBible,
    hasOwnLexicon,
    languageLabel,
    languages,
    plural,
    readerFace,
    script,
    t, rememberLangChosen } from "../lib/i18n.svelte";

  const s = getSession();

  // The colours a glow can take: the six a plan may wear, as the core lists
  // them (`config::GLOW_COLORS` is `plan::COLORS`).
  const GLOW_COLORS = $derived((s.q("plans", "")?.colors ?? []) as string[]);
  /** The configured Sunday service start as an `<input type="time">` value —
   *  "HH:MM", or "" when never set. */
  function serviceTimeValue(): string {
    const m = s.config.sundayService;
    if (typeof m !== "number") return "";
    return `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
  }

  /** The daily memorization cap (0 = no limit). Lived on the Plans screen's
   *  Memorize card until 2026-10-29; a number the reader sets once belongs here. */
  function setMemorizePerDay(e: Event): void {
    s.setMemorizePerDay(Number((e.currentTarget as HTMLInputElement).value));
  }
  function setServiceTime(e: Event): void {
    const v = (e.currentTarget as HTMLInputElement).value;
    if (!v) {
      // Cleared: back to the before-noon rule. undefined drops the key from the
      // snapshot, so the file loses it rather than storing a null.
      s.config.sundayService = undefined;
    } else {
      const [h, m] = v.split(":").map(Number);
      s.config.sundayService = h * 60 + m;
    }
    s.saveConfig();
  }

  /** The switch in progress: which language, and how far its Bible has come
   *  (null fraction = nothing to download). Drives the full-screen overlay at
   *  the bottom of this file. */
  let switching = $state<{
    endonym: string;
    fraction: number | null;
    /** The TARGET language's catalogue, falling back to the live one. */
    say: (id: string, args?: Record<string, string | number>) => string;
  } | null>(null);

  /** Choose a language, or `""` to follow the device. Reloads: book names come
   *  from the TOC, which the engine hands over once on boot and session.svelte.ts
   *  pins, so a live swap would leave "Genesis" in the passage navigator.
   *
   *  Flush, then await, then reload — `flushConfig` only posts the save, and a
   *  reload in the same tick tears the page down before the worker writes it.
   *  The overlay goes up before any await (this can take seconds), and speaks the
   *  TARGET language, so the sentence is fetched from its catalogue up front. */
  async function setLanguage(code: string): Promise<void> {
    if ((s.config.language ?? "") === code) return;
    s.config.language = code;
    // A CHOICE, which is what lets a later shared link's `?lang=` be declined —
    // see `langChosen`.
    rememberLangChosen(!!code);
    const target = await s.rpc
      .static("i18nCatalog", code, deviceLocale())
      .then((c: any) => c?.strings ?? null)
      .catch(() => null);
    const say = (id: string, args?: Record<string, string | number>) =>
      target?.[id] ? fill(target[id], args) : t(id, args);
    switching = {
      endonym: languages().find((l) => l.code === code)?.endonym ?? code,
      fraction: null,
      say,
    };

    // The splash after the reload seeds itself from this key. It is otherwise
    // only written when a catalogue arrives — after the boot the splash belongs
    // to — so without this the reader gets an English splash mid-switch.
    try {
      localStorage.setItem("plumbline.lang", code || shippedBase(navigator.languages?.[0] ?? "en") || "en");
    } catch {
      // A private window costs one frame of the old language. Not worth failing.
    }

    s.flushConfig();
    await s.rpc.flush();
    // The text too, not just the interface. Failure must not block the switch —
    // `corpus_for` falls back to the KJV. The gate is `hasOwnBible` (the
    // catalogue's corpus role), never the DOWNLOAD list, which empties for a
    // language with no dictionary and let the reload race the very download it
    // needed. The question is "is that Bible on this device right now", so ask
    // the depot and install only if it is absent.
    if (hasOwnBible(code)) {
      const state = await s.rpc.langPackState(code).catch(() => null);
      if (state?.available && !state.installed) {
        switching = { ...switching!, fraction: 0 };
        s.rpc.onLangPackProgress = (f) => (switching = { ...switching!, fraction: f });
        await s.rpc.installLangPack(code).catch(() => false);
      }
    }
    location.reload();
  }

  /** English definitions over this language's own dictionary: flush, await,
   *  reload — setLanguage's discipline, because it is picked at open. */
  async function setBaseLexicon(off: boolean): Promise<void> {
    s.config.localizedLexiconOff = off;
    s.flushConfig();
    await s.rpc.flush();
    location.reload();
  }

  /** No `applyTheme()` here: the choice IS the input, and App.svelte's writer
   *  effects paint whatever it resolves to. A second caller would be a second
   *  owner of the same pixels. */
  function setTheme(theme: string): void {
    s.setTheme(theme);
  }
  function setNum(key: "bodySize" | "sideMargin" | "lineSpacing", v: number): void {
    s.config[key] = v;
    s.saveConfig();
  }
  /** The style knobs back to core::config's shipped defaults: size, spacing,
   *  margins, both faces, theme. Nothing else — reading aids and the reader's
   *  data are not "style". */
  async function defaultStyle(): Promise<void> {
    setTheme("system");
    setNum("bodySize", 20);
    setNum("sideMargin", 28);
    setNum("lineSpacing", 1.35);
    if ((s.config.chromeFont ?? DEFAULT_FONT) !== DEFAULT_FONT) s.setChromeFont(DEFAULT_FONT);
    // Last and guarded: the text face relayouts the chapter.
    if ((s.config.textFont ?? DEFAULT_FONT) !== DEFAULT_FONT) await setTextFont(DEFAULT_FONT);
  }
  async function toggleBundled(): Promise<void> {
    await s.rpc.setBundled(!s.bundledOn);
    s.flushConfig();
    location.reload(); // the engine re-opens with/without the stock set
  }

  // The suggested weaves, on request: 194 machine-proposed links, a download
  // rather than boot payload for a reader who may never open the weave library.
  let suggested = $state<{ available: boolean; installed: boolean; gzBytes: number } | null>(null);
  let installing = $state(false);
  let suggestedError = $state("");
  $effect(() => {
    void s.rpc.suggestedState().then(
      (st) => (suggested = st),
      // A pack with no bundle answers `available: false` rather than throwing, so
      // reaching here means the worker is unreachable and the row does not appear.
      () => (suggested = null),
    );
  });
  async function installSuggested(): Promise<void> {
    installing = true;
    suggestedError = "";
    try {
      await s.rpc.installSuggested();
      suggested = await s.rpc.suggestedState();
    } catch (e) {
      suggestedError =
        e instanceof Error && e.message ? t("settings.downloadFailedWhy", { why: e.message }) : t("settings.downloadFailed");
    } finally {
      installing = false;
    }
  }

  // Offline completeness: the answer to "will this work with no signal?", and
  // the repair when it wouldn't have.
  let offline = $state<OfflineSurvey | null>(null);
  let offlineBusy = $state(false);
  let offlineProgress = $state(0);
  const mb = (n: number) => `${(n / 1048576).toFixed(1)} MB`;
  // A claim about bytes only, never about whether this session has finished
  // PREPARING them — otherwise a phone holding every byte is told "still to
  // download" for as long as the engine is parsing. See `preparingNote`.
  const offlineComplete = $derived(!!offline && offline.missing.length === 0);
  /** What is still missing, in a sentence — the text itself never is. */
  const offlineSummary = $derived.by(() => {
    const files = offline?.missing.length ?? 0;
    if (files) {
      return plural("settings.offlineMissing.one", "settings.offlineMissing.other", files, {
        size: mb(offline!.missingBytes),
      });
    }
    return t("settings.offlineComplete");
  });
  $effect(() => {
    if (s.showSettings && !offlineBusy) void surveyOffline().then((r) => (offline = r));
  });

  async function downloadEverything(): Promise<void> {
    offlineBusy = true;
    offlineProgress = 0;
    try {
      offline = await completeOffline((f) => (offlineProgress = f));
    } catch {
      s.showToast(t("settings.offlineFailed"));
    } finally {
      offlineBusy = false;
      offlineProgress = 0;
    }
  }

  // Fresh timings whenever the dialog opens: background stages keep appending to
  // the boot trace. Read with PERF OFF too — `diagnostics` is not gated, so the
  // report header is identical in a release build; the numbers come back zeroed
  // there and `reportMeasurements` refuses to print them.
  let diag = $state<WorkerDiagnostics | null>(null);
  let copied = $state(false);
  $effect(() => {
    if (!s.showSettings) return;
    // One round trip, so trace, stall total and per-file costs share an instant;
    // separate reads drift while the background load is still running.
    void s.rpc
      .diagnostics()
      .then((d) => {
        diag = d;
        s.bootTrace = d.trace;
        s.turnTrace = d.turn;
      })
      // A dead worker rejects every call and this runs in every session. Nothing
      // in the header needs it, so a failure must not become an unhandled
      // rejection while the reader is reporting the crash that caused it.
      .catch(() => {});
  });

  /** The trace mixes kilobytes, counts and milliseconds under one label column;
   *  without this every row is suffixed " ms". */
  function unitOf(label: string): string {
    if (/\(KB\)$/.test(label)) return " KB";
    if (/^(worker font faces|items|wasm→JS)/.test(label)) return "";
    return " ms";
  }

  /** The header of a bug report: which build, which data, what kind of device.
   *  Not PERF-gated, and no line in here may become so — a release build with
   *  measurement off must still paste something answerable. */
  function reportHeader(): string[] {
    const nav = navigator as any;
    const c = nav.connection ?? {};
    const L: string[] = [];
    L.push(`Plumbline ${__APP_VERSION__} · build ${__BUILD_ID__} · engine ${s.engineVersion}`);
    // The pack version off the SESSION (it arrives in BootInfo), not out of the
    // diagnostics round trip: same `manifest.version`, but still there when the
    // worker is gone — which is when a report matters most.
    L.push(`data pack ${s.packVersion || "?"}${diag?.fromPin ? " (warm: stage 1 off the device)" : ""}`);
    L.push("");
    L.push("DEVICE");
    L.push(`  ua              ${navigator.userAgent}`);
    // The browser's OWN estimate — a byte count over a wall clock measures this
    // thread being busy, not the connection.
    L.push(`  connection      ${c.effectiveType ?? "?"} · downlink ${c.downlink ?? "?"} Mbps · rtt ${c.rtt ?? "?"} ms · saveData ${c.saveData ?? false}`);
    L.push(`  cpu threads     ${navigator.hardwareConcurrency ?? "?"}`);
    L.push(`  device memory   ${nav.deviceMemory ?? "?"} GB`);
    L.push(`  screen          ${screen.width}x${screen.height} @${devicePixelRatio}`);
    L.push(`  storage used    ${offline?.bytesOnDevice ? mb(offline.bytesOnDevice) : "?"} · persisted ${offline?.persisted ?? "?"}`);
    L.push(`  pack files      ${offline?.totalFiles ?? "?"} · missing ${offline?.missing.length ?? "?"}`);
    return L;
  }

  /** The measured half of a report. Missing whole rather than zeroed: with PERF
   *  off nothing is timed, and `total 0 ms across 0 stalls` reads as a device that
   *  never stalled rather than one nobody watched. */
  function reportMeasurements(): string[] {
    if (!PERF) return ["", "(this build is not measuring itself — no boot trace, no stall meter)"];
    const L: string[] = [];
    if (diag) {
      L.push("");
      L.push("ENGINE THREAD UNAVAILABLE");
      L.push(`  total           ${Math.round(diag.stall.totalMs)} ms across ${diag.stall.count} stalls`);
      L.push(`  worst single    ${Math.round(diag.stall.worstMs)} ms`);
      // Reported, and excluded from the numbers above: a hidden tab has its
      // timers and downloads frozen, which counts as engine work otherwise.
      L.push(`  page hidden     ${Math.round(diag.stall.hiddenMs)} ms (excluded above)`);
      L.push("  (time this thread could not answer a tap, a layout, OR its own downloads)");
      if (diag.slowCalls.length) {
        L.push("");
        L.push("SLOWEST ENGINE CALLS");
        for (const [name, ms] of diag.slowCalls) L.push(`  ${String(ms).padStart(7)} ms  ${name}`);
      }
      if (diag.packFiles.length) {
        L.push("");
        L.push("PACK FILES        ours = wall clock · net = the browser's own timing");
        for (const f of diag.packFiles) {
          const net = f.netMs == null ? "     -" : `${f.netMs}`.padStart(6);
          L.push(
            `  ${f.from.padEnd(7)} ours ${String(f.ms).padStart(6)} ms · net ${net} ms  ${(f.gzBytes / 1024).toFixed(0).padStart(6)} KB  ${f.path}`,
          );
        }
      }
      L.push("");
      L.push("BOOT");
      for (const [k, v] of diag.trace) L.push(`  ${k.padEnd(34)} ${v}${unitOf(k)}`);
      if (diag.turn.length) {
        L.push("");
        L.push("LAST CHAPTER TURN");
        for (const [k, v] of diag.turn) L.push(`  ${k.padEnd(34)} ${v}${unitOf(k)}`);
      }
    }
    return L;
  }

  /** The whole paste: the facts first, then whatever was measured. */
  function report(): string {
    return [...reportHeader(), ...reportMeasurements()].join("\n");
  }
  /** Shown as well as copied — the clipboard can be refused, and copying by hand
   *  needs text on screen. Derived, so what is read is what is copied. */
  const reportText = $derived(report());

  async function copyReport(): Promise<void> {
    const text = reportText;
    try {
      await navigator.clipboard.writeText(text);
      copied = true;
      setTimeout(() => (copied = false), 2000);
    } catch {
      // Clipboard needs a secure context and a user gesture, and some phone
      // browsers refuse anyway; fall back to the share sheet, then to the toast.
      try {
        await navigator.share?.({ text });
      } catch {
        s.showToast(t("settings.copyBlocked"));
      }
    }
  }

  // Tokens only: the label is looked up at render, so a language change repaints
  // the picker. Keep in step with core::theme::ThemeChoice and the worker's
  // THEME_TOKENS.
  const themes = [
    "system",
    "nord-light",
    "nord",
    "night",
    "light",
    "solarized-light",
    "solarized-dark",
    "gruvbox",
    "sepia",
    "tokyo-night",
    "rose-pine",
    "synthwave",
    "gruvbox-light",
    "rose-pine-dawn",
    "plain-light",
    "plain-dark",
          "sage",
          "blush",
          "lilac",
          "mulberry",
    "amber",
    "ember",
    "lagoon",
    "legal-pad",
    "riso",
    "newsprint",
    "mint",
    "revelation",
    "everforest",
    "kanagawa",
    "matte-black",
    "osaka-jade",
    "ristretto",
    "scriptorium",
    "blueprint",
    "phosphor",
  ] as const;
  const themeLabel: Record<(typeof themes)[number], string> = {
    system: "themeSystem",
    light: "themeLight",
    night: "themeNight",
    "solarized-light": "themeSolarizedLight",
    "solarized-dark": "themeSolarizedDark",
    gruvbox: "themeGruvbox",
    nord: "themeNord",
    "nord-light": "themeNordLight",
    sepia: "themeSepia",
    "tokyo-night": "themeTokyoNight",
    "rose-pine": "themeRosePine",
    synthwave: "themeSynthwave",
    "gruvbox-light": "themeGruvboxLight",
    "rose-pine-dawn": "themeRosePineDawn",
    "plain-light": "themePlainLight",
    "plain-dark": "themePlainDark",
    sage: "themeSage",
    blush: "themeBlush",
    lilac: "themeLilac",
    mulberry: "themeMulberry",
    amber: "themeAmber",
    ember: "themeEmber",
    lagoon: "themeLagoon",
    "legal-pad": "themeLegalPad",
    riso: "themeRiso",
    newsprint: "themeNewsprint",
    mint: "themeMint",
    revelation: "themeRevelation",
    everforest: "themeEverforest",
    kanagawa: "themeKanagawa",
    "matte-black": "themeMatteBlack",
    "osaka-jade": "themeOsakaJade",
    ristretto: "themeRistretto",
    scriptorium: "themeScriptorium",
    blueprint: "themeBlueprint",
    phosphor: "themePhosphor",
  };
  // The faces this language can be read in, straight off the generated registry
  // so a family added to scripts/subset-fonts.mjs appears here with no edit. The
  // label is the typeface's own name — a proper noun, so not in the catalogue.
  //
  // Filtered by SCRIPT (`core::font::Font::offered_for` is the same rule in
  // Rust): per-glyph fallback would paint Arabic in Amiri whatever was picked,
  // and since `FONT_SCALE` reads off the SELECTED token, offering Inter to an
  // Arabic reader would render Amiri at Inter's 0.87 — a mislabelled size slider.
  //
  // When exactly one face qualifies the pickers are not rendered at all;
  // `readerFace` in lib/i18n.svelte.ts resolves applied tokens to the script face.
  const fonts = $derived(
    Object.keys(FONT_CSS_FAMILY).filter((tok) => FONT_SCRIPT[tok] === script()),
  );
  const fontName = (token: string): string => FONT_CSS_FAMILY[token] ?? token;

  let fontBusy = $state(false);
  async function setTextFont(token: string): Promise<void> {
    // Awaited with the control disabled: the face must be in both the worker
    // (which measures) and this thread (which paints) before the relayout, and
    // on a slow connection that is a real download.
    fontBusy = true;
    try {
      await s.setTextFont(token);
    } finally {
      fontBusy = false;
    }
  }

  const copyOpts = ["verse", "verseRef", "verseMarkdown"] as const;
  const copyLabel = { verse: "copyVerse", verseRef: "copyVerseRef", verseMarkdown: "copyMarkdown" };

  // The pages of Settings, in the order the first screen lists them, each with
  // the id of its name. `s.settingsPage` is which one is open ("" = the list),
  // on the session so a link or a test can open Settings at a page.
  const PAGES = ["language", "appearance", "reading", "downloads", "report"] as const;
  type PageId = (typeof PAGES)[number];
  const pageName: Record<PageId, string> = {
    language: "settings.language",
    appearance: "settings.pageAppearance",
    reading: "settings.pageReading",
    downloads: "settings.pageDownloads",
    report: "settings.report",
  };
  /** What each page holds, in a few words under its name: the list has to say
   *  where a setting is before the reader opens anything (maintainer,
   *  2026-12-14: names alone did not). Language needs none. */
  const pageDesc: Partial<Record<PageId, string>> = {
    appearance: "settings.pageAppearanceDesc",
    reading: "settings.pageReadingDesc",
    downloads: "settings.pageDownloadsDesc",
    report: "settings.pageReportDesc",
  };
  const page = $derived(((PAGES as readonly string[]).includes(s.settingsPage) ? s.settingsPage : "") as PageId | "");
  /** What a row of the list shows beside its name: the current choice, for
   *  the pages where one word says it. */
  function pageValue(id: PageId): string {
    if (id === "language") {
      const l = languages().find((l) => l.code === s.config.language);
      return l ? languageLabel(l) : t("settings.languageDevice");
    }
    if (id === "appearance") {
      const key = themeLabel[s.themeChoice as (typeof themes)[number]];
      return key ? t(`settings.${key}`) : "";
    }
    return "";
  }
  // Closed, it opens on the list next time. Moving between the list and a
  // page puts the keyboard's focus on the way back, or on the row it left.
  let lastPage = "";
  $effect(() => {
    if (!s.showSettings) {
      s.settingsPage = "";
      lastPage = "";
      return;
    }
    const now = page;
    if (now === lastPage) return;
    const from = lastPage;
    lastPage = now;
    void tick().then(() => {
      const root = document.querySelector('[data-surface="settings"]');
      const target = now ? root?.querySelector("[data-settings-back]") : root?.querySelector(`[data-settings-open="${from}"]`);
      (target as HTMLElement | null)?.focus();
    });
  });
</script>

{#if s.showSettings}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="backdrop" onclick={() => (s.showSettings = false)}></div>
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-label={t("settings.title")}
    data-surface="settings"
    data-page={page}
    use:modal={{ close: () => (s.showSettings = false) }}
  >
    <div class="head">
      {#if page}
        <button class="back" data-settings-back aria-label={t("common.back")} onclick={() => (s.settingsPage = "")}>‹</button>
      {/if}
      <h2>{page ? t(pageName[page]) : t("settings.title")}</h2>
    </div>
    <div class="content">
      {#if page === ""}
        <!-- The first screen is a list of pages (maintainer, 2026-12-14). It was
             one scroll with an "Advanced" fold that had come to hold fifteen
             unrelated things, and the theme cards competed with all of it. A
             row says what its page holds, and carries its current value
             where one word says it. Everything about how the app looks is one
             page, the glow included: "Glow and marks" beside "Appearance" was
             two places to look for one thing. Five pages, and no more
             without a reason a reader would give: daily limits and the Sunday
             service are how the app is read, so they are on Reading, and
             Offline with the study sets is Downloads. -->
        <nav class="pages" aria-label={t("settings.title")}>
          {#each PAGES as id (id)}
            <button class="pagerow" data-settings-open={id} onclick={() => (s.settingsPage = id)}>
              <span class="body">
                <span class="name">{t(pageName[id])}</span>
                {#if pageDesc[id]}<span class="desc">{t(pageDesc[id]!)}</span>{/if}
              </span>
              <span class="value">{pageValue(id)}</span>
              <span class="chev" aria-hidden="true">›</span>
            </button>
          {/each}
        </nav>
      {:else if page === "language"}
      <!-- First: it decides what the rest of this dialog is written in, and a
           reader who cannot read the labels must not have to hunt for it. -->
      <p class="desc-note">{t("settings.languageDesc")}</p>
      <!-- Options are ENDONYMS, always — someone looking for German is looking
           for "Deutsch", in a dialog they may not be able to read. -->
      <select
        class="dropdown"
        aria-label={t("settings.language")}
        value={s.config.language ?? ""}
        onchange={(e) => void setLanguage((e.currentTarget as HTMLSelectElement).value)}
      >
        <option value="">{t("settings.languageDevice")}</option>
        {#each languages() as l (l.code)}
          <option value={l.code}>{languageLabel(l)}</option>
        {/each}
      </select>
      {#if hasOwnLexicon()}
        <!-- Escape hatch from a machine-translated dictionary back to the English
             original. Shown for any language the registry says has one of its
             own. Reloads: the dictionary is picked when the engine opens. -->
        <label class="toggle">
          <span class="body">
            <span class="name">{t("settings.baseLexicon")}</span>
            <span class="desc">{t("settings.baseLexiconDesc")}</span>
          </span>
          <input
            type="checkbox"
            checked={s.config.localizedLexiconOff === true}
            onchange={(e) => void setBaseLexicon(e.currentTarget.checked)}
          />
        </label>
      {/if}
      {:else if page === "appearance"}
      <ThemePicker
        {themes}
        label={(token) => t(`settings.${themeLabel[token as (typeof themes)[number]]}`)}
        value={s.themeChoice}
        name={t("settings.theme")}
        onpick={setTheme}
      />
      {#if fonts.length > 1}
        <hr />
        <p class="label">{t("settings.textFont")}</p>
        <select
          class="dropdown"
          aria-label={t("settings.textFont")}
          disabled={fontBusy}
          value={readerFace(s.config.textFont ?? DEFAULT_FONT)}
          onchange={(e) => setTextFont((e.currentTarget as HTMLSelectElement).value)}
        >
          {#each fonts as token (token)}
            <option value={token} style:font-family={fontStackFor(token)}>{fontName(token)}</option>
          {/each}
        </select>
        <p class="label">{t("settings.chromeFont")}</p>
        <select
          class="dropdown"
          aria-label={t("settings.chromeFont")}
          value={readerFace(s.config.chromeFont ?? DEFAULT_FONT)}
          onchange={(e) => s.setChromeFont((e.currentTarget as HTMLSelectElement).value)}
        >
          {#each fonts as token (token)}
            <option value={token} style:font-family={fontStackFor(token)}>{fontName(token)}</option>
          {/each}
        </select>
      {/if}
      <hr />
      <p class="label">{t("settings.textSize")}</p>
      <p class="aa" style:font-size="{Number(s.config.bodySize ?? 20)}px">Aa</p>
      <input
        type="range"
        min="14"
        max="30"
        value={Number(s.config.bodySize ?? 20)}
        oninput={(e) => setNum("bodySize", Number((e.target as HTMLInputElement).value))}
      />
      <p class="label">{t("settings.margin")}</p>
      <input
        type="range"
        min="16"
        max="56"
        value={Number(s.config.sideMargin ?? 28)}
        oninput={(e) => setNum("sideMargin", Number((e.target as HTMLInputElement).value))}
      />
      <p class="label">{t("settings.lineSpacing")}</p>
      <input
        type="range"
        min="1.2"
        max="2"
        step="0.05"
        value={Number(s.config.lineSpacing ?? 1.35)}
        oninput={(e) => setNum("lineSpacing", Number((e.target as HTMLInputElement).value))}
      />
      <hr />
      <p class="label">{t("settings.glow")}</p>
        <!-- Four kinds of glow, each a switch with its own colour under it
             once it is on (maintainer, 2026-12-13). The theme's own is for
             the theme on screen: Revelation has it until it is turned off,
             any other dark theme once it is turned on, and it is not offered
             on a light theme, where a halo of dark ink is a smudge. The two
             on the reader's own verses are for every theme. The colour is
             picked from discs of the colours themselves, as the theme on
             screen has them: a dropdown of names showed nothing of what was
             being chosen. They are small, under the shell's 44px floor on
             purpose: three rows of seven at a thumb's size took the screen. -->
        {#snippet glowRow(kind: string, name: string, desc: string, on: boolean, toggle: () => void)}
          <label class="toggle">
            <span class="body">
              <span class="name">{name}</span>
              <span class="desc">{desc}</span>
            </span>
            <input type="checkbox" data-setting={kind === "text" ? "glow" : `glow-${kind}`} checked={on} onchange={toggle} />
          </label>
          {#if on}
            {@const chosen = (s.config.glowColors ?? {})[kind] ?? ""}
            <div class="glowcolor" role="group" aria-label={t("settings.glowColor")}>
              <!-- The ring first: the default, each text's own colour. -->
              <button
                class="own"
                class:on={chosen === ""}
                aria-pressed={chosen === ""}
                aria-label={t("plans.colorDefault")}
                title={t("plans.colorDefault")}
                data-glow-color={`${kind}:`}
                onclick={() => s.setGlowColor(kind, undefined)}
              ></button>
              {#each GLOW_COLORS as tok (tok)}
                <button
                  class:on={chosen === tok}
                  aria-pressed={chosen === tok}
                  aria-label={t(`plans.color.${tok}`)}
                  title={t(`plans.color.${tok}`)}
                  data-glow-color={`${kind}:${tok}`}
                  style={planColorStyle(tok)}
                  onclick={() => s.setGlowColor(kind, tok)}
                ></button>
              {/each}
            </div>
          {/if}
        {/snippet}
        {#if s.palette.dark === true}
          {@render glowRow("text", t("settings.glow"), t("settings.glowDesc"), s.palette.glow === true, () =>
            s.setGlow(s.palette.glow !== true),
          )}
        {/if}
        {@render glowRow("tagged", t("settings.glowTagged"), t("settings.glowTaggedDesc"), s.config.glowTagged === true, () => {
          s.config.glowTagged = s.config.glowTagged !== true ? true : undefined;
          s.saveConfig();
        })}
        {@render glowRow("notes", t("settings.glowNotes"), t("settings.glowNotesDesc"), s.config.glowNotes === true, () => {
          s.config.glowNotes = s.config.glowNotes !== true ? true : undefined;
          s.saveConfig();
        })}
        {@render glowRow("memorized", t("settings.glowMemorized"), t("settings.glowMemorizedDesc"), s.config.glowMemorized === true, () => {
          s.config.glowMemorized = s.config.glowMemorized !== true ? true : undefined;
          s.saveConfig();
        })}
        <!-- One strength for every glow, ordinary or high (maintainer,
             2026-12-14). A switch while there are two; the stored value is a
             token (`glowStrength`), so a third is not a second switch. -->
        <label class="toggle">
          <span class="body">
            <span class="name">{t("settings.glowStrong")}</span>
            <span class="desc">{t("settings.glowStrongDesc")}</span>
          </span>
          <input
            type="checkbox"
            data-setting="glowStrong"
            checked={s.config.glowStrength === "high"}
            onchange={() => {
              s.config.glowStrength = s.config.glowStrength === "high" ? undefined : "high";
              s.saveConfig();
            }}
          />
        </label>
      <hr />
      <div class="row">
        <button class="action" disabled={fontBusy} onclick={() => void defaultStyle()}>{t("settings.defaultStyle")}</button>
      </div>
      <p class="desc-note">{t("settings.defaultStyleDesc")}</p>
      {:else if page === "reading"}
      {#if s.akjvAvailable}
        <!-- A choice, not a switch, so each option can say what it costs. Still a
             reading aid over the SAME text, not a version picker: the words stay
             the KJV's for memorize, Present, copy and share. -->
        <p class="label">{t("settings.wording")}</p>
        <label class="radio rich">
          <input
            type="radio"
            name="wording"
            checked={s.config.akjvOverlay !== true}
            onchange={() => void s.setAkjvOverlay(false)}
          />
          <span class="body">
            <span class="name">{t("settings.wordingClassic")}</span>
            <span class="desc">{t("settings.wordingClassicDesc")}</span>
          </span>
        </label>
        <label class="radio rich">
          <input
            type="radio"
            name="wording"
            checked={s.config.akjvOverlay === true}
            onchange={() => void s.setAkjvOverlay(true)}
          />
          <span class="body">
            <span class="name">{t("settings.wordingModern")}</span>
            <span class="desc">{t("settings.wordingModernDesc")}</span>
          </span>
        </label>
      {/if}
      {#if s.akjvAvailable}<hr />{/if}
      <!-- Both typography switches default ON, so `!== false` is the read: an
           absent key is a config from before the setting existed, not an opt-out.
           Numbers are a layout input (the worker re-lays out); italics repaint. -->
      <label class="toggle">
        <span class="body">
          <span class="name">{t("settings.verseNumbers")}</span>
          <span class="desc">{t("settings.verseNumbersDesc")}</span>
        </span>
        <input
          type="checkbox"
          checked={s.config.verseNumbers !== false}
          onchange={() => {
            s.config.verseNumbers = s.config.verseNumbers === false;
            s.saveConfig();
          }}
        />
      </label>
      <!-- Only does anything while the numbers are off, so it is disabled —
           not hidden — while they are on. -->
      <label class="toggle">
        <span class="body">
          <span class="name">{t("settings.verseNumbersSunday")}</span>
          <span class="desc">{t("settings.verseNumbersSundayDesc")}</span>
        </span>
        <input
          type="checkbox"
          data-setting="verseNumbersSunday"
          checked={s.config.verseNumbersSunday === true}
          disabled={s.config.verseNumbers !== false}
          onchange={() => {
            s.config.verseNumbersSunday = s.config.verseNumbersSunday !== true;
            s.saveConfig();
          }}
        />
      </label>
      <label class="toggle">
        <span class="body">
          <span class="name">{t("settings.versePerLine")}</span>
          <span class="desc">{t("settings.versePerLineDesc")}</span>
        </span>
        <input
          type="checkbox"
          checked={!!s.config.versePerLine}
          onchange={() => {
            s.config.versePerLine = !s.config.versePerLine;
            s.saveConfig();
          }}
        />
      </label>
      <label class="toggle">
        <span class="body">
          <span class="name">{t("settings.addedItalics")}</span>
          <span class="desc">{t("settings.addedItalicsDesc")}</span>
        </span>
        <input
          type="checkbox"
          checked={s.config.addedItalics !== false}
          onchange={() => {
            s.config.addedItalics = s.config.addedItalics === false;
            s.saveConfig();
          }}
        />
      </label>
      <label class="toggle">
        <span class="body">
          <span class="name">{t("settings.pageTurn")}</span>
          <span class="desc">{t("settings.pageTurnDesc")}</span>
        </span>
        <input
          type="checkbox"
          checked={!!s.config.pageTurn}
          onchange={() => {
            s.config.pageTurn = !s.config.pageTurn;
            s.saveConfig();
          }}
        />
      </label>
        <!-- Stored as the opt-out (`weaveDotsOff`), so the dots are on until
             turned off. -->
        <label class="toggle">
          <span class="body">
            <span class="name">{t("settings.weaveDots")}</span>
            <span class="desc">{t("settings.weaveDotsDesc")}</span>
          </span>
          <input
            type="checkbox"
            data-setting="weaveDots"
            checked={s.config.weaveDotsOff !== true}
            onchange={() => {
              s.config.weaveDotsOff = s.config.weaveDotsOff !== true ? true : undefined;
              s.saveConfig();
            }}
          />
        </label>
      <hr />
      <p class="label">{t("settings.copyFormat")}</p>
      <select
        class="dropdown"
        data-setting="copyStyle"
        aria-label={t("settings.copyFormat")}
        value={s.config.copyStyle ?? "verseRef"}
        onchange={(e) => {
          s.config.copyStyle = (e.currentTarget as HTMLSelectElement).value;
          s.saveConfig();
        }}
      >
        {#each copyOpts as token (token)}
          <option value={token}>{t(`settings.${copyLabel[token]}`)}</option>
        {/each}
      </select>
      <hr />
      <!-- Which thread the gospel button opens. The stored value is the thread's
           NAME, and the empty option means the default rather than "none" —
           storing "Romans Road" would freeze a name the reader can change.

           The displayed value repeats the resolver's existence check: a deleted
           thread behaves as the default, so the control must show the default
           rather than a blank select or a stale name. -->
      <p class="label">{t("settings.gospelThread")}</p>
      <p class="desc-note">{t("settings.gospelThreadDesc")}</p>
      <select
        class="dropdown"
        aria-label={t("settings.gospelThread")}
        value={(s.q("threads")?.threads ?? []).some((th: any) => th.name === s.config.gospelThread)
          ? s.config.gospelThread
          : ""}
        onchange={(e) => {
          s.config.gospelThread = (e.currentTarget as HTMLSelectElement).value;
          s.saveConfig();
        }}
      >
        <option value="">{t("settings.gospelThreadDefault")}</option>
        {#each (s.q("threads")?.threads ?? []) as th (th.name)}
          <option value={th.name}>{th.name}</option>
        {/each}
      </select>
      <hr />
      <!-- Everyday, not Advanced: the memorization cap is a number a reader
           sets once and may revisit, and it used to sit on the Plans screen's
           Memorize card where nobody expected a setting (maintainer, 2026-10-29). -->
      <label class="toggle">
        <span class="body">
          <span class="name">{t("settings.memorizePerDay")}</span>
          <span class="desc">{t("settings.memorizePerDayDesc")}</span>
        </span>
        <input
          type="number"
          class="num"
          min="0"
          max="500"
          step="1"
          value={s.memorizePerDay}
          onchange={setMemorizePerDay}
          data-surface="memorize-per-day"
        />
      </label>
      <label class="toggle">
        <span class="body">
          <span class="name">{t("settings.prayersPerDay")}</span>
          <span class="desc">{t("settings.prayersPerDayDesc")}</span>
        </span>
        <input
          type="number"
          class="num"
          min="0"
          max="500"
          step="1"
          value={s.prayersPerDay}
          onchange={(e) => s.setPrayersPerDay(Number((e.currentTarget as HTMLInputElement).value))}
          data-surface="prayers-per-day"
        />
      </label>
      <hr />
      <label class="toggle">
        <span class="body">
          <span class="name">{t("settings.sundayService")}</span>
          <span class="desc">{t("settings.sundayServiceDesc")}</span>
        </span>
        <input type="time" class="time" value={serviceTimeValue()} onchange={setServiceTime} />
      </label>
      <!-- The whole feature, not just its mark: off, every hour is the everyday
           seating. Stored as the opt-out (`serviceDetectionOff`), so it is on
           until turned off. The save re-asks the seating, so it takes effect at once. -->
      <label class="toggle">
        <span class="body">
          <span class="name">{t("settings.serviceDetection")}</span>
          <span class="desc">{t("settings.serviceDetectionDesc")}</span>
        </span>
        <input
          type="checkbox"
          data-setting="serviceDetection"
          checked={s.config.serviceDetectionOff !== true}
          onchange={() => {
            s.config.serviceDetectionOff = s.config.serviceDetectionOff !== true ? true : undefined;
            s.saveConfig();
          }}
        />
      </label>
      {:else if page === "downloads"}
      <p class="label">{t("settings.offline")}</p>
      <div class="offline">
        {#if offlineBusy}
          <span class="off-note">
            {t("settings.offlineDownloading", { percent: Math.round(offlineProgress * 100) })}
          </span>
          <div class="off-bar">
            <div
              class="off-fill"
              style:width={`${offlineProgress * 100}%`}
            ></div>
          </div>
        {:else if offlineComplete}
          <span class="off-ok">{t("settings.offlineOk")}</span>
          <span class="off-note">
            {t("settings.offlineNoConnection")}{offline?.bytesOnDevice
              ? ` ${t("settings.offlineUsing", { size: mb(offline.bytesOnDevice) })}`
              : ""}
          </span>
          <!-- "All downloaded" and "it will still be there" are different claims:
               browsers evict storage under pressure. Say which one is true. -->
          {#if offline?.persisted === false}
            <span class="off-note">{t("settings.offlineMayClear")}</span>
          {:else if offline?.persisted}
            <span class="off-note">{t("settings.offlinePermanent")}</span>
          {/if}
        {:else}
          <span class="off-note">{offlineSummary}</span>
          <button class="off-go" onclick={downloadEverything}>{t("settings.offlineGo")}</button>
        {/if}
      </div>
      <hr />
      <label class="toggle">
        <span class="body">
          <span class="name">{t("settings.bundled")}</span>
          <span class="desc">{t("settings.bundledDesc")} {t("settings.bundledReloads")}</span>
        </span>
        <input type="checkbox" checked={s.bundledOn} onchange={toggleBundled} />
      </label>
      {#if suggested?.available}
        <div class="toggle">
          <span class="body">
            <span class="name">{t("settings.suggested")}</span>
            <span class="desc">
              {#if suggested.installed}
                {t("settings.suggestedInstalled")}
              {:else}
                {t("settings.suggestedOffer", { kb: Math.round(suggested.gzBytes / 1024) })}
              {/if}
            </span>
          </span>
          {#if !suggested.installed}
            <button class="action" disabled={installing} onclick={installSuggested}>
              {installing ? t("settings.downloading") : t("settings.download")}
            </button>
          {/if}
        </div>
        {#if suggestedError}
          <p class="desc-note err">{suggestedError}</p>
        {/if}
      {/if}
      {:else if page === "report"}
      <!-- Always here, measuring build or not: the app ships with the perf switch
           off and a bug report still needs something to paste. -->
      <p class="desc-note">{t("settings.reportDesc")}</p>
      <div class="row">
        <button class="action" onclick={copyReport}>{copied ? t("settings.reportCopied") : t("settings.reportCopy")}</button>
      </div>
      <details class="diag">
        <summary>{t("settings.reportShow")}</summary>
        <pre class="report">{reportText}</pre>
      </details>
      <!-- i18n-ignore-start: PERF-only — renders only in a measuring build, and
           its contents are stage names out of the engine's own trace. -->
      {#if PERF && s.bootTrace.length}
        <hr />
        <details class="diag">
          <summary>Boot diagnostics — this device</summary>
          {#if diag}
            <p class="diag-sub">Engine thread unavailable</p>
            <table>
              <tbody>
                <tr>
                  <td>total, across {diag.stall.count} stalls</td>
                  <td class="ms">{Math.round(diag.stall.totalMs)} ms</td>
                </tr>
                <tr><td>worst single stall</td><td class="ms">{Math.round(diag.stall.worstMs)} ms</td></tr>
                <tr><td>page hidden (not counted)</td><td class="ms">{Math.round(diag.stall.hiddenMs)} ms</td></tr>
              </tbody>
            </table>
            <p class="diag-note">
              Time the engine could not answer a tap, a layout, or its own downloads. Time with the
              screen off or the tab in the background is excluded — the browser freezes both the
              engine and its downloads then, and counting it would read as a fault.
            </p>
          {/if}
          {#if diag?.slowCalls.length}
            <p class="diag-sub">Slowest engine calls</p>
            <table>
              <tbody>
                {#each diag.slowCalls as [name, ms], i (i)}
                  <tr><td>{name}</td><td class="ms">{ms} ms</td></tr>
                {/each}
              </tbody>
            </table>
          {/if}
          {#if diag?.packFiles.length}
            <p class="diag-sub">Pack files</p>
            <table>
              <tbody>
                {#each diag.packFiles as f, i (i)}
                  <tr>
                    <td>{f.from === "depot" ? "on device" : "downloaded"} · {f.path}</td>
                    <td class="ms">{f.ms} ms{f.netMs == null ? "" : ` · net ${f.netMs}`}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {/if}
          <p class="diag-sub">Boot</p>
          <table>
            <tbody>
              {#each s.bootTrace as [stage, n], i (i)}
                <tr><td>{stage}</td><td class="ms">{n}{unitOf(stage)}</td></tr>
              {/each}
            </tbody>
          </table>
          {#if s.turnTrace.length}
            <p class="diag-sub">Last chapter turn</p>
            <table>
              <tbody>
                {#each s.turnTrace as [stage, n], i (i)}
                  <tr><td>{stage}</td><td class="ms">{n}{unitOf(stage)}</td></tr>
                {/each}
              </tbody>
            </table>
          {/if}
        </details>
      {/if}
      <!-- i18n-ignore-end -->
      {/if}
    </div>
    <button class="done" onclick={() => (s.showSettings = false)}>{t("settings.done")}</button>
  </div>
{/if}

{#if switching}
  <!-- The language transition: full-screen and above everything, because the
       change takes the whole app with it (config write, maybe a 2 MB download,
       reload). Styled like the splash, which it hands straight over to. -->
  <div class="switching" role="status" aria-live="polite">
    <div class="sw-mark" aria-hidden="true">✦</div>
    <p class="sw-what">{switching.say("settings.switchingTo", { language: switching.endonym })}</p>
    {#if switching.fraction !== null}
      <div class="sw-bar">
        <div class="sw-fill" style:width="{Math.round(switching.fraction * 100)}%"></div>
      </div>
      <p class="sw-detail">{switching.say("settings.gettingTheBible", { language: switching.endonym, percent: Math.round(switching.fraction * 100) })}</p>
      <p class="sw-note">{switching.say("settings.gettingTheBibleNote")}</p>
    {/if}
  </div>
{/if}


<style>
  /* The language transition, in the splash's own look (App.svelte): it is
     replaced by the splash a moment later. System serif, like the splash. */
  .switching {
    position: fixed;
    inset: 0;
    z-index: 100; /* above the dialog (40/41) and the failure bar (70) */
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 0 24px;
    text-align: center;
    font-family: Georgia, "Times New Roman", serif;
    background: var(--paper, #fcf9f4);
    color: var(--ink, #211f1a);
  }
  .sw-mark {
    font-size: 28px;
    color: var(--gold, #7d632c);
  }
  .sw-what {
    font-size: calc(19px * var(--uiScale, 1));
  }
  .sw-bar {
    width: min(340px, 70vw);
    height: 5px;
    margin-top: 10px;
    border-radius: 3px;
    background: var(--rule, #d8cba8);
    overflow: hidden;
  }
  .sw-fill {
    height: 100%;
    background: var(--gold, #7d632c);
    border-radius: 3px;
    transition: width 0.15s ease;
  }
  .sw-detail {
    font-size: calc(13px * var(--uiScale, 1));
    color: var(--faded, #6c665d);
  }
  .sw-note {
    font-size: calc(12px * var(--uiScale, 1));
    color: var(--faded, #6c665d);
    opacity: 0.85;
    max-width: 30em;
  }

  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(20, 16, 8, 0.35);
    z-index: 40;
  }
  .dialog {
    position: fixed;
    z-index: 41;
    top: 8vh;
    left: 50%;
    transform: translateX(-50%);
    width: min(440px, 94vw);
    /* Less the destination bar, or the last setting sits under it. */
    max-height: calc(84vh - var(--bottomNavH, 0px));
    display: flex;
    flex-direction: column;
    background: var(--popupPaper, #f2eee6);
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 12px;
    padding: 18px;
    box-shadow: 0 12px 48px rgba(0, 0, 0, 0.25);
    gap: 10px;
    /* A floor, so the dialog does not shrink to a strip on a short page and
       jump back on the way out. */
    min-height: min(420px, calc(84vh - var(--bottomNavH, 0px)));
  }
  .content {
    flex: 1;
  }
  h2 {
    font-size: calc(17px * var(--uiScale, 1));
    font-weight: 600;
  }
  /* The title's line: the way back, when a page is open, then the name. */
  .head {
    display: flex;
    align-items: center;
    gap: 4px;
    min-height: 44px;
  }
  .head .back {
    font-size: calc(24px * var(--uiScale, 1));
    line-height: 1;
    color: var(--gold, #9e7d38);
    margin-inline-start: -12px;
  }
  /* The list of pages: a row each, its name, its value, a chevron. */
  .pages {
    display: flex;
    flex-direction: column;
  }
  .pagerow {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 2px;
    text-align: start;
    border-bottom: 1px solid var(--rule, #d8cba8);
    cursor: pointer;
  }
  .pagerow:last-child {
    border-bottom: 0;
  }
  .pagerow .body {
    flex: 1;
    display: flex;
    flex-direction: column;
    padding: 6px 0;
  }
  .pagerow .name {
    font-size: calc(15px * var(--uiScale, 1));
  }
  .pagerow .desc {
    font-size: calc(12px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .pagerow .value {
    font-size: calc(13px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .pagerow .chev {
    color: var(--faded, #8a8276);
    font-size: calc(18px * var(--uiScale, 1));
  }
  .diag summary {
    font-size: calc(13px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
    cursor: pointer;
  }
  .offline {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 0 2px 4px;
  }
  .off-ok {
    font-weight: 600;
    color: var(--tierHuman, #6f8f6a);
  }
  .off-note {
    font-size: calc(12.5px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
    line-height: 1.4;
  }
  .off-go {
    align-self: flex-start;
    font-size: calc(13px * var(--uiScale, 1));
    font-weight: 600;
    color: var(--gold, #9e7d38);
    border: 1px solid var(--gold, #9e7d38);
    border-radius: 6px;
    padding: 3px 12px;
  }
  .off-go:hover {
    background: color-mix(in srgb, var(--gold, #9e7d38) 12%, transparent);
  }
  .off-bar {
    height: 4px;
    border-radius: 2px;
    background: color-mix(in srgb, var(--gold, #9e7d38) 18%, transparent);
    overflow: hidden;
  }
  .off-fill {
    height: 100%;
    background: var(--gold, #9e7d38);
    transition: width 0.2s ease;
  }
  .diag-sub {
    margin-top: 8px;
    font-size: calc(12.5px * var(--uiScale, 1));
    font-weight: 600;
    color: var(--faded, #8a8276);
  }
  .diag table {
    width: 100%;
    margin-top: 6px;
    font-size: calc(12.5px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
    border-collapse: collapse;
  }
  .diag td {
    padding: 1px 0;
  }
  .diag .ms {
    text-align: end;
    font-variant-numeric: tabular-nums;
    color: var(--ink, #211f1a);
  }
  /* The fallback when the clipboard is refused, so it has to be selectable. */
  .report {
    margin-top: 6px;
    max-height: 38vh;
    overflow: auto;
    white-space: pre-wrap;
    /* The user-agent string is one ~130-character unbroken token; without this it
       widens the dialog past the edge of a phone. */
    overflow-wrap: anywhere;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: calc(11px * var(--uiScale, 1));
    line-height: 1.35;
    color: var(--faded, #8a8276);
    user-select: text;
  }
  .diag-note {
    margin-top: 4px;
    font-size: calc(11.5px * var(--uiScale, 1));
    line-height: 1.35;
    color: var(--faded, #8a8276);
  }
  .content {
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .toggle {
    display: flex;
    align-items: center;
    gap: 12px;
    cursor: pointer;
  }
  .toggle .body {
    flex: 1;
    display: flex;
    flex-direction: column;
  }
  .toggle .name {
    font-size: calc(15px * var(--uiScale, 1));
  }
  .toggle .desc {
    font-size: calc(12px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .toggle input,
  .radio input {
    accent-color: var(--gold, #9e7d38);
    width: 17px;
    height: 17px;
  }
  /* The time input is text-shaped, not a 17px checkbox square. `--popupPaper`,
     not `--popup`: the latter is not a palette variable, so it silently takes
     the light-cream fallback and vanishes on every dark theme. */
  .toggle input.time,
  .toggle input.num {
    width: auto;
    height: auto;
    font: inherit;
    font-size: calc(14px * var(--uiScale, 1));
    color: var(--ink, #211f1a);
    background: var(--popupPaper, #f2eee6);
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 6px;
    padding: 4px 6px;
  }
  .toggle input.num {
    width: 5.5em;
    font-variant-numeric: tabular-nums;
  }
  /* A glow's colour, under its switch: a row of small discs, each the colour
     itself, the chosen one ringed. The button is wider and taller than its
     disc so a finger still lands on it. */
  .glowcolor {
    display: flex;
    align-items: center;
    margin: -4px 0 6px -6px;
  }
  .glowcolor button {
    min-width: 0;
    min-height: 0;
    width: 32px;
    height: 34px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    border: 0;
    background: none;
    color: var(--ink, #211f1a);
    cursor: pointer;
  }
  .glowcolor button::before {
    content: "";
    width: 18px;
    height: 18px;
    box-sizing: border-box;
    border-radius: 999px;
    background: currentColor;
  }
  /* The default is each text's own colour, so it is a ring with no fill. */
  .glowcolor button.own::before {
    background: none;
    border: 2px solid var(--faded, #8a8276);
  }
  .glowcolor button.on::before {
    outline: 2px solid currentColor;
    outline-offset: 2px;
  }
  .glowcolor button.own.on::before {
    outline-color: var(--faded, #8a8276);
  }
  hr {
    border: none;
    border-top: 1px solid var(--rule, #d8cba8);
    margin: 6px 0;
  }
  .label {
    font-size: calc(12px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .aa {
    line-height: 1;
  }
  input[type="range"] {
    accent-color: var(--gold, #9e7d38);
  }
  .radio {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: calc(14.5px * var(--uiScale, 1));
    cursor: pointer;
    padding: 2px 0;
  }
  /* A radio with a description under its name. */
  .rich {
    align-items: flex-start;
  }
  .rich input {
    margin-top: 3px;
  }
  .rich .body {
    flex: 1;
    display: flex;
    flex-direction: column;
  }
  .rich .name {
    font-size: calc(15px * var(--uiScale, 1));
  }
  .rich .desc {
    font-size: calc(12px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .dropdown {
    font: inherit;
    font-size: calc(14.5px * var(--uiScale, 1));
    color: var(--ink, #211f1a);
    background: var(--popupPaper, #f2eee6);
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 7px;
    padding: 6px 10px;
    max-width: 100%;
    cursor: pointer;
  }
  .done {
    align-self: flex-end;
    padding: 6px 18px;
    border: 1px solid var(--gold, #9e7d38);
    color: var(--gold, #9e7d38);
    border-radius: 7px;
  }
  .row {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .action {
    padding: 5px 12px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 7px;
    cursor: pointer;
    font-size: calc(14px * var(--uiScale, 1));
    /* Restore is a `<label>` wrapping a file input, so app.css's 44px tap floor
       does not reach it — it stretches to the row height beside a button that
       the floor DID reach, and a label does not centre its own text. */
    align-content: center;
  }
  .action:hover {
    border-color: var(--gold, #9e7d38);
    color: var(--gold, #9e7d38);
  }
  .desc-note {
    font-size: calc(11.5px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .desc-note.err {
    color: var(--disputed, #9b3b2f);
  }
</style>
