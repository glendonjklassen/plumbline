<script lang="ts">
  import { bootErrorCopy } from "./engine/bootError";
  import { deviceLocale, langChosen, lastLang, ownHint, rememberLangChosen, rememberOwn, setCatalog, t, readerFace } from "./lib/i18n.svelte";
  import { isOwnChoice } from "./engine/ownBible";
  import { DEFAULT_FONT, FONT_CSS_FAMILY, FONT_FILES } from "./engine/fonts.generated";
  import { EngineRpc, type WorkerProgress } from "./engine/worker-client";
  import { startersWanted } from "./engine/starter";
  import {
    churchFromQuery,
    hasChurch,
    launchDestination,
    sharedAtRef,
    sharedDevotional,
    sharedLang,
    sharedThread,
  } from "./shell/church";
  import { initSession, type Session } from "./state/session.svelte";
  import { dispatchLink } from "./study/links";
  import Shell from "./shell/Shell.svelte";

  let phase = $state<WorkerProgress>({ phase: "prepare" });
  let error = $state<string | null>(null);
  let session = $state<Session | null>(null);

  $effect(() => {
    session?.applyTheme();
  });
  $effect(() => {
    session?.applyChrome();
  });

  const goUri = (refKey: string): string => `go:${refKey.replace(/ (?=\S*$)/, ":")}`;

  let mishap = $state<string | null>(null);
  let mishapSpent = false;
  let leaving = false;
  addEventListener("pagehide", () => (leaving = true));

  function noteMishap(detail: string): void {
    if (mishapSpent || leaving || !session) return;
    mishapSpent = true;
    mishap = detail;
  }

  const BENIGN = /^ResizeObserver loop/;

  addEventListener("error", (e: ErrorEvent) => {
    if (BENIGN.test(e.message ?? "")) return;
    noteMishap(e.error instanceof Error ? `${e.error.name}: ${e.error.message}` : e.message || "error");
  });
  addEventListener("unhandledrejection", (e: PromiseRejectionEvent) => {
    const r = e.reason;
    noteMishap(r instanceof Error ? `${r.name}: ${r.message}` : String(r));
  });

  function hintedTextFont(): string {
    try {
      const token = localStorage.getItem("plumbline:textFont");
      if (token && FONT_FILES[token]) return token;
    } catch {
    }
    return DEFAULT_FONT;
  }

  function documentFaces(token: string): Promise<unknown>[] {
    const fam = FONT_CSS_FAMILY[token] ?? FONT_CSS_FAMILY[DEFAULT_FONT];
    const loads = [document.fonts.load(`18px "${fam}"`), document.fonts.load(`bold 18px "${fam}"`)];
    if (FONT_FILES[token]?.italic) loads.push(document.fonts.load(`italic 18px "${fam}"`));
    return loads;
  }

  function expectedFaces(token: string): number {
    return FONT_FILES[token]?.italic ? 2 : 1;
  }

  const PENDING_LINK = "plumbline.pendingLink";
  const RETRIED_LINK = "plumbline.retriedLink";

  function takePendingLink(): string {
    try {
      const v = sessionStorage.getItem(PENDING_LINK) ?? "";
      if (v) {
        sessionStorage.removeItem(PENDING_LINK);
        sessionStorage.setItem(RETRIED_LINK, v);
      }
      return v;
    } catch {
      return "";
    }
  }

  async function retryAfterUpdate(s: Session, search: string): Promise<void> {
    try {
      if (sessionStorage.getItem(RETRIED_LINK) === search) return;
    } catch {
      return;
    }
    if (!(await s.checkForUpdate(true))) return;
    try {
      sessionStorage.setItem(PENDING_LINK, search);
    } catch {
      return;
    }
    s.flushConfig();
    await s.rpc.flush();
    s.applyUpdate();
  }

  async function start(): Promise<void> {
    try {
      const rpc = new EngineRpc();
      rpc.onProgress = (p) => (phase = p);
      const hinted = hintedTextFont();
      const search = location.search || takePendingLink();
      const linkLang = sharedLang(search) ?? "";
      const [info] = await Promise.all([
        rpc.boot({
          locale: deviceLocale(),
          lang: ownHint() ? "en" : linkLang && !langChosen() ? linkLang : lastLang(),
          sharedLang: linkLang,
          textFont: hinted,
          starters: startersWanted(),
        }),
        ...documentFaces(hinted),
      ]);
      if (info.fontFaces !== expectedFaces(hinted)) {
        console.warn(
          `[plumbline] engine worker loaded ${info.fontFaces}/${expectedFaces(hinted)} reader faces — ` +
            `layout is being measured with fallback metrics`,
        );
      }
      setCatalog(info.i18n);
      const s = initSession(rpc, info, info.palettes ?? {}, info.bundledOn);
      s.applyFonts();
      s.writeConfigOnFirstBoot(info.config?.firstRun === true);
      if (readerFace(s.config.textFont ?? DEFAULT_FONT) !== hinted) {
        await s.setTextFont(s.config.textFont ?? DEFAULT_FONT);
      }
      const shared = churchFromQuery(search);
      if (shared && !s.config.church?.name) {
        s.setChurch(shared);
        s.flushConfig();
        s.sharedByChurch = shared;
      } else if (shared) {
        s.sharedByChurch = shared;
      }
      const at = sharedAtRef(search);
      const linkThread = sharedThread(search);
      const linkDevotional = sharedDevotional(search);
      if (linkLang && !s.config.language) {
        s.config.language = info.i18n?.lang ?? linkLang;
        s.saveConfig();
      }
      rememberLangChosen(!!s.config.language);
      rememberOwn(isOwnChoice(s.config.language));
      const opened = launchDestination(search);
      if (shared || at || opened || linkLang || linkThread || linkDevotional) {
        history.replaceState(null, "", location.pathname + location.hash);
      }
      if (hasChurch(shared)) {
        s.showToast(t("shell.homeChurchSet", { church: shared.name }));
      }
      await s.fetchQ("toc");
      s.seatPresentBooks();

      const nav = performance.getEntriesByType("navigation")[0] as PerformanceNavigationTiming | undefined;
      const routed = nav?.type === "reload" ? null : s.routeFromHash(location.hash);
      if (routed) s.navigate(0, routed.book, routed.chapter, null, { history: false });
      s.installRouter();
      session = s;
      rpc.onFatal = (e) => noteMishap(e.message);
      if (at) void dispatchLink(s, goUri(at));
      if (opened === "hymnal") s.screen = "hymnal";
      else if (opened) {
        s.screen = "memorize";
        s.memorize = { view: opened === "review" ? "review" : "hub" };
      }
      const arrive = (found: Promise<boolean>): void => {
        void found.then((ok) => {
          if (!ok) void retryAfterUpdate(s, search);
        });
      };
      if (linkDevotional) arrive(s.openSharedDevotional(linkDevotional));
      else if (linkThread) arrive(s.openSharedThread(linkThread));
      void rpc.bootTrace().then((t) => {
        s.bootTrace = t;
        console.table(t.map(([stage, ms]) => ({ stage, ms })));
      });
      const idle = globalThis.requestIdleCallback ?? ((f: () => void) => setTimeout(f, 1200));
      idle(() => {
        void s.sweepCaches();
        void s.checkForUpdate();
        s.refreshAppBadge();
      });
      document.addEventListener("visibilitychange", () => {
        if (document.visibilityState === "visible") {
          void s.checkForUpdate();
          s.refreshAppBadge();
        }
      });
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  start();

  $effect(() => {
    session?.syncUrl();
  });

  $effect(() => {
    const s = session;
    if (!s) return;
    if (s.transientOpen) s.pushSurfaceEntry();
    else s.dropSurfaceEntry();
  });

  const phaseLabel = $derived(
    phase.phase === "download"
      ? t("boot.phase.download", { percent: Math.round((phase.fraction ?? 0) * 100) })
      : t(`boot.phase.${phase.phase}`),
  );
</script>

{#if mishap}
  <div class="mishap" role="alert">
    <span class="what">{t("boot.mishap")}</span>
    <button class="act" onclick={() => location.reload()}>{t("boot.reload")}</button>
    <button class="act" onclick={() => (mishap = null)}>{t("boot.dismiss")}</button>
    <details>
      <summary>{t("boot.details")}</summary>
      <pre>{mishap}</pre>
    </details>
  </div>
{/if}

{#if session}
  <Shell />
{:else}
  <div class="splash">
    <div class="mark">✦</div>
    <h1>Plumbline</h1>
    <p class="sub">{t("boot.tagline")}</p>
    {#if error}
      <p class="error">{t(bootErrorCopy(error))}</p>
      <button onclick={() => location.reload()}>{t("boot.retry")}</button>
      <details>
        <summary>{t("boot.details")}</summary>
        <pre>{error}</pre>
      </details>
    {:else}
      <div class="bar">
        <div
          class="fill"
          class:indeterminate={phase.phase !== "download"}
          style:width={phase.phase === "download" ? `${(phase.fraction ?? 0) * 100}%` : "100%"}
        ></div>
      </div>
      <p class="detail">{phaseLabel}</p>
      {#if phase.phase === "download"}
        <p class="once">{t("boot.oneTime")}</p>
      {/if}
    {/if}
  </div>
{/if}

<style>
  .splash {
    font-family: Georgia, "Times New Roman", serif;
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    background: var(--paper, #fcf9f4);
    color: var(--ink, #211f1a);
  }
  .mark {
    font-size: 28px;
    color: var(--gold, #7d632c);
  }
  h1 {
    font-weight: 500;
    font-size: 30px;
    letter-spacing: 0.04em;
  }
  .sub {
    color: var(--faded, #6c665d);
    font-style: italic;
  }
  .bar {
    width: min(340px, 70vw);
    height: 5px;
    margin-top: 18px;
    border-radius: 3px;
    background: var(--rule, #d8cba8);
    overflow: hidden;
  }
  .fill {
    height: 100%;
    background: var(--gold, #7d632c);
    border-radius: 3px;
    transition: width 0.15s ease;
  }
  .fill.indeterminate {
    animation: pulse 1.2s ease-in-out infinite;
  }
  @keyframes pulse {
    0%,
    100% {
      opacity: 0.45;
    }
    50% {
      opacity: 1;
    }
  }
  .detail {
    font-size: 13px;
    color: var(--faded, #6c665d);
  }
  .once {
    font-size: 12px;
    color: var(--faded, #6c665d);
    opacity: 0.85;
    max-width: 32em;
    text-align: center;
    padding: 0 16px;
  }
  .error {
    color: var(--tierResearch, #b04a3a);
    max-width: 40em;
    text-align: center;
    padding: 0 16px;
  }
  .splash button {
    margin-top: 8px;
    padding: 6px 18px;
    border: 1px solid var(--gold, #7d632c);
    border-radius: 6px;
    color: var(--gold, #7d632c);
  }
  details {
    max-width: min(48em, calc(100vw - 32px));
    font-size: 12px;
    color: var(--faded, #6c665d);
  }
  summary {
    cursor: pointer;
  }
  details pre {
    margin-top: 6px;
    max-height: 8em;
    overflow: auto;
    white-space: pre-wrap;
    word-break: break-word;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    user-select: text;
  }

  .mishap {
    position: fixed;
    top: 0;
    left: 0;
    right: 0;
    z-index: 70;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    padding: calc(8px + var(--safeTop, 0px)) 12px 8px;
    background: var(--ink, #211f1a);
    color: var(--paper, #fcf9f4);
    border-bottom: 4px solid var(--tierResearch, #b04a3a);
    font-size: calc(14px * var(--uiScale, 1));
    box-shadow: 0 6px 24px rgba(0, 0, 0, 0.25);
  }
  .mishap .what {
    flex: 1 1 auto;
  }
  .mishap .act {
    padding: 5px 12px;
    border: 1px solid currentColor;
    border-radius: 6px;
    font-size: 14px;
    white-space: nowrap;
  }
  .mishap details {
    flex: 1 1 100%;
    color: inherit;
    opacity: 0.8;
  }
</style>
