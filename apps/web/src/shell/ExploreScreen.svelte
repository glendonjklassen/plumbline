<script lang="ts">
  import { dayLabel } from "../lib/day";
  import { getSession } from "../state/session.svelte";
  import ScreenBar from "../lib/ScreenBar.svelte";
  import { dayStamp, localDay } from "../engine/StudyEngine";
  import { todayPlans } from "./planToday";
  import { dateLocale, lang, plural, t } from "../lib/i18n.svelte";

  const s = getSession();

  const plansQ = $derived(s.qStale("plans", ""));
  const dueQ = $derived(s.qStale("memoryDue", dayStamp()));
  const suggestedQ = $derived(s.qStale("suggestedWeaves"));
  const booksQ = $derived(s.qStale("readingBooks", dayStamp()));

  const ready = $derived(plansQ != null && dueQ != null && suggestedQ != null && booksQ != null);

  let waited = $state(false);
  $effect(() => {
    const timer = setTimeout(() => (waited = true), 3_000);
    return () => clearTimeout(timer);
  });
  const showReal = $derived(ready || waited);

  const todays = $derived(todayPlans(plansQ));
  const devotionals = $derived(
    (((s.qStale("devotionals", lang(), localDay())?.running ?? []) as any[]) ?? []).filter(
      (r) => !r.paused && r.today?.available,
    ),
  );
  const dueCount = $derived(((dueQ?.refs ?? []) as string[]).length);
  const suggestedCount = $derived(((suggestedQ?.suggested ?? []) as any[]).length);

  const sections = $derived(((booksQ?.sections ?? []) as any[]) ?? []);
  const bible = $derived(sections.find((x) => x.id === "bible"));

  const bookById = $derived(new Map((((booksQ?.books ?? []) as any[]) ?? []).map((b) => [b.book, b])));
  const parents = $derived(new Set(sections.filter((x, i) => (sections[i + 1]?.depth ?? 0) > x.depth).map((x) => x.id)));
  let openBooks = $state<Set<string>>(new Set());
  function toggleBooks(id: string): void {
    const next = new Set(openBooks);
    if (!next.delete(id)) next.add(id);
    openBooks = next;
  }

  const coverage = $derived.by(() => {
    if (!bible || !bible.chapters) return null;
    const read = Number(bible.ahead ?? 0);
    const total = Number(bible.chapters);
    return { read, total, frac: read / total };
  });

  const nf = $derived(new Intl.NumberFormat(lang()));

  const forecast = $derived((booksQ?.forecast ?? null) as { start: string; finish: string } | null);

  type PaceWindow = {
    id: string;
    days: number;
    words: number;
    chapters: number;
    wordsPerDay: number;
    chaptersPerDay: number;
    prevDays: number;
    prevWords: number;
    prevChapters: number;
  };
  const paceWindows = $derived((booksQ?.pace?.windows ?? []) as PaceWindow[]);
  const PACE_KEY = "plumbline:paceWindow";
  const PACE_IDS = ["day", "week", "month", "year", "all"] as const;
  const PACE_LABEL: Record<string, string> = {
    day: "explore.paceToday",
    week: "explore.paceWeek",
    month: "explore.paceMonth",
    year: "explore.paceYear",
    all: "explore.paceAll",
  };
  function readPaceWindow(): string {
    try {
      const v = localStorage.getItem(PACE_KEY);
      return v && (PACE_IDS as readonly string[]).includes(v) ? v : "month";
    } catch {
      return "month";
    }
  }
  let paceId = $state(readPaceWindow());
  function pickPace(id: string): void {
    paceId = id;
    try {
      localStorage.setItem(PACE_KEY, id);
    } catch {
    }
  }
  const pace = $derived(paceWindows.find((w) => w.id === paceId) ?? null);
  type MemoryWindow = { id: string; days: number; reviews: number; added: number; prevDays: number; prevReviews: number; prevAdded: number; kept: number; keptOf: number; prevKept: number };
  const memQ = $derived(s.qStale("memoryPace", dayStamp()));
  const memWindows = $derived((memQ?.windows ?? []) as MemoryWindow[]);
  const mem = $derived(memWindows.find((w) => w.id === paceId) ?? null);
  type PrayerWindow = { id: string; days: number; prayedDays: number; prevDays: number; prevPrayedDays: number };
  const prayQ = $derived(s.qStale("prayerPace", localDay()));
  const prayWindows = $derived((prayQ?.windows ?? []) as PrayerWindow[]);
  const pray = $derived(prayWindows.find((w) => w.id === paceId) ?? null);

  type CoreTrend = { id: "up" | "down" | "level" | "open" | "none"; everyDay: boolean; days: number };
  type Next =
    | { kind: "read"; words: number; today: boolean }
    | { kind: "kept" | "pray"; days: number }
    | { kind: "keptToday" | "prayToday" | "add" }
    | { kind: "verses"; n: number }
    | { kind: "besides"; have: "read" | "mem" | "pray" }
    | null;
  type Mark = {
    id: "none" | "empty" | "low" | "most" | "steady" | "ahead" | "best";
    days: number;
    grew: "all" | "some" | "none";
    next: Next;
    read: number;
    mem: number;
    pray: number;
    perYear: number;
    memHigh: boolean;
    memTier: number;
    prayTier: number;
    prayHeldDays: number;
  };
  type Activity = { id: string; standing: Mark; words: CoreTrend; chapters: CoreTrend; kept: CoreTrend; prayed: CoreTrend };
  const NO_TREND: CoreTrend = { id: "none", everyDay: false, days: 0 };
  const NO_MARK: Mark = { id: "none", days: 0, grew: "none", next: null, read: 0, mem: 0, pray: 0, perYear: 0, memHigh: false, memTier: 0, prayTier: 0, prayHeldDays: 0 };
  const activityQ = $derived(s.qStale("activity", localDay()));
  const activity = $derived(((activityQ?.windows ?? []) as Activity[]).find((w) => w.id === paceId) ?? null);
  type Trend = { id: CoreTrend["id"]; label: string };
  function trendOf(c: CoreTrend | undefined): Trend {
    const p = c ?? NO_TREND;
    const n = nf.format(p.days);
    const key = { none: "explore.paceNoBefore", up: p.everyDay ? "explore.paceEveryDay" : "explore.paceAbove", level: "explore.paceLevel", open: "explore.paceOpen", down: "explore.paceBelow" }[p.id];
    return { id: p.id, label: t(key, { n }) };
  }
  const wordsTrend = $derived(trendOf(activity?.words));
  const chaptersTrend = $derived(trendOf(activity?.chapters));
  const keptTrend = $derived(trendOf(activity?.kept));
  const prayTrend = $derived(trendOf(activity?.prayed));

  const memKnown = $derived((memQ?.known ?? 0) as number);
  const mark = $derived(activity?.standing ?? NO_MARK);
  const PRAY_GLINTS = [
    "M14.2 23Q14.2 25 16.2 25Q14.2 25 14.2 27Q14.2 25 12.2 25Q14.2 25 14.2 23z",
    "M18 22.4Q18 23.6 19.2 23.6Q18 23.6 18 24.8Q18 23.6 16.8 23.6Q18 23.6 18 22.4z",
    "M10.6 24.6Q10.6 25.6 11.6 25.6Q10.6 25.6 10.6 26.6Q10.6 25.6 9.6 25.6Q10.6 25.6 10.6 24.6z",
  ];
  const READ_GLINTS = [
    "M21.8 0.6Q21.8 3.6 24.8 3.6Q21.8 3.6 21.8 6.6Q21.8 3.6 18.8 3.6Q21.8 3.6 21.8 0.6z",
    "M23.7 8.9Q23.7 10.4 25.2 10.4Q23.7 10.4 23.7 11.9Q23.7 10.4 22.2 10.4Q23.7 10.4 23.7 8.9z",
    "M21.48 19.32Q20.8 21.2 22.68 21.88Q20.8 21.2 20.12 23.08Q20.8 21.2 18.92 20.52Q20.8 21.2 21.48 19.32z",
    "M15.36 -2.38Q15.6 -1 16.98 -1.24Q15.6 -1 15.84 0.38Q15.6 -1 14.22 -0.76Q15.6 -1 15.36 -2.38z",
  ];
  const MEM_GLINTS = [
    "M1.24 1.56Q1.8 4.2 4.44 3.64Q1.8 4.2 2.36 6.84Q1.8 4.2 -0.84 4.76Q1.8 4.2 1.24 1.56z",
    "M2.08 16.31Q1.4 18.4 3.49 19.08Q1.4 18.4 0.72 20.49Q1.4 18.4 -0.69 17.72Q1.4 18.4 2.08 16.31z",
    "M0.2 10.2Q0.2 11.6 1.6 11.6Q0.2 11.6 0.2 13Q0.2 11.6 -1.2 11.6Q0.2 11.6 0.2 10.2z",
    "M8.49 23.43Q8.2 24.8 9.57 25.09Q8.2 24.8 7.91 26.17Q8.2 24.8 6.83 24.51Q8.2 24.8 8.49 23.43z",
  ];
  function nextText(next: Next): string {
    if (!next) return "";
    const count = (one: string, other: string, n: number): string => plural(one, other, n, { n: nf.format(n) });
    switch (next.kind) {
      case "read":
        return next.today
          ? count("explore.paceNextReadToday.one", "explore.paceNextReadToday.other", next.words)
          : count("explore.paceNextRead.one", "explore.paceNextRead.other", next.words);
      case "kept":
        return count("explore.paceNextKept.one", "explore.paceNextKept.other", next.days);
      case "pray":
        return count("explore.paceNextPray.one", "explore.paceNextPray.other", next.days);
      case "keptToday":
        return t("explore.paceNextKeptToday");
      case "prayToday":
        return t("explore.paceNextPrayToday");
      case "verses":
        return count("explore.paceNextVerses.one", "explore.paceNextVerses.other", next.n);
      case "add":
        return t("explore.paceNextAdd");
      case "besides":
        return t(next.have === "read" ? "explore.paceNextBesidesRead" : next.have === "mem" ? "explore.paceNextBesidesMem" : "explore.paceNextBesidesPray");
    }
  }
  const standing = $derived.by(() => {
    const m = mark;
    const n = nf.format(m.days);
    const shine: string[] = [];
    if (m.perYear >= 1) shine.push(plural("explore.pacePerYear.one", "explore.pacePerYear.other", m.perYear, { n: nf.format(m.perYear) }));
    if (m.memHigh) shine.push(m.memTier > 0 ? t("explore.paceMemDeck", { n: nf.format(memKnown) }) : t("explore.paceMemAdding"));
    if (m.prayTier > 0) shine.push(t("explore.pacePrayHeld", { n: nf.format(m.prayHeldDays) }));
    let label: string;
    if (m.id === "none") label = t("explore.paceNoBefore");
    else if (m.id === "empty") label = t("explore.paceEmpty");
    else if (m.id === "low") label = t("explore.paceLow", { n });
    else if (m.id === "most") label = t("explore.paceMost", { n });
    else {
      const lead = m.days === 0 ? [] : [t(m.grew === "all" ? "explore.paceAheadAll" : m.grew === "some" ? "explore.paceAhead" : "explore.paceSteady", { n })];
      label = shine.length > 0 ? [...lead, ...shine].join(". ") + "." : lead[0];
    }
    return { id: m.id, label, next: nextText(m.next), read: m.read, mem: m.mem, pray: m.pray };
  });

  const week = $derived(
    [
      { id: "reading", name: "explore.paceReading", days: (booksQ?.pace?.recent ?? []) as number[] },
      { id: "memory", name: "explore.paceMemory", days: (memQ?.recent ?? []) as number[] },
      { id: "prayer", name: "explore.pacePrayer", days: (prayQ?.recent ?? []) as number[] },
    ].filter((r) => r.days.length > 0),
  );
  const weekLetters = $derived.by(() => {
    void dayStamp();
    const n = week[0]?.days.length ?? 0;
    const now = new Date();
    const fmt = new Intl.DateTimeFormat(dateLocale(), { weekday: "narrow" });
    return Array.from({ length: n }, (_, i) => fmt.format(new Date(now.getFullYear(), now.getMonth(), now.getDate() - (n - 1 - i))));
  });
  function rate(one: string, other: string, n: number, f: Intl.NumberFormat): string {
    const shown = f.format(n);
    return t(shown === f.format(1) ? one : other, { n: shown });
  }
  const nf0 = $derived(new Intl.NumberFormat(lang(), { maximumFractionDigits: 0 }));
  const nf1 = $derived(new Intl.NumberFormat(lang(), { maximumFractionDigits: 1 }));

  const base = $derived(Number(s.config.bibleReads ?? -1));
  const readsSet = $derived(base >= 0);
  const reads = $derived(Math.max(0, base) + Number(bible?.reads ?? 0));

  async function setReads(): Promise<void> {
    if (readsSet) return;
    const n = await s.askNumber(t("explore.readsAsk"));
    if (n === null) return;
    s.config.bibleReads = Math.max(0, n - Number(bible?.reads ?? 0));
    s.saveConfig();
  }

  const OPEN_KEY = "plumbline:sectionsOpen";
  let sectionsOpen = $state(readOpen());
  function readOpen(): boolean {
    try {
      return localStorage.getItem(OPEN_KEY) === "1";
    } catch {
      return false;
    }
  }
  function toggleSections(): void {
    sectionsOpen = !sectionsOpen;
    try {
      localStorage.setItem(OPEN_KEY, sectionsOpen ? "1" : "0");
    } catch {
    }
  }

  function openPlans(): void {
    s.screen = "plans";
  }
  function openMemorize(): void {
    s.screen = "memorize";
    s.memorize = { view: "hub" };
  }
  function openConceptStudy(): void {
    s.screen = "conceptStudy";
  }
  const activeStudy = $derived.by(() => {
    if (!s.inConceptStudy) return null;
    return (((plansQ?.running ?? []) as any[]).find((p) => p.id === s.conceptStudyId) as any) ?? null;
  });
  const lead = $derived([
    {
      id: "plans",
      name: "explore.plansShort",
      full: "explore.plans",
      icon: "M5 6h14v13H5zM5 10h14M9 4v4M15 4v4",
      count: todays.length + devotionals.length,
      go: openPlans,
    },
    {
      id: "memorize",
      name: "explore.memorize",
      full: "explore.memorize",
      icon: "M4 9h13v10H4zM7 9V6h13v10h-3",
      count: dueCount,
      go: openMemorize,
    },
    {
      id: "tags",
      name: "explore.tags",
      full: "explore.tags",
      icon: "M4 4h8l8 8-8 8-8-8zM8.5 8.5h.01",
      count: ((s.qStale("tags")?.tags ?? []) as any[]).length,
      go: () => (s.screen = "tags"),
    },
    {
      id: "notes",
      name: "explore.notes",
      full: "explore.notes",
      icon: "M6 4h9l3 3v13H6zM9 11h6M9 15h6",
      count: ((s.qStale("userNotes")?.notes ?? []) as any[]).length,
      go: () => (s.panel = { kind: "notesBrowser" }),
    },
  ]);

  const cards = $derived([
    { id: "conceptStudy", count: null as number | null, go: openConceptStudy },
    {
      id: "threads",
      count: ((s.qStale("threads")?.threads ?? []) as any[]).length,
      go: () => (s.panel = { kind: "threads" }),
    },
    {
      id: "sermons",
      count: ((s.qStale("threads")?.threads ?? []) as any[]).filter((t) => (t.outline?.length ?? 0) > 0).length,
      go: () => s.openSermons("explore"),
    },
    {
      id: "weaves",
      count: ((s.qStale("weaves")?.weaves ?? []) as any[]).length,
      go: () => (s.screen = "weaves"),
    },
  ]);

