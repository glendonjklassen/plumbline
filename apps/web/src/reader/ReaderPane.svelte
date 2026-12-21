<script module lang="ts">
  interface ResizeProbe {
    requests: number;
    ticks: number;
    timerFires: number;
    firstRequestTimerFires: number | null;
    reset(): void;
  }
  const resizeProbe: ResizeProbe = {
    requests: 0,
    ticks: 0,
    timerFires: 0,
    firstRequestTimerFires: null,
    reset(): void {
      this.requests = 0;
      this.ticks = 0;
      this.timerFires = 0;
    },
  };
  (globalThis as { __plumblineResize?: unknown }).__plumblineResize = resizeProbe;
</script>

<script lang="ts">
  import { untrack } from "svelte";
  import { getSession } from "../state/session.svelte";
  import { dayStamp } from "../engine/StudyEngine";
  import { hitTest, MARGIN, paintChapter, verseExtents, type LayoutItem, type PaintOverlays } from "./paint";
  import { languages, t } from "../lib/i18n.svelte";

  const MAX_COLUMN = 720;
  const PAGE_TURN_MARGIN = 44;

  interface Props {
    paneIdx: number;
    onWordStudy?: (refKey: string, tokenIndex: number, lang?: string) => void;
    overlays?: PaintOverlays;
  }
  let { paneIdx, onWordStudy, overlays = {} }: Props = $props();

  const s = getSession();
  const pane = $derived(s.panes[paneIdx]);

  let container: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  let cssW = $state(0);
  let cssH = $state(0);

  let items = $state.raw<readonly LayoutItem[]>([]);
  let itemsRtl = $state(false);
  let contentH = $state(0);
  let shownKey = "";

  const fontPx = $derived(Number(s.config.bodySize ?? 20));
  const sideMargin = $derived.by(() => {
    const m = Number(s.config.sideMargin ?? 28);
    return s.config.pageTurn ? Math.max(m, PAGE_TURN_MARGIN) : m;
  });
  const lineSpacing = $derived(Number(s.config.lineSpacing ?? 1.35));
  const versePerLine = $derived(!!s.config.versePerLine);
  const verseNumbers = $derived(
    s.config.verseNumbers !== false || (s.config.verseNumbersSunday === true && s.slot === "sunday-morning"),
  );
  const addedItalics = $derived(s.config.addedItalics !== false);
  const columnWidth = $derived(Math.max(120, Math.min(cssW - 2 * sideMargin, MAX_COLUMN)));
  const marginX = $derived(Math.max(sideMargin, (cssW - columnWidth) / 2));

  const toc = $derived(s.q("toc"));
  const bookName = $derived(toc?.books?.find((b) => b.id === pane.book)?.name ?? pane.book);

  const weaveDots = $derived.by(() => {
    void s.studyEpoch;
    const set = new Set<number>();
    for (const p of s.q("linkPairs")?.pairs ?? []) {
      if (p.aBook === pane.book && p.aChapter === pane.chapter) set.add(p.aVerse);
      if (p.bBook === pane.book && p.bChapter === pane.chapter) set.add(p.bVerse);
    }
    return set;
  });

  const verseNumOf = (refKey: string) => Number(refKey.slice(refKey.lastIndexOf(":") + 1)) || 0;

  const noteVerses = $derived.by(() => {
    void s.studyEpoch;
    const prefix = `${pane.book} ${pane.chapter}:`;
    const set = new Set<number>();
    for (const n of s.q("userNotes")?.notes ?? [])
      if (n.verse.startsWith(prefix)) set.add(verseNumOf(n.verse));
    return set;
  });

  const taggedVerses = $derived.by(() => {
    void s.studyEpoch;
    const set = new Set<number>();
    if (s.config.glowTagged !== true) return set;
    const prefix = `${pane.book} ${pane.chapter}:`;
    for (const tag of s.q("tags")?.tags ?? [])
      for (const m of tag.members ?? [])
        if (m.kind === "verse" && typeof m.verse === "string" && m.verse.startsWith(prefix)) set.add(verseNumOf(m.verse));
    return set;
  });

  const memorizedVerses = $derived.by(() => {
    void s.studyEpoch;
    const set = new Set<number>();
    if (s.config.glowMemorizedOff === true) return set;
    const prefix = `${pane.book} ${pane.chapter}:`;
    for (const v of s.q("memoryCoverage", dayStamp())?.verses ?? [])
      if (typeof v.ref === "string" && v.ref.startsWith(prefix)) set.add(verseNumOf(v.ref));
    return set;
  });

  const glowVerses = $derived.by(() => {
    const map = new Map<number, string | null>();
    if (s.config.glowNotesOff !== true) {
      const c = s.glowColorOf(s.resolvedTheme, "notes") ?? null;
      for (const v of noteVerses) map.set(v, c);
    }
    const c = s.glowColorOf(s.resolvedTheme, "tagged") ?? null;
    for (const v of taggedVerses) map.set(v, c);
    const m = s.glowColorOf(s.resolvedTheme, "memorized") ?? null;
    for (const v of memorizedVerses) map.set(v, m);
    return map;
  });
  const glowStrong = $derived(s.config.glowStrength === "high");

  const shownWeaveDots = $derived(s.config.weaveDotsOff === true ? undefined : weaveDots);

  let layoutSeq = 0;
  $effect(() => {
    if (!pane || cssW <= 0) return;
    if (pane.lang && (pane.langLoading || pane.langError)) return;
    void s.layoutEpoch;
    const seq = ++layoutSeq;
    const key = `${pane.book} ${pane.chapter} ${pane.lang ?? ""}`;
    if (key !== shownKey) {
      untrack(() => {
        shownKey = key;
        items = [];
        itemsRtl = false;
        contentH = 0;
        s.paneVerseGeom[paneIdx] = new Map();
      });
    }
    resizeProbe.requests++;
    if (resizeProbe.firstRequestTimerFires === null)
      resizeProbe.firstRequestTimerFires = resizeProbe.timerFires;
    s.rpc
      .layout(pane.book, pane.chapter, {
        font: fontPx,
        width: columnWidth,
        lineSpacing,
        versePerLine,
        verseNumbers,
        lang: pane.lang,
      })
      .then((raw: { items: LayoutItem[]; height: number; rtl?: boolean } | null) => {
        if (seq !== layoutSeq || !raw) return;
        items = raw.items;
        itemsRtl = raw.rtl === true;
        contentH = raw.height;
        const geom = new Map<number, { y: number; h: number }>();
        for (const it of raw.items)
          if (it.kind === "verseNumber" && it.verseNumber !== null && !geom.has(it.verseNumber))
            geom.set(it.verseNumber, { y: it.y, h: it.h });
        s.paneVerseGeom[paneIdx] = geom;
        untrack(clampScroll);
        untrack(prefetchNeighbours);
      });
  });

  const mirror = $derived.by(() => {
    const verses: { n: number; text: string }[] = [];
    let cur: { n: number; text: string } | null = null;
    for (const it of items) {
      if (it.kind === "verseNumber") {
        if (it.verseNumber === null) continue;
        cur = { n: it.verseNumber, text: "" };
        verses.push(cur);
      } else if (cur) {
        cur.text += cur.text ? ` ${it.text}` : it.text;
      }
    }
    return verses;
  });

  let prefetchTimer: ReturnType<typeof setTimeout> | null = null;
  function prefetchNeighbours(): void {
    if (prefetchTimer) clearTimeout(prefetchTimer);
    const cfg = { font: fontPx, width: columnWidth, lineSpacing, versePerLine, verseNumbers, lang: pane.lang };
    const { book, chapter } = pane;
    const count = s.chapterCount(book);
    prefetchTimer = setTimeout(() => {
      for (const c of [chapter + 1, chapter - 1])
        if (c >= 1 && (count === 0 || c <= count)) void s.rpc.prefetch(book, c, cfg);
    }, 400);
  }

  $effect(() => {
    if (!pane.pendingScroll) return;
    void items;
    untrack(() => {
      const e = pane.targetVerse != null ? verseExtents(items).get(pane.targetVerse) : undefined;
      if (e) pane.scrollY = Math.max(0, e.top - 8);
      clampScroll();
    });
  });

  const END_ROOM = 40;
  const readHere = $derived(
    paneIdx === 0 && s.readJust?.book === pane.book && s.readJust?.chapter === pane.chapter,
  );
  const nextChapter = $derived.by(() => {
    const to = s.adjacentChapter(paneIdx, 1);
    if (!to) return null;
    const name = toc?.books?.find((b) => b.id === to.book)?.name ?? to.book;
    return `${name} ${to.chapter}`;
  });

  const lastLineTop = $derived(
    items.reduce((m, it) => (it.kind === "word" && it.y > m ? it.y : m), 0) || contentH,
  );
  function maxScroll(): number {
    if (s.narrow) return lastLineTop + MARGIN;
    return Math.max(0, contentH + 2 * MARGIN + END_ROOM - cssH);
  }
  function clampScroll(): void {
    if (contentH <= 0) return;
    pane.scrollY = Math.min(Math.max(pane.scrollY, 0), maxScroll());
  }

  const spacerH = $derived(
    contentH > 0
      ? cssH + (s.narrow ? lastLineTop + MARGIN : Math.max(0, contentH + 2 * MARGIN + END_ROOM - cssH))
      : cssH,
  );
  let programmaticScroll = false;
  function onScroll(): void {
    const top = container.scrollTop;
    if (programmaticScroll) {
      programmaticScroll = false;
    } else if (Math.abs(top - pane.scrollY) > 0.5) {
      pane.pendingScroll = false;
      s.activePane = paneIdx;
      pane.scrollY = top;
      s.syncLinkedScroll(paneIdx);
    }
    pane.scrollY = top;
    trackReached();
  }

  function trackReached(): void {
    if (!items.length || cssH <= 0) return;
    const top = pane.scrollY - MARGIN;
    const bottom = pane.scrollY + cssH - MARGIN;
    let deepest = 0;
    let first = 0;
    let last = 0;
    for (const it of items) {
      if (it.kind !== "word" || it.y + it.h > bottom) continue;
      const v = it.verse ? Number(it.verse.slice(it.verse.lastIndexOf(":") + 1)) : 0;
      if (v > deepest) deepest = v;
      if (!v || it.y < top) continue;
      if (!first || v < first) first = v;
      if (v > last) last = v;
    }
    if (deepest > (pane.reached ?? 0)) pane.reached = deepest;
    if (first !== pane.onScreen?.first || last !== pane.onScreen?.last) pane.onScreen = { first, last };
  }

  $effect(() => {
    void items;
    void cssH;
    trackReached();
  });
  $effect(() => {
    const y = pane.scrollY;
    void contentH;
    if (!container || contentH <= 0) return;
    if (Math.abs(container.scrollTop - y) > 0.5) {
      programmaticScroll = true;
      container.scrollTop = y;
    }
  });

  let rafId = 0;
  $effect(() => {
    void items;
    void pane.scrollY;
    void s.palette;
    void overlays;
    void shownWeaveDots;
    void noteVerses;
    void glowVerses;
    void glowStrong;
    void cssW;
    void cssH;
    void pane.targetVerse;
    void addedItalics;
    untrack(clampScroll);
    cancelAnimationFrame(rafId);
    rafId = requestAnimationFrame(draw);
  });

  function draw(): void {
    if (!canvas || cssW <= 0) return;
    const dpr = devicePixelRatio || 1;
    if (canvas.width !== Math.round(cssW * dpr) || canvas.height !== Math.round(cssH * dpr)) {
      canvas.width = Math.round(cssW * dpr);
      canvas.height = Math.round(cssH * dpr);
    }
    const ctx = canvas.getContext("2d")!;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    paintChapter(
      ctx,
      items,
      {
        palette: s.palette,
        fontPx,
        marginX,
        columnWidth,
        scrollY: pane.scrollY,
        viewportW: cssW,
        viewportH: cssH,
        addedItalics,
        glowStrong,
        rtl: itemsRtl,
      },
      {
        bandVerse: pane.targetVerse,
        weaveDotVerses: shownWeaveDots,
        noteVerses,
        glowVerses,
        ...overlays,
      },
    );
  }

  const RESIZE_SETTLE_MS = 120;
  $effect(() => {
    let settle: ReturnType<typeof setTimeout> | null = null;
    let pendingW = 0;
    const ro = new ResizeObserver(() => {
      cssH = container.clientHeight;
      pendingW = container.clientWidth;
      if (settle) clearTimeout(settle);
      settle = null;
      if (pendingW === cssW) return;
      resizeProbe.ticks++;
      if (cssW === 0) {
        cssW = pendingW;
        return;
      }
      settle = setTimeout(() => {
        settle = null;
        resizeProbe.timerFires++;
        cssW = pendingW;
      }, RESIZE_SETTLE_MS);
    });
    ro.observe(container);
    return () => {
      ro.disconnect();
      if (settle) clearTimeout(settle);
      settle = null;
    };
  });

  function onWheelModifiers(e: WheelEvent): void {
    if (e.ctrlKey) {
      e.preventDefault();
      s.setZoom(fontPx + (e.deltaY < 0 ? 1 : -1));
    } else if (e.shiftKey) {
      e.preventDefault();
      s.activePane = paneIdx;
      for (const p of s.panes) {
        p.scrollY = Math.max(0, p.scrollY + e.deltaY);
        p.pendingScroll = false;
      }
    }
  }
  $effect(() => {
    container.addEventListener("wheel", onWheelModifiers, { passive: false });
    return () => container.removeEventListener("wheel", onWheelModifiers);
  });

  function hitAt(e: MouseEvent | PointerEvent) {
    const rect = canvas.getBoundingClientRect();
    return hitTest(items, e.clientX - rect.left - marginX, e.clientY - rect.top - MARGIN + pane.scrollY);
  }

  function verseAt(e: MouseEvent | PointerEvent): string | null {
    const hit = hitAt(e);
    if (hit?.verse) return hit.verse;
    const rect = canvas.getBoundingClientRect();
    const lx = e.clientX - rect.left - marginX;
    const ly = e.clientY - rect.top - MARGIN + pane.scrollY;
    let best: LayoutItem | null = null;
    let bestKey = Infinity;
    for (const it of items) {
      const dy = ly < it.y ? it.y - ly : ly > it.y + it.h ? ly - (it.y + it.h) : 0;
      if (dy > it.h) continue;
      const dx = lx < it.x ? it.x - lx : lx > it.x + it.w ? lx - (it.x + it.w) : 0;
      const key = dy * 10000 + dx;
      if (key < bestKey) {
        bestKey = key;
        best = it;
      }
    }
    if (best?.verse) return best.verse;
    return best?.verseNumber != null ? `${pane.book} ${pane.chapter}:${best.verseNumber}` : null;
  }

  function openContextMenu(clientX: number, clientY: number, e: MouseEvent | PointerEvent): void {
    const refKey = verseAt(e);
    if (refKey) s.contextMenu = { x: clientX, y: clientY, refKey };
  }

  let touchStartX = 0;
  let touchStartY = 0;
  let touchDx = 0;
  let touchCancelled = false;
  let moved = false;
  let longPress: ReturnType<typeof setTimeout> | null = null;
  let suppressClick = false;

  function onPointerDown(e: PointerEvent): void {
    s.activePane = paneIdx;
    moved = false;
    suppressClick = false;
    if (e.pointerType === "touch") {
      touchCancelled = false;
      touchStartX = e.clientX;
      touchStartY = e.clientY;
      touchDx = 0;
      const { clientX, clientY } = e;
      longPress = setTimeout(() => {
        if (!moved && !touchCancelled) {
          openContextMenu(clientX, clientY, e);
          moved = true;
        }
      }, 480);
    }
  }
  function onPointerMove(e: PointerEvent): void {
    if (e.pointerType === "touch") {
      touchDx = e.clientX - touchStartX;
      if (Math.abs(e.clientY - touchStartY) > 8 || Math.abs(touchDx) > 8) {
        moved = true;
        if (longPress) clearTimeout(longPress);
      }
    }
  }
  function onPointerCancel(): void {
    touchCancelled = true;
    moved = true;
    if (longPress) clearTimeout(longPress);
  }
  function onPointerUp(e: PointerEvent): void {
    if (longPress) clearTimeout(longPress);
    if (e.button === 3 || e.button === 4) {
      s.historyStep(paneIdx, e.button === 3 ? -1 : 1);
      return;
    }
    if (e.pointerType === "touch") {
      if (touchCancelled) return;
      if (Math.abs(touchDx) > 72 && Math.abs(touchDx) > Math.abs(e.clientY - touchStartY)) {
        s.stepChapter(paneIdx, touchDx < 0 !== itemsRtl ? 1 : -1);
        touchDx = 0;
        return;
      }
      if (!moved) {
        suppressClick = true;
        swallowGhostClick();
        if (!pageTurnTap(e)) onTapWord(e);
      }
      return;
    }
  }
  function swallowGhostClick(): void {
    const swallow = (e: MouseEvent): void => {
      e.preventDefault();
      e.stopPropagation();
    };
    document.addEventListener("click", swallow, { capture: true, once: true });
    setTimeout(() => document.removeEventListener("click", swallow, true), 200);
  }
  function pageTurnTap(e: MouseEvent | PointerEvent): boolean {
    if (!s.config.pageTurn) return false;
    const rect = canvas.getBoundingClientRect();
    const x = e.clientX - rect.left;
    if (x >= marginX && x <= marginX + columnWidth) return false;
    const forward = x > marginX + columnWidth ? 1 : -1;
    const dir = itemsRtl ? -forward : forward;
    pane.pendingScroll = false;
    pane.scrollY = Math.min(Math.max(0, pane.scrollY + dir * 0.85 * cssH), maxScroll());
    return true;
  }

  function onTapWord(e: MouseEvent | PointerEvent): void {
    if (s.inConceptStudy) {
      const refKey = verseAt(e);
      if (refKey) void s.conceptStudyTagVerse(refKey);
      return;
    }
    const hit = hitAt(e);
    if (hit?.tokenIndex != null) onWordStudy?.(hit.verse, hit.tokenIndex, pane.lang);
  }
  function onClick(e: MouseEvent): void {
    if (suppressClick) {
      suppressClick = false;
      return;
    }
    if (pageTurnTap(e)) return;
    onTapWord(e);
  }
  function onContextMenu(e: MouseEvent): void {
    e.preventDefault();
    s.activePane = paneIdx;
    openContextMenu(e.clientX, e.clientY, e);
  }

  let hoverTitle = $state("");
  function onMouseMove(e: MouseEvent): void {
    const hit = hitAt(e);
    if (hit?.strongs?.length) {
      const st = s.qIn(pane.lang, "strongs", hit.strongs[0]);
      hoverTitle = st ? `${st.code}  ${st.lemma ?? ""}${st.xlit ? `  ${st.xlit}` : ""}` : "";
      canvas.style.cursor = "pointer";
    } else {
      hoverTitle = "";
      canvas.style.cursor = "default";
    }
  }

  const isActive = $derived(s.activePane === paneIdx && s.panes.length > 1);

  let langMenu = $state(false);
  const langChoices = $derived(languages());
  const paneBible = $derived.by(() => {
    const own = langChoices.find((l) => l.code === (pane.lang || s.config.language || ""));
    return own?.bible ?? langChoices.find((l) => l.code === "en")?.bible ?? "";
  });
  let langFraction = $state<number | null>(null);
  $effect(() => {
    const prev = s.rpc.onPaneLangProgress;
    s.rpc.onPaneLangProgress = (code, fraction) => {
      prev(code, fraction);
      if (pane.langLoading && code === pendingLang) langFraction = fraction;
    };
    return () => {
      s.rpc.onPaneLangProgress = prev;
    };
  });
  let pendingLang = $state("");

  async function pickLang(code: string): Promise<void> {
    langMenu = false;
    pendingLang = code;
    langFraction = null;
    await s.setPaneLang(paneIdx, code);
    pendingLang = "";
    langFraction = null;
  }
