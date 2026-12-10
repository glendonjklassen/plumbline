<script lang="ts">
  // The STUDY hub as its own screen. (The file and screen id keep the Explore
  // name; the role the bar sells is Study.) Every tool carries a sentence saying
  // what it is, because "Suggested" and "Constellation" mean nothing cold.
  //
  // The band above the cards is what is in flight, and every collection card says
  // how big it has grown — otherwise the screen is fixed text that looks the same
  // after a year of study as on install day. No new engine calls: each number is
  // a query some other screen already makes, arriving through the same cache.
  import { getSession } from "../state/session.svelte";
  import ScreenBar from "../lib/ScreenBar.svelte";
  import { dayStamp, localDay } from "../engine/StudyEngine";
  import { todayPlans } from "./planToday";
  import { dateLocale, lang, plural, t } from "../lib/i18n.svelte";

  const s = getSession();

  // `dayStamp()` is midday, not now: the stamp is part of the query cache's key,
  // so a ticking clock would mint a fresh entry per read.
  //
  // The four reads the band is built from, held once so readiness can be told
  // from emptiness — `q` answers null while a fetch is in flight, and null and
  // "nothing running" render identically, so the band would draw empty and then
  // grow, shoving the cards down the page. `qStale`, not `q`, for the same
  // reason: every authoring write and dwell tick invalidates the cache. A held
  // count self-corrects when the fresh answer lands, and nothing here aims a tap
  // by ordinal, so a beat of staleness costs nothing. Plan rows go through
  // `todayPlans` (concept studies have no day, paused plans ask nothing).
  const plansQ = $derived(s.qStale("plans", ""));
  const dueQ = $derived(s.qStale("memoryDue", dayStamp()));
  const suggestedQ = $derived(s.qStale("suggestedWeaves"));
  const booksQ = $derived(s.qStale("readingBooks", dayStamp()));

  /** Every band read has answered. Not a spinner's flag — it decides whether the
   *  band draws its real rows or a placeholder of the same shape, so the page
   *  never changes height under the reader's thumb. */
  const ready = $derived(plansQ != null && dueQ != null && suggestedQ != null && booksQ != null);

  /** A read that never answers must not leave a skeleton on screen forever: one
   *  failed query would otherwise strand the whole band. After this the band
   *  shows whatever it has, which for a failed read is the honest empty state. */
  let waited = $state(false);
  $effect(() => {
    const timer = setTimeout(() => (waited = true), 3_000);
    return () => clearTimeout(timer);
  });
  const showReal = $derived(ready || waited);

  const todays = $derived(todayPlans(plansQ));
  /** Running devotionals with an entry still on offer today. Retirement is the
   *  difference from a plan row above: a devotional is one entry a day, so a
   *  banked day leaves the band until tomorrow rather than rolling straight on
   *  to the next portion. */
  const devotionals = $derived(
    (((s.qStale("devotionals", lang(), localDay())?.running ?? []) as any[]) ?? []).filter(
      (r) => !r.paused && r.today?.available,
    ),
  );
  const dueCount = $derived(((dueQ?.refs ?? []) as string[]).length);
  const suggestedCount = $derived(((suggestedQ?.suggested ?? []) as any[]).length);

  // Times through the Bible and each part of it, counted by the engine from
  // per-chapter reads: a part has been read as many times as its least-read
  // chapter. The parts are only bundles of books — nothing is stored per part.
  const sections = $derived(((booksQ?.sections ?? []) as any[]) ?? []);
  const bible = $derived(sections.find((x) => x.id === "bible"));

  // Each book's own count, under its section (maintainer, 2026-10-29). The wire
  // already carries it — `books[].reads` is the fewest reads of the book's
  // chapters, the same rule as a section — and each section names its books,
  // so nothing here restates the canon's grouping. Books hang under the LEAF
  // sections only (a part with no parts under it: Law, Psalms, Prophecy), since
  // a testament's books are already listed under its parts. Folded per section
  // until tapped, because 66 rows is a page of scrolling nobody asked for.
  const bookById = $derived(new Map((((booksQ?.books ?? []) as any[]) ?? []).map((b) => [b.book, b])));
  const parents = $derived(new Set(sections.filter((x, i) => (sections[i + 1]?.depth ?? 0) > x.depth).map((x) => x.id)));
  let openBooks = $state<Set<string>>(new Set());
  function toggleBooks(id: string): void {
    const next = new Set(openBooks);
    if (!next.delete(id)) next.add(id);
    openBooks = next;
  }

  // The reading map as one number and one bar. CHAPTERS, not a word-weighted
  // percentage: "412 of 1,189" is a thing a reader can hold. It is the time
  // through under way — chapters read more often than the least-read one — so
  // it empties again after each finish instead of sitting full for good. Painted
  // in the map's `readDone` hue, so it follows whichever theme is on.
  const coverage = $derived.by(() => {
    if (!bible || !bible.chapters) return null;
    const read = Number(bible.ahead ?? 0);
    const total = Number(bible.chapters);
    return { read, total, frac: read / total };
  });

  const nf = $derived(new Intl.NumberFormat(lang()));

  // The finish-date forecast, worked out in the core from the map (`reading::forecast`):
  // the words read through since the earliest full read, projected over what is left.
  // Absent until a chapter has been read through, and once every chapter has.
  const forecast = $derived((booksQ?.forecast ?? null) as { start: string; finish: string } | null);

  /** "30 Jul 2026" from the wire's `YYYY-MM-DD`, in the reader's language. Parsed
   *  by parts: `new Date("2026-07-30")` is UTC midnight, which is the 29th in the
   *  Americas. */
  function dayLabel(ymd: string): string {
    const [y, m, d] = ymd.split("-").map(Number);
    if (!y || !m || !d) return ymd;
    return new Date(y, m - 1, d).toLocaleDateString(dateLocale(), { day: "numeric", month: "short", year: "numeric" });
  }

  // The reader's pace, from the core's day ledger (`reading::pace`): words and
  // chapters a day over five windows ending today — today, 7 days, 30 days,
  // the last 365 days, and all time, which opens on the day the reader
  // started with the app. Today's window is one day, so it is shown as totals
  // — what was read today — rather than as a rate. All time is shown as
  // totals too (maintainer, 2026-12-08): a figure per day over years says
  // less than what the years add up to. Absent until something has
  // been read through. The window picked is a per-viewer convenience, so it
  // lives in this browser and a failure to store it is harmless.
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
      /* per-viewer convenience only */
    }
  }
  const pace = $derived(paceWindows.find((w) => w.id === paceId) ?? null);
  // Memorization over the same windows (`memory::pace`): reviews done and
  // verses added. Empty until there is a card. Verses added is shown as the
  // window's count and is not compared with the period before.
  type MemoryWindow = { id: string; days: number; reviews: number; added: number; prevDays: number; prevReviews: number; prevAdded: number; kept: number; prevKept: number };
  const memQ = $derived(s.qStale("memoryPace", dayStamp()));
  const memWindows = $derived((memQ?.windows ?? []) as MemoryWindow[]);
  const mem = $derived(memWindows.find((w) => w.id === paceId) ?? null);
  // Prayer over the same windows (`prayer::pace`): the days on which anything
  // on the prayer list was marked prayed. Empty until there is a prayer. Asked
  // by the reader's own day, as the prayer list is.
  type PrayerWindow = { id: string; days: number; prayedDays: number; prevDays: number; prevPrayedDays: number };
  const prayQ = $derived(s.qStale("prayerPace", localDay()));
  const prayWindows = $derived((prayQ?.windows ?? []) as PrayerWindow[]);
  const pray = $derived(prayWindows.find((w) => w.id === paceId) ?? null);
  // The card is there from the first open, with zeros (maintainer,
  // 2026-12-08: it appeared only once something had been done). A window the
  // core has not reported yet is its length in days with nothing in it; all
  // time is then one day long, today.
  const WINDOW_DAYS: Record<string, number> = { day: 1, week: 7, month: 30, year: 365, all: 1 };
  const windowDays = $derived(WINDOW_DAYS[paceId] ?? 1);

  // Each figure against the period before it, which the core works out
  // (`reading::baseline`): the last 7 days against the 7 before them, the 30
  // against the 30 before, today against the daily figure of the 7 days before
  // it. Up when this window's figure per day is the higher, down when it is
  // the lower, a dash when they are level — and three dots for all time, or
  // until the reader's time with the app covers the whole earlier period
  // (`prevDays` is then 0). A line always carries one of the four, and the
  // card always carries a mark (maintainer, 2026-12-04): a mark that came and
  // went read as something broken, not as something to say.
  //
  // It was the next BROADER window (the 30 days against all time) until
  // 2026-12-01. That window contains the one measured, and the mark read as
  // "against the period before": a 30 days above the 7 was marked down because
  // all time was higher still.
  //
  // The same rule for all three columns. `now` and `before` are totals; a
  // Pair holds them as figures per day. `spared` is `now` with an unfinished
  // today left out when that is the higher: seven days that end this morning
  // are six days' reading over seven, and the card's mark must not go every
  // morning for it. The arrows use `now`, the figure the line shows.
  type Pair = { now: number; spared: number; before: number; days: number } | null;
  function pairOf<W extends { id: string; days: number; prevDays: number }>(windows: W[], total: (w: W) => number, before: (w: W) => number): Pair {
    const w = windows.find((x) => x.id === paceId);
    if (!w || !w.prevDays) return null;
    const now = total(w) / Math.max(1, w.days);
    const today = windows.find((x) => x.id === "day");
    const spared = today && w.days > 1 ? Math.max(now, (total(w) - total(today)) / (w.days - 1)) : now;
    return { now, spared, before: before(w) / w.prevDays, days: w.prevDays };
  }
  // No down arrow on Today: a day not over yet is not a day fallen short, so
  // it draws the dash ("open") and says the day is not finished.
  //
  // A figure counted in days — reviews kept up, prayer — has a most it can
  // be: every day of the window. Level there is up, not a dash (maintainer,
  // 2026-12-09): the reader who prays every day, and has prayed today, was
  // shown a dash on Today for it, the one reader who could never get the
  // arrow. `byDay` marks those figures; words and chapters have no most.
  type Trend = { id: "up" | "down" | "level" | "open" | "none"; label: string };
  function trendOf(p: Pair, byDay = false): Trend {
    if (!p) return { id: "none", label: t("explore.paceNoBefore") };
    const n = nf.format(p.days);
    if (p.now > p.before) return { id: "up", label: t("explore.paceAbove", { n }) };
    if (p.now === p.before) {
      if (byDay && p.now >= 1) return { id: "up", label: t("explore.paceEveryDay", { n }) };
      return { id: "level", label: t("explore.paceLevel", { n }) };
    }
    if (paceId === "day") return { id: "open", label: t("explore.paceOpen") };
    return { id: "down", label: t("explore.paceBelow", { n }) };
  }
  const wordsPair = $derived(pairOf(paceWindows, (w) => w.words, (w) => w.prevWords));
  // Memorization is judged by the days its reviews were kept up, which the
  // core works out (`memory::Upkeep`), not by how many there were: a schedule
  // asks for fewer as verses mature, so the count falls for a reader who
  // misses none. The count is still shown; it carries no arrow.
  const keptPair = $derived(pairOf(memWindows, (w) => w.kept ?? 0, (w) => w.prevKept ?? 0));
  // Prayer is a share of days already; its pair compares that share.
  const prayPair = $derived(pairOf(prayWindows, (w) => w.prayedDays, (w) => w.prevPrayedDays));
  const wordsTrend = $derived(trendOf(wordsPair));
  const chaptersTrend = $derived(trendOf(pairOf(paceWindows, (w) => w.chapters, (w) => w.prevChapters)));
  const keptTrend = $derived(trendOf(keptPair, true));
  const prayTrend = $derived(trendOf(prayPair, true));

  // The card's one mark, from the lead figure of each practice — words read,
  // days the reviews were kept up, days prayed — against the same earlier
  // period. A practice counts once it has anything in either period. There is
  // always a mark, one of seven, and it reads in one direction:
  //   none    no earlier period to measure against (a dotted ring)
  //   empty   nothing in this window (an empty ring)
  //   low     the weakest practice under half of the earlier figure
  //   most    the weakest practice under 90% of it
  //   steady  every practice at 90% or better (a tick)
  //   ahead   that, with at least one practice ahead (a silver star)
  //   best    two practices or more, none of them short of ahead (a gold one)
  // The weakest practice decides the levels under "steady", as one lagging
  // practice used to take the tick away. None of them is a warning: the ring
  // only fills less.
  //
  // "Ahead" is growth OR a high level held (maintainer, 2026-12-04). Growth
  // alone is a ratio with a ceiling: a reader who prays every day, or has read
  // ten chapters a day for a year, can never be 10% up on that, and was held
  // to the tick for it. So each practice has a bar in its own terms:
  //   reading       the whole Bible in a year, in words a day
  //   memorization  reviews kept up on 90% of days, with 50 verses known
  //                 or one added a week
  //   prayer        prayed on 90% of days
  // A practice over its bar is never counted below steady, and one that holds
  // 90% of the earlier period over its bar is ahead. A chapter a day is under
  // the reading bar on purpose: steadiness alone is the tick, not the star.
  // Prayer has no "more" past every day, so its bar keeps it from holding the
  // card back and never earns the star by itself.
  const HOLD = 0.9;
  const HALF = 0.5;
  const BEAT = 1.1;
  /** The Bible once in a year: about 789,000 words over 365 days. */
  const YEAR_WORDS_A_DAY = 2162;
  /** How many times a year the window's reading goes through the Bible. */
  const perYear = $derived(Math.floor((pace ? pace.words / Math.max(1, pace.days) : 0) / YEAR_WORDS_A_DAY));
  // The mark's shine, on the tick and on either star. Reading on the right:
  // a glint for each time a year up to three. Memorization on the left: a
  // glint at 50 verses known with the reviews kept up, two at 100, three at
  // 250. The top of either — five times a year, 500 verses — is level 4: a
  // fourth glint, and the ring runs through the palette's colours.
  const readTier = $derived(perYear >= 5 ? 4 : Math.min(perYear, 3));
  /** Verses known (`memory::known`): on a schedule, not merely added. */
  const memKnown = $derived((memQ?.known ?? 0) as number);
  const MEM_TIERS = [50, 100, 250, 500];
  const memKept = $derived(!!mem && mem.kept >= mem.days * HOLD);
  const memTier = $derived(memKept ? MEM_TIERS.filter((n) => memKnown >= n).length : 0);
  const memHigh = $derived(memKept && (memTier > 0 || mem!.added * 7 >= mem!.days));
  const prayHigh = $derived(!!pray && pray.prayedDays >= pray.days * HOLD);
  // Prayer's glints, under the ring (maintainer, 2026-12-09): prayer had no
  // part of the mark its own. There is no more past every day, so its tiers
  // are how long it has been held: prayed on 90% of the last 7 days, of the
  // last 30 as well, of the last 365 as well. Read off those three windows
  // whichever one is picked, and never a fourth: prayer does not run the
  // ring through the colours, as it does not earn the star by itself.
  const PRAY_SPANS = ["week", "month", "year"];
  const prayTier = $derived.by(() => {
    let n = 0;
    for (const id of PRAY_SPANS) {
      const w = prayWindows.find((x) => x.id === id);
      if (!w || w.prayedDays < w.days * HOLD) break;
      n++;
    }
    return n;
  });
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
  // What the next level takes, said with the mark's own message on a tap
  // (maintainer, 2026-12-05): one sentence, in the practice's own terms —
  // words a day, days of reviews, days prayed, verses. Reading is said in
  // words, the figure the levels are worked out in (maintainer, 2026-12-09).
  // It was chapters at the Bible's average of 664 words to one, to the nearest
  // half: a guess, since the chapter the reader is in may be Psalm 117 or 119.
  const today = $derived(paceId === "day");
  /** Read `words` more a day. */
  function nextRead(words: number): string {
    const n = Math.max(1, Math.ceil(words));
    const arg = { n: nf.format(n) };
    return today
      ? plural("explore.paceNextReadToday.one", "explore.paceNextReadToday.other", n, arg)
      : plural("explore.paceNextRead.one", "explore.paceNextRead.other", n, arg);
  }
  /** Reading up to `rate` words a day, from where the window stands. */
  const readUpTo = (rate: number): string => nextRead(rate - (pace ? pace.words / Math.max(1, pace.days) : 0));
  /** Reviews kept up, or prayer, on `share` of the window's days. */
  function nextDays(kind: "Kept" | "Pray", have: number, days: number, share: number): string {
    if (today) return t(kind === "Kept" ? "explore.paceNextKeptToday" : "explore.paceNextPrayToday");
    const n = Math.max(1, Math.ceil(days * share - have));
    const arg = { n: nf.format(n) };
    return kind === "Kept"
      ? plural("explore.paceNextKept.one", "explore.paceNextKept.other", n, arg)
      : plural("explore.paceNextPray.one", "explore.paceNextPray.other", n, arg);
  }
  /** The next glint: reading's next pace, else memorization's next count. */
  function nextShine(): string {
    const pace = [1, 2, 3, 5].find((x) => x > perYear);
    if (pace) return readUpTo(pace * YEAR_WORDS_A_DAY);
    if (mem && !memKept) return nextDays("Kept", mem.kept, mem.days, HOLD);
    const tier = MEM_TIERS.find((x) => x > memKnown);
    if (!tier) return "";
    return plural("explore.paceNextVerses.one", "explore.paceNextVerses.other", tier - memKnown, { n: nf.format(tier - memKnown) });
  }
  type Practice = { kind: "read" | "mem" | "pray"; p: NonNullable<Pair>; high: boolean; earns: boolean };
  /** What brings one practice to `share` of the period before. */
  function nextShare(e: Practice, share: number): string {
    if (e.kind === "read") return nextRead(e.p.before * share - e.p.spared);
    if (e.kind === "mem") return nextDays("Kept", mem?.kept ?? 0, mem?.days ?? 1, e.p.before * share);
    return nextDays("Pray", pray?.prayedDays ?? 0, pray?.days ?? 1, e.p.before * share);
  }
  /** What puts one practice ahead: over its bar, or 10% up, whichever is nearer. */
  function nextAhead(e: Practice): string {
    if (e.kind === "read") return readUpTo(Math.min(YEAR_WORDS_A_DAY, e.p.before * BEAT + 1));
    if (e.kind === "mem") return mem && !memKept ? nextDays("Kept", mem.kept, mem.days, HOLD) : t("explore.paceNextAdd");
    return nextDays("Pray", pray?.prayedDays ?? 0, pray?.days ?? 1, HOLD);
  }
  /** Gold takes two of the three: what to take up beside the one kept. */
  const nextBesides = (kind: Practice["kind"]): string =>
    t(kind === "read" ? "explore.paceNextBesidesRead" : kind === "mem" ? "explore.paceNextBesidesMem" : "explore.paceNextBesidesPray");
  type Standing = { id: "none" | "empty" | "low" | "most" | "steady" | "ahead" | "best"; label: string; next: string; read: number; mem: number; pray: number };
  const standing = $derived.by((): Standing => {
    const known = (
      [
        { kind: "read", p: wordsPair, high: perYear >= 1, earns: true },
        { kind: "mem", p: keptPair, high: memHigh, earns: true },
        { kind: "pray", p: prayPair, high: prayHigh, earns: false },
      ] as (Omit<Practice, "p"> & { p: Pair })[]
    ).filter((e) => e.p !== null) as Practice[];
    // What holds a practice over its bar is said in its own terms, as whole
    // sentences: the pace in Bibles a year, the verses kept up. They are also
    // why the mark shines.
    const why: string[] = [];
    if (perYear >= 1) why.push(plural("explore.pacePerYear.one", "explore.pacePerYear.other", perYear, { n: nf.format(perYear) }));
    if (memHigh) why.push(memTier > 0 ? t("explore.paceMemDeck", { n: nf.format(memKnown) }) : t("explore.paceMemAdding"));
    const quiet = { read: 0, mem: 0, pray: 0 };
    const lit = { read: readTier, mem: memTier, pray: prayTier };
    // What the mark says when it shines: the bars above, and prayer's glints.
    // Prayer's sentence is not in `why`, which also decides the tick where
    // there is no earlier period: prayer does not earn that alone.
    const shine = prayTier > 0 ? [...why, t("explore.pacePrayHeld", { n: nf.format(prayWindows.find((x) => x.id === PRAY_SPANS[prayTier - 1])!.days) })] : why;
    // No earlier period — all time, or a window the reader's time with the
    // app does not cover. A practice over its bar is still worth the tick and
    // its shine there: all time is the window a faithful reader looks at, and
    // it showed them a dotted ring.
    if (known.length === 0) {
      if (why.length > 0) return { id: "steady", label: shine.join(". ") + ".", next: nextShine(), ...lit };
      return { id: "none", label: t("explore.paceNoBefore"), next: readUpTo(YEAR_WORDS_A_DAY), ...quiet };
    }
    const n = nf.format(known[0].p.days);
    const all = known.filter((e) => e.p.now > 0 || e.p.before > 0);
    if (all.every((e) => e.p.now === 0)) return { id: "empty", label: t("explore.paceEmpty"), next: "", ...quiet };
    // Under the tick, the next level is the weakest practice's to reach.
    const under = all.filter((e) => !e.high).sort((a, b) => a.p.spared / a.p.before - b.p.spared / b.p.before);
    const weak = under[0];
    if (weak && weak.p.spared < weak.p.before * HALF) return { id: "low", label: t("explore.paceLow", { n }), next: nextShare(weak, HALF), ...quiet };
    if (weak && weak.p.spared < weak.p.before * HOLD) return { id: "most", label: t("explore.paceMost", { n }), next: nextShare(weak, HOLD), ...quiet };
    const grew = (e: Practice) => e.p.now > e.p.before * BEAT;
    const ahead = all.filter((e) => grew(e) || (e.high && e.earns && e.p.spared >= e.p.before * HOLD));
    const best = all.length > 1 && ahead.length > 0 && all.every((e) => e.high || ahead.includes(e));
    let id: Standing["id"] = "steady";
    let label = t("explore.paceSteady", { n });
    if (best) id = "best";
    else if (ahead.length > 0) id = "ahead";
    if (all.length > 1 && all.every(grew)) label = t("explore.paceAheadAll", { n });
    else if (all.some(grew)) label = t("explore.paceAhead", { n });
    if (shine.length > 0) label = [label, ...shine].join(". ") + ".";
    // Past the tick: the star takes one practice ahead, reading first; gold
    // takes a second practice and none short; after gold, the next glint.
    let next = "";
    if (id === "best") next = nextShine();
    else if (id === "ahead") {
      const short = all.find((e) => !e.high && !ahead.includes(e));
      next = all.length < 2 ? nextBesides(all[0].kind) : short ? nextAhead(short) : nextShine();
    } else {
      const earner = all.find((e) => e.earns);
      next = earner ? nextAhead(earner) : nextBesides("pray");
    }
    return { id, label, next, ...lit };
  });

  // The last 7 days of each practice, oldest first and today last, as the
  // core reports them: 1 done, 0 not, and for memorization 2 — no review was
  // owed. A rate cannot tell seven chapters on one day from one a day.
  //
  // One block for all three, under its own heading and the weekdays' letters,
  // and not a strip under each column: unlabelled there, the dots read as part
  // of whichever window was picked (maintainer, 2026-12-02).
  const week = $derived(
    [
      { id: "reading", name: "explore.paceReading", days: (booksQ?.pace?.recent ?? []) as number[] },
      { id: "memory", name: "explore.paceMemory", days: (memQ?.recent ?? []) as number[] },
      { id: "prayer", name: "explore.pacePrayer", days: (prayQ?.recent ?? []) as number[] },
    ].filter((r) => r.days.length > 0),
  );
  /** The weekday letter over each dot, oldest first and today last. */
  const weekLetters = $derived.by(() => {
    void dayStamp();
    const n = week[0]?.days.length ?? 0;
    const now = new Date();
    const fmt = new Intl.DateTimeFormat(dateLocale(), { weekday: "narrow" });
    return Array.from({ length: n }, (_, i) => fmt.format(new Date(now.getFullYear(), now.getMonth(), now.getDate() - (n - 1 - i))));
  });
  /** A rate's line: singular when the figure SHOWN is 1 ("1 chapter a day"). */
  function rate(one: string, other: string, n: number, f: Intl.NumberFormat): string {
    const shown = f.format(n);
    return t(shown === f.format(1) ? one : other, { n: shown });
  }
  const nf0 = $derived(new Intl.NumberFormat(lang(), { maximumFractionDigits: 0 }));
  const nf1 = $derived(new Intl.NumberFormat(lang(), { maximumFractionDigits: 1 }));

  // The lifetime counter: how many times this reader has been through the whole
  // Bible. `bibleReads` is what they had read BEFORE the map's own count, asked
  // once and added to every part alike; everything after is the map's. -1 is
  // "never said", deliberately not 0: a reader who answers "none" has told us
  // something and must not be asked again.
  const base = $derived(Number(s.config.bibleReads ?? -1));
  const readsSet = $derived(base >= 0);
  const reads = $derived(Math.max(0, base) + Number(bible?.reads ?? 0));

  async function setReads(): Promise<void> {
    // Asked once; no edit path afterwards, on purpose.
    if (readsSet) return;
    const n = await s.askNumber(t("explore.readsAsk"));
    if (n === null) return;
    // The answer is the whole count today, so whatever the map has already
    // counted is part of it, not added on top.
    s.config.bibleReads = Math.max(0, n - Number(bible?.reads ?? 0));
    s.saveConfig();
  }

  // The parts, folded under the counter: a tap opens them. Remembered on this
  // device only — a per-viewer convenience, so a failure to store is harmless.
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
      // Private window or blocked storage: it simply starts closed next time.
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
  /** The concept study the reader is IN, for the band: the run behind
   *  `config.conceptStudy`, with its sweep count. Null outside the mode — a
   *  run merely on file is not in progress, it is on the Concept Study screen. */
  const activeStudy = $derived.by(() => {
    if (!s.inConceptStudy) return null;
    return (((plansQ?.running ?? []) as any[]).find((p) => p.id === s.conceptStudyId) as any) ?? null;
  });
  // The daily activities lead the page, side by side above everything
  // else (maintainer, 2026-11-27: Memorize was a card below the activity and
  // reading bands, off the first screen). Memorize carries what is due today.
  const lead = $derived([
    // One card for devotionals AND reading plans — they open the same screen.
    // A door rather than a shortcut into today's entry: that screen also offers
    // starting a second booklet and stopping this one.
    // A calendar page; a stack of cards.
    // `full` is what the door is called where there is room to say it: the
    // short name fits two across on a phone, the full one is its tooltip and
    // what a screen reader hears.
    {
      id: "plans",
      name: "explore.plansShort",
      full: "explore.plans",
      icon: "M5 6h14v13H5zM5 10h14M9 4v4M15 4v4",
      // Plans and devotionals with something to read today.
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
    // Tags and notes sit beside them (maintainer, 2026-12-06): what a reader
    // makes while reading, a tap from the top of the page and not cards below
    // the activity. Each counts what is in it. A luggage tag; a written page.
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

  // The library tools, each with the count of what is IN it.
  const cards = $derived([
    // Its own door, not a section of Plans (maintainer, 2026-10-29): a sweep for
    // a theme is a study activity in its own right, with its own reader mode.
    { id: "conceptStudy", count: null as number | null, go: openConceptStudy },
    {
      id: "threads",
      count: ((s.qStale("threads")?.threads ?? []) as any[]).length,
      go: () => (s.panel = { kind: "threads" }),
    },
    // The sermon editor: a thread written top to bottom as headings, points
    // and passages. Counts the threads that have that shape.
    {
      id: "sermons",
      count: ((s.qStale("threads")?.threads ?? []) as any[]).filter((t) => (t.outline?.length ?? 0) > 0).length,
      go: () => s.openSermons("explore"),
    },
    // A door for the same reason: the weave library and its suggested-review
    // queue are two views of one collection. The band above still surfaces the
    // pending review count directly.
    {
      id: "weaves",
      count: ((s.qStale("weaves")?.weaves ?? []) as any[]).length,
      go: () => (s.screen = "weaves"),
    },
  ]);

  // The maps live under ONE card, which is a door onto shell/VizScreen.svelte
  // rather than something that unfolds in place: a destination replaces what
  // came before.
</script>

<!-- The mark beside a reading rate. Drawn in CSS and empty of text, so the
     line still reads as its number alone; what it means is in its label, and
     a tap says it, since a phone has no hover. -->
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
        <!-- `ex-card` is the door's name to the tests; the look is `.lead`'s. -->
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

    <!-- Where the reader stands, next: activity, then the projected finish,
         then times through the Bible (maintainer, 2026-11-21). One card style
         for all three. What is in flight today comes after. -->
    <section class="band" aria-label={t("explore.pace")}>
      {#if !showReal}
        <!-- A placeholder of the same shape, not a spinner: the band's job is to
             hold its own height. Hidden from assistive tech; nothing to read. -->
        <div class="skeleton" aria-hidden="true">
          <div class="coverage ghost"></div>
          <div class="reads ghost"></div>
        </div>
      {:else}
        <div class="settled">
            <!-- Reading and memorization over one set of windows. Its own
                 block, not inside the coverage button: a chip row cannot sit
                 inside a button. Chapters read through only, as the map counts. -->
            <div class="card pace" data-surface="pace">
              <!-- The title and the mark on one line, the chips on the next,
                   the practices always in the same places: nothing on the
                   card moves when a chip is picked or the mark comes and goes
                   (it did all three; maintainer, 2026-12-02). -->
              <div class="pace-head">
                <span class="card-title">{t("explore.pace")}</span>
                <!-- One mark of seven, always there: a ring that fills as
                     the window catches up with the period before, then a
                     tick, then a star. A tap says what it means and does
                     nothing else. -->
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
                    <!-- Glints around the ring, clear of it: reading's on the
                         right, memorization's on the left, prayer's
                         underneath. Not on the
                         diagonals, not mirrored and not one size: they read
                         as rote that way. -->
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
                  <!-- As reading: today is what was done today, a longer window
                       is a figure per day. The arrow is never for the number
                       of reviews: it is for the days they were kept up, which
                       on Today is whether today's are done. -->
                  {#if paceId === "day"}
                    <p class="pace-fact" data-fact="reviews">
                      {plural("explore.paceReviews.one", "explore.paceReviews.other", mem?.reviews ?? 0, { n: nf.format(mem?.reviews ?? 0) })}{@render arrow(keptTrend)}
                    </p>
                    <p class="pace-fact" data-fact="added">
                      {plural("explore.paceAdded.one", "explore.paceAdded.other", mem?.added ?? 0, { n: nf.format(mem?.added ?? 0) })}
                    </p>
                  {:else}
                    <!-- Two lines, as reading has: the days the reviews were
                         kept up, and verses added. Reviews a day is gone: it
                         drove nothing and fell as verses matured. -->
                    <p class="pace-fact" data-fact="kept">
                      {t((mem?.days ?? windowDays) === 1 ? "explore.paceKept.one" : "explore.paceKept.other", {
                        n: nf.format(mem?.kept ?? windowDays),
                        days: nf.format(mem?.days ?? windowDays),
                      })}{@render arrow(keptTrend)}
                    </p>
                    <!-- Verses added is a count for the window, with no arrow
                         and never a figure per day (maintainer, 2026-12-06):
                         "0.1 verses added a day" under a red triangle read as
                         a daily duty fallen short. Adding is not daily; the
                         reviews are, and they have the line above. -->
                    <p class="pace-fact" data-fact="added">
                      {plural("explore.paceAdded.one", "explore.paceAdded.other", mem?.added ?? 0, { n: nf.format(mem?.added ?? 0) })}
                    </p>
                  {/if}
                </div>
                {#if pray}
                  <!-- Only with a prayer list: without one there is no day to
                       count from. -->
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
                <!-- The last 7 days of each practice, whatever window is picked. -->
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
          <!-- The lifetime counter, beside the coverage bar: one says how far
               through this time you are, the other how many times there have
               been. Unset it is an invitation; set, a tap folds out the same
               count for each part of the Bible — inside the same card, under
               a rule, so the parts read as belonging to the count that opened
               them (they were a second box below it; maintainer, 2026-11-29).
               The bar itself opens the navigator, where the map lives. -->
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
                        <!-- A leaf part opens onto its books, each counted the same way. -->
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

    <!-- Only rows with something to say are drawn; with nothing running at all
         the band is one invitation rather than an empty box. -->
    <section class="band" aria-label={t("explore.inProgress")}>
      {#if !showReal}
        <div class="skeleton" aria-hidden="true">
          <div class="row ghost"></div>
        </div>
      {:else}
        <div class="settled">
          <!-- No row per plan or devotional (maintainer, 2026-12-08: three
               running plans were three rows here, on top of the Plans door).
               They are on the Plans screen; the door above counts the ones
               with something to read today. -->
          <!-- The sweep under way: a tap returns to the text, where the sweep
               happens. Its tag and chapter count are what the banner says. -->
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
          <!-- Last: a review queue is housekeeping, not what the reader came for. -->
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
  /* The band spans the width; the tools grid flows under it. */
  .band {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  /* The placeholder and the real thing are the same stack, so swapping one for
     the other moves nothing sideways. */
  .skeleton,
  .settled {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  /* A ghost is the row's own box with no content: same height, radius, rule. */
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
  /* The real content fades up rather than pushing: the placeholder it replaces
     was the same height. */
  .settled {
    animation: settle 0.18s ease-out both;
  }
  @keyframes settle {
    from { opacity: 0; }
    to { opacity: 1; }
  }
  /* Reduced motion: the content is simply there. The point was never the
     animation, it was not moving the page. */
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
    /* The band sits on the reader's own paper while the tool cards below sit on
       the chrome's, so the two halves are told apart by depth. */
    background: var(--paper, #fcf9f4);
  }
  .row:hover {
    border-color: var(--gold, #9e7d38);
  }
  /* The plan's own glyph in its own hue, gold by default — the same mark the
     nav-strip chip wears, so the row and the chip read as one plan. */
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
  /* The count, and the fold for each part's count under it. */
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
  /* Both forms are tap targets now: 44px is the floor the rest of the chrome
     keeps (e2e/touch-targets.spec.ts), restated because the band's other cards
     set `min-height: auto`. */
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
  /* The count and its parts are ONE card: the frame is the card's, the count
     is its heading row and the parts hang under a rule. */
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
  /* Each part as a row: name, count, and the way into the next time through.
     Testaments at the margin, their parts set in under them. */
  .sections {
    list-style: none;
    margin: 0 14px;
    padding: 4px 0 6px;
    border-top: 1px solid var(--rule, #d8cba8);
  }
  .section {
    padding: 7px 0;
  }
  /* The row proper: name, count, and the way into the next time through. A
     leaf part's row is a button (it opens the books) and must look like the
     static rows beside it — same grid, no button chrome. */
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
    /* The map's two colours, but the track must read as empty when it is: at 22%
       the unread gold looked like a full bar. Faint ground plus a hairline, so
       the track still has an edge where the fill has not reached. */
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
  /* The activity block: a title and its window chips, then reading and
     memorization side by side. The band's one card: paper, rule, 12/14. */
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
  /* The band heading's own type, so a card's title and a band's read alike. */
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
  /* As many columns as the card's width holds, decided by the width alone,
     so the practices never change places when the figures change length. */
  .pace-cols {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(13em, 1fr));
    gap: 10px 24px;
    align-content: start;
  }
  /* The figures, then the last 7 days. Stacked on a phone, where the days
     run the card's width; side by side from 44em, where stacked they left
     the right half of the card empty (maintainer, 2026-12-08). The card's own
     width decides, not the window's: the card is narrower beside a panel. */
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
  /* One line, and as tall with the mark as without it. */
  .pace-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    min-height: calc(24px * var(--uiScale, 1));
  }
  /* The card's mark, one of seven: a ring in the faded ink that fills in the
     arrows' green, a tick in that green, then a star in silver and in gold. No level is
     drawn as a warning. */
  /* A 44px tap target that takes a line's height in the heading, as the
     arrows do, and sits flush with the card's edge. */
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
  /* The shine: glints clear of the ring, reading's in the palette's sky,
     memorization's in its violet and prayer's in its rose — neither the tick's green nor the star's
     gold. */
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
  /* The glints shimmer, and more the higher the tier: slow and faint at the
     first, quicker and deeper at each one after, swelling from the third.
     Each glint is out of step with the next. Still for a reader who asks for
     less motion. */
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
    /* The top tier of either: the ring runs through the palette's six
       colours and its gold, and that side's glints run half a turn behind
       it. Every one of them is text-grade on this paper, so the ring never
       fades out. The tick or the star inside keeps its own colour, which is
       what tells the three top marks apart. */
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
  /* Five equal chips across the card. */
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
  /* Every line the same height, arrow or none: the arrow's tap area is
     centred inside the line and never taller than it. */
  .pace-line,
  .pace-fact {
    margin: 0;
    display: flex;
    align-items: center;
    min-height: calc(24px * var(--uiScale, 1));
    font-size: calc(15px * var(--uiScale, 1));
    color: var(--ink, #211f1a);
  }
  /* Against the period before, always one of four: a triangle in the
     palette's green for above or its red for below, which every theme holds
     to body-text contrast, a dash for level and three dots when there is no
     earlier period. */
  /* The app's 44px tap floor applies to the mark (app.css). Its negative
     margin gives the extra height back, so the line it sits in stays a line. */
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
  /* The last 7 days: a name, then a dot under each weekday's letter. A filled
     dot for a day done, a ring for a day not, a small faint one for a day that
     asked for nothing. The review log's colours. */
  .week {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-top: 10px;
    border-top: 1px solid color-mix(in srgb, var(--rule, #d8cba8) 55%, transparent);
  }
  .week-grid {
    display: grid;
    /* A day's column grows with the card up to 4em, so the block spans a
       phone's width and does not sprawl on a desktop's. */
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
  /* The forecast under the bar: the date in ink, its basis quieter. */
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
  /* Four doors: two by two on a phone, four across where there is room, and
     never three and one. One short line each — an icon, a name and a count —
     in the in-progress rows' own look. No chevron: on a phone it cost
     "Memorize" its last four letters. */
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
    /* The tap floor must not squash the text: app.css's `min-height: 44px`
       REPLACES the automatic minimum size, so the grid sized these rows below
       their two-line descriptions and the second line spilled under the border.
       `auto` restores the content-driven minimum; the floor is still met by
       geometry (a 17px line + 32px padding is 56px). */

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
  /* Absent at zero rather than shown as "0". */
  .ex-count {
    /* The cards are on screen from the first frame; only the counts wait on a
       query, so they fade in. Inline, so nothing moves when they land. */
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
  /* The one card that opens a page rather than a panel; the chevron says so. */
  .ex-chevron {
    color: var(--gold, #9e7d38);
    font-size: calc(13px * var(--uiScale, 1));
  }
</style>
