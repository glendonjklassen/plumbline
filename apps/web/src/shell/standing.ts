// The Activity card's mark and what the next one takes, as plain arithmetic
// over the windows the core reports. No strings and no Svelte, so that
// `e2e/standing.spec.ts` can run it on numbers: it was inside the card, tested
// only by eye, and told a reader already over the reading bar "1 more word for
// the next badge" whatever they read (maintainer, 2026-12-12).
//
// The mark, from the lead figure of each practice — words read, days the
// reviews were kept up, days prayed — against the same earlier period. A
// practice counts once it has anything in either period. There is always a
// mark, one of seven, and it reads in one direction:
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

export const HOLD = 0.9;
export const HALF = 0.5;
export const BEAT = 1.1;
/** The Bible once in a year: about 789,000 words over 365 days. */
export const YEAR_WORDS_A_DAY = 2162;
/** Verses known at each of memorization's glints. */
export const MEM_TIERS = [50, 100, 250, 500];
/** Reading's glints, in times a year through the Bible. */
const READ_PACES = [1, 2, 3, 5];
/** Prayer's glints: 90% of the days of each of these windows, in order. */
export const PRAY_SPANS = ["week", "month", "year"];

type Window = { id: string; days: number; prevDays: number };
export type ReadWindow = Window & { words: number; prevWords: number };
/** `keptOf` is the days `kept` is out of: the window's days since the first
 *  verse was added, which the core works out. Never `days` for that: a day
 *  before memorization began is not a day the reviews were kept up. */
export type MemWindow = Window & { kept: number; keptOf: number; prevKept: number; added: number };
export type PrayWindow = Window & { prayedDays: number; prevPrayedDays: number };

/** A window's figure per day beside the earlier period's. `spared` is `now`
 *  with an unfinished today left out when that is the higher: seven days that
 *  end this morning are six days' reading over seven, and the card's mark must
 *  not go every morning for it. Null with no earlier period. */
export type Pair = { now: number; spared: number; before: number; days: number } | null;
export function pairOf<W extends Window>(windows: W[], paceId: string, total: (w: W) => number, before: (w: W) => number): Pair {
  const w = windows.find((x) => x.id === paceId);
  if (!w || !w.prevDays) return null;
  const now = total(w) / Math.max(1, w.days);
  const today = windows.find((x) => x.id === "day");
  const spared = today && w.days > 1 ? Math.max(now, (total(w) - total(today)) / (w.days - 1)) : now;
  return { now, spared, before: before(w) / w.prevDays, days: w.prevDays };
}

/** What the next level takes. `words` and `days` are whole and at least 1. */
export type Next =
  | { kind: "read"; words: number; today: boolean }
  | { kind: "kept" | "pray"; days: number }
  | { kind: "keptToday" | "prayToday" }
  | { kind: "verses"; n: number }
  | { kind: "add" }
  | { kind: "besides"; have: "read" | "mem" | "pray" }
  | null;

export type Standing = {
  id: "none" | "empty" | "low" | "most" | "steady" | "ahead" | "best";
  /** Days of the earlier period measured against; 0 with none. */
  days: number;
  /** How many practices grew on the earlier period: every one, some, none. */
  grew: "all" | "some" | "none";
  /** How many practices are ahead. */
  ahead: number;
  next: Next;
  /** Glints lit: reading's, memorization's, prayer's. */
  read: number;
  mem: number;
  pray: number;
  /** Times a year the window's reading goes through the Bible. */
  perYear: number;
  /** Memorization is over its bar, and by which glint (0: by adding). */
  memHigh: boolean;
  memTier: number;
  /** Prayer's glints, whichever window is picked. */
  prayTier: number;
};

type Practice = { kind: "read" | "mem" | "pray"; p: NonNullable<Pair>; high: boolean; earns: boolean };

