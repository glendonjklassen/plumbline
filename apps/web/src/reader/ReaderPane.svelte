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
  import {
    hitTest,
    MARGIN,
    paintChapter,
    verseExtents,
    verseNumberAt,
    type LayoutItem,
    type PaintOverlays,
    type WordMatch,
  } from "./paint";
  import { languages, t } from "../lib/i18n.svelte";
  import { isOwnChoice } from "../engine/ownBible";
  import { takeTapAgainHint } from "./tapAgainHint";

  const MAX_COLUMN = 720;
  const PAGE_TURN_MARGIN = 44;

  interface Props {
    paneIdx: number;
    onWordStudy?: (refKey: string, tokenIndex: number, lang?: string) => void;
    onCodeStudy?: (code: string) => void;
    overlays?: PaintOverlays;
  }
  let { paneIdx, onWordStudy, onCodeStudy, overlays = {} }: Props = $props();

  const s = getSession();
  const pane = $derived(s.panes[paneIdx]);

  let container: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  let cssW = $state(0);
  let cssH = $state(0);

  interface Laid {
    items: LayoutItem[];
    height: number;
    rtl?: boolean;
    markScale?: number;
    greekScale?: number;
    romanScale?: number;
  }
  interface Segment {
    readonly chapter: number;
    readonly items: readonly LayoutItem[];
    readonly height: number;
    readonly top: number;
    readonly lastLineTop: number;
    readonly markScale?: number;
    readonly greekScale?: number;
    readonly romanScale?: number;
  }
  function segment(chapter: number, raw: Laid, top: number): Segment {
    let lastLineTop = 0;
    for (const it of raw.items) if (it.kind === "word" && it.y > lastLineTop) lastLineTop = it.y;
    return {
      chapter,
      items: raw.items,
      height: raw.height,
      top,
      lastLineTop: lastLineTop || raw.height,
      markScale: raw.markScale,
      greekScale: raw.greekScale,
      romanScale: raw.romanScale,
    };
  }

  let segs = $state.raw<readonly Segment[]>([]);
  let itemsRtl = $state(false);
  let targetChapter = $state(0);
  const contentH = $derived(segs.length ? segs[segs.length - 1].top + segs[segs.length - 1].height : 0);
  const current = $derived(segs.find((g) => g.chapter === pane.chapter) ?? null);
  const items = $derived(current?.items ?? []);
  const continuous = $derived(s.config.continuousScroll === true);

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
  const PARAGRAPH_SPACING = 0.45;
  const chapterGap = $derived(Math.round((segs[0]?.items[0]?.h ?? fontPx * lineSpacing) * PARAGRAPH_SPACING));
  const marginX = $derived(Math.max(sideMargin, (cssW - columnWidth) / 2));

  const toc = $derived(s.q("toc"));
  const bookName = $derived(toc?.books?.find((b) => b.id === pane.book)?.name ?? pane.book);

  type ChapterVerses = Map<number, Set<number>>;
  function mark(into: ChapterVerses, chapter: number, verse: number): void {
    const set = into.get(chapter);
    if (set) set.add(verse);
    else into.set(chapter, new Set([verse]));
  }
  function markRef(into: ChapterVerses, book: string, ref: unknown): void {
    if (typeof ref !== "string" || !ref.startsWith(`${book} `)) return;
    const colon = ref.lastIndexOf(":");
    const chapter = Number(ref.slice(book.length + 1, colon));
    const verse = Number(ref.slice(colon + 1));
    if (colon > 0 && chapter > 0 && verse > 0) mark(into, chapter, verse);
  }

  const weaveDots = $derived.by(() => {
    void s.studyEpoch;
    const out: ChapterVerses = new Map();
    for (const p of s.q("linkPairs")?.pairs ?? []) {
      if (p.aBook === pane.book) mark(out, p.aChapter, p.aVerse);
      if (p.bBook === pane.book) mark(out, p.bChapter, p.bVerse);
    }
    return out;
  });

  const noteVerses = $derived.by(() => {
    void s.studyEpoch;
    const out: ChapterVerses = new Map();
    for (const n of s.q("userNotes")?.notes ?? []) markRef(out, pane.book, n.verse);
    return out;
  });

  const taggedVerses = $derived.by(() => {
    void s.studyEpoch;
    const out: ChapterVerses = new Map();
    if (s.config.glowTagged !== true) return out;
    for (const tag of s.q("tags")?.tags ?? [])
      for (const m of tag.members ?? []) if (m.kind === "verse") markRef(out, pane.book, m.verse);
    return out;
  });

  const memorizedVerses = $derived.by(() => {
    void s.studyEpoch;
    const out: ChapterVerses = new Map();
    if (s.config.glowMemorizedOff === true) return out;
    for (const v of s.q("memoryCoverage", dayStamp())?.verses ?? []) markRef(out, pane.book, v.ref);
    return out;
  });

  const glowVerses = $derived.by(() => {
    const out = new Map<number, Map<number, string | null>>();
    const light = (from: ChapterVerses, color: string | null): void => {
      for (const [chapter, verses] of from) {
        const lit = out.get(chapter) ?? new Map<number, string | null>();
        for (const v of verses) lit.set(v, color);
        out.set(chapter, lit);
      }
    };
    if (s.config.glowNotesOff !== true) light(noteVerses, s.glowColorOf(s.resolvedTheme, "notes") ?? null);
    light(taggedVerses, s.glowColorOf(s.resolvedTheme, "tagged") ?? null);
    light(memorizedVerses, s.glowColorOf(s.resolvedTheme, "memorized") ?? null);
    return out;
  });
  const glowStrong = $derived(s.config.glowStrength === "high");

  const shownWeaveDots = $derived(s.config.weaveDotsOff === true ? undefined : weaveDots);

  const rows = $derived(s.originalReadyFor(pane.book) ? s.rowTokens.join(",") : "");
  let marked = $state<{ chapter: number; verse: number } | null>(null);
  let match = $state.raw<(WordMatch & { chapter: number; word: string }) | null>(null);
  $effect(() => {
    if (s.rowsOn) s.ensureOriginal(pane.book);
  });
  $effect(() => {
    void pane.book;
    void pane.lang;
    void rows;
    marked = null;
    match = null;
  });

  const layoutCfg = $derived({
    font: fontPx,
    width: columnWidth,
    lineSpacing,
    versePerLine,
    verseNumbers,
    chapterLabel: continuous,
    lang: pane.lang,
    rows,
    greekSize: rows ? (s.config.greekSize ?? 0) : 0,
    romanSize: rows ? (s.config.romanSize ?? 0) : 0,
  });
  type LayoutAsk = typeof layoutCfg & { marked: number };
  function askFor(cfg: typeof layoutCfg, chapter: number): LayoutAsk {
    return { ...cfg, marked: marked?.chapter === chapter ? marked.verse : 0 };
  }

  const SCROLL_IDLE_MS = 140;
  let gen = 0;
  let shownPlace = "";
  let shownChapter = 0;
  let shownCfg = "";
  let shownNav = 0;
  let shownContinuous = false;
  let anchorPending = false;
  let loadingNext = false;
  let loadingPrev = false;
  let heldPrev: { gen: number; chapter: number; raw: Laid } | null = null;
  let prevTimer: ReturnType<typeof setTimeout> | null = null;
  let lastScrollAt = 0;

  $effect(() => {
    if (!pane || cssW <= 0) return;
    if (pane.lang && (pane.langLoading || pane.langError)) return;
    const cfg = layoutCfg;
    const cfgKey = `${s.layoutEpoch}|${Object.values(cfg).join("|")}|${marked?.chapter ?? 0}:${marked?.verse ?? 0}`;
    const place = `${pane.book} ${pane.lang ?? ""}`;
    const nav = continuous ? (pane.nav ?? 0) : 0;
    const { book, chapter } = pane;
    untrack(() => {
      const navigated =
        place !== shownPlace || chapter !== shownChapter || (continuous === shownContinuous && nav !== shownNav);
      if (!navigated && cfgKey === shownCfg) return;
      shownPlace = place;
      shownChapter = chapter;
      shownCfg = cfgKey;
      shownNav = nav;
      shownContinuous = continuous;
      if (navigated) {
        segs = [];
        itemsRtl = false;
        targetChapter = chapter;
      }
      const seq = ++gen;
      anchorPending = true;
      loadingNext = false;
      loadingPrev = false;
      heldPrev = null;
      resizeProbe.requests++;
      if (resizeProbe.firstRequestTimerFires === null)
        resizeProbe.firstRequestTimerFires = resizeProbe.timerFires;
      void s.rpc.layout(book, chapter, askFor(cfg, chapter)).then((raw: Laid | null) => {
        if (seq !== gen) return;
        anchorPending = false;
        if (!raw) return;
        const shifted = segs.find((g) => g.chapter === chapter)?.top ?? 0;
        segs = [segment(chapter, raw, 0)];
        itemsRtl = raw.rtl === true;
        if (shifted > 0) pane.scrollY = Math.max(0, pane.scrollY - shifted);
        clampScroll();
        if (!continuous) prefetchNeighbours();
      });
    });
  });

  $effect(() => {
    const here = current;
    const geom = new Map<number, { y: number; h: number }>();
    for (const it of here?.items ?? [])
      if (it.kind === "verseNumber" && it.verseNumber !== null && !geom.has(it.verseNumber))
        geom.set(it.verseNumber, { y: here!.top + it.y, h: it.h });
    s.paneVerseGeom[paneIdx] = geom;
  });

  function extend(): void {
    if (!continuous || anchorPending || !segs.length || cssH <= 0) return;
    const count = s.chapterCount(pane.book);
    const first = segs[0];
    const last = segs[segs.length - 1];
    if (!loadingNext && last.chapter < count && contentH - (pane.scrollY + cssH) < 2 * cssH) {
      loadingNext = true;
      fetchNeighbour(last.chapter + 1, 1);
    }
    if (!loadingPrev && first.chapter > 1 && pane.scrollY < 2 * cssH) {
      loadingPrev = true;
      fetchNeighbour(first.chapter - 1, -1);
    }
  }

  function fetchNeighbour(chapter: number, dir: -1 | 1): void {
    const seq = gen;
    void s.rpc.layout(pane.book, chapter, askFor(layoutCfg, chapter)).then((raw: Laid | null) => {
      if (seq !== gen) return;
      if (dir > 0) {
        loadingNext = false;
        const last = segs[segs.length - 1];
        if (!raw || last?.chapter !== chapter - 1) return;
        segs = [...segs, segment(chapter, raw, last.top + last.height + chapterGap)];
        return;
      }
      if (!raw) {
        loadingPrev = false;
        return;
      }
      heldPrev = { gen: seq, chapter, raw };
      placePrev();
    });
  }

  function placePrev(): void {
    if (prevTimer) clearTimeout(prevTimer);
    prevTimer = null;
    const held = heldPrev;
    if (!held || held.gen !== gen) return;
    const since = performance.now() - lastScrollAt;
    if (since < SCROLL_IDLE_MS && container.scrollTop > 0) {
      prevTimer = setTimeout(placePrev, SCROLL_IDLE_MS - since + 10);
      return;
    }
    heldPrev = null;
    loadingPrev = false;
    if (segs[0]?.chapter !== held.chapter + 1) return;
    const shift = held.raw.height + chapterGap;
    segs = [segment(held.chapter, held.raw, 0), ...segs.map((g) => ({ ...g, top: g.top + shift }))];
    pane.scrollY += shift;
  }

  $effect(() => {
    void segs;
    void cssH;
    void pane.scrollY;
    untrack(extend);
  });
  $effect(() => () => {
    if (prevTimer) clearTimeout(prevTimer);
  });

  const mirror = $derived.by(() => {
    const verses: { n: number; text: string }[] = [];
    let cur: { n: number; text: string } | null = null;
    for (const it of items) {
      if (it.kind === "mark" || it.row === "roman" || it.row) continue;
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
    const cfg = layoutCfg;
    const { book, chapter } = pane;
    const count = s.chapterCount(book);
    prefetchTimer = setTimeout(() => {
      for (const c of [chapter + 1, chapter - 1])
        if (c >= 1 && (count === 0 || c <= count)) void s.rpc.prefetch(book, c, askFor(cfg, c));
    }, 400);
  }

  $effect(() => {
    if (!pane.pendingScroll) return;
    void segs;
    untrack(() => {
      const g = segs.find((x) => x.chapter === targetChapter);
      const e = g && pane.targetVerse != null ? verseExtents(g.items).get(pane.targetVerse) : undefined;
      if (g && e) pane.scrollY = Math.max(0, g.top + e.top - 8);
      clampScroll();
    });
  });

  const END_ROOM = 40;
  const END_BAR = 44;
  const clearOfBar = $derived(pane.scrollY + cssH - MARGIN - END_BAR);
  const endsShown = $derived(
    segs.filter((g) => g.top + g.height <= clearOfBar && g.top + g.height >= pane.scrollY - MARGIN),
  );
  const lastChapter = $derived(s.chapterCount(pane.book));
  const readShown = $derived(
    paneIdx === 0 &&
      s.readJust?.book === pane.book &&
      (continuous
        ? endsShown.some((g) => g.chapter === s.readJust?.chapter)
        : s.readJust?.chapter === pane.chapter && contentH <= clearOfBar),
  );
  const nextStep = $derived.by(() => {
    if (!segs.length || contentH > clearOfBar) return null;
    if (!continuous) {
      const to = s.adjacentChapter(paneIdx, 1);
      return to ? { ...to, label: `${s.bookName(to.book)} ${to.chapter}` } : null;
    }
    if (segs[segs.length - 1].chapter < lastChapter) return null;
    const books = toc?.books ?? [];
    const next = books.slice(books.findIndex((b) => b.id === pane.book) + 1).find((b) => s.hasBook(b.id));
    return next ? { book: next.id, chapter: 1, label: next.name ?? next.id } : null;
  });

  const lastLineTop = $derived(
    segs.length ? segs[segs.length - 1].top + segs[segs.length - 1].lastLineTop : contentH,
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
    lastScrollAt = performance.now();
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
    if (!segs.length || cssH <= 0) return;
    const top = pane.scrollY - MARGIN;
    const bottom = pane.scrollY + cssH - MARGIN;
    let upper: { chapter: number; first: number; last: number; deepest: number } | null = null;
    let lower: { chapter: number; last: number } | null = null;
    for (const g of segs) {
      if (g.top > bottom || g.top + g.height < top) continue;
      if (!continuous && g !== current) continue;
      let deepest = 0;
      let first = 0;
      let last = 0;
      for (const it of g.items) {
        if (it.kind !== "word" || it.row || g.top + it.y + it.h > bottom) continue;
        const v = it.verse ? Number(it.verse.slice(it.verse.lastIndexOf(":") + 1)) : 0;
        if (v > deepest) deepest = v;
        if (!v || g.top + it.y < top) continue;
        if (!first || v < first) first = v;
        if (v > last) last = v;
      }
      if (!upper) {
        if (continuous && !last) continue;
        upper = { chapter: g.chapter, first, last, deepest };
      } else if (last) lower = { chapter: g.chapter, last };
    }
    if (!upper) {
      if (pane.onScreen?.first || pane.onScreen?.last) pane.onScreen = { first: 0, last: 0 };
      return;
    }
    if (continuous && upper.chapter !== pane.chapter && !anchorPending) {
      shownChapter = upper.chapter;
      s.followChapter(paneIdx, upper.chapter);
    }
    if (upper.deepest > (pane.reached ?? 0)) pane.reached = upper.deepest;
    const seen = {
      first: upper.first,
      last: upper.last,
      throughChapter: lower?.chapter ?? 0,
      throughVerse: lower?.last ?? 0,
    };
    const was = pane.onScreen;
    if (
      seen.first !== was?.first ||
      seen.last !== was?.last ||
      seen.throughChapter !== (was?.throughChapter ?? 0) ||
      seen.throughVerse !== (was?.throughVerse ?? 0)
    )
      pane.onScreen = seen;
  }

  $effect(() => {
    void segs;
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
    void segs;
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
    void targetChapter;
    void addedItalics;
    void match;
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
    const opts = {
      palette: s.palette,
      fontPx,
      marginX,
      columnWidth,
      viewportW: cssW,
      viewportH: cssH,
      addedItalics,
      glowStrong,
      rtl: itemsRtl,
    };
    const onScreen = segs.filter(
      (g) => g.top + g.height + MARGIN >= pane.scrollY - cssH && g.top + MARGIN <= pane.scrollY + 2 * cssH,
    );
    if (!onScreen.length) paintChapter(ctx, [], { ...opts, scrollY: pane.scrollY }, {});
    onScreen.forEach((g, i) =>
      paintChapter(
        ctx,
        g.items,
        { ...opts, scrollY: pane.scrollY - g.top, keepPaper: i > 0, markScale: g.markScale, greekScale: g.greekScale, romanScale: g.romanScale },
        {
          match: match?.chapter === g.chapter ? match : null,
          bandVerse: g.chapter === targetChapter ? pane.targetVerse : null,
          weaveDotVerses: shownWeaveDots?.get(g.chapter),
          noteVerses: noteVerses.get(g.chapter),
          glowVerses: glowVerses.get(g.chapter),
          ...overlays,
        },
      ),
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

  function pointIn(e: MouseEvent | PointerEvent): { x: number; y: number; seg: Segment | null } {
    const rect = canvas.getBoundingClientRect();
    const x = e.clientX - rect.left - marginX;
    const y = e.clientY - rect.top - MARGIN + pane.scrollY;
    let seg: Segment | null = null;
    for (const g of segs) if (!seg || g.top <= y) seg = g;
    return { x, y: y - (seg?.top ?? 0), seg };
  }

  function hitAt(e: MouseEvent | PointerEvent) {
    const { x, y, seg } = pointIn(e);
    return seg ? hitTest(seg.items, x, y) : null;
  }

  function verseAt(e: MouseEvent | PointerEvent): string | null {
    const { x: lx, y: ly, seg } = pointIn(e);
    if (!seg) return null;
    const hit = hitTest(seg.items, lx, ly);
    if (hit?.verse) return hit.verse;
    let best: LayoutItem | null = null;
    let bestKey = Infinity;
    for (const it of seg.items) {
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
    return best?.verseNumber != null ? `${pane.book} ${seg.chapter}:${best.verseNumber}` : null;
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
    const { x, y, seg } = pointIn(e);
    const hit = seg ? hitTest(seg.items, x, y) : null;
    if (!rows || !seg) {
      if (hit?.tokenIndex != null) onWordStudy?.(hit.verse, hit.tokenIndex, pane.lang);
      return;
    }
    if (!hit) {
      match = null;
      const verse = verseNumberAt(seg.items, x, y, fontPx * 0.6);
      if (verse !== null)
        marked = marked?.chapter === seg.chapter && marked.verse === verse ? null : { chapter: seg.chapter, verse };
      return;
    }
    const word = `${hit.verse}|${hit.row ?? ""}|${hit.tokenIndex}`;
    if (match?.word !== word) {
      const verse = Number(hit.verse.slice(hit.verse.lastIndexOf(":") + 1));
      match = {
        chapter: seg.chapter,
        verse,
        links: new Set(hit.links),
        word,
        row: hit.row,
        tokenIndex: hit.tokenIndex,
      };
      if (takeTapAgainHint()) s.showToast(t("reader.tapAgain"));
      return;
    }
    if (!hit.row) onWordStudy?.(hit.verse, hit.tokenIndex, pane.lang);
    else if (hit.strongs.length) onCodeStudy?.(hit.strongs[0]);
  }
  function firstWordOnScreen(): { item: LayoutItem; x: number; y: number } | null {
    const rect = canvas.getBoundingClientRect();
    for (const seg of segs)
      for (const it of seg.items) {
        if (it.kind !== "word" || it.row || it.verse == null || it.tokenIndex == null || !it.strongs.length) continue;
        const top = seg.top + it.y + MARGIN - pane.scrollY;
        if (top < 0 || top + it.h > cssH) continue;
        return { item: it, x: rect.left + marginX + it.x + it.w / 2, y: rect.top + top + it.h / 2 };
      }
    return null;
  }
  $effect(() => {
    const demo = s.demo;
    if (!demo || s.activePane !== paneIdx || s.screen !== "read" || !segs.length || cssH <= 0) return;
    untrack(() => {
      s.demo = null;
      const found = firstWordOnScreen();
      if (!found?.item.verse || found.item.tokenIndex == null) return;
      if (demo === "menu") s.contextMenu = { x: found.x, y: found.y, refKey: found.item.verse };
      else onWordStudy?.(found.item.verse, found.item.tokenIndex, pane.lang);
    });
  });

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
  const langChoices = $derived(languages().filter((l) => !l.menusOnly));
  const ownBible = $derived(isOwnChoice(s.config.language) ? s.q("own") : null);
  const ownBibleName = $derived(ownBible ? ownBible.short || ownBible.name : "");
  const homeCode = $derived.by(() => {
    const chosen = s.config.language || "en";
    return languages().find((l) => l.code === chosen)?.menusOnly ? "en" : chosen;
  });
  const paneBible = $derived.by(() => {
    if (!pane.lang && ownBibleName) return ownBibleName;
    const mine = langChoices.find((l) => l.code === (pane.lang || homeCode));
    return mine?.bible ?? langChoices.find((l) => l.code === "en")?.bible ?? "";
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
      {#if ownBibleName}
        <button role="menuitem" class:on={!pane.lang} data-own-bible onclick={() => void pickLang("")}>
          <span class="bible">{ownBibleName}</span>
        </button>
      {/if}
      {#each langChoices as l (l.code)}
        <button
          role="menuitem"
          class:on={(pane.lang || "") === (l.code === homeCode ? "" : l.code)}
          onclick={() => void pickLang(l.code === homeCode ? "" : l.code)}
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
    {#if segs.length === 0}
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
    </div>
    <div class="mirror">
      {#each mirror as v (v.n)}
        <p data-verse={v.n}>{v.n} {v.text}</p>
      {/each}
    </div>
  </div>
  {#if readShown || nextStep}
    <div class="chapter-end" data-surface="chapter-end" style:padding-inline={`${marginX}px`}>
      {#if readShown}
        <span class="read-mark" data-read>
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 16.2 4.8 12l-1.4 1.4L9 19 21 7l-1.4-1.4z" /></svg>
          {t("pane.chapterRead")}
        </span>
      {/if}
      {#if nextStep}
        <button class="next" onclick={() => s.navigate(paneIdx, nextStep.book, nextStep.chapter)}>{nextStep.label} ›</button>
      {/if}
    </div>
  {/if}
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
    bottom: 0;
    z-index: 1;
    box-sizing: border-box;
    height: 44px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    font-size: calc(13.5px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
    background: var(--paper, #fcf9f4);
    border-top: 1px solid var(--rule, #d8cba8);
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