</script>

{#snippet arrow(tr: Trend)}
  <button class="trend" aria-label={tr.label} title={tr.label} data-trend={tr.id} onclick={() => s.showToast(tr.label)}>
    <svg viewBox="0 0 14 14" aria-hidden="true">
      {#if tr.id === "up"}
        <path class="solid" d="M7 2.5l5 8.5H2z" />
      {:else if tr.id === "down"}
        <path class="solid" d="M7 11.5l5-8.5H2z" />
      {:else if tr.id === "none"}
        <circle class="solid" cx="3" cy="7" r="1" /><circle class="solid" cx="7" cy="7" r="1" /><circle class="solid" cx="11" cy="7" r="1" />
      {:else}
        <path d="M3 7h8" />
      {/if}
    </svg>
  </button>
{/snippet}

<section class="screen" aria-label={t("nav.study")}>
  <ScreenBar top title={t("nav.study")} onBack={() => s.goRead()} onMenu={() => (s.menuOpen = true)} />
  <div class="content">
    <div class="lead" data-surface="study-lead">
      {#each lead as c (c.id)}
        <button
          class="ex-card"
          data-lead={c.id}
          title={t(c.full)}
          aria-label={c.count > 0 ? `${t(c.full)} · ${nf.format(c.count)}` : t(c.full)}
          onclick={c.go}
        >
          <svg class="lead-icon" viewBox="0 0 24 24" aria-hidden="true"><path d={c.icon} /></svg>
          <span class="lead-name">{t(c.name)}</span>
          {#if c.count > 0}<span class="ex-count">{nf.format(c.count)}</span>{/if}
        </button>
      {/each}
    </div>

    <section class="band" aria-label={t("explore.pace")}>
      {#if !showReal}
        <div class="skeleton" aria-hidden="true">
          <div class="coverage ghost"></div>
          <div class="reads ghost"></div>
        </div>
      {:else}
        <div class="settled">
            <div class="card pace" data-surface="pace">
              <div class="pace-head">
                <span class="card-title">{t("explore.pace")}</span>
                <button
                  class="standing"
                  data-standing={standing.id}
                  data-read={standing.read}
                  data-mem={standing.mem}
                  data-pray={standing.pray}
                  data-super={standing.read > 3 || standing.mem > 3 ? 1 : 0}
                  aria-label={standing.label}
                  title={standing.label}
                  data-next={standing.next}
                  onclick={() => s.showToast([standing.label.replace(/\.$/, ""), standing.next.replace(/\.$/, "")].filter(Boolean).join(". ") + ".")}
                >
                  <svg viewBox="0 0 24 24" aria-hidden="true">
                    <circle class="ring" cx="12" cy="12" r="9" />
                    {#if standing.id === "low" || standing.id === "most"}
                      <circle class="arc" cx="12" cy="12" r="9" pathLength="100" transform="rotate(-90 12 12)" />
                    {:else if standing.id === "steady"}
                      <path class="tick" d="M8 12.3l2.8 2.8 5.4-5.9" />
                    {:else if standing.id === "ahead" || standing.id === "best"}
                      <path class="star" d="M12 6.5l1.35 3.64 3.88.16-3.04 2.41 1.04 3.74L12 14.3l-3.23 2.15 1.04-3.74-3.04-2.41 3.88-.16z" />
                    {/if}
                    {#each READ_GLINTS.slice(0, standing.read) as d, i (d)}
                      <path class="glint r g{i + 1}" {d} />
                    {/each}
                    {#each MEM_GLINTS.slice(0, standing.mem) as d, i (d)}
                      <path class="glint m g{i + 2}" {d} />
                    {/each}
                    {#each PRAY_GLINTS.slice(0, standing.pray) as d, i (d)}
                      <path class="glint p g{i + 3}" {d} />
                    {/each}
                  </svg>
                </button>
              </div>
              <div class="pace-chips" role="group" aria-label={t("explore.pace")}>
                {#each PACE_IDS as id (id)}
                  <button class="chip" class:on={id === paceId} aria-pressed={id === paceId} onclick={() => pickPace(id)}>
                    {t(PACE_LABEL[id])}
                  </button>
                {/each}
              </div>
              <div class="pace-body">
              <div class="pace-cols">
                <div class="pace-col" data-surface="pace-reading">
                  <p class="pace-sub">{t("explore.paceReading")}</p>
                  {#if paceId === "day" || paceId === "all"}
                    <p class="pace-line">
                      {plural("explore.paceTodayWords.one", "explore.paceTodayWords.other", pace?.words ?? 0, { n: nf.format(pace?.words ?? 0) })}{@render arrow(wordsTrend)}
                    </p>
                    <p class="pace-line">
                      {plural("explore.paceTodayChapters.one", "explore.paceTodayChapters.other", pace?.chapters ?? 0, { n: nf.format(pace?.chapters ?? 0) })}{@render arrow(chaptersTrend)}
                    </p>
                  {:else}
                    <p class="pace-line">
                      {rate("explore.paceWords.one", "explore.paceWords.other", pace?.wordsPerDay ?? 0, nf0)}{@render arrow(wordsTrend)}
                    </p>
                    <p class="pace-line">
                      {rate("explore.paceChapters.one", "explore.paceChapters.other", pace?.chaptersPerDay ?? 0, nf1)}{@render arrow(chaptersTrend)}
                    </p>
                  {/if}
                </div>
                <div class="pace-col" data-surface="pace-memory">
                  <p class="pace-sub">{t("explore.paceMemory")}</p>
                  {#if paceId === "day"}
                    <p class="pace-fact" data-fact="reviews">
                      {plural("explore.paceReviews.one", "explore.paceReviews.other", mem?.reviews ?? 0, { n: nf.format(mem?.reviews ?? 0) })}{@render arrow(keptTrend)}
                    </p>
                    <p class="pace-fact" data-fact="added">
                      {plural("explore.paceAdded.one", "explore.paceAdded.other", mem?.added ?? 0, { n: nf.format(mem?.added ?? 0) })}
                    </p>
                  {:else}
                    <p class="pace-fact" data-fact="kept">
                      {t((mem?.keptOf ?? 0) === 1 ? "explore.paceKept.one" : "explore.paceKept.other", {
                        n: nf.format(mem?.kept ?? 0),
                        days: nf.format(mem?.keptOf ?? 0),
                      })}{@render arrow(keptTrend)}
                    </p>
                    <p class="pace-fact" data-fact="added">
                      {plural("explore.paceAdded.one", "explore.paceAdded.other", mem?.added ?? 0, { n: nf.format(mem?.added ?? 0) })}
                    </p>
                  {/if}
                </div>
                {#if pray}
                  <div class="pace-col" data-surface="pace-prayer">
                    <p class="pace-sub">{t("explore.pacePrayer")}</p>
                    <p class="pace-fact">
                      {#if paceId === "day"}
                        {t(pray.prayedDays > 0 ? "explore.pacePrayedYes" : "explore.pacePrayedNo")}
                      {:else}
                        {t(pray.days === 1 ? "explore.pacePrayedDays.one" : "explore.pacePrayedDays.other", {
                          n: nf.format(pray.prayedDays),
                          days: nf.format(pray.days),
                        })}
                      {/if}{@render arrow(prayTrend)}
                    </p>
                  </div>
                {/if}
              </div>
              {#if week.length > 0}
                <div class="week" data-surface="pace-week">
                  <span class="pace-sub">{t("explore.paceDots")}</span>
                  <div class="week-grid" style="--days: {weekLetters.length}">
                    <span></span>
                    {#each weekLetters as l, i (i)}<span class="week-day" aria-hidden="true">{l}</span>{/each}
                    {#each week as row (row.id)}
                      <span class="week-name">{t(row.name)}</span>
                      <span
                        class="week-dots"
                        data-week={row.id}
                        role="img"
                        aria-label={t("explore.paceStrip", { n: nf.format(row.days.filter((d) => d !== 0).length), days: nf.format(row.days.length) })}
                      >
                        {#each row.days as d, i (i)}<i data-day={d}></i>{/each}
                      </span>
                    {/each}
                  </div>
                  <p class="week-key">
                    <i data-day="1"></i>{t("explore.paceDotDone")}
                    <i data-day="0"></i>{t("explore.paceDotMissed")}
                    {#if week.some((r) => r.id === "memory")}<i data-day="2"></i>{t("explore.paceDotFree")}{/if}
                  </p>
                </div>
              {/if}
              </div>
            </div>
          {#if coverage}
            <button class="coverage" onclick={() => (s.bookNavFor = s.activePane)}>
              <span class="cov-text">
                {t("explore.chaptersRead", { read: nf.format(coverage.read), total: nf.format(coverage.total) })}
              </span>
              <span class="cov-bar" aria-hidden="true">
                <span class="cov-fill" style="width: {(coverage.frac * 100).toFixed(2)}%"></span>
              </span>
              {#if forecast}
                <span class="cov-forecast">{t("explore.finishForecast", { date: dayLabel(forecast.finish) })}</span>
                <span class="cov-pace">{t("explore.finishPace", { start: dayLabel(forecast.start) })}</span>
              {/if}
            </button>
          {/if}
          {#if readsSet}
            <div class="reads-card" data-surface="times-through">
              <button class="reads" aria-expanded={sectionsOpen} onclick={toggleSections}>
                <span class="reads-n">{nf.format(reads)}</span>
                <span class="reads-label">{plural("explore.readsTimes.one", "explore.readsTimes.other", reads)}</span>
                <svg class="reads-fold" class:open={sectionsOpen} viewBox="0 0 16 16" aria-hidden="true">
                  <path d="M4 6l4 4 4-4" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" />
                </svg>
              </button>
              {#if sectionsOpen}
                <ul class="sections" aria-label={t("explore.sectionsTitle")}>
                  {#each sections.filter((x) => x.id !== "bible" && x.chapters > 0) as sec (sec.id)}
                    <li class="section" class:child={sec.depth > 0}>
                      {#if parents.has(sec.id)}
                        <div class="section-row">
                          <span class="section-name">{sec.name}</span>
                          <span class="section-n">{nf.format(base + Number(sec.reads))}</span>
                          <span class="section-next">
                            {t("explore.sectionNext", { ahead: nf.format(sec.ahead), total: nf.format(sec.chapters) })}
                          </span>
                        </div>
                      {:else}
                        <button class="section-row" aria-expanded={openBooks.has(sec.id)} onclick={() => toggleBooks(sec.id)}>
                          <span class="section-name">{sec.name}</span>
                          <span class="section-n">{nf.format(base + Number(sec.reads))}</span>
                          <svg class="books-fold" class:open={openBooks.has(sec.id)} viewBox="0 0 16 16" aria-hidden="true">
                            <path d="M4 6l4 4 4-4" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" />
                          </svg>
                          <span class="section-next">
                            {t("explore.sectionNext", { ahead: nf.format(sec.ahead), total: nf.format(sec.chapters) })}
                          </span>
                        </button>
                        {#if openBooks.has(sec.id)}
                          <ul class="books" aria-label={sec.name}>
                            {#each ((sec.books ?? []) as string[]).map((id) => bookById.get(id)).filter((b) => b && b.chapters > 0) as b (b.book)}
                              <li class="book">
                                <span class="book-name">{b.name}</span>
                                <span class="book-n">{nf.format(base + Number(b.reads))}</span>
                                <span class="book-next">
                                  {t("explore.sectionNext", { ahead: nf.format(b.ahead ?? 0), total: nf.format(b.chapters) })}
                                </span>
                              </li>
                            {/each}
                          </ul>
                        {/if}
                      {/if}
                    </li>
                  {/each}
                </ul>
              {/if}
            </div>
          {:else}
            <button class="reads unset" onclick={setReads}>
              <span class="reads-label">{t("explore.readsSet")}</span>
            </button>
          {/if}
        </div>
      {/if}
    </section>

    <section class="band" aria-label={t("explore.inProgress")}>
      {#if !showReal}
        <div class="skeleton" aria-hidden="true">
          <div class="row ghost"></div>
        </div>
      {:else}
        <div class="settled">
          {#if activeStudy}
            <button class="row" onclick={() => s.goRead()}>
              <span class="row-name">{t("plans.conceptStudyTag", { tag: activeStudy.tag })}</span>
              <span class="row-note">
                {t("plans.sweepProgress", { done: activeStudy.sweepProgress[0], total: activeStudy.sweepProgress[1] })}
              </span>
            </button>
          {/if}
          {#if dueCount > 0}
            <button class="row" onclick={openMemorize}>
              <span class="row-name">{t("explore.memorize")}</span>
              <span class="row-note">{plural("memorize.reviews.one", "memorize.reviews.other", dueCount)}</span>
            </button>
          {/if}
          {#if todays.length === 0 && devotionals.length === 0 && !activeStudy && dueCount === 0 && suggestedCount === 0}
            <button class="row invite" onclick={openPlans}>
              <span class="row-note">{t("explore.nothingRunning")}</span>
            </button>
          {/if}
          {#if suggestedCount > 0}
            <button class="row" onclick={() => (s.panel = { kind: "suggested" })}>
              <span class="row-name">{t("explore.suggested")}</span>
              <span class="row-note">{plural("explore.toReview.one", "explore.toReview.other", suggestedCount)}</span>
            </button>
          {/if}
        </div>
      {/if}
    </section>

    <div class="grid">
      {#each cards as c (c.id)}
        <button class="ex-card" onclick={c.go}>
          <span class="ex-name">
            {t(`explore.${c.id}`)}
            {#if c.count !== null && c.count > 0}<span class="ex-count">{nf.format(c.count)}</span>{/if}
          </span>
          <span class="ex-desc">{t(`explore.${c.id}.desc`)}</span>
        </button>
      {/each}
      <button class="ex-card" onclick={() => (s.screen = "viz")}>
        <span class="ex-name">{t("explore.viz")} <span class="ex-chevron">›</span></span>
        <span class="ex-desc">{t("explore.viz.desc")}</span>
      </button>
    </div>
  </div>
</section>

<style>
  .screen {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--paper, #fcf9f4);
  }
  .content {
    flex: 1;
    overflow-y: auto;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .band {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .skeleton,
  .settled {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .ghost {
    background: color-mix(in srgb, var(--ink, #211f1a) 4%, var(--paper, #fcf9f4));
    animation: breathe 1.6s ease-in-out infinite;
  }
  .row.ghost {
    min-height: calc(46px * var(--uiScale, 1));
  }
  .coverage.ghost {
    min-height: calc(56px * var(--uiScale, 1));
  }
  .reads.ghost {
    min-height: calc(34px * var(--uiScale, 1));
  }
  @keyframes breathe {
    0%, 100% { opacity: 0.55; }
    50% { opacity: 0.85; }
  }
  .settled {
    animation: settle 0.18s ease-out both;
  }
  @keyframes settle {
    from { opacity: 0; }
    to { opacity: 1; }
  }
  @media (prefers-reduced-motion: reduce) {
    .ghost {
      animation: none;
    }
    .settled {
      animation: none;
    }
  }
  .row {
    min-height: auto;
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 4px 10px;
    text-align: start;
    padding: 12px 14px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 10px;
    background: var(--paper, #fcf9f4);
  }
  .row:hover {
    border-color: var(--gold, #9e7d38);
  }
  .row-icon {
    flex: 0 0 auto;
    align-self: center;
    width: calc(18px * var(--uiScale, 1));
    height: calc(18px * var(--uiScale, 1));
    fill: currentColor;
    color: var(--gold, #9e7d38);
  }
  .row-name {
    font-size: calc(16px * var(--uiScale, 1));
    font-weight: 600;
    color: var(--ink, #211f1a);
  }
  .row-note {
    font-size: calc(14.5px * var(--uiScale, 1));
    color: var(--gold, #9e7d38);
  }
  .invite .row-note {
    color: var(--faded, #8a8276);
  }
  .coverage {
    min-height: auto;
    display: flex;
    flex-direction: column;
    gap: 7px;
    text-align: start;
    padding: 12px 14px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 10px;
    background: var(--paper, #fcf9f4);
  }
  .coverage:hover {
    border-color: var(--gold, #9e7d38);
  }
  .reads {
    width: 100%;
    display: flex;
    align-items: baseline;
    gap: 8px;
    padding: 12px 14px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 10px;
    background: var(--paper, #fcf9f4);
    text-align: start;
  }
  .reads-n {
    font-size: calc(22px * var(--uiScale, 1));
    font-weight: 600;
    color: var(--gold, #9e7d38);
  }
  .reads-label {
    font-size: calc(14.5px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .reads {
    min-height: 44px;
  }
  .reads.unset {
    align-items: center;
  }
  .reads:hover,
  .reads-card:has(> .reads:hover) {
    border-color: var(--gold, #9e7d38);
  }
  .reads-card {
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 10px;
    background: var(--paper, #fcf9f4);
  }
  .reads-card > .reads {
    border: none;
    border-radius: 9px;
    background: none;
  }
  .reads-fold {
    margin-inline-start: auto;
    align-self: center;
    flex: none;
    width: calc(18px * var(--uiScale, 1));
    height: calc(18px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
    transition: transform 0.15s ease-out;
  }
  .reads-fold.open {
    transform: rotate(180deg);
  }
  .sections {
    list-style: none;
    margin: 0 14px;
    padding: 4px 0 6px;
    border-top: 1px solid var(--rule, #d8cba8);
  }
  .section {
    padding: 7px 0;
  }
  .section-row {
    display: grid;
    grid-template-columns: 1fr auto;
    column-gap: 10px;
    width: 100%;
    padding: 0;
    border: none;
    background: none;
    text-align: start;
    font: inherit;
    color: inherit;
    cursor: default;
  }
  button.section-row {
    cursor: pointer;
    grid-template-columns: 1fr auto auto;
    align-items: baseline;
  }
  button.section-row:hover .section-name {
    color: var(--gold, #9e7d38);
  }
  .books-fold {
    align-self: center;
    width: calc(14px * var(--uiScale, 1));
    height: calc(14px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
    transition: transform 0.15s ease-out;
  }
  .books-fold.open {
    transform: rotate(180deg);
  }
  .books {
    list-style: none;
    margin: 6px 0 0;
    padding: 0 0 0 16px;
    border-inline-start: 2px solid color-mix(in srgb, var(--rule, #d8cba8) 70%, transparent);
  }
  .book {
    display: grid;
    grid-template-columns: 1fr auto;
    column-gap: 10px;
    padding: 5px 0;
  }
  .book + .book {
    border-top: 1px solid color-mix(in srgb, var(--rule, #d8cba8) 35%, transparent);
  }
  .book-name {
    font-size: calc(14px * var(--uiScale, 1));
    color: var(--ink, #211f1a);
  }
  .book-n {
    font-size: calc(14.5px * var(--uiScale, 1));
    font-weight: 600;
    color: var(--gold, #9e7d38);
    font-variant-numeric: tabular-nums;
  }
  .book-next {
    grid-column: 1 / -1;
    font-size: calc(12px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .section + .section {
    border-top: 1px solid color-mix(in srgb, var(--rule, #d8cba8) 55%, transparent);
  }
  .section.child {
    padding-inline-start: 16px;
  }
  .section-name {
    font-size: calc(15px * var(--uiScale, 1));
    font-weight: 600;
    color: var(--ink, #211f1a);
  }
  .section.child .section-name {
    font-weight: 500;
  }
  .section-n {
    font-size: calc(16px * var(--uiScale, 1));
    font-weight: 600;
    color: var(--gold, #9e7d38);
    font-variant-numeric: tabular-nums;
  }
  .section-next {
    grid-column: 1 / -1;
    font-size: calc(12.5px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .cov-text {
    font-size: calc(14.5px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .cov-bar {
    display: block;
    height: 8px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--readUnread, #c9a227) 12%, transparent);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--rule, #d8cba8) 60%, transparent);
    overflow: hidden;
  }
  .cov-fill {
    display: block;
    height: 100%;
    border-radius: 999px;
    background: var(--readDone, #6f8f6a);
  }
  .pace {
    container-type: inline-size;
    padding: 12px 14px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 10px;
    background: var(--paper, #fcf9f4);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .card-title,
  .pace-sub {
    margin: 0;
    font-size: calc(12px * var(--uiScale, 1));
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--section, #776537);
  }
  .pace-sub {
    font-weight: 400;
    color: var(--faded, #8a8276);
  }
  .pace-cols {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(13em, 1fr));
    gap: 10px 24px;
    align-content: start;
  }
  .pace-body {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  @container (min-width: 44em) {
    .pace-body {
      display: grid;
      grid-template-columns: minmax(0, 1fr) minmax(20em, 26em);
      gap: 24px;
    }
    .pace-body .week {
      padding-top: 0;
      border-top: none;
      padding-inline-start: 24px;
      border-inline-start: 1px solid color-mix(in srgb, var(--rule, #d8cba8) 55%, transparent);
    }
  }
  .pace-col {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .pace-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    min-height: calc(24px * var(--uiScale, 1));
  }
  .standing {
    display: inline-flex;
    align-items: center;
    justify-content: flex-end;
    margin-block: -10px;
    padding: 0;
    border: none;
    background: none;
    cursor: pointer;
    --mark: var(--planMoss, #55733f);
  }
  .standing[data-standing="ahead"] {
    --mark: color-mix(in srgb, var(--ink, #211f1a) 62%, var(--paper, #fcf9f4));
  }
  .standing[data-standing="best"] {
    --mark: var(--gold, #9e7d38);
  }
  .standing svg {
    width: calc(22px * var(--uiScale, 1));
    height: calc(22px * var(--uiScale, 1));
    fill: none;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .standing .ring {
    stroke: var(--mark);
  }
  .standing[data-standing="none"] .ring,
  .standing[data-standing="empty"] .ring {
    stroke: var(--faded, #8a8276);
  }
  .standing[data-standing="none"] .ring {
    stroke-dasharray: 2 3.65;
  }
  .standing[data-standing="low"] .ring,
  .standing[data-standing="most"] .ring {
    stroke: var(--rule, #d8cba8);
  }
  .standing .arc {
    stroke: var(--mark);
    stroke-dasharray: 25 100;
  }
  .standing[data-standing="most"] .arc {
    stroke-dasharray: 75 100;
  }
  .standing .tick {
    stroke: var(--mark);
  }
  .standing .star {
    fill: var(--mark);
    stroke: none;
  }
  .standing svg {
    overflow: visible;
  }
  .standing .glint {
    stroke: none;
  }
  .standing .r {
    fill: var(--planSky, #1f61ad);
  }
  .standing .m {
    fill: var(--planViolet, #8c26d5);
  }
  .standing .p {
    fill: var(--planRose, #a8453f);
  }
  @media (prefers-reduced-motion: no-preference) {
    .standing .glint {
      transform-box: fill-box;
      transform-origin: center;
      animation: glint var(--shimmer, 6s) ease-in-out infinite;
    }
    .standing .g2 {
      animation-delay: calc(var(--shimmer, 6s) / -3), -2s;
    }
    .standing .g3 {
      animation-delay: calc(var(--shimmer, 6s) / -1.5), -2.5s;
    }
    .standing .g4 {
      animation-delay: calc(var(--shimmer, 6s) / -2), -1s;
    }
    .standing .g5 {
      animation-delay: calc(var(--shimmer, 6s) / -1.2), -0.5s;
    }
    .standing[data-read="1"] .r,
    .standing[data-mem="1"] .m,
    .standing[data-pray="1"] .p {
      --shimmer: 6s;
      --dim: 0.6;
      --swell: 1;
    }
    .standing[data-read="2"] .r,
    .standing[data-mem="2"] .m,
    .standing[data-pray="2"] .p {
      --shimmer: 4s;
      --dim: 0.4;
      --swell: 1;
    }
    .standing[data-read="3"] .r,
    .standing[data-mem="3"] .m,
    .standing[data-pray="3"] .p {
      --shimmer: 2.4s;
      --dim: 0.25;
      --swell: 1.25;
    }
    .standing[data-read="4"] .r,
    .standing[data-mem="4"] .m {
      --shimmer: 1.6s;
      --dim: 0.3;
      --swell: 1.35;
    }
    .standing[data-super="1"] svg {
      animation: colours 3s linear infinite;
    }
    .standing[data-super="1"] .ring {
      stroke: currentColor;
    }
    .standing[data-read="4"] .r,
    .standing[data-mem="4"] .m {
      fill: currentColor;
      animation-name: glint, colours;
      animation-duration: var(--shimmer), 3s;
      animation-timing-function: ease-in-out, linear;
    }
  }
  @keyframes glint {
    0%,
    100% {
      opacity: 1;
      transform: scale(var(--swell, 1));
    }
    50% {
      opacity: var(--dim, 0.6);
      transform: scale(1);
    }
  }
  @keyframes colours {
    0%,
    100% {
      color: var(--gold, #9e7d38);
    }
    14% {
      color: var(--planAmber, #9e7d38);
    }
    28% {
      color: var(--planRose, #a8453f);
    }
    42% {
      color: var(--planViolet, #6b4fa0);
    }
    57% {
      color: var(--planSky, #1f61ad);
    }
    71% {
      color: var(--planTeal, #1f7a78);
    }
    85% {
      color: var(--planMoss, #55733f);
    }
  }
  .pace-chips {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 6px;
  }
  .pace .chip {
    font-size: calc(12.5px * var(--uiScale, 1));
    padding: 5px 4px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 6px;
    background: var(--paper, #fcf9f4);
    color: var(--faded, #8a8276);
  }
  .pace .chip.on {
    color: var(--gold, #9e7d38);
    border-color: var(--gold, #9e7d38);
    background: color-mix(in srgb, var(--gold, #9e7d38) 12%, transparent);
  }
  .pace-line,
  .pace-fact {
    margin: 0;
    display: flex;
    align-items: center;
    min-height: calc(24px * var(--uiScale, 1));
    font-size: calc(15px * var(--uiScale, 1));
    color: var(--ink, #211f1a);
  }
  .trend {
    display: inline-flex;
    align-items: center;
    justify-content: flex-start;
    margin-block: -10px;
    padding: 0 0 0 8px;
    border: none;
    background: none;
    cursor: pointer;
  }
  .trend svg {
    width: calc(12px * var(--uiScale, 1));
    height: calc(12px * var(--uiScale, 1));
    fill: none;
    stroke: var(--faded, #8a8276);
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .trend .solid {
    fill: var(--faded, #8a8276);
    stroke: none;
  }
  .trend[data-trend="up"] .solid {
    fill: var(--planMoss, #55733f);
  }
  .trend[data-trend="down"] .solid {
    fill: var(--planRose, #a8453f);
  }
  .week {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-top: 10px;
    border-top: 1px solid color-mix(in srgb, var(--rule, #d8cba8) 55%, transparent);
  }
  .week-grid {
    display: grid;
    grid-template-columns: max-content repeat(var(--days, 7), minmax(calc(20px * var(--uiScale, 1)), 4em));
    align-items: center;
    gap: 4px 0;
    font-size: calc(13.5px * var(--uiScale, 1));
    color: var(--ink, #211f1a);
  }
  .week-name {
    padding-inline-end: 14px;
  }
  .week-day {
    text-align: center;
    font-size: calc(11px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .week-dots {
    grid-column: span var(--days, 7);
    display: grid;
    grid-template-columns: subgrid;
    justify-items: center;
    align-items: center;
  }
  .week i {
    box-sizing: border-box;
    width: calc(8px * var(--uiScale, 1));
    height: calc(8px * var(--uiScale, 1));
    border-radius: 50%;
    border: 1px solid var(--faded, #8a8276);
  }
  .week i[data-day="1"] {
    border-color: var(--tierHuman, #6f8f6a);
    background: var(--tierHuman, #6f8f6a);
  }
  .week i[data-day="2"] {
    width: calc(4px * var(--uiScale, 1));
    height: calc(4px * var(--uiScale, 1));
    border: none;
    background: color-mix(in srgb, var(--faded, #8a8276) 60%, transparent);
  }
  .week-key {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 6px;
    margin: 0;
    font-size: calc(12px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .week-key i:not(:first-child) {
    margin-inline-start: 8px;
  }
  .cov-forecast {
    font-size: calc(14.5px * var(--uiScale, 1));
    color: var(--ink, #211f1a);
  }
  .cov-pace {
    font-size: calc(12.5px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
    margin-top: -3px;
  }
  .grid {
    display: grid;
    gap: 10px;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    align-content: start;
  }
  .lead {
    display: grid;
    gap: 10px;
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  @media (min-width: 720px) {
    .lead {
      grid-template-columns: repeat(4, minmax(0, 1fr));
    }
  }
  .lead .ex-card {
    flex-direction: row;
    align-items: center;
    gap: 8px;
    padding: 12px;
    background: var(--paper, #fcf9f4);
  }
  .lead-icon {
    flex: none;
    width: calc(20px * var(--uiScale, 1));
    height: calc(20px * var(--uiScale, 1));
    fill: none;
    stroke: var(--gold, #9e7d38);
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .lead-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: calc(15.5px * var(--uiScale, 1));
    font-weight: 600;
    color: var(--ink, #211f1a);
  }
  .lead .ex-count {
    flex: none;
    margin-inline-start: auto;
  }

  .ex-card {
    min-height: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
    text-align: start;

    padding: 16px 18px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 10px;
    background: var(--popupPaper, #f2eee6);
  }
  .ex-card:hover {
    border-color: var(--gold, #9e7d38);
  }
  .ex-name {
    font-size: calc(17px * var(--uiScale, 1));
    font-weight: 600;
    color: var(--ink, #211f1a);
  }
  .ex-count {
    animation: settle 0.18s ease-out both;
    margin-inline-start: 6px;
    font-size: calc(13px * var(--uiScale, 1));
    font-weight: 600;
    color: var(--gold, #9e7d38);
    background: color-mix(in srgb, var(--gold, #9e7d38) 13%, transparent);
    border-radius: 999px;
    padding: 1px 8px;
  }
  .ex-desc {
    font-size: calc(14.5px * var(--uiScale, 1));
    line-height: 1.4;
    color: var(--faded, #8a8276);
  }
  .ex-chevron {
    color: var(--gold, #9e7d38);
    font-size: calc(13px * var(--uiScale, 1));
  }
</style>
