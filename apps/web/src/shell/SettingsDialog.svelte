<script lang="ts">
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
  import type { OwnImported, WorkerDiagnostics } from "../engine/worker-client";
  import type * as W from "../engine/wire.generated";
  import { isOwnChoice, ownChoice, ownInterface } from "../engine/ownBible";
  import {
    deviceLocale,
    fill,
    hasOwnBible,
    languageLabel,
    languages,
    plural,
    readerFace,
    script,
    t, rememberLangChosen, rememberOwn, dateLocale, lang } from "../lib/i18n.svelte";

  const s = getSession();
  const shownRows = $derived<string[]>(s.rowsOn ? s.rowTokens : ["bible"]);
  const rowShown = (row: string): boolean => shownRows.includes(row);
  const readingSpec = $derived(s.qs("readingSpec"));
  const nf = $derived(new Intl.NumberFormat(dateLocale()));

  const GLOW_COLORS = $derived((s.q("plans", "")?.colors ?? []) as string[]);
  function serviceTimeValue(): string {
    const m = s.config.sundayService;
    if (typeof m !== "number") return "";
    return `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
  }

  function setMemorizePerDay(e: Event): void {
    s.setMemorizePerDay(Number((e.currentTarget as HTMLInputElement).value));
  }
  function setServiceTime(e: Event): void {
    const v = (e.currentTarget as HTMLInputElement).value;
    if (!v) {
      s.config.sundayService = undefined;
    } else {
      const [h, m] = v.split(":").map(Number);
      s.config.sundayService = h * 60 + m;
    }
    s.saveConfig();
  }

  let switching = $state<{
    endonym: string;
    fraction: number | null;
    say: (id: string, args?: Record<string, string | number>) => string;
  } | null>(null);

  type Say = (id: string, args?: Record<string, string | number>) => string;

  async function sayIn(code: string): Promise<Say> {
    const target = await s.rpc
      .static("i18nCatalog", code, deviceLocale())
      .then((c) => c?.strings ?? null)
      .catch(() => null);
    return (id, args) => (target?.[id] ? fill(target[id], args) : t(id, args));
  }

  async function setLanguage(code: string, ownName?: string): Promise<void> {
    if (ownName === undefined && (s.config.language ?? "") === code) return;
    s.config.language = code;
    rememberLangChosen(!!code);
    rememberOwn(isOwnChoice(code));
    const say = await sayIn(code);
    switching = {
      endonym: ownName ?? languages().find((l) => l.code === code)?.endonym ?? code,
      fraction: null,
      say,
    };

    try {
      localStorage.setItem(
        "plumbline.lang",
        ownInterface(code) || shippedBase(navigator.languages?.[0] ?? "en") || "en",
      );
    } catch {
    }

    s.flushConfig();
    await s.rpc.flush();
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

  type OwnFound = Extract<OwnImported, { files: object }>;
  type Adding =
    | { step: "language" }
    | { step: "file"; code: string; say: Say; error: string; needed: boolean }
    | { step: "reading"; code: string; say: Say }
    | { step: "summary"; code: string; say: Say; found: OwnFound };

  let own = $state.raw<{ stored: W.WireOwnBible | null; active: W.WireOwnBible | null } | null>(null);
  let adding = $state.raw<Adding | null>(null);
  $effect(() => {
    void s.rpc.ownState().then(
      (st) => (own = st),
      () => (own = { stored: null, active: null }),
    );
  });

  const ownOption = $derived.by(() => {
    const chosen = s.config.language ?? "";
    const bible = own?.active ?? own?.stored ?? null;
    if (isOwnChoice(chosen)) return { code: chosen, name: bible?.name || t("own.title") };
    return bible ? { code: ownChoice(chosen || lang()), name: bible.name } : null;
  });
  const ownMissing = $derived(isOwnChoice(s.config.language) && own !== null && !own.active);

  function ownSummaryLine(b: W.WireOwnBible, say: Say): string {
    return say("own.summaryBooks", { books: nf.format(b.books.length), verses: nf.format(b.verses) });
  }
  function ownDir(code: string): "rtl" | "ltr" {
    return languages().find((l) => l.code === code)?.rtl ? "rtl" : "ltr";
  }

  function chooseLanguage(e: Event): void {
    const select = e.currentTarget as HTMLSelectElement;
    const code = select.value;
    if (languages().find((l) => l.code === code)?.menusOnly) {
      select.value = s.config.language ?? "";
      void pickOwnLanguage(code, true);
      return;
    }
    void setLanguage(code, isOwnChoice(code) ? ownOption?.name : undefined);
  }

  async function pickOwnLanguage(code: string, needed = false): Promise<void> {
    adding = { step: "file", code, say: await sayIn(code), error: "", needed };
  }

  function endonymOf(code: string): string {
    return languages().find((l) => l.code === code)?.endonym ?? code;
  }
  function languageMark(l: { preview: boolean; menusOnly: boolean }): string {
    if (l.menusOnly) return ` · ${t("settings.languageMenusOnly")}`;
    return l.preview ? ` · ${t("settings.languagePreview")}` : "";
  }

  async function readOwnFile(e: Event): Promise<void> {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    const at = adding;
    if (!file || at?.step !== "file") return;
    const { code, say, needed } = at;
    adding = { step: "reading", code, say };
    const got = await file
      .arrayBuffer()
      .then((bytes) => s.rpc.ownImport(new Uint8Array(bytes)))
      .catch((): OwnImported => ({ error: { kind: "damaged", detail: "", message: "" } }));
    adding = got.error
      ? { step: "file", code, say, needed, error: say(`own.error.${got.error.kind}`, { detail: got.error.detail }) }
      : { step: "summary", code, say, found: got };
  }

  async function useOwn(): Promise<void> {
    const at = adding;
    if (at?.step !== "summary") return;
    await s.rpc.ownStore(at.found.files);
    await setLanguage(ownChoice(at.code), at.found.summary?.name ?? "");
  }

  async function removeOwn(): Promise<void> {
    await s.rpc.ownRemove();
    own = { stored: null, active: null };
    if (isOwnChoice(s.config.language)) await setLanguage(ownInterface(s.config.language));
  }

  function setTheme(theme: string): void {
    s.setTheme(theme);
  }
  function setNum(key: "bodySize" | "sideMargin" | "lineSpacing", v: number): void {
    s.config[key] = v;
    s.saveConfig();
  }
  function setRowSize(key: "greekSize" | "romanSize", percent: number): void {
    s.config[key] = percent;
    s.saveConfig();
  }
  async function defaultStyle(): Promise<void> {
    setTheme("system");
    setNum("bodySize", 20);
    setNum("sideMargin", 28);
    setNum("lineSpacing", 1.35);
    if ((s.config.chromeFont ?? DEFAULT_FONT) !== DEFAULT_FONT) s.setChromeFont(DEFAULT_FONT);
    if ((s.config.textFont ?? DEFAULT_FONT) !== DEFAULT_FONT) await setTextFont(DEFAULT_FONT);
  }
  async function toggleBundled(): Promise<void> {
    await s.rpc.setBundled(!s.bundledOn);
    s.flushConfig();
    location.reload();
  }

  let suggested = $state<{ available: boolean; installed: boolean; gzBytes: number } | null>(null);
  let installing = $state(false);
  let suggestedError = $state("");
  $effect(() => {
    void s.rpc.suggestedState().then(
      (st) => (suggested = st),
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

  let offline = $state<OfflineSurvey | null>(null);
  let offlineBusy = $state(false);
  let offlineProgress = $state(0);
  const mb = (n: number) => `${(n / 1048576).toFixed(1)} MB`;
  const offlineComplete = $derived(!!offline && offline.missing.length === 0);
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

  let diag = $state<WorkerDiagnostics | null>(null);
  let copied = $state(false);
  $effect(() => {
    if (!s.showSettings) return;
    void s.rpc
      .diagnostics()
      .then((d) => {
        diag = d;
        s.bootTrace = d.trace;
        s.turnTrace = d.turn;
      })
      .catch(() => {});
  });

  function unitOf(label: string): string {
    if (/\(KB\)$/.test(label)) return " KB";
    if (/^(worker font faces|items|wasm→JS)/.test(label)) return "";
    return " ms";
  }

  function reportHeader(): string[] {
    const nav = navigator as Navigator & {
      connection?: { effectiveType?: string; downlink?: number; rtt?: number; saveData?: boolean };
      deviceMemory?: number;
    };
    const c = nav.connection ?? {};
    const L: string[] = [];
    L.push(`Plumbline ${__APP_VERSION__} · build ${__BUILD_ID__} · engine ${s.engineVersion}`);
    L.push(`data pack ${s.packVersion || "?"}${diag?.fromPin ? " (warm: stage 1 off the device)" : ""}`);
    L.push("");
    L.push("DEVICE");
    L.push(`  ua              ${navigator.userAgent}`);
    L.push(`  connection      ${c.effectiveType ?? "?"} · downlink ${c.downlink ?? "?"} Mbps · rtt ${c.rtt ?? "?"} ms · saveData ${c.saveData ?? false}`);
    L.push(`  cpu threads     ${navigator.hardwareConcurrency ?? "?"}`);
    L.push(`  device memory   ${nav.deviceMemory ?? "?"} GB`);
    L.push(`  screen          ${screen.width}x${screen.height} @${devicePixelRatio}`);
    L.push(`  storage used    ${offline?.bytesOnDevice ? mb(offline.bytesOnDevice) : "?"} · persisted ${offline?.persisted ?? "?"}`);
    L.push(`  pack files      ${offline?.totalFiles ?? "?"} · missing ${offline?.missing.length ?? "?"}`);
    return L;
  }

  function reportMeasurements(): string[] {
    if (!PERF) return ["", "(this build is not measuring itself — no boot trace, no stall meter)"];
    const L: string[] = [];
    if (diag) {
      L.push("");
      L.push("ENGINE THREAD UNAVAILABLE");
      L.push(`  total           ${Math.round(diag.stall.totalMs)} ms across ${diag.stall.count} stalls`);
      L.push(`  worst single    ${Math.round(diag.stall.worstMs)} ms`);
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

  function report(): string {
    return [...reportHeader(), ...reportMeasurements()].join("\n");
  }
  const reportText = $derived(report());

  async function copyReport(): Promise<void> {
    const text = reportText;
    try {
      await navigator.clipboard.writeText(text);
      copied = true;
      setTimeout(() => (copied = false), 2000);
    } catch {
      try {
        await navigator.share?.({ text });
      } catch {
        s.showToast(t("settings.copyBlocked"));
      }
    }
  }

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
  const fonts = $derived(
    Object.keys(FONT_CSS_FAMILY).filter((tok) => FONT_SCRIPT[tok] === script()),
  );
  const fontName = (token: string): string => FONT_CSS_FAMILY[token] ?? token;

  let fontBusy = $state(false);
  async function setTextFont(token: string): Promise<void> {
    fontBusy = true;
    try {
      await s.setTextFont(token);
    } finally {
      fontBusy = false;
    }
  }

  const copyOpts = ["verse", "verseRef", "verseMarkdown"] as const;
  const copyLabel = { verse: "copyVerse", verseRef: "copyVerseRef", verseMarkdown: "copyMarkdown" };

  const PAGES = ["language", "appearance", "reading", "downloads", "report"] as const;
  type PageId = (typeof PAGES)[number];
  const pageName: Record<PageId, string> = {
    language: "settings.language",
    appearance: "settings.pageAppearance",
    reading: "settings.pageReading",
    downloads: "settings.pageDownloads",
    report: "settings.report",
  };
  const pageDesc: Partial<Record<PageId, string>> = {
    appearance: "settings.pageAppearanceDesc",
    reading: "settings.pageReadingDesc",
    downloads: "settings.pageDownloadsDesc",
    report: "settings.pageReportDesc",
  };
  const page = $derived(((PAGES as readonly string[]).includes(s.settingsPage) ? s.settingsPage : "") as PageId | "");
  function pageValue(id: PageId): string {
    if (id === "language") {
      if (isOwnChoice(s.config.language)) return ownOption?.name ?? "";
      const l = languages().find((l) => l.code === s.config.language);
      return l ? languageLabel(l) : t("settings.languageDevice");
    }
    if (id === "appearance") {
      const key = themeLabel[s.themeChoice as (typeof themes)[number]];
      return key ? t(`settings.${key}`) : "";
    }
    return "";
  }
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
      <p class="desc-note">{t("settings.languageDesc")}</p>
      <select
        class="dropdown"
        aria-label={t("settings.language")}
        value={s.config.language ?? ""}
        onchange={chooseLanguage}
      >
        <option value="">{t("settings.languageDevice")}</option>
        {#each languages() as l (l.code)}
          <option value={l.code}>{languageLabel(l)}{languageMark(l)}</option>
        {/each}
        {#if ownOption}
          <option value={ownOption.code} data-own-option>{ownOption.name} · {t("settings.languagePreview")}</option>
        {/if}
      </select>
      {#if ownOption || languages().some((l) => l.preview)}
        <p class="desc-note" data-language-preview-note>{t("settings.languagePreviewDesc")}</p>
      {/if}
      {#if languages().some((l) => l.menusOnly)}
        <p class="desc-note" data-language-menus-only-note>{t("settings.languageMenusOnlyDesc")}</p>
      {/if}
      {#if ownMissing}
        <p class="desc-note err" data-own-missing>{t("own.missing")}</p>
      {/if}
      <section class="ownbible" data-own-step={adding?.step ?? "idle"}>
        {#if !adding}
          <h3 class="own-title">{t("own.title")}</h3>
          <p class="own-note">{t("own.desc")}</p>
          {#if own?.stored}
            <div class="own-have">
              <p class="own-name" data-own-stored>{own.stored.name}</p>
              <p class="own-note">{ownSummaryLine(own.stored, t)}</p>
            </div>
          {/if}
          <div class="own-actions">
            <button class="own-primary" data-own-start onclick={() => (adding = { step: "language" })}>{t("own.start")}</button>
            {#if own?.stored}
              <div class="own-quiet">
                <button data-own-remove onclick={() => void removeOwn()}>{t("own.remove")}</button>
              </div>
            {/if}
          </div>
        {:else if adding.step === "language"}
          <h3 class="own-title">{t("own.title")}</h3>
          <p class="own-note">{t("own.pickLanguage")}</p>
          <div class="own-langs">
            {#each languages() as l (l.code)}
              <button lang={l.code} data-own-language={l.code} onclick={() => void pickOwnLanguage(l.code)}>{l.endonym}</button>
            {/each}
          </div>
          <div class="own-quiet">
            <button onclick={() => (adding = null)}>{t("common.cancel")}</button>
          </div>
        {:else if adding.step === "file"}
          <div class="own-steps" lang={adding.code} dir={ownDir(adding.code)}>
            <h3 class="own-title">{adding.say("own.title")}</h3>
            {#if adding.needed}
              <p class="own-lead" data-own-needed>{adding.say("own.needed", { language: endonymOf(adding.code) })}</p>
            {/if}
            <ol>
              <li>{adding.say("own.stepGet")}</li>
              <li>{adding.say("own.stepChoose")}</li>
            </ol>
            <p class="own-note">{adding.say("own.rule")}</p>
            {#if adding.error}
              <p class="own-note err" role="alert" data-own-error>{adding.error}</p>
            {/if}
            <div class="own-actions">
              <label class="own-primary">
                {adding.say("own.chooseFile")}
                <input type="file" accept=".zip,application/zip" hidden data-own-file onchange={(e) => void readOwnFile(e)} />
              </label>
              <div class="own-quiet">
                {#if adding.needed}
                  {@const code = adding.code}
                  <button data-own-use-shipped onclick={() => void setLanguage(code)}>{adding.say("own.useShipped")}</button>
                {/if}
                <button onclick={() => (adding = null)}>{adding.say("common.cancel")}</button>
              </div>
            </div>
          </div>
        {:else if adding.step === "reading"}
          <div class="own-steps" lang={adding.code} dir={ownDir(adding.code)} role="status" aria-live="polite">
            <h3 class="own-title">{adding.say("own.title")}</h3>
            <p class="own-note">{adding.say("own.reading")}</p>
            <div class="own-busy"><div class="own-busy-fill"></div></div>
          </div>
        {:else}
          {@const b = adding.found.summary}
          <div class="own-steps" lang={adding.code} dir={ownDir(adding.code)}>
            <h3 class="own-title">{adding.say("own.title")}</h3>
            {#if b}
              <div class="own-have">
                <p class="own-name" data-own-found>{b.name}</p>
                <p class="own-note">{ownSummaryLine(b, adding.say)}</p>
              </div>
              {#if b.renumbered > 0}
                <p class="own-note">{adding.say("own.summaryRenumbered", { n: nf.format(b.renumbered) })}</p>
              {/if}
              {#if b.outside > 0}
                <p class="own-note">{adding.say("own.summaryOutside", { n: nf.format(b.outside) })}</p>
              {/if}
              {#if b.books.length < 66}
                <p class="own-note">{adding.say("own.summaryPartial")}</p>
              {/if}
              {#if b.copyright || b.license}
                <p class="own-note" dir="auto">{[b.copyright, b.license].filter(Boolean).join(" · ")}</p>
              {/if}
            {/if}
            <div class="own-actions">
              <button class="own-primary" data-own-use onclick={() => void useOwn()}>{adding.say("own.use")}</button>
              <div class="own-quiet">
                <button onclick={() => (adding = null)}>{adding.say("common.cancel")}</button>
              </div>
            </div>
          </div>
        {/if}
      </section>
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
        {@render glowRow("notes", t("settings.glowNotes"), t("settings.glowNotesDesc"), s.config.glowNotesOff !== true, () => {
          s.config.glowNotesOff = s.config.glowNotesOff !== true ? true : undefined;
          s.saveConfig();
        })}
        {@render glowRow("memorized", t("settings.glowMemorized"), t("settings.glowMemorizedDesc"), s.config.glowMemorizedOff !== true, () => {
          s.config.glowMemorizedOff = s.config.glowMemorizedOff !== true ? true : undefined;
          s.saveConfig();
        })}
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
      <label class="toggle">
        <span class="body">
          <span class="name">{t("settings.hideTopBar")}</span>
          <span class="desc">{t("settings.hideTopBarDesc")}</span>
        </span>
        <input
          type="checkbox"
          data-setting="hideTopBar"
          checked={s.topBarHidden}
          onchange={() => {
            s.config.hideTopBar = !s.topBarHidden;
            s.saveConfig();
          }}
        />
      </label>
      <label class="toggle">
        <span class="body">
          <span class="name">{t("settings.canonStrip")}</span>
          <span class="desc">{t("settings.canonStripDesc")}</span>
        </span>
        <input
          type="checkbox"
          data-setting="canonStrip"
          checked={s.canonStripShown}
          onchange={() => {
            s.config.canonStrip = !s.canonStripShown;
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
          <span class="name">{t("settings.continuousScroll")}</span>
          <span class="desc">{t("settings.continuousScrollDesc")}</span>
        </span>
        <input
          type="checkbox"
          data-setting="continuousScroll"
          checked={s.config.continuousScroll === true}
          onchange={() => {
            s.config.continuousScroll = s.config.continuousScroll !== true;
            s.saveConfig();
          }}
        />
      </label>
      <hr />
      <p class="label">{t("settings.rows")}</p>
      <p class="desc-note">{t("settings.rowsDesc")}</p>
      <label class="toggle">
        <span class="body">
          <span class="name">{t("settings.rowBible")}</span>
        </span>
        <input
          type="checkbox"
          data-row="bible"
          checked={rowShown("bible")}
          disabled={rowShown("bible") && shownRows.length === 1}
          onchange={() => s.setRow("bible", !rowShown("bible"))}
        />
      </label>
      <label class="toggle">
        <span class="body">
          <span class="name">{t("settings.rowGreek")}</span>
        </span>
        <input
          type="checkbox"
          data-row="greek"
          checked={rowShown("greek")}
          disabled={rowShown("greek") && shownRows.length === 1}
          onchange={() => s.setRow("greek", !rowShown("greek"))}
        />
      </label>
      <label class="toggle">
        <span class="body">
          <span class="name">{t("settings.rowRoman")}</span>
        </span>
        <input
          type="checkbox"
          data-row="roman"
          checked={rowShown("roman")}
          disabled={rowShown("roman") && shownRows.length === 1}
          onchange={() => s.setRow("roman", !rowShown("roman"))}
        />
      </label>
      {#if rowShown("greek") && s.rowsOn}
        <p class="label">{t("settings.rowGreekSize")}</p>
        <input
          type="range"
          data-row-size="greek"
          min={readingSpec?.smallestRowPercent ?? 100}
          max="100"
          step={readingSpec?.rowPercentStep ?? 1}
          value={s.config.greekSize || (readingSpec?.defaultRowPercent ?? 100)}
          oninput={(e) => setRowSize("greekSize", Number((e.target as HTMLInputElement).value))}
        />
      {/if}
      {#if rowShown("roman") && s.rowsOn}
        <p class="label">{t("settings.rowRomanSize")}</p>
        <input
          type="range"
          data-row-size="roman"
          min={readingSpec?.smallestRowPercent ?? 100}
          max="100"
          step={readingSpec?.rowPercentStep ?? 1}
          value={s.config.romanSize || (readingSpec?.defaultRowPercent ?? 100)}
          oninput={(e) => setRowSize("romanSize", Number((e.target as HTMLInputElement).value))}
        />
      {/if}
      {#if s.rowsOn}
        <p class="desc-note" data-rows-guide>
          {t("settings.rowsGuide")}
          <button
            class="inline-link"
            onclick={() => {
              s.showSettings = false;
              s.panel = { kind: "guide" };
            }}>{t("settings.rowsGuideOpen")}</button>
        </p>
      {/if}
      <hr />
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
      <p class="label">{t("settings.gospelThread")}</p>
      <p class="desc-note">{t("settings.gospelThreadDesc")}</p>
      <select
        class="dropdown"
        aria-label={t("settings.gospelThread")}
        value={(s.q("threads")?.threads ?? []).some((th) => th.name === s.config.gospelThread)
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
      <hr />
      <p class="label">{t("settings.advanced")}</p>
      <label class="toggle">
        <span class="body">
          <span class="name">{t("settings.readingSpeed")}</span>
          <span class="desc">
            {t("settings.readingSpeedDesc", { n: nf.format(readingSpec?.defaultWordsPerMinute ?? 0) })}
          </span>
        </span>
        <input
          type="number"
          class="num"
          min={readingSpec?.slowestWordsPerMinute}
          max={readingSpec?.fastestWordsPerMinute}
          step="10"
          placeholder={String(readingSpec?.defaultWordsPerMinute ?? "")}
          value={s.readingWordsPerMinute || ""}
          onchange={(e) => s.setReadingWordsPerMinute(Number((e.currentTarget as HTMLInputElement).value))}
          data-surface="reading-speed"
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
      <p class="desc-note">{t("settings.reportDesc")}</p>
      <div class="row">
        <button class="action" onclick={copyReport}>{copied ? t("settings.reportCopied") : t("settings.reportCopy")}</button>
      </div>
      <details class="diag">
        <summary>{t("settings.reportShow")}</summary>
        <pre class="report">{reportText}</pre>
      </details>
      <!-- i18n-ignore-start -->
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
  .switching {
    position: fixed;
    inset: 0;
    z-index: 100;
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
    max-height: calc(84vh - var(--bottomNavH, 0px));
    display: flex;
    flex-direction: column;
    background: var(--popupPaper, #f2eee6);
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 12px;
    padding: 18px;
    box-shadow: 0 12px 48px rgba(0, 0, 0, 0.25);
    gap: 10px;
    min-height: min(420px, calc(84vh - var(--bottomNavH, 0px)));
  }
  .content {
    flex: 1;
  }
  h2 {
    font-size: calc(17px * var(--uiScale, 1));
    font-weight: 600;
  }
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
  .report {
    margin-top: 6px;
    max-height: 38vh;
    overflow: auto;
    white-space: pre-wrap;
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
  .ownbible {
    display: grid;
    gap: 10px;
    margin-top: 16px;
    padding: 14px 16px 12px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 10px;
    background: color-mix(in srgb, var(--ink, #2a2620) 3%, transparent);
  }
  .own-steps {
    display: grid;
    gap: 10px;
  }
  .own-title {
    margin: 0;
    font-size: calc(15px * var(--uiScale, 1));
    font-weight: 600;
  }
  .own-lead,
  .own-steps ol {
    margin: 0;
    font-size: calc(13.5px * var(--uiScale, 1));
    line-height: 1.45;
  }
  .own-steps ol {
    padding-inline-start: 1.3em;
    display: grid;
    gap: 6px;
  }
  .own-steps li::marker {
    color: var(--faded, #8a8276);
  }
  .own-note {
    margin: 0;
    font-size: calc(12px * var(--uiScale, 1));
    line-height: 1.4;
    color: var(--faded, #8a8276);
  }
  .own-note.err {
    color: var(--disputed, #9b3b2f);
  }
  .own-have {
    display: grid;
    gap: 2px;
    padding-inline-start: 10px;
    border-inline-start: 2px solid var(--gold, #9e7d38);
  }
  .own-name {
    margin: 0;
    font-size: calc(14px * var(--uiScale, 1));
    font-weight: 600;
  }
  .own-actions {
    display: grid;
    gap: 6px;
    margin-top: 4px;
  }
  .own-primary {
    display: block;
    padding: 8px 14px;
    border: 1px solid var(--gold, #9e7d38);
    border-radius: 8px;
    color: var(--gold, #9e7d38);
    font-size: calc(14px * var(--uiScale, 1));
    font-weight: 600;
    text-align: center;
    cursor: pointer;
  }
  .own-primary:hover,
  .own-primary:focus-within {
    background: color-mix(in srgb, var(--gold, #9e7d38) 14%, transparent);
  }
  .own-quiet {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 2px 16px;
  }
  .own-quiet button {
    padding: 6px 2px;
    font-size: calc(13px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
    text-decoration: underline;
    text-decoration-color: color-mix(in srgb, currentColor 40%, transparent);
    text-underline-offset: 3px;
    cursor: pointer;
  }
  .own-quiet button:hover {
    color: var(--ink, #2a2620);
  }
  .own-quiet button:only-child {
    margin-inline-start: auto;
  }
  .own-langs {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(calc(120px * var(--uiScale, 1)), 1fr));
    gap: 6px;
  }
  .own-langs button {
    padding: 7px 10px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 8px;
    font-size: calc(14px * var(--uiScale, 1));
    text-align: start;
    cursor: pointer;
  }
  .own-langs button:hover {
    border-color: var(--gold, #9e7d38);
    color: var(--gold, #9e7d38);
  }
  .own-busy {
    height: 4px;
    border-radius: 2px;
    overflow: hidden;
    background: var(--rule, #d8cba8);
  }
  .own-busy-fill {
    width: 35%;
    height: 100%;
    background: var(--gold, #9e7d38);
    animation: own-busy 1.2s linear infinite;
  }
  @keyframes own-busy {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(290%);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .own-busy-fill {
      width: 100%;
      animation: none;
    }
  }
  .inline-link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--gold, #7d632c);
    font: inherit;
    text-decoration: underline;
    cursor: pointer;
  }
  .desc-note.err {
    color: var(--disputed, #9b3b2f);
  }
</style>
