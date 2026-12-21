<script lang="ts">
  // The nav-strip BOOKMARKS row, grown out of the plan chip (docs/READING-PLANS.md
  // decision #5; bookmarks per maintainer ask, 2026-08-24). One row above the
  // canon strip of pill chips, each an ICON naming the bookmark's kind beside
  // WHAT IT HOLDS: a flag per running plan ("Genesis 30–31" — what is left of
  // today), a booklet per running devotional ("Day 4" — today's entry, and
  // gone once it is read). The stored seatings (`config.slots`,
  // core::session_slot) were chips here too — "Psalms 23:4" under a sun — and
  // are all stood down now; see SLOT_ORDER.
  //
  // Icon + passage, no more (maintainer, 2026-08-25, second turn). The chips
  // went icon-only that morning; the reference came back the same day — a row
  // of four glyphs said WHICH bookmark but not WHERE, and where is the reason
  // to tap. The kind's NAME stays off the face: it rides the aria-label/title
  // ("Sunday morning · Psalms 23:4") and the toast a tap raises ("Sunday
  // morning bookmark"). Several are visible at once — centred while they fit,
  // left-anchored and scrolling the moment they don't, so a chip cut at the
  // edge is what says "more". (It began as a one-tile-per-page pager carrying
  // the kind's name AND the passage; one at a time hid that there were others.)
  //
  // NOT shown in concept-study mode — any of it: the tracker is suspended
  // there, so a chip inviting schedule reading would promise credit the mode
  // deliberately withholds, and a bookmark yanking the reader out of a sweep
  // is a mode exit nobody asked for.
  import { getSession } from "../state/session.svelte";
  import { chapterSpan, firstUnread, remaining, todayPlans } from "./planToday";
  import { planColorStyle, planIconPath } from "./planLook";
  import { SEATING_ICONS } from "./seatingIcons";
  import { FEATURE_BY_ID, nextFeature, weekKey, type SpotlightState } from "./spotlight";
  import { plural, t } from "../lib/i18n.svelte";
  import { localDay } from "../engine/StudyEngine";

  const s = getSession();

  // HOLD the last answer through a refetch. `q()` answers null while a
  // refetch is in flight, and the plans read is now invalidated by every
  // ~30-second dwell report (session.onReadingWrote) and every mark-read
  // write — so rendering `q()` raw made this whole row (border and padding
  // included) unmount for the in-flight frames and remount when the answer
  // landed: a repeating jitter at the bottom of the screen, worst at the
  // moment a chapter completed (the UAT report, 2026-08-11). Only a REAL
  // answer may change what the chip shows; the gap between answers may not.
  let held: any[] = [];
  const plans = $derived.by(() => {
    void s.studyEpoch;
    const q = s.q("plans", "");
    if (q == null) return held;
    // The chip RETIRES for the rest of the local day once a day's worth is read
    // (`doneToday`, computed in the core off the plan-day's own completion
    // stamp), and comes back at the next local midnight with the next portion —
    // same rule as the devotional chip below. History, because this has flipped
    // twice: it retired (2026-08-12), then kept showing the next portion so a
    // reader could work ahead (UAT, 2026-08-18), and now retires again
    // (maintainer, 2026-09-07: "when you are done the reading for the day, it
    // should clear that badge rather than just start the next day"). Working
    // ahead is still open from the Study hub, which keeps showing the next
    // portion — only the bookmark row stops asking.
    //
    // A STAMP, not the reading store's dates (2026-09-23): dated by its chapters'
    // last reads, a plan-day was "done today" whenever one of its chapters was
    // read today for ANY reason — so with two plans running, finishing one
    // plan's day retired the other's chip too, wherever the shared chapter fell
    // in it. Now the core stamps a day the moment its last unread chapter gets
    // its first full pass, and only a stamped day the reader has actually
    // reached counts: a re-read closes nothing, and a day read ahead does not
    // stand in for today's.
    return (held = todayPlans(q));
  });

  // Material icon paths (24×24), matching the NAV table's idiom.
  const ICONS: Record<string, string> = {
    // history — the everyday "last opened" position
    other:
      "M13 3a9 9 0 0 0-9 9H1l3.89 3.89.07.14L9 12H6c0-3.87 3.13-7 7-7s7 3.13 7 7-3.13 7-7 7c-1.93 0-3.68-.79-4.94-2.06l-1.42 1.42A8.954 8.954 0 0 0 13 21a9 9 0 0 0 0-18zm-1 5v5l4.28 2.54.72-1.21-3.5-2.08V8z",
    // The named seatings, shared with the History sheet (seatingIcons.ts).
    ...SEATING_ICONS,
    // lightbulb — the weekly feature tile
    spotlight:
      "M9 21c0 .55.45 1 1 1h4c.55 0 1-.45 1-1v-1H9v1zm3-19C8.14 2 5 5.14 5 9c0 2.38 1.19 4.47 3 5.74V17c0 .55.45 1 1 1h6c.55 0 1-.45 1-1v-2.26c1.81-1.27 3-3.36 3-5.74 0-3.86-3.14-7-7-7z",
    // flag — a running reading plan's original glyph; each plan now wears its
    // own (planLook.ts), so this is only the fallback for a glyph this build
    // cannot draw.
    plan: "M14.4 6L14 4H5v17h2v-7h5.6l.4 2h7V6z",
    // chat_bubble — the daily prayer reminder; the Pray tab's own glyph
    prayer: "M20 2H4c-1.1 0-2 .9-2 2v18l4-4h14c1.1 0 2-.9 2-2V4c0-1.1-.9-2-2-2z",
    // school — today's memorization
    memory: "M5 13.18v4L12 21l7-3.82v-4L12 17l-7-3.82zM12 3L1 9l11 6 9-4.91V17h2V9L12 3z",
    // auto_stories — a running devotional, the booklet it is
    devotional:
      "M19 1l-5 5v11l5-4.5V1zM1 6v14.65c0 .25.25.5.5.5.1 0 .15-.05.25-.05C3.1 20.45 5.05 20 6.5 20c1.95 0 4.05.4 5.5 1.5V6c-1.45-1.1-3.55-1.5-5.5-1.5S2.45 4.9 1 6zm22 13.5V6c-.6-.45-1.25-.75-2-1v13.5c-1.1-.35-2.3-.5-3.5-.5-1.7 0-4.15.65-5.5 1.5v2c1.35-.85 3.8-1.5 5.5-1.5 1.65 0 3.35.3 4.75 1.05.1.05.15.05.25.05.25 0 .5-.25.5-.5v-1.1z",
  };

  /** The seating tiles: the named seatings, in the order a week meets them.
   *  Only seatings the reader has actually been in exist in `config.slots`, so
   *  nothing is invented.
   *
   *  ALL FOUR are OFF now. Sunday evening and Wednesday evening went first,
   *  because a row of four was more bookmarks than the strip wanted to carry,
   *  and LAST OPENED with them because it was never a bookmark in the first
   *  place (maintainer, both 2026-08-26): the app already reopens where the
   *  reader left off, so a chip for it named the place they were already
   *  standing and changed every time they turned a page. Sunday morning
   *  followed on 2026-09-21 — "there should still be a Sunday morning bookmark
   *  so I open it at the right place on Sunday, I just don't need to see it as
   *  a card on the reader screen". The BOOKMARK is the seating itself:
   *  `core::session_slot` still recognises every one, the engine still stores a
   *  place for each, `Session.#reseat` still reopens it, and the History sheet
   *  marks the runs read in a named seating with its icon. The four lines below
   *  are all it takes to bring any of them back here with every reader's
   *  position intact; the icons stay in [[ICONS]] for the same reason. */
  const SLOT_ORDER: { token: string; key: string }[] = [
    // { token: "other", key: "bookmarks.lastOpened" },
    // { token: "sunday-morning", key: "bookmarks.sundayMorning" },
    // { token: "sunday-evening", key: "bookmarks.sundayEvening" },
    // { token: "wednesday-evening", key: "bookmarks.wednesdayEvening" },
  ];

  /** "Psalms 23:4" — the TOC's own book name, as everywhere else the web names
   *  a verse (reader/refname.ts). There is no abbreviation table in the core or
   *  the catalogues, and one written here would be a second copy of 66 names
   *  in three languages; the row scrolls when the full names outgrow it. */
  function passageName(book: string, chapter: number, verse?: number | null): string {
    const name = s.q("toc")?.books?.find((b: any) => b.id === book)?.name ?? book;
    return verse && verse > 1 ? `${name} ${chapter}:${verse}` : `${name} ${chapter}`;
  }

  /** One chip per running schedule — where "+{n} more" used to hang off the
   *  first one — each carrying its own day label, its own first-unread target,
   *  and on its face what is LEFT of today ("Genesis 30–31"). The label is
   *  what a screen reader hears and what a desktop tooltip shows. */
  const planTiles = $derived(
    plans.flatMap((p: any, i: number) => {
      if (p.doneToday) return [];
      const target = firstUnread(p);
      if (!target) return [];
      const passage = chapterSpan(remaining(p));
      return [
        {
          key: String(p.id ?? i),
          label: t("plans.chip", { day: p.day, chapters: passage }),
          passage,
          target,
          // What the toast calls it: two plans running are two bookmarks, and
          // "Reading plan bookmark" named neither (maintainer, 2026-12-09).
          name: p.name as string,
          // Its own glyph and hue (planLook.ts): two plans running are told
          // apart on the row without reading either passage.
          icon: p.icon as string,
          color: p.color as string | null,
        },
      ];
    }),
  );

  /** One chip per running devotional with a day still on offer.
   *
   *  The retirement rule is the DIFFERENCE from the plan chip above, and it is
   *  deliberate: a plan chip keeps showing the next portion so a reader can
   *  work ahead, but a devotional is one entry a day (maintainer, 2026-08-26).
   *  So the chip goes the moment the day is banked and returns at the next
   *  local midnight — which is exactly what `today.available` answers, computed
   *  in the core against the reader's OWN local date. A paused booklet asks
   *  nothing, and a finished one has no `today` at all. */
  /** The memory chip: today's capped review queue, gone once the day's cap
   *  is spent or nothing is due — the devotional's retirement rule, for the
   *  same reason (a day's worth, then quiet). Held through a refetch like the
   *  plans above. */
  let heldMemory: { n: number; refs: string[] } | null = null;
  const memoryTile = $derived.by(() => {
    const q = s.memoryToday();
    if (q == null) return heldMemory;
    const refs = (q.refs ?? []) as string[];
    return (heldMemory = refs.length > 0 ? { n: refs.length, refs } : null);
  });

  /** A day with nothing to review: on about half of them, suggest finding a
   *  verse to memorize, so most days hold some memory activity (maintainer,
   *  2026-11-21). The coin is a hash of the local date, not `Math.random()` —
   *  it must land the same way on every render and reload of one day, or the
   *  chip would blink in and out. Hashed rather than odd/even days so it does
   *  not read as a schedule. */
  function coin(day: string): boolean {
    let h = 2166136261;
    for (let i = 0; i < day.length; i++) h = Math.imul(h ^ day.charCodeAt(i), 16777619);
    return ((h >>> 0) % 2) === 0;
  }
  // Held through a refetch like the tile above, in a plain variable: writing
  // `$state` from inside a `$derived` is an error in Svelte 5. False until the
  // engine has answered, so "not asked yet" never reads as "nothing due".
  let heldFind = false;
  const memoryFind = $derived.by(() => {
    const q = s.memoryToday();
    if (q == null) return heldFind;
    // Not once the day has had its memory activity: a verse added today is
    // due at once (the review chip takes over) and reviewing it counts here.
    const idle = ((q.refs ?? []) as string[]).length === 0 && Number(q.reviewedToday ?? 0) === 0;
    return (heldFind = idle && coin(localDay()));
  });

  /** The daily prayer reminder. With prayers on the list it counts the ones not
   *  yet prayed for today and retires once they all are, returning at the next
   *  local midnight — the devotional's rule. With an empty list it asks for a
   *  first prayer instead (maintainer, 2026-11-21). Held through a refetch like
   *  the plans above; null before the first answer, so the chip never flashes
   *  "Add a prayer" at a reader who has ten. */
  let heldPrayer: { left: number } | { add: true } | null = null;
  const prayerTile = $derived.by(() => {
    void s.studyEpoch;
    const q = s.q("prayers", localDay());
    if (q == null) return heldPrayer;
    const praying = (q.praying ?? []) as { id: string; prayedToday: boolean }[];
    if (praying.length === 0) return (heldPrayer = { add: true });
    // Under a daily limit only the day's prayers are asked for, so only they
    // are counted: the chip retires when those are prayed, not the whole list.
    const cap = s.prayersPerDay;
    const day = cap > 0 ? s.q("prayersToday", localDay(), cap) : null;
    if (cap > 0 && day == null) return heldPrayer;
    const asked = day ? new Set(day.ids as string[]) : null;
    const left = praying.filter((p) => !p.prayedToday && (!asked || asked.has(p.id))).length;
    return (heldPrayer = left > 0 ? { left } : null);
  });
  /** An answer remembered today: a prayer answered on this date in an earlier
   *  year. The chip names the oldest and opens Pray, where each is shown with
   *  the note written at the time; having opened Pray today retires it
   *  (`Session.answersSeenOn`). Held through a refetch like the rest. */
  let heldAnswer: number | null = null;
  const answerYears = $derived.by(() => {
    void s.studyEpoch;
    const q = s.q("prayers", localDay());
    if (q == null) return heldAnswer;
    const years = ((q.answered ?? []) as { yearsAgo?: number }[]).map((p) => p.yearsAgo ?? 0);
    return (heldAnswer = Math.max(0, ...years) || null);
  });
  const answerTile = $derived(answerYears !== null && s.answersSeenOn !== localDay() ? answerYears : null);
  const answerLabel = $derived(
    answerTile === null ? "" : plural("prayer.yearsAgo.one", "prayer.yearsAgo.other", answerTile, { n: answerTile }),
  );
  const prayerLabel = $derived(
    !prayerTile ? "" : "add" in prayerTile ? t("prayer.chipAdd") : plural("prayer.chip.one", "prayer.chip.other", prayerTile.left),
  );

  const devotionalTiles = $derived(
    (((s.devotionals()?.running ?? []) as any[]) ?? []).flatMap((r: any) => {
      if (r.paused || !r.today?.available) return [];
      return [{ key: String(r.id), id: r.id as string, day: r.today.day as number, name: r.name as string }];
    }),
  );

  const slotTiles = $derived.by(() => {
    const slots = (s.config.slots ?? {}) as Record<string, any>;
    return SLOT_ORDER.flatMap(({ token, key }) => {
      const seat = slots[token];
      if (!seat?.book) return [];
      return [
        {
          token,
          label: t(key),
          passage: passageName(seat.book, seat.chapter, seat.verse),
          book: seat.book as string,
          chapter: Number(seat.chapter),
          verse: seat.verse && seat.verse > 1 ? Number(seat.verse) : null,
        },
      ];
    });
  });

  // The weekly feature tile (shell/spotlight.ts). Picked once per local week,
  // the first time the row renders in it, and only once every usage read has
  // answered — a tile pinned before the answers could name a feature the reader
  // already uses. Within the week the chip stays until Done.
  //
  // The pick is written to the config IN MEMORY ONLY — no saveConfig here. A
  // save at an unpredictable moment after boot is what broke two tests that
  // plant state under the shell (session-slots, persist: CI 2026-10-30), and
  // the pick does not need one: the next ordinary save carries it, Done saves
  // explicitly, and a week whose pick was never written simply picks the same
  // feature again next boot.
  const week = weekKey();
  const spot = $derived((s.config.spotlight ?? null) as SpotlightState | null);
  const needsPick = $derived(spot?.week !== week);
  $effect(() => {
    // After boot has answered its seating question, so the usage reads queue
    // behind boot's own work rather than ahead of it (see `Session.seated`).
    if (!needsPick || !s.seated) return;
    const id = nextFeature(spot?.id ?? null, s);
    if (id == null) return;
    s.config.spotlight = { week, id, done: false };
  });
  const spotTile = $derived(!needsPick && spot && !spot.done && FEATURE_BY_ID[spot.id] ? spot.id : null);

  function goPlan(tile: (typeof planTiles)[number]): void {
    s.showToast(t("bookmarks.going", { name: tile.name }));
    s.navigate(s.activePane, tile.target.book, tile.target.chapter);
  }

  function goMemory(tile: { refs: string[] }): void {
    s.showToast(t("bookmarks.going", { name: t("memorize.title") }));
    s.memorize = { view: "review", queue: tile.refs };
    s.screen = "memorize";
  }

  function goDevotional(tile: (typeof devotionalTiles)[number]): void {
    s.showToast(t("bookmarks.going", { name: tile.name }));
    s.openDevotional(tile.id, tile.day);
  }

  function goSlot(tile: (typeof slotTiles)[number]): void {
    // The toast names the BOOKMARK, nothing else — the kind's name is not on
    // the chip, so this is the confirmation of which one was pressed; the
    // destination is on the face and on screen the moment the pane lands.
    s.showToast(t("bookmarks.going", { name: tile.label }));
    s.navigate(s.activePane, tile.book, tile.chapter, tile.verse);
  }