</script>

<div class="pane" class:active={isActive}>
  <div class="nav">
    <button onclick={() => s.stepChapter(paneIdx, -1)} title={t("common.previousChapter")}>‹</button>
    <button
      class="passage"
      onclick={() => (s.bookNavFor = paneIdx)}
      title={t("pane.goTo")}
    >
      {bookName}
      {pane.chapter} ▾
    </button>
    <button onclick={() => s.stepChapter(paneIdx, 1)} title={t("common.nextChapter")}>›</button>
    <span class="spacer"></span>
    {#if langChoices.length > 1}
      <button
        class="lang"
        onclick={() => (langMenu = !langMenu)}
        title={t("pane.textLanguage")}
        aria-haspopup="menu"
        aria-expanded={langMenu}
      >
        {paneBible} ▾
      </button>
    {/if}
    {#if s.panes.some((p, j) => j !== paneIdx && p.book === pane.book && p.chapter === pane.chapter)}
      <button
        class="chain"
        class:on={s.scrollLinked}
        aria-pressed={s.scrollLinked}
        onclick={() => (s.scrollLinked = !s.scrollLinked)}
        title={t("pane.linkScroll")}>⛓︎</button>
    {/if}
    {#if s.panes.length < s.maxPanes}
      <button onclick={() => s.addPane(paneIdx)} title={t("pane.split")}>＋</button>
    {/if}
    {#if s.panes.length > 1}
      <button onclick={() => s.closePane(paneIdx)} title={t("pane.close")}>✕</button>
    {/if}
  </div>
  {#if langMenu}
    <button class="lang-backdrop" onclick={() => (langMenu = false)} aria-label={t("common.close")}></button>
    <div class="lang-menu" role="menu">
      {#each langChoices as l (l.code)}
        <button
          role="menuitem"
          class:on={(pane.lang || "") === (l.code === (s.config.language || "en") ? "" : l.code)}
          onclick={() => void pickLang(l.code === (s.config.language || "en") ? "" : l.code)}
        >
          <span class="bible">{l.bible}</span>
          <span class="endonym">{l.endonym}</span>
        </button>
      {/each}
    </div>
  {/if}
  {#if pane.langLoading}
    <p class="lang-status" role="status">
      {langFraction === null
        ? t("pane.langOpening")
        : t("pane.langDownloading", { percent: Math.round(langFraction * 100) })}
    </p>
  {:else if pane.langError}
    <p class="lang-status error" role="status">{t("pane.langFailed")}</p>
  {/if}
  <div
    class="scroll"
    bind:this={container}
    onscroll={onScroll}
    title={hoverTitle}
    role="region"
    aria-label={`${bookName} ${pane.chapter}`}
  >
    {#if items.length === 0}
      <p class="settling" aria-hidden="true">{t("pane.settling")}</p>
    {/if}
    <div class="spacer" style:height={`${spacerH}px`}>
      <canvas
        bind:this={canvas}
        style:height={`${cssH}px`}
        aria-hidden="true"
        onclick={onClick}
        oncontextmenu={onContextMenu}
        onpointerdown={onPointerDown}
        onpointermove={onPointerMove}
        onpointerup={onPointerUp}
        onpointercancel={onPointerCancel}
        onmousemove={onMouseMove}
      ></canvas>
      {#if items.length > 0 && contentH > 0}
        <div
          class="chapter-end"
          data-surface="chapter-end"
          style:top={`${contentH + MARGIN + 4}px`}
          style:padding-inline={`${marginX}px`}
        >
          {#if readHere}
            <span class="read-mark" data-read>
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 16.2 4.8 12l-1.4 1.4L9 19 21 7l-1.4-1.4z" /></svg>
              {t("pane.chapterRead")}
            </span>
          {/if}
          {#if nextChapter}
            <button class="next" onclick={() => s.stepChapter(paneIdx, 1)}>{nextChapter} ›</button>
          {/if}
        </div>
      {/if}
    </div>
    <div class="mirror">
      {#each mirror as v (v.n)}
        <p data-verse={v.n}>{v.n} {v.text}</p>
      {/each}
    </div>
  </div>
</div>

<style>
  .pane {
    position: relative;
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
    border-top: 2px solid transparent;
  }
  .pane.active {
    border-top-color: var(--gold, #9e7d38);
  }
  .nav {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 10px;
    background: var(--paneNavBg, #efeae1);
    font-size: calc(16px * var(--uiScale, 1));
  }
  .nav .lang {
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 999px;
    padding: 6px 12px;
    font-size: calc(13px * var(--uiScale, 1));
    color: var(--faded, #6c665d);
  }
  .nav .lang:hover {
    background: color-mix(in srgb, var(--gold, #9e7d38) 12%, transparent);
  }
  .lang-backdrop {
    position: fixed;
    inset: 0;
    z-index: 30;
    background: transparent;
  }
  .lang-menu {
    position: absolute;
    z-index: 31;
    inset-inline-end: 8px;
    margin-top: 2px;
    background: var(--popupPaper, #f2eee6);
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 8px;
    padding: 4px;
    box-shadow: 0 6px 20px rgb(0 0 0 / 18%);
    display: flex;
    flex-direction: column;
    min-width: 180px;
  }
  .lang-menu button {
    display: flex;
    justify-content: space-between;
    gap: 14px;
    align-items: baseline;
    padding: 10px 12px;
    border-radius: 6px;
    text-align: start;
    color: var(--ink, #211f1a);
  }
  .lang-menu button:hover {
    background: color-mix(in srgb, var(--gold, #9e7d38) 14%, transparent);
  }
  .lang-menu button.on .bible {
    color: var(--gold, #9e7d38);
    font-weight: 600;
  }
  .lang-menu .endonym {
    color: var(--faded, #6c665d);
    font-size: calc(12px * var(--uiScale, 1));
  }
  .lang-status {
    margin: 0;
    padding: 6px 12px;
    font-size: calc(13px * var(--uiScale, 1));
    color: var(--faded, #6c665d);
    background: var(--paneNavBg, #efeae1);
    border-bottom: 1px solid var(--rule, #d8cba8);
  }
  .lang-status.error {
    color: var(--tierResearch, #aa4838);
  }
  .nav .passage {
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 7px;
    padding: 9px 16px;
    min-height: 44px;
    font-weight: 600;
    font-size: calc(16.5px * var(--uiScale, 1));
  }
  .nav button {
    padding: 9px 13px;
    min-height: 44px;
    min-width: 40px;
    border-radius: 6px;
    font-size: calc(17px * var(--uiScale, 1));
  }
  .nav button:hover {
    background: color-mix(in srgb, var(--gold, #9e7d38) 14%, transparent);
  }
  .spacer {
    flex: 1;
  }
  .scroll {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
    overscroll-behavior: contain;
    scrollbar-width: none;
  }
  .scroll::-webkit-scrollbar {
    display: none;
  }
  .spacer {
    position: relative;
  }
  .settling {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    margin: 0;
    font-size: calc(15px * var(--uiScale, 1));
    font-style: italic;
    color: var(--faded, #8a8276);
    pointer-events: none;
  }
  .mirror {
    position: fixed;
    top: 0;
    left: 0;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .chapter-end {
    position: absolute;
    inset-inline: 0;
    z-index: 1;
    height: 36px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    font-size: calc(13.5px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
    pointer-events: none;
  }
  .read-mark {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .read-mark svg {
    width: 16px;
    height: 16px;
    fill: var(--gold, #9e7d38);
  }
  .chapter-end .next {
    margin-inline-start: auto;
    pointer-events: auto;
    background: none;
    border: 0;
    padding: 8px 0;
    font: inherit;
    color: var(--gold, #9e7d38);
    cursor: pointer;
  }
  canvas {
    position: sticky;
    top: 0;
    display: block;
    width: 100%;
    touch-action: pan-y;
    user-select: none;
    -webkit-user-select: none;
  }
  .chain.on {
    color: var(--gold, #9e7d38);
    text-shadow: 0 0 1px currentColor;
  }
</style>
