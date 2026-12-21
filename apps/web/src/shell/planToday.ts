// The "today" view of the running schedule plans, shared by the two surfaces
// decision #5 puts in the reader's way: the nav-strip chip (PlanChip.svelte)
// and the passage navigator's today card (BookNav.svelte). Both read the same
// plans wire object (`q("plans", "")`), so the shaping lives once, here.

import { t } from "../lib/i18n.svelte";

export interface TodayChapter {
  book: string;
  chapter: number;
  display: string;
  read: boolean;
}

export interface TodayPlan {
  id: string;
  /** The plan's display name: a custom plan's own, else the builtin catalogue's nameKey. */
  name: string;
  day: number;
  chapters: TodayChapter[];
  /** The icon it wears (a `plan::ICONS` token — the reader's pick, else the
   *  built-in's own, else the flag) and its colour token, null for the gold. */
  icon: string;
  color: string | null;
  /** A plan-day THIS plan had reached was finished today (even yesterday's
   *  leftovers) — the core's own stamp on the day, not a re-derivation from the
   *  reading store, so a chapter re-read today or a day read ahead for another
   *  plan does not set it (2026-09-23). The nav-strip chip retires on it for the
   *  rest of the day (2026-09-07, restoring the 2026-08-12 rule after the
   *  2026-08-18 work-ahead interlude); the Study hub's band says so in words
   *  while its row keeps showing the NEXT portion, so working ahead stays
   *  possible from there. */
  doneToday: boolean;
}

/** Running schedules that still have a day to read, oldest-declared first.
 *  `today` is null once a plan is finished, so a finished plan simply drops
 *  out — and a PAUSED plan asks nothing anywhere, so it drops out here too.
 *  Concept studies never appear — they have no days. */
/** A plan's display name. A custom or renamed plan carries its name on the
 *  wire (the engine spells it in the reader's language); a built-in's is its
 *  catalogue key. */
export function planName(plans: any, p: any): string {
  if (typeof p.name === "string" && p.name) return p.name;
  const b = ((plans?.builtins ?? []) as any[]).find((x) => x.id === p.id);
  return b ? t(b.nameKey) : p.id;
}

export function todayPlans(plans: any): TodayPlan[] {
  const nameOf = (p: any): string => planName(plans, p);
  return ((plans?.running ?? []) as any[])
    .filter((p) => p.kind === "schedule" && p.today && !p.paused)
    .map((p) => ({
      id: p.id,
      name: nameOf(p),
      day: p.today.day,
      chapters: p.today.chapters,
      icon: typeof p.icon === "string" ? p.icon : "flag",
      color: typeof p.color === "string" ? p.color : null,
      doneToday: p.doneToday === true,
    }));
}

/** Today's chapters, ranges collapsed the way the spec writes them:
 *  `Gen 30, Gen 31` → "Gen 30–31"; a book change starts a new group. Built
 *  from the wire's `display` names so it is right in German too. */
export function chapterSpan(chapters: TodayChapter[]): string {
  const groups: string[] = [];
  let start: TodayChapter | null = null;
  let prev: TodayChapter | null = null;
  const flush = (): void => {
    if (!start || !prev) return;
    groups.push(start === prev ? start.display : `${start.display}–${prev.chapter}`);
  };
  for (const c of chapters) {
    if (prev && c.book === prev.book && c.chapter === prev.chapter + 1) {
      prev = c;
      continue;
    }
    flush();
    start = prev = c;
  }
  flush();
  return groups.join(" · ");
}

/** Where a tap on a plan's today goes: its first unread chapter, or the first
 *  chapter when everything shown is read (the day is about to roll over;
 *  going to its start is still the plan's text). */
export function firstUnread(plan: TodayPlan): TodayChapter | null {
  return plan.chapters.find((c) => !c.read) ?? plan.chapters[0] ?? null;
}

/** What is LEFT of today, for the chip's label — so a reader who finished
 *  Genesis 1 of a Gen 1–4 day sees "Gen 2–4" and knows the tap will take them
 *  to Genesis 2, rather than a label that never moves all evening (the
 *  maintainer's UAT call, 2026-08-11). Falls back to the whole day once every
 *  chapter is read, which is the moment the day is about to roll over. */
export function remaining(plan: TodayPlan): TodayChapter[] {
  const left = plan.chapters.filter((c) => !c.read);
  return left.length > 0 ? left : plan.chapters;
}
