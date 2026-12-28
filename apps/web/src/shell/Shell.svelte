<script lang="ts">
  import ReaderPane from "../reader/ReaderPane.svelte";
  import StudyPanel from "../study/StudyPanel.svelte";
  import PromptDialog from "./PromptDialog.svelte";
  import PhraseDialog from "./PhraseDialog.svelte";
  import Shortcuts from "./Shortcuts.svelte";
  import BookNav from "./BookNav.svelte";
  import ExploreScreen from "./ExploreScreen.svelte";
  import PlansScreen from "./PlansScreen.svelte";
  import DevotionalScreen from "./DevotionalScreen.svelte";
  import VizScreen from "./VizScreen.svelte";
  import TagsScreen from "./TagsScreen.svelte";
  import WeavesScreen from "./WeavesScreen.svelte";
  import SermonScreen from "./SermonScreen.svelte";
  import HymnalScreen from "../hymnal/HymnalScreen.svelte";
  import PrayerScreen from "./PrayerScreen.svelte";
  import MarkReadDialog from "./MarkReadDialog.svelte";
  import ConfirmDialog from "./ConfirmDialog.svelte";
  import PickDialog from "./PickDialog.svelte";
  import CanonStrip from "./CanonStrip.svelte";
  import PlanChip from "./PlanChip.svelte";
  import { fade } from "svelte/transition";
  import HistorySheet from "./HistorySheet.svelte";
  import { SEATING_ICONS, SEATING_LABEL_KEY } from "./seatingIcons";
  import SettingsDialog from "./SettingsDialog.svelte";
  import BackupDialog from "./BackupDialog.svelte";
  import MemorizeHost from "../memorize/MemorizeHost.svelte";
  import PassagePicker from "../memorize/PassagePicker.svelte";
  import ConceptStudyScreen from "./ConceptStudyScreen.svelte";
  import SpotlightCard from "./SpotlightCard.svelte";
  import PresentHost from "../present/PresentHost.svelte";
  import ConnectorsOverlay from "./ConnectorsOverlay.svelte";
  import MapsHost from "../maps/MapsHost.svelte";
  import ContextMenu from "../reader/ContextMenu.svelte";
  import { ttsSpeaking, ttsStop } from "../reader/tts.svelte";
  import TagPicker from "../study/TagPicker.svelte";
  import ThreadPicker from "../study/ThreadPicker.svelte";
  import TagWeave from "../study/TagWeave.svelte";
  import ShareScreen from "./ShareScreen.svelte";
  import SearchScreen from "./SearchScreen.svelte";
  import { t } from "../lib/i18n.svelte";
  import { uiScale } from "../lib/uiScale";
  import { DEFAULT_FONT, FONT_SCALE } from "../engine/fonts.generated";
  import { getSession, Session } from "../state/session.svelte";
  import { startReadingTracker } from "../state/readingTracker";
  import { planName } from "./planToday";

  const s = getSession();

  $effect(() =>
    startReadingTracker({
      target: () => {
        if (s.showPresent || s.screen !== "read" || s.mapPopup || s.inConceptStudy || s.panel) return null;
        const p = s.panes[0];
        return p ? { book: p.book, chapter: p.chapter } : null;
      },
      onScreen: () => s.panes[0]?.onScreen ?? { first: 0, last: 0 },
      tick: (book, chapter, first, last, step, interacted, throughChapter, throughVerse) =>
        s.rpc
          .call(
            "readingTick",
            book,
            chapter,
            last,
            step,
            interacted,
            new Date().toISOString(),
            first,
            throughChapter,
            throughVerse,
          )
          .catch(() => null),
      onCompleted: (book, chapter) => (s.readJust = { book, chapter, at: performance.now() }),
    }),
  );

  const PLAN_TOAST_WINDOW_MS = 15_000;
  const planDays = new Map<string, number>();
  $effect(() => {
    void s.studyEpoch;
    const q = s.q("plans", "");
    if (q == null) return;
    const fresh = s.readJust !== null && performance.now() - s.readJust.at < PLAN_TOAST_WINDOW_MS;
    for (const p of (q.running ?? [])) {
      if (p.kind !== "schedule" || !Array.isArray(p.scheduleProgress)) continue;
      const [done, total] = p.scheduleProgress as [number, number];
      const was = planDays.get(p.id);
      planDays.set(p.id, done);
      if (was === undefined || done <= was || !fresh) continue;
      const name = planName(q, p);
      s.showToast(done >= total ? t("plans.finishedToast", { name }) : t("plans.dayDone", { name, day: done, total }));
    }
  });

  const seating = $derived(s.slot && SEATING_ICONS[s.slot] ? s.slot : null);

  const DOUBLE_TAP_MS = 450;
  let seatingTapAt = -Infinity;
  function tapSeating(slot: string): void {
    const now = performance.now();
    const double = now - seatingTapAt < DOUBLE_TAP_MS;
    seatingTapAt = double ? -Infinity : now;
    if (double) {
      s.dismissService();
      s.showToast(t("shell.serviceRemoved"));
    } else {
      s.showToast(t("shell.serviceWhy", { service: t(SEATING_LABEL_KEY[slot]) }));
    }
  }

  const subtitle = $derived.by(() => {
    const p = s.panes[s.activePane];
    return p ? `${s.bookName(p.book)} ${p.chapter}` : "";
  });
  const passageBook = $derived.by(() => {
    const p = s.panes[s.activePane];
    return p ? s.bookName(p.book) : "";
  });
  const passageChapter = $derived(s.panes[s.activePane]?.chapter ?? "");

  const bottomBar = $derived(s.topBarHidden);
  const reading = $derived(s.screen === "read" && !s.showPresent);
  const searching = $derived(s.screen === "search");
  function toggleSearch(): void {
    const wasSearching = searching;
    s.goRead();
    if (wasSearching) s.clearSearch();
    else openSearch();
  }
  const SEARCH_ICON =
    "M15.5 14h-.79l-.28-.27A6.47 6.47 0 0 0 16 9.5 6.5 6.5 0 1 0 9.5 16c1.61 0 3.09-.59 4.23-1.57l.27.28v.79" +
    "l5 4.99L20.49 19l-4.99-5zm-6 0C7.01 14 5 11.99 5 9.5S7.01 5 9.5 5 14 7.01 14 9.5 11.99 14 9.5 14z";
  const MENU_ICON = "M3 18h18v-2H3v2zm0-5h18v-2H3v2zm0-7v2h18V6H3z";

  const sweepProgress = $derived.by(() => {
    if (!s.inConceptStudy) return null;
    const run = ((s.q("plans", "")?.running ?? [])).find((p) => p.id === s.conceptStudyId);
    return (run?.sweepProgress as [number, number] | undefined) ?? null;
  });

  function openWordStudy(refKey: string, tokenIndex: number, lang?: string): void {
    s.panel = { kind: "wordUsage", word: "", refKey, tokenIndex, scope: "all", page: 0, lang };
  }

  function openCodeStudy(code: string): void {
    s.panel = { kind: "codeStudy", code, word: null };
  }

  function openSearch(): void {
    s.searchScope = "all";
    s.searchMatch = Session.DEFAULT_SEARCH_MATCH;
    s.screen = "search";
  }
  function go(action: () => void): () => void {
    return () => {
      s.dismissTransient();
      action();
    };
  }

  const NAV = [
    {
      key: "read",
      path:
        "M18 2H6c-1.1 0-2 .9-2 2v16c0 1.1.9 2 2 2h12c1.1 0 2-.9 2-2V4c0-1.1-.9-2-2-2z" +
        "M6 4h5v8l-2.5-1.5L6 12V4z",
      go: () => {},
    },
    {
      key: "study",
      path: "M5 13.18v4L12 21l7-3.82v-4L12 17l-7-3.82zM12 3L1 9l11 6 11-6-11-6z",
      go: () => (s.screen = "explore"),
    },
    {
      key: "pray",
      path: "M20 2H4c-1.1 0-2 .9-2 2v18l4-4h14c1.1 0 2-.9 2-2V4c0-1.1-.9-2-2-2z",
      go: () => (s.screen = "prayer"),
    },
    {
      key: "sing",
      path: "M12 3v10.55c-.59-.34-1.27-.55-2-.55-2.21 0-4 1.79-4 4s1.79 4 4 4 4-1.79 4-4V7h4V3h-6z",
      go: () => (s.screen = "hymnal"),
    },
    {
      key: "share",
      path:
        "M18 16.08c-.76 0-1.44.3-1.96.77L8.91 12.7c.05-.23.09-.46.09-.7s-.04-.47-.09-.7l7.05-4.11" +
        "c.54.5 1.25.81 2.04.81 1.66 0 3-1.34 3-3s-1.34-3-3-3-3 1.34-3 3c0 .24.04.47.09.7L8.04 9.81" +
        "C7.5 9.31 6.79 9 6 9c-1.66 0-3 1.34-3 3s1.34 3 3 3c.79 0 1.5-.31 2.04-.81l7.12 4.16" +
        "c-.05.21-.08.43-.08.65 0 1.61 1.31 2.92 2.92 2.92s2.92-1.31 2.92-2.92-1.31-2.92-2.92-2.92z",
      go: () => (s.screen = "share"),
    },
  ] as const;

  let navEl = $state<HTMLElement | null>(null);
  const reduceMotion = matchMedia("(prefers-reduced-motion: reduce)").matches;
  $effect(() => {
    const el = navEl;
    if (!el) return;
    const publish = () =>
      document.documentElement.style.setProperty("--bottomNavH", `${el.offsetHeight}px`);
    publish();
    const ro = new ResizeObserver(publish);
    ro.observe(el);
    return () => {
      ro.disconnect();
      document.documentElement.style.removeProperty("--bottomNavH");
    };
  });

  const dest = $derived(
    s.showPresent
      ? "share"
      : s.screen === "explore" ||
          s.screen === "memorize" ||
          s.screen === "plans" ||
          s.screen === "conceptStudy" ||
          s.screen === "devotional" ||
          s.screen === "viz" ||
          s.screen === "tags" ||
          s.screen === "weaves"
        ? "study"
        : s.screen === "hymnal"
          ? "sing"
          : s.screen === "prayer"
            ? "pray"
            : s.screen === "share"
            ? "share"
            : s.screen === "sermon"
              ?
                s.sermonFrom === "explore"
                ? "study"
                : "share"
              : "read",
  );

  const readerScale = $derived(
    (Number(s.config.bodySize ?? 20) / 18) * (FONT_SCALE[s.config.chromeFont ?? DEFAULT_FONT] ?? 1),
  );

  function isEditable(t: EventTarget | null): boolean {
    return (
      t instanceof HTMLInputElement ||
      t instanceof HTMLTextAreaElement ||
      t instanceof HTMLSelectElement ||
      (t instanceof HTMLElement && t.isContentEditable)
    );
  }
  function onKeydown(e: KeyboardEvent): void {
    if (isEditable(e.target) || s.promptReq) return;
    if (s.mapPopup && e.key !== "Escape") return;
    const pane = s.panes[s.activePane];
    if (!pane) return;
    const fontPx = Number(s.config.bodySize ?? 20);
    const line = fontPx * 3;
    const page = 0.85 * (innerHeight - 120);
    const scroll = (dy: number, all = false) => {
      for (const p of all ? s.panes : [pane]) {
        p.scrollY = Math.max(0, p.scrollY + dy);
        p.pendingScroll = false;
      }
      if (!all) s.syncLinkedScroll(s.activePane);
    };
    switch (e.key) {
      case "ArrowUp":
        scroll(-line);
        break;
      case "ArrowDown":
        scroll(line);
        break;
      case "PageUp":
        scroll(-page, e.shiftKey);
        break;
      case "PageDown":
      case " ":
        scroll(page, e.shiftKey);
        break;
      case "Home":
        pane.scrollY = 0;
        pane.pendingScroll = false;
        break;
      case "End":
        pane.scrollY = Number.MAX_SAFE_INTEGER;
        pane.pendingScroll = false;
        break;
      case "ArrowRight":
        if (e.altKey) s.historyStep(s.activePane, 1);
        else s.stepChapter(s.activePane, 1);
        break;
      case "]":
        s.stepChapter(s.activePane, 1);
        break;
      case "ArrowLeft":
        if (e.altKey) s.historyStep(s.activePane, -1);
        else s.stepChapter(s.activePane, -1);
        break;
      case "[":
        s.stepChapter(s.activePane, -1);
        break;
      case "0":
        if (e.ctrlKey) s.setZoom(18);
        else return;
        break;
      case "+":
      case "=":
        if (e.ctrlKey) s.setZoom(fontPx + 1);
        else return;
        break;
      case "-":
        if (e.ctrlKey) s.setZoom(fontPx - 1);
        else return;
        break;
      case "Escape":
        s.popOneLayer();
        break;
      case "?":
      case "F1":
        s.showShortcuts = true;
        break;
      default:
        return;
    }
    e.preventDefault();
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="frame" data-screen={dest} data-bar={bottomBar ? "bottom" : undefined}>
  <div class="rem-probe" aria-hidden="true" use:uiScale={readerScale}></div>
  {#if !bottomBar}
  <header>
    <div class="chapter-nav">
      <button onclick={() => s.stepChapter(s.activePane, -1)} aria-label={t("common.previousChapter")}>‹</button>
      <button class="passage" onclick={() => (s.bookNavFor = s.activePane)}>
        <span class="pbook">{passageBook}</span>
        <span class="pchap">{passageChapter} ▾</span>
      </button>
      <button onclick={() => s.stepChapter(s.activePane, 1)} aria-label={t("common.nextChapter")}>›</button>
    </div>
    <span class="subtitle" class:solo={s.panes.length < 2}>{subtitle}</span>
    <nav class="browse" aria-label={t("nav.destinations")}>
      {#each NAV as item (item.key)}
        <button class:on={dest === item.key} aria-current={dest === item.key ? "page" : undefined} onclick={go(item.go)}>
          {t(`nav.${item.key}`)}
        </button>
      {/each}
    </nav>
    <span class="spacer"></span>
    {#if seating}
      <button
        class="seating"
        data-seating={seating}
        aria-label={t(SEATING_LABEL_KEY[seating])}
        title={t(SEATING_LABEL_KEY[seating])}
        onclick={() => tapSeating(seating!)}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d={SEATING_ICONS[seating]} /></svg>
      </button>
    {/if}
    <button class="glass" onclick={openSearch} aria-label={t("common.openSearch")}>⌕</button>
    <button class="menu-btn" onclick={() => (s.menuOpen = !s.menuOpen)} aria-label={t("common.menu")}>≡</button>
  </header>
  {/if}

  <div class="body">
    {#if s.screen === "explore"}
      <ExploreScreen />
    {:else if s.screen === "memorize"}
      <MemorizeHost />
    {:else if s.screen === "plans"}
      <PlansScreen />
    {:else if s.screen === "conceptStudy"}
      <ConceptStudyScreen />
    {:else if s.screen === "devotional"}
      <DevotionalScreen />
    {:else if s.screen === "viz"}
      <VizScreen />
    {:else if s.screen === "tags"}
      <TagsScreen />
    {:else if s.screen === "weaves"}
      <WeavesScreen />
    {:else if s.screen === "sermon"}
      <SermonScreen />
    {:else if s.screen === "hymnal"}
      <HymnalScreen />
    {:else if s.screen === "prayer"}
      <PrayerScreen />
    {:else if s.screen === "share"}
      <ShareScreen />
    {:else if s.screen === "search"}
      <SearchScreen />
    {:else}
      <div class="reading">
        {#if s.inConceptStudy}
          <div class="concept-study-banner" role="status">
            <span class="tag">{t("conceptStudy.banner", { tag: s.conceptStudyTag ?? "" })}</span>
            {#if sweepProgress}
              <span class="prog">{t("plans.sweepProgress", { done: sweepProgress[0], total: sweepProgress[1] })}</span>
            {/if}
            <button class="exit" onclick={() => s.exitConceptStudy()}>{t("conceptStudy.exit")}</button>
          </div>
        {/if}
        <div class="panes">
          {#each s.panes as _, i (i)}
            <ReaderPane paneIdx={i} onWordStudy={openWordStudy} onCodeStudy={openCodeStudy} />
          {/each}
          {#if s.panes.length > 1}
            <ConnectorsOverlay />
          {/if}
        </div>
        <PlanChip />
        {#if s.canonStripShown}
          <CanonStrip />
        {/if}
      </div>
    {/if}
    <StudyPanel />
  </div>

  <nav class="bottom-nav" class:bar={bottomBar} aria-label={t("nav.destinations")} bind:this={navEl}>
    {#if bottomBar}
      <button class="step" class:away={!reading} onclick={() => s.stepChapter(s.activePane, -1)} aria-label={t("common.previousChapter")}>‹</button>
      <button
        class="passage"
        class:on={reading}
        aria-current={reading ? "page" : undefined}
        title={reading ? t("pane.goTo") : t("bar.backToReading")}
        aria-expanded={reading ? s.bookNavFor !== null : undefined}
        onclick={reading
          ? () => (s.bookNavFor = s.bookNavFor === null ? s.activePane : null)
          : go(() => s.goRead())}
      >
        <span class="pbook">{passageBook}</span>
        <span class="pchap">{passageChapter}</span>
      </button>
      <button class="step" class:away={!reading} onclick={() => s.stepChapter(s.activePane, 1)} aria-label={t("common.nextChapter")}>›</button>
      <span class="gap"></span>
      {#if seating}
        <button
          class="seating"
          data-seating={seating}
          aria-label={t(SEATING_LABEL_KEY[seating])}
          title={t(SEATING_LABEL_KEY[seating])}
          onclick={() => tapSeating(seating!)}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d={SEATING_ICONS[seating]} /></svg>
        </button>
      {/if}
      <button
        class="glass"
        class:on={searching}
        aria-pressed={searching}
        onclick={toggleSearch}
        aria-label={t("common.openSearch")}
        title={t("common.openSearch")}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d={SEARCH_ICON} /></svg>
      </button>
      <button
        class="menu-btn"
        class:on={s.menuOpen || (dest !== "read" && !searching)}
        aria-expanded={s.menuOpen}
        onclick={() => (s.menuOpen = !s.menuOpen)}
        aria-label={t("common.menu")}
        title={t("common.menu")}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d={MENU_ICON} /></svg>
      </button>
    {:else}
      {#each NAV as item (item.key)}
        <button
          class:on={dest === item.key}
          aria-current={dest === item.key ? "page" : undefined}
          onclick={go(item.go)}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d={item.path} /></svg>
          <span class="label">{t(`nav.${item.key}`)}</span>
        </button>
      {/each}
    {/if}
  </nav>
</div>

{#if s.menuOpen}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="backdrop" onclick={() => (s.menuOpen = false)}></div>
  <div class="menu" class:low={bottomBar} role="menu" aria-label={t("common.menu")}>
    {#if bottomBar}
      {#each NAV as item (item.key)}
        <button
          class="dest"
          class:on={dest === item.key}
          aria-current={dest === item.key ? "page" : undefined}
          onclick={go(item.key === "read" ? () => s.goRead() : item.go)}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d={item.path} /></svg>
          {t(`nav.${item.key}`)}
        </button>
      {/each}
      <hr />
      {#if s.screen === "read" && s.panes.length < s.maxPanes}
        <button onclick={go(() => s.addPane(s.activePane))}>{t("pane.split")}</button>
        <hr />
      {/if}
    {/if}
    <button onclick={go(() => (s.showSettings = true))}>{t("shell.settings")}</button>
    <button onclick={go(() => (s.showHistory = true))}>{t("shell.history")}</button>
    <button data-menu="randomVerse" onclick={go(() => void s.openRandomVerse())}>{t("shell.randomVerse")}</button>
    <button onclick={go(() => (s.showBackup = true))}>{t("shell.backup")}</button>
    <hr />
    <button onclick={go(() => (s.panel = { kind: "guide" }))}>{t("shell.guide")}</button>
    <button class="keys" onclick={go(() => (s.showShortcuts = true))}>{t("shell.shortcuts")}</button>
    <button onclick={go(() => (s.panel = { kind: "about" }))}>{t("shell.about")}</button>
  </div>
{/if}

{#if s.toast}
  <div class="toast brief" role="status" transition:fade={{ duration: reduceMotion ? 0 : 150 }}>{s.toast}</div>
{/if}

{#if ttsSpeaking()}
  <div class="toast update" class:stacked={s.updateReady} role="status">
    <span>{t("tts.reading")} · {ttsSpeaking()!.passage}</span>
    <button class="dismiss" aria-label={t("tts.stop")} onclick={ttsStop}>✕</button>
  </div>
{/if}

{#if s.updateReady}
  <div class="toast update" role="status">
    <span>{t("update.ready")}</span>
    <button class="upd" onclick={() => s.applyUpdate()}>{t("update.action")}</button>
    <button class="dismiss" aria-label={t("update.notNow")} onclick={() => (s.updateReady = false)}>✕</button>
  </div>
{/if}

{#if s.backupDue && !s.updateReady && !s.persistFailed && !s.showBackup}
  <div class="toast update" role="status" data-notice="backup">
    <span>{t("backup.reminder")}</span>
    <button
      class="upd"
      onclick={() => {
        s.backupDue = false;
        s.showBackup = true;
      }}>{t("settings.backupPlainVerb")}</button
    >
    <button class="dismiss" aria-label={t("boot.dismiss")} onclick={() => s.backupReminderDone()}>✕</button>
  </div>
{/if}

{#if s.persistFailed}
  <div class="toast warn" class:stacked={s.updateReady} role="status" title={s.persistFailed.detail}>
    <span>
      {s.persistFailed.retrying ? t("persist.retrying") : t("persist.failed")}
    </span>
    <button class="upd" onclick={() => s.retryPersist()}>{t("persist.tryAgain")}</button>
    <button class="dismiss" aria-label={t("boot.dismiss")} onclick={() => (s.persistFailed = null)}>✕</button>
  </div>
{/if}
<PromptDialog />
<PhraseDialog />
<Shortcuts />
<MapsHost />
<ContextMenu />
<TagPicker />
<TagWeave />
<PassagePicker />
<HistorySheet />
<PresentHost />
<SettingsDialog />
<BackupDialog />
<BookNav />
<MarkReadDialog />
<ThreadPicker />
<SpotlightCard />
<ConfirmDialog />
<PickDialog />

<style>
  .frame {
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--paper, #fcf9f4);
    padding-inline-start: var(--safeLeft);
    padding-inline-end: var(--safeRight);
  }
  .frame::after {
    content: "";
    flex: none;
    height: var(--safeBottom);
    background: var(--paneNavBg, #efeae1);
  }
  .rem-probe {
    position: fixed;
    top: 0;
    left: 0;
    width: 1rem;
    height: 1rem;
    visibility: hidden;
    pointer-events: none;
  }
  header {
    --headerPadY: 10px;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: var(--headerPadY) 14px;
    padding-top: calc(var(--headerPadY) + var(--safeTop));
    min-height: 52px;
    background: var(--paneNavBg, #efeae1);
    border-bottom: 1px solid var(--rule, #d8cba8);
    flex-wrap: wrap;
    position: relative;
    z-index: 46;
  }
  .chapter-nav {
    display: none;
    align-items: center;
    gap: 2px;
    flex: 1 1 0;
    min-width: 0;
  }
  .chapter-nav button {
    font-size: calc(19px * var(--uiScale, 1));
    line-height: 1;
    padding: 8px 12px;
    border-radius: 6px;
    color: var(--gold, #9e7d38);
  }
  .chapter-nav .passage {
    font-size: calc(19px * var(--uiScale, 1));
    padding: 8px 10px;
    color: var(--ink, #211f1a);
    display: flex;
    align-items: baseline;
    gap: 0.3em;
    min-width: 0;
  }
  .chapter-nav .pbook {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }
  .chapter-nav .pchap {
    flex: none;
    white-space: nowrap;
  }
  .subtitle {
    color: var(--faded, #8a8276);
    font-size: calc(16px * var(--uiScale, 1));
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .subtitle.solo,
  .frame:not([data-screen="read"]) .subtitle {
    display: none;
  }
  .seating {
    flex: none;
    padding: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 6px;
    color: var(--faded, #8a8276);
  }
  .seating svg {
    width: calc(17px * var(--uiScale, 1));
    height: calc(17px * var(--uiScale, 1));
    fill: currentColor;
  }
  .seating:hover {
    color: var(--gold, #9e7d38);
  }
  .frame:not([data-screen="read"]) .seating {
    display: none;
  }
  .browse {
    display: flex;
    gap: 2px;
    margin-inline-start: 8px;
  }
  .browse button {
    font-size: calc(16px * var(--uiScale, 1));
    padding: 8px 13px;
    border-radius: 6px;
    color: var(--gold, #9e7d38);
  }
  .browse button:hover {
    background: color-mix(in srgb, var(--gold, #9e7d38) 12%, transparent);
  }
  .browse button.on {
    font-weight: 600;
    background: color-mix(in srgb, var(--gold, #9e7d38) 14%, transparent);
  }
  .bottom-nav {
    display: none;
  }
  @media (max-width: 700px) {
    .bottom-nav {
      display: flex;
      background: var(--paneNavBg, #efeae1);
      border-top: 1px solid var(--rule, #d8cba8);
      position: relative;
      z-index: 46;
      padding-bottom: var(--safeBottom);
    }
    .frame::after {
      display: none;
    }
    .bottom-nav button {
      flex: 1;
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 2px;
      padding: 7px 0 5px;
      color: var(--faded, #8a8276);
      min-height: 52px;
    }
    .bottom-nav svg {
      width: 24px;
      height: 24px;
      fill: currentColor;
      border-radius: 999px;
      padding: 2px 14px;
      box-sizing: content-box;
    }
    .bottom-nav button.on {
      color: var(--gold, #9e7d38);
    }
    .bottom-nav button.on svg {
      background: color-mix(in srgb, var(--gold, #9e7d38) 14%, transparent);
    }
    .bottom-nav span {
      font-size: calc(11px * var(--uiScale, 1));
      letter-spacing: 0.01em;
    }
    .browse,
    .subtitle {
      display: none;
    }
    .frame:not([data-screen="read"]) > header {
      display: none;
    }
    .frame:not([data-screen="read"]) {
      --screenBarTop: var(--safeTop);
    }
    .chapter-nav {
      display: flex;
    }
    .reading :global(.pane > .nav) {
      display: none;
    }
    header {
      gap: 6px;
    }
    header .spacer {
      flex: 0 0 0;
    }
  }
  .frame[data-bar="bottom"][data-screen="read"] {
    padding-top: var(--safeTop);
  }
  .frame[data-bar="bottom"]:not([data-screen="read"]) {
    --screenBarTop: var(--safeTop);
  }
  .frame[data-bar="bottom"]::after {
    display: none;
  }
  .frame[data-bar="bottom"] .panes > :global(.pane:only-child) {
    border-top-color: transparent;
  }
  .frame[data-bar="bottom"] .panes > :global(.pane:only-child > .nav) {
    display: none;
  }
  .bottom-nav.bar {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 0 6px var(--safeBottom);
    background: var(--paneNavBg, #efeae1);
    border-top: 1px solid var(--rule, #d8cba8);
    position: relative;
    z-index: 46;
  }
  .bottom-nav.bar button {
    flex: 0 1 auto;
    display: flex;
    flex-direction: row;
    align-items: center;
    justify-content: center;
    min-height: calc(44px * var(--uiScale, 1));
    min-width: 36px;
    padding: 0;
    border-radius: 6px;
    color: var(--faded, #8a8276);
    font-size: inherit;
  }
  .bottom-nav.bar .step {
    flex-basis: calc(28px * var(--uiScale, 1));
    min-width: 28px;
    font-size: calc(28px * var(--uiScale, 1));
    line-height: 1;
    color: var(--gold, #9e7d38);
  }
  .bottom-nav.bar .step.away {
    visibility: hidden;
  }
  .bottom-nav.bar .gap {
    flex: 1;
  }
  .bottom-nav.bar button.on {
    color: var(--gold, #9e7d38);
  }
  .bottom-nav.bar svg {
    flex: 0 1 auto;
    min-width: 0;
    width: calc(44px * var(--uiScale, 1));
    height: calc(44px * var(--uiScale, 1));
    fill: currentColor;
    border-radius: 999px;
    padding: calc(4px * var(--uiScale, 1));
    box-sizing: border-box;
  }
  .bottom-nav.bar button.on svg {
    background: color-mix(in srgb, var(--gold, #9e7d38) 14%, transparent);
  }
  .bottom-nav.bar button:hover svg {
    background: color-mix(in srgb, var(--gold, #9e7d38) 12%, transparent);
  }
  .bottom-nav.bar .seating svg {
    padding: calc(11px * var(--uiScale, 1));
  }
  .bottom-nav.bar .passage {
    flex: 0 1 auto;
    min-width: 0;
    padding: 0 6px;
    gap: 0.3em;
    color: var(--ink, #211f1a);
    font-size: calc(16px * var(--uiScale, 1));
  }
  .bottom-nav.bar .passage.on {
    color: var(--ink, #211f1a);
    font-weight: 600;
  }
  .bottom-nav.bar .passage span {
    font-size: inherit;
    letter-spacing: normal;
    white-space: nowrap;
  }
  .bottom-nav.bar .pbook {
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }
  .bottom-nav.bar .pchap {
    flex: none;
  }
  .menu.low {
    top: auto;
    bottom: calc(var(--bottomNavH, 0px) + 8px);
  }
  .spacer {
    flex: 1;
  }
  .glass {
    font-size: calc(20px * var(--uiScale, 1));
    line-height: 1;
    padding: 0 6px;
    color: var(--gold, #9e7d38);
  }
  .menu-btn {
    font-size: calc(20px * var(--uiScale, 1));
    padding: 0 8px;
  }
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 47;
  }
  .menu {
    position: fixed;
    inset-inline-end: 8px;
    top: calc(var(--safeTop, 0px) + 52px);
    z-index: 48;
    min-width: 190px;
    background: var(--popupPaper, #f2eee6);
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 8px;
    box-shadow: 0 6px 24px rgba(0, 0, 0, 0.12);
    padding: 6px;
    display: flex;
    flex-direction: column;
    max-height: 80vh;
    overflow-y: auto;
  }
  .menu button {
    text-align: start;
    padding: 5px 8px;
    border-radius: 5px;
  }
  .menu .dest {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px;
  }
  .menu .dest svg {
    flex: none;
    width: calc(20px * var(--uiScale, 1));
    height: calc(20px * var(--uiScale, 1));
    fill: currentColor;
    color: var(--faded, #8a8276);
  }
  .menu .dest.on {
    font-weight: 600;
    color: var(--gold, #9e7d38);
  }
  .menu .dest.on svg {
    color: var(--gold, #9e7d38);
  }
  .menu hr {
    width: 100%;
    margin: 4px 0;
    border: none;
    border-top: 1px solid var(--rule, #d8cba8);
  }
  @media (hover: none) and (pointer: coarse) {
    .menu .keys {
      display: none;
    }
  }
  .menu button:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .menu button:not(:disabled):hover {
    background: color-mix(in srgb, var(--gold, #9e7d38) 12%, transparent);
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .reading {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .panes {
    flex: 1;
    min-height: 0;
    display: flex;
    position: relative;
  }
  .concept-study-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    padding: 0.35rem 0.9rem;
    background: color-mix(in srgb, var(--tierResearch, #b04a3a) 14%, var(--paper, #fcf9f4));
    border-bottom: 1px solid var(--tierResearch, #b04a3a);
    color: var(--ink, #211f1a);
    font-size: 0.95rem;
  }
  .concept-study-banner .tag {
    font-weight: 600;
    flex: 1;
    min-width: 0;
  }
  .concept-study-banner .prog {
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
    color: var(--faded, #8a8276);
  }
  .concept-study-banner .exit {
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 4px;
    padding: 0.2rem 0.6rem;
    background: var(--paper, #fcf9f4);
    color: var(--ink, #211f1a);
    cursor: pointer;
  }
  .panes > :global(.pane + .pane) {
    border-inline-start: 1px solid var(--rule, #d8cba8);
  }
  .toast {
    --toastBottom: calc(max(var(--bottomNavH, 0px), var(--safeBottom)) + 22px);
    position: fixed;
    bottom: var(--toastBottom);
    left: 12px;
    right: 12px;
    margin-inline: auto;
    width: fit-content;
    z-index: 50;
    background: var(--ink, #211f1a);
    color: var(--paper, #fcf9f4);
    padding: 8px 16px;
    border-radius: 8px;
    font-size: calc(14px * var(--uiScale, 1));
    box-shadow: 0 6px 24px rgba(0, 0, 0, 0.25);
    max-width: min(560px, calc(100% - 24px));
    box-sizing: border-box;
  }
  .toast.brief {
    z-index: 65;
    text-align: center;
  }
  .toast.update,
  .toast.warn {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 10px 8px 16px;
  }
  .toast.update .upd,
  .toast.warn .upd {
    background: var(--gold, #9e7d38);
    color: #fff;
    border: none;
    border-radius: 6px;
    padding: 5px 12px;
    font-size: calc(14px * var(--uiScale, 1));
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
  }
  .toast.update .dismiss,
  .toast.warn .dismiss {
    background: none;
    border: none;
    color: inherit;
    opacity: 0.7;
    font-size: calc(14px * var(--uiScale, 1));
    cursor: pointer;
  }
  .toast.warn {
    border-inline-start: 4px solid var(--tierResearch, #b04a3a);
  }
  .toast.warn .upd {
    background: var(--tierResearch, #b04a3a);
  }
  .toast.warn.stacked {
    bottom: calc(var(--toastBottom) + 44px + 16px + 12px);
  }
</style>