</script>

{#if (planTiles.length > 0 || devotionalTiles.length > 0 || slotTiles.length > 0 || memoryTile || memoryFind || prayerTile || answerTile !== null || spotTile) && !s.inConceptStudy}
  <div class="plan-chip-row">
    <div class="tiles">
      {#each planTiles as p (p.key)}
        <button
          class="plan-chip"
          data-plan-icon={p.icon}
          data-plan-color={p.color}
          style={planColorStyle(p.color)}
          aria-label={p.label}
          title={p.label}
          onclick={() => goPlan(p)}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d={planIconPath(p.icon)} /></svg>
          <span class="ref">{p.passage}</span>
        </button>
      {/each}
      {#each devotionalTiles as d (d.key)}
        <button
          class="plan-chip"
          data-devotional={d.id}
          aria-label="{d.name} · {t('devotional.chip', { day: d.day })}"
          title="{d.name} · {t('devotional.chip', { day: d.day })}"
          onclick={() => goDevotional(d)}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS.devotional} /></svg>
          <span class="ref">{t("devotional.chip", { day: d.day })}</span>
        </button>
      {/each}
      {#if memoryTile}
        <button
          class="plan-chip"
          data-memory={memoryTile.n}
          aria-label="{t('memorize.title')} · {t('memorize.chip', { n: memoryTile.n })}"
          title="{t('memorize.title')} · {t('memorize.chip', { n: memoryTile.n })}"
          onclick={() => goMemory(memoryTile)}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS.memory} /></svg>
          <span class="ref">{t("memorize.chip", { n: memoryTile.n })}</span>
        </button>
      {/if}
      {#if memoryFind}
        <button
          class="find-chip"
          data-memory-find
          aria-label="{t('memorize.title')} · {t('memorize.chipFind')}"
          title="{t('memorize.title')} · {t('memorize.chipFind')}"
          onclick={() => {
            s.dismissTransient();
            s.memorize = { view: "hub" };
            s.screen = "memorize";
          }}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS.memory} /></svg>
          <span class="ref">{t("memorize.chipFind")}</span>
        </button>
      {/if}
      {#if answerTile !== null}
        <button
          class="answer-chip"
          data-years={answerTile}
          aria-label="{t('prayer.title')} · {answerLabel}"
          title="{t('prayer.title')} · {answerLabel}"
          onclick={() => {
            s.dismissTransient();
            s.screen = "prayer";
          }}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS.prayer} /></svg>
          <span class="ref">{answerLabel}</span>
        </button>
      {/if}
      {#if prayerTile}
        <button
          class="prayer-chip"
          data-prayer={"add" in prayerTile ? "add" : prayerTile.left}
          aria-label="{t('prayer.title')} · {prayerLabel}"
          title="{t('prayer.title')} · {prayerLabel}"
          onclick={() => {
            s.dismissTransient();
            s.screen = "prayer";
          }}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS.prayer} /></svg>
          <span class="ref">{prayerLabel}</span>
        </button>
      {/if}
      {#each slotTiles as tile (tile.token)}
        <button
          class="bm-tile"
          data-slot={tile.token}
          aria-label="{tile.label} · {tile.passage}"
          title="{tile.label} · {tile.passage}"
          onclick={() => goSlot(tile)}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS[tile.token]} /></svg>
          <span class="ref">{tile.passage}</span>
        </button>
      {/each}
      {#if spotTile}
        <!-- The lightbulb and the feature's short name; the card does the explaining. -->
        <button
          class="spot-chip"
          data-spotlight={spotTile}
          aria-label="{t('spotlight.title')} · {t(`spotlight.${spotTile}.name`)}"
          title="{t('spotlight.title')} · {t(`spotlight.${spotTile}.name`)}"
          onclick={() => (s.spotlight = spotTile)}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS.spotlight} /></svg>
          <span class="ref">{t(`spotlight.${spotTile}.name`)}</span>
        </button>
      {/if}
    </div>
  </div>
{/if}

<style>
  /* A quiet row of pill chips just above the canon strip: present, not
     campaigning — the reading-map philosophy (an invitation, not a debt). */
  .plan-chip-row {
    padding: 5px 8px;
    background: var(--paneNavBg, #efeae1);
    border-top: 1px solid var(--rule, #d8cba8);
  }
  .tiles {
    display: flex;
    gap: 10px;
    overflow-x: auto;
    scrollbar-width: none;
    padding: 0 2px;
  }
  .tiles::-webkit-scrollbar {
    display: none;
  }
  /* Centred while they fit, left-anchored the moment they don't: auto margins
     on the two ends absorb the free space, and under overflow there is none to
     absorb — which is what keeps the first chip reachable by scrolling. */
  .tiles > :first-child {
    margin-inline-start: auto;
  }
  .tiles > :last-child {
    margin-inline-end: auto;
  }
  /* `.prayer-chip` is its own class, not `.plan-chip`: the suite counts plan
     chips by that class, and a reminder that is always there would be counted. */
  .plan-chip,
  .prayer-chip,
  .answer-chip,
  .find-chip,
  .bm-tile,
  .spot-chip {
    flex: 0 0 auto;
    /* The 44px touch floor (app.css), scaled with the chrome; the pill grows
       sideways with its passage and never wraps it. */
    height: calc(44px * var(--uiScale, 1));
    min-width: calc(44px * var(--uiScale, 1));
    padding: 0 calc(14px * var(--uiScale, 1)) 0 calc(11px * var(--uiScale, 1));
    border-radius: 999px;
    border: 1px solid var(--rule, #d8cba8);
    background: var(--paper, #fcf9f4);
    color: var(--gold, #9e7d38);
    display: inline-flex;
    align-items: center;
    gap: calc(6px * var(--uiScale, 1));
    white-space: nowrap;
  }
  .plan-chip svg,
  .prayer-chip svg,
  .answer-chip svg,
  .find-chip svg,
  .bm-tile svg,
  .spot-chip svg {
    flex: 0 0 auto;
    width: calc(20px * var(--uiScale, 1));
    height: calc(20px * var(--uiScale, 1));
    fill: currentColor;
  }
  /* The passage in ink beside the gold glyph: the icon is the accent, the
     words are what the eye reads. */
  .ref {
    color: var(--ink, #211f1a);
    font-size: calc(13.5px * var(--uiScale, 1));
    font-variant-numeric: tabular-nums;
  }
  .plan-chip:hover,
  .prayer-chip:hover,
  .answer-chip:hover,
  .find-chip:hover,
  .bm-tile:hover,
  .spot-chip:hover {
    border-color: var(--gold, #9e7d38);
  }
</style>
