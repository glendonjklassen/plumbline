import { t } from "../lib/i18n.svelte";

export interface TodayChapter {
  book: string;
  chapter: number;
  display: string;
  read: boolean;
}

export interface TodayPlan {
  id: string;
  name: string;
  day: number;
  chapters: TodayChapter[];
  icon: string;
  color: string | null;
  doneToday: boolean;
}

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

export function firstUnread(plan: TodayPlan): TodayChapter | null {
  return plan.chapters.find((c) => !c.read) ?? plan.chapters[0] ?? null;
}

export function remaining(plan: TodayPlan): TodayChapter[] {
  const left = plan.chapters.filter((c) => !c.read);
  return left.length > 0 ? left : plan.chapters;
}
