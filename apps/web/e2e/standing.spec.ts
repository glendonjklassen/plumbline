import { expect, test } from "@playwright/test";
import {
  YEAR_WORDS_A_DAY,
  standingOf,
  type MemWindow,
  type PrayWindow,
  type ReadWindow,
  type Standing,
} from "../src/shell/standing";

// The Activity card's "for the next badge" figure, on numbers alone: no page
// is opened. The card said "1 more word today for the next badge" to a reader
// over the Bible-in-a-year pace but under their earlier period, and went on
// saying it whatever they read (maintainer, 2026-12-12): the target was the
// yearly pace, which they had passed, so the distance was negative and the
// message's floor of 1 was all that was left.
//
// Why these can fail against that bug (reasoned, not mutation-tested, per the
// repo's testing rules): the first test is that reader exactly — 5,000 words a
// day before, 2,500 today. The old target was min(2162, 5000 × 1.1 + 1) − 2500,
// which is negative, so it answered 1 where 2,000 is asked for here. The sweep
// then holds every reading figure to its word: read what it says, and either
// the card stands higher or it has stopped asking for reading. A figure of 1
// that changes nothing fails it at once.

const day = (words: number, prevWords: number): ReadWindow => ({ id: "day", days: 1, words, prevDays: 7, prevWords });

/** Higher is a better mark: the level, then practices ahead, then glints. */
const RANK = ["none", "empty", "low", "most", "steady", "ahead", "best"];
const rank = (s: Standing): number => RANK.indexOf(s.id) * 1000 + s.ahead * 100 + s.read * 10 + s.mem;

test("a reader over the yearly pace is told what holding the earlier period takes", () => {
  // 35,000 words in the 7 days before: 5,000 a day. Today 2,500, over the bar.
  const s = standingOf("day", [day(2500, 35000)], [], [], 0);
  expect(s.id).toBe("steady");
  // 90% of 5,000 is 4,500.
  expect(s.next).toEqual({ kind: "read", words: 2000, today: true });
  const after = standingOf("day", [day(4500, 35000)], [], [], 0);
  expect(after.id).toBe("ahead");
});

test("under the yearly pace the next badge is the pace or 10% up, whichever is nearer", () => {
  // 1,000 a day before, 1,000 today: 10% up is 1,101, nearer than 2,162.
  expect(standingOf("day", [day(1000, 7000)], [], [], 0).next).toEqual({ kind: "read", words: 101, today: true });
  // 2,100 a day before, 2,100 today: the pace is 62 off, 10% up is 211.
  expect(standingOf("day", [day(2100, 14700)], [], [], 0).next).toEqual({ kind: "read", words: 62, today: true });
});

test("past the star the next badge is the next time a year through the Bible", () => {
  const s = standingOf("day", [day(3000, 7000)], [], [], 0);
  expect(s.id).toBe("ahead");
  expect(s.read).toBe(1);
  // Only reading is kept, so gold asks for a second practice.
  expect(s.next).toEqual({ kind: "besides", have: "read" });
  // With no earlier period the next glint is asked for directly.
  const all: ReadWindow = { id: "all", days: 10, words: 30000, prevDays: 0, prevWords: 0 };
  expect(standingOf("all", [all], [], [], 0).next).toEqual({ kind: "read", words: 2 * YEAR_WORDS_A_DAY - 3000, today: false });
});

/** A small seeded generator (mulberry32), so a failure names its case. */
function seeded(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let x = Math.imul(a ^ (a >>> 15), 1 | a);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
}

type Case = { paceId: string; reads: ReadWindow[]; mems: MemWindow[]; prays: PrayWindow[]; known: number };

