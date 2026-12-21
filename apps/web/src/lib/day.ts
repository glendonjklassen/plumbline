import { dateLocale } from "./i18n.svelte";

export function dayDate(ymd: string): Date | null {
  const [y, m, d] = ymd.split("-").map(Number);
  return y && m && d ? new Date(y, m - 1, d) : null;
}

export function dayLabel(ymd: string, year = true): string {
  const date = dayDate(ymd);
  if (!date) return ymd;
  return date.toLocaleDateString(dateLocale(), { day: "numeric", month: "short", ...(year ? { year: "numeric" } : {}) });
}

export function daysBetween(from: string, to: string): number | null {
  const a = dayDate(from);
  const b = dayDate(to);
  return a && b ? Math.round((b.getTime() - a.getTime()) / 86_400_000) : null;
}
