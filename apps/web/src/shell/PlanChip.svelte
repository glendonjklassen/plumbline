<script lang="ts">
  import { getSession } from "../state/session.svelte";
  import { chapterSpan, firstUnread, remaining, todayPlans, type TodayPlan } from "./planToday";
  import { planColorStyle, planIconPath } from "./planLook";
  import { SEATING_ICONS } from "./seatingIcons";
  import { FEATURE_BY_ID, INSTALL, nextTip, tipDue, type SpotlightState } from "./spotlight";
  import { installHintDue } from "./installHint.svelte";
  import { plural, t } from "../lib/i18n.svelte";
  import { localDay } from "../engine/StudyEngine";

  const s = getSession();

  let held: TodayPlan[] = [];
  const plans = $derived.by(() => {
    void s.studyEpoch;
    const q = s.q("plans", "");
    if (q == null) return held;
    return (held = todayPlans(q));
  });

  const ICONS: Record<string, string> = {
    other:
      "M13 3a9 9 0 0 0-9 9H1l3.89 3.89.07.14L9 12H6c0-3.87 3.13-7 7-7s7 3.13 7 7-3.13 7-7 7c-1.93 0-3.68-.79-4.94-2.06l-1.42 1.42A8.954 8.954 0 0 0 13 21a9 9 0 0 0 0-18zm-1 5v5l4.28 2.54.72-1.21-3.5-2.08V8z",
    ...SEATING_ICONS,
    install: "M19 9h-4V3H9v6H5l7 7 7-7zM5 18v2h14v-2H5z",
    spotlight:
      "M9 21c0 .55.45 1 1 1h4c.55 0 1-.45 1-1v-1H9v1zm3-19C8.14 2 5 5.14 5 9c0 2.38 1.19 4.47 3 5.74V17c0 .55.45 1 1 1h6c.55 0 1-.45 1-1v-2.26c1.81-1.27 3-3.36 3-5.74 0-3.86-3.14-7-7-7z",
    plan: "M14.4 6L14 4H5v17h2v-7h5.6l.4 2h7V6z",
    prayer: "M20 2H4c-1.1 0-2 .9-2 2v18l4-4h14c1.1 0 2-.9 2-2V4c0-1.1-.9-2-2-2z",
    memory: "M5 13.18v4L12 21l7-3.82v-4L12 17l-7-3.82zM12 3L1 9l11 6 9-4.91V17h2V9L12 3z",
    devotional:
      "M19 1l-5 5v11l5-4.5V1zM1 6v14.65c0 .25.25.5.5.5.1 0 .15-.05.25-.05C3.1 20.45 5.05 20 6.5 20c1.95 0 4.05.4 5.5 1.5V6c-1.45-1.1-3.55-1.5-5.5-1.5S2.45 4.9 1 6zm22 13.5V6c-.6-.45-1.25-.75-2-1v13.5c-1.1-.35-2.3-.5-3.5-.5-1.7 0-4.15.65-5.5 1.5v2c1.35-.85 3.8-1.5 5.5-1.5 1.65 0 3.35.3 4.75 1.05.1.05.15.05.25.05.25 0 .5-.25.5-.5v-1.1z",
  };

  const SLOT_ORDER: { token: string; key: string }[] = [
  ];

  function passageName(book: string, chapter: number, verse?: number | null): string {
    const name = s.q("toc")?.books?.find((b) => b.id === book)?.name ?? book;
    return verse && verse > 1 ? `${name} ${chapter}:${verse}` : `${name} ${chapter}`;
  }

  const planTiles = $derived(
    plans.flatMap((p, i) => {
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
          name: p.name as string,
          icon: p.icon as string,
          color: p.color as string | null,
        },
      ];
    }),
  );

  let heldMemory: { n: number; refs: string[] } | null = null;
  const memoryTile = $derived.by(() => {
    const q = s.memoryToday();
    if (q == null) return heldMemory;
    const refs = (q.refs ?? []) as string[];
    return (heldMemory = refs.length > 0 ? { n: refs.length, refs } : null);
  });

  function coin(day: string): boolean {
    let h = 2166136261;
    for (let i = 0; i < day.length; i++) h = Math.imul(h ^ day.charCodeAt(i), 16777619);
    return ((h >>> 0) % 2) === 0;
  }
  let heldFind = false;
  const memoryFind = $derived.by(() => {
    const q = s.memoryToday();
    if (q == null) return heldFind;
    const idle = ((q.refs ?? []) as string[]).length === 0 && Number(q.reviewedToday ?? 0) === 0;
    return (heldFind = idle && coin(localDay()));
  });

  let heldPrayer: { left: number } | { add: true } | null = null;
  const prayerTile = $derived.by(() => {
    void s.studyEpoch;
    const q = s.q("prayers", localDay());
    if (q == null) return heldPrayer;
    const praying = (q.praying ?? []) as { id: string; prayedToday: boolean }[];
    if (praying.length === 0) return (heldPrayer = { add: true });
    const cap = s.prayersPerDay;
    const day = cap > 0 ? s.q("prayersToday", localDay(), cap) : null;
    if (cap > 0 && day == null) return heldPrayer;
    const asked = day ? new Set(day.ids as string[]) : null;
    const left = praying.filter((p) => !p.prayedToday && (!asked || asked.has(p.id))).length;
    return (heldPrayer = left > 0 ? { left } : null);
  });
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
    (((s.devotionals()?.running ?? [])) ?? []).flatMap((r) => {
      if (r.paused || !r.today?.available) return [];
      return [{ key: String(r.id), id: r.id as string, day: r.today.day as number, name: r.name as string }];
    }),
  );

  const slotTiles = $derived.by(() => {
    const slots = s.config.slots ?? {};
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

  const today = localDay();
  const spot = $derived((s.config.spotlight ?? null) as SpotlightState | null);
  const needsPick = $derived(tipDue(spot, today));
  $effect(() => {
    if (!needsPick || !s.seated) return;
    const tip = nextTip(spot, today, s);
    if (tip) s.config.spotlight = tip;
  });
  const spotTile = $derived(!needsPick && spot && !spot.done && FEATURE_BY_ID[spot.id] ? spot.id : null);

  const installTile = $derived(installHintDue());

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
    s.showToast(t("bookmarks.going", { name: tile.label }));
    s.navigate(s.activePane, tile.book, tile.chapter, tile.verse);
  }
</script>

{#if (planTiles.length > 0 || devotionalTiles.length > 0 || slotTiles.length > 0 || memoryTile || memoryFind || prayerTile || answerTile !== null || spotTile || installTile) && !s.inConceptStudy}
  <div class="plan-chip-row">
    <div class="tiles">
      {#if spotTile}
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
      {#if installTile}
        <button
          class="spot-chip"
          data-install
          aria-label={t("spotlight.install.name")}
          title={t("spotlight.install.name")}
          onclick={() => (s.spotlight = INSTALL.id)}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS.install} /></svg>
          <span class="ref">{t("spotlight.install.name")}</span>
        </button>
      {/if}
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
            s.prayerNew = "add" in prayerTile;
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
    </div>
  </div>
{/if}

<style>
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
  .tiles > :first-child {
    margin-inline-start: auto;
  }
  .tiles > :last-child {
    margin-inline-end: auto;
  }
  .plan-chip,
  .prayer-chip,
  .answer-chip,
  .find-chip,
  .bm-tile,
  .spot-chip {
    flex: 0 0 auto;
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