export function standingOf(paceId: string, reads: ReadWindow[], mems: MemWindow[], prays: PrayWindow[], memKnown: number): Standing {
  const today = paceId === "day";
  const read = reads.find((w) => w.id === paceId) ?? null;
  const mem = mems.find((w) => w.id === paceId) ?? null;
  const pray = prays.find((w) => w.id === paceId) ?? null;
  const rate = read ? read.words / Math.max(1, read.days) : 0;

  const perYear = Math.floor(rate / YEAR_WORDS_A_DAY);
  // Reading on the right: a glint for each time a year up to three. The top,
  // five times a year, is the fourth.
  const readTier = perYear >= 5 ? 4 : Math.min(perYear, 3);
  // An unfinished today is left out when that is the better figure, as
  // reading's is (`pairOf`): a review owed this morning made six days of
  // seven, under the bar, until it was done, every day.
  const memDay = mems.find((w) => w.id === "day");
  const memKept =
    !!mem &&
    mem.keptOf > 0 &&
    (mem.kept >= mem.keptOf * HOLD || (mem.keptOf > 1 && !!memDay && mem.kept - memDay.kept >= (mem.keptOf - 1) * HOLD));
  const memTier = memKept ? MEM_TIERS.filter((n) => memKnown >= n).length : 0;
  const memHigh = memKept && (memTier > 0 || mem!.added * 7 >= mem!.days);
  const prayHigh = !!pray && pray.prayedDays >= pray.days * HOLD;
  let prayTier = 0;
  for (const id of PRAY_SPANS) {
    const w = prays.find((x) => x.id === id);
    if (!w || w.prayedDays < w.days * HOLD) break;
    prayTier++;
  }

  /** `words` more a day. Never asked for nothing: a caller with no distance
   *  left to cover has picked the wrong target, and "1 more word" would be
   *  said for ever. */
  const nextRead = (words: number): Next => ({ kind: "read", words: Math.max(1, Math.ceil(words)), today });
  /** Reading up to `to` words a day, from where the window stands. */
  const readUpTo = (to: number): Next => nextRead(to - rate);
  /** Reviews kept up, or prayer, on `share` of the window's days. */
  const nextDays = (kind: "kept" | "pray", have: number, days: number, share: number): Next =>
    today ? { kind: kind === "kept" ? "keptToday" : "prayToday" } : { kind, days: Math.max(1, Math.ceil(days * share - have)) };
  /** The next glint: reading's next pace, else memorization's next count. */
  const nextShine = (): Next => {
    const pace = READ_PACES.find((x) => x > perYear);
    if (pace) return readUpTo(pace * YEAR_WORDS_A_DAY);
    if (mem && !memKept) return nextDays("kept", mem.kept, mem.keptOf, HOLD);
    const tier = MEM_TIERS.find((x) => x > memKnown);
    return tier ? { kind: "verses", n: tier - memKnown } : null;
  };
  /** What brings one practice to `share` of the period before. Reading under
   *  its bar is never asked for more than the bar, which also lifts it: half
   *  of a heavy earlier period can be further off than the yearly pace. */
  const nextShare = (e: Practice, share: number): Next => {
    if (e.kind === "read") {
      const toShare = e.p.before * share - e.p.spared;
      return nextRead(e.high ? toShare : Math.min(toShare, YEAR_WORDS_A_DAY - rate));
    }
    if (e.kind === "mem") return nextDays("kept", mem?.kept ?? 0, mem?.keptOf ?? 1, e.p.before * share);
    return nextDays("pray", pray?.prayedDays ?? 0, pray?.days ?? 1, e.p.before * share);
  };
  /** What puts one practice ahead. Over its bar already, that is holding 90%
   *  of the period before. It was the bar itself for reading whatever the
   *  pace: a reader past it had a target behind them, so nothing to read, and
   *  the least the message can say is 1. Under the bar it is the bar or 10%
   *  up, whichever is nearer. */
  const nextAhead = (e: Practice): Next => {
    if (e.high) return nextShare(e, HOLD);
    // Growth is MORE than 10% up, so the first whole word past it; the bar is
    // reached, not passed.
    if (e.kind === "read") return nextRead(Math.min(YEAR_WORDS_A_DAY - rate, Math.floor(e.p.before * BEAT - rate) + 1));
    if (e.kind === "mem") return mem && !memKept ? nextDays("kept", mem.kept, mem.keptOf, HOLD) : { kind: "add" };
    return nextDays("pray", pray?.prayedDays ?? 0, pray?.days ?? 1, HOLD);
  };

  const tiers = { perYear, memHigh, memTier, prayTier };
  const quiet = { read: 0, mem: 0, pray: 0, ...tiers };
  const lit = { read: readTier, mem: memTier, pray: prayTier, ...tiers };
  const known = (
    [
      { kind: "read", p: pairOf(reads, paceId, (w) => w.words, (w) => w.prevWords), high: perYear >= 1, earns: true },
      { kind: "mem", p: pairOf(mems, paceId, (w) => w.kept ?? 0, (w) => w.prevKept ?? 0), high: memHigh, earns: true },
      { kind: "pray", p: pairOf(prays, paceId, (w) => w.prayedDays, (w) => w.prevPrayedDays), high: prayHigh, earns: false },
    ] as (Omit<Practice, "p"> & { p: Pair })[]
  ).filter((e) => e.p !== null) as Practice[];

  // No earlier period — all time, or a window the reader's time with the app
  // does not cover. A practice over its bar is still worth the tick and its
  // shine there: all time is the window a faithful reader looks at, and it
  // showed them a dotted ring. Prayer does not earn that alone.
  if (known.length === 0) {
    if (perYear >= 1 || memHigh) return { id: "steady", days: 0, grew: "none", ahead: 0, next: nextShine(), ...lit };
    return { id: "none", days: 0, grew: "none", ahead: 0, next: readUpTo(YEAR_WORDS_A_DAY), ...quiet };
  }
  const days = known[0].p.days;
  const all = known.filter((e) => e.p.now > 0 || e.p.before > 0);
  if (all.every((e) => e.p.now === 0)) return { id: "empty", days, grew: "none", ahead: 0, next: null, ...quiet };
  // Under the tick, the next level is the weakest practice's to reach.
  const under = all.filter((e) => !e.high).sort((a, b) => a.p.spared / a.p.before - b.p.spared / b.p.before);
  const weak = under[0];
  if (weak && weak.p.spared < weak.p.before * HALF) return { id: "low", days, grew: "none", ahead: 0, next: nextShare(weak, HALF), ...quiet };
  if (weak && weak.p.spared < weak.p.before * HOLD) return { id: "most", days, grew: "none", ahead: 0, next: nextShare(weak, HOLD), ...quiet };
  const grew = (e: Practice) => e.p.now > e.p.before * BEAT;
  const ahead = all.filter((e) => grew(e) || (e.high && e.earns && e.p.spared >= e.p.before * HOLD));
  const best = all.length > 1 && ahead.length > 0 && all.every((e) => e.high || ahead.includes(e));
  const id = best ? "best" : ahead.length > 0 ? "ahead" : "steady";
  // Past the tick: the star takes one practice ahead, reading first; gold
  // takes a second practice and none short; after gold, the next glint.
  let next: Next;
  if (id === "best") next = nextShine();
  else if (id === "ahead") {
    const short = all.find((e) => !e.high && !ahead.includes(e));
    next = all.length < 2 ? { kind: "besides", have: all[0].kind } : short ? nextAhead(short) : nextShine();
  } else {
    const earner = all.find((e) => e.earns);
    next = earner ? nextAhead(earner) : { kind: "besides", have: "pray" };
  }
  return { id, days, grew: all.length > 1 && all.every(grew) ? "all" : all.some(grew) ? "some" : "none", ahead: ahead.length, next, ...lit };
}