function randomCase(r: () => number): Case {
  const int = (n: number) => Math.floor(r() * n);
  const paceId = ["day", "week", "month", "year"][int(4)];
  const days = { day: 1, week: 7, month: 30, year: 365 }[paceId]!;
  // Today is measured against 7 days; an earlier period is missing one time in six.
  const prevDays = int(6) === 0 ? 0 : paceId === "day" ? 7 : days;
  // Words a day from nothing to six times through the Bible a year.
  const words = () => (int(5) === 0 ? 0 : int(13000));
  const todayWords = words();
  const reads: ReadWindow[] = [{ id: "day", days: 1, words: todayWords, prevDays: paceId === "day" ? prevDays : 7, prevWords: words() * 7 }];
  if (paceId !== "day") reads.push({ id: paceId, days, words: todayWords + words() * (days - 1), prevDays, prevWords: words() * prevDays });
  const mems: MemWindow[] = [];
  const prays: PrayWindow[] = [];
  if (int(2) === 0) {
    const today = int(2);
    mems.push({ id: "day", days: 1, keptOf: 1, kept: today, prevDays: paceId === "day" ? prevDays : 7, prevKept: int(8), added: int(2) });
    if (paceId !== "day") mems.push({ id: paceId, days, keptOf: days, kept: today + int(days), prevDays, prevKept: int(prevDays + 1), added: int(8) });
  }
  if (int(2) === 0) {
    const today = int(2);
    prays.push({ id: "day", days: 1, prayedDays: today, prevDays: paceId === "day" ? prevDays : 7, prevPrayedDays: int(8) });
    if (paceId !== "day") prays.push({ id: paceId, days, prayedDays: today + int(days), prevDays, prevPrayedDays: int(prevDays + 1) });
  }
  return { paceId, reads, mems, prays, known: int(3) === 0 ? int(600) : 0 };
}

const stand = (c: Case): Standing => standingOf(c.paceId, c.reads, c.mems, c.prays, c.known);

/** The case after reading `words` more: today, or a day across the window.
 *  "A day" is a rate, so it is added to the days before today, which is what
 *  both of the window's figures (with today and without it) rise by. */
function afterReading(c: Case, words: number, today: boolean): Case {
  const reads = c.reads.map((w) => {
    if (today) return { ...w, words: w.words + words };
    return w.id === c.paceId ? { ...w, words: w.words + words * w.days } : w;
  });
  return { ...c, reads };
}

test("reading what the card asks for moves the card, in every case", () => {
  const r = seeded(20261212);
  let asked = 0;
  for (let i = 0; i < 6000; i++) {
    const c = randomCase(r);
    const before = stand(c);
    const next = before.next;
    if (next?.kind === "kept" || next?.kind === "pray") {
      expect(Number.isInteger(next.days) && next.days >= 1, JSON.stringify(c)).toBe(true);
    }
    if (next?.kind !== "read") continue;
    asked++;
    expect(Number.isInteger(next.words) && next.words >= 1, JSON.stringify(c)).toBe(true);
    expect(next.today, JSON.stringify(c)).toBe(c.paceId === "day");
    const after = stand(afterReading(c, next.words, next.today));
    // Higher, or the next thing asked for is no longer reading: with two
    // practices short the weakest is brought up first, then the other.
    const moved = rank(after) > rank(before) || after.next?.kind !== "read";
    expect(moved, `${JSON.stringify(c)} asked for ${next.words}, then ${JSON.stringify(after.next)}`).toBe(true);
    // And it asked for no more than it took: one word fewer does not do it,
    // wherever the figure is more than the least the message can say. Held
    // to Today only, where the figure is exact: across a window the figure
    // without today rises by a little more than the one with it.
    if (next.today && next.words > 1) {
      const short = stand(afterReading(c, next.words - 1, next.today));
      const early = rank(short) > rank(before) && short.id !== before.id;
      expect(early, `${JSON.stringify(c)} asked for ${next.words}, one fewer was enough`).toBe(false);
    }
  }
  // The sweep is only worth its name if reading is asked for often.
  expect(asked).toBeGreaterThan(1500);
});
