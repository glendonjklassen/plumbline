import { Session } from "../state/session.svelte";
import { dayStamp } from "../engine/StudyEngine";

export interface SpotlightState {
  week: string;
  id: string;
  done: boolean;
}

type Signal = (s: Session) => boolean | null;

export interface Feature {
  id: string;
  used?: Signal;
  go: (s: Session) => void;
}

function after(stamp: unknown, since: string): boolean {
  return typeof stamp === "string" && stamp.slice(0, 10) > since;
}

function sinceOf(s: Session): string | null {
  const q = s.q("readingBooks", dayStamp());
  return q == null ? null : String(q.since ?? "");
}

const hasOwnTags: Signal = (s) => {
  const since = sinceOf(s);
  const tags = s.q("tags")?.tags ?? null;
  if (since == null || tags == null) return null;
  return tags.some((t) => after(t.created, since) || (t.members ?? []).some((m) => after(m.added, since)));
};
const ownThreads = (s: Session) => {
  const since = sinceOf(s);
  const threads = s.q("threads")?.threads ?? null;
  if (since == null || threads == null) return null;
  return threads.filter((t) => after(t.created, since));
};
const hasOwnThreads: Signal = (s) => ownThreads(s)?.some(() => true) ?? null;
const hasOwnSermons: Signal = (s) => ownThreads(s)?.some((t) => (t.outline?.length ?? 0) > 0) ?? null;
const hasOwnWeaves: Signal = (s) => {
  const since = sinceOf(s);
  const weaves = s.q("weaves")?.weaves ?? null;
  if (since == null || weaves == null) return null;
  return weaves.some((w) => after(w.created, since));
};
const hasNotes: Signal = (s) => {
  const notes = s.q("userNotes")?.notes ?? null;
  return notes == null ? null : notes.length > 0;
};
const hasConceptStudy: Signal = (s) => {
  const running = s.q("plans", "")?.running ?? null;
  return running == null ? null : running.some((p) => p.kind === "conceptStudy");
};
const hasPlans: Signal = (s) => {
  const running = s.q("plans", "")?.running ?? null;
  const dev = s.devotionals();
  if (running == null || dev == null) return null;
  return running.some((p) => p.kind !== "conceptStudy") || ((dev.running ?? [])).length > 0;
};
const hasCards: Signal = (s) => {
  const cards = s.q("memoryCoverage", dayStamp())?.cards ?? null;
  return cards == null ? null : cards.length > 0;
};
const overlayOnOrAbsent: Signal = (s) => !s.akjvAvailable || !!s.config.akjvOverlay;

const notesBrowser = (s: Session): void => {
  s.screen = "explore";
  s.panel = { kind: "notesBrowser" };
};
const threads = (s: Session): void => {
  s.screen = "explore";
  s.panel = { kind: "threads" };
};

export const FEATURES: Feature[] = [
  { id: "wordStudy", go: (s) => s.goRead() },
  {
    id: "search",
    go: (s) => {
      s.searchScope = "all";
      s.searchMatch = Session.DEFAULT_SEARCH_MATCH;
      s.screen = "search";
    },
  },
  { id: "notes", used: hasNotes, go: notesBrowser },
  { id: "tags", used: hasOwnTags, go: (s) => (s.screen = "tags") },
  { id: "threads", used: hasOwnThreads, go: threads },
  { id: "sermons", used: hasOwnSermons, go: (s) => s.openSermons("explore") },
  { id: "weaves", used: hasOwnWeaves, go: (s) => (s.screen = "weaves") },
  { id: "conceptStudy", used: hasConceptStudy, go: (s) => (s.screen = "conceptStudy") },
  {
    id: "memorize",
    used: hasCards,
    go: (s) => {
      s.screen = "memorize";
      s.memorize = { view: "hub" };
    },
  },
  { id: "plans", used: hasPlans, go: (s) => (s.screen = "plans") },
  { id: "readingMap", go: (s) => (s.bookNavFor = s.activePane) },
  { id: "continuousScroll", used: (s) => s.config.continuousScroll === true, go: (s) => (s.showSettings = true) },
  { id: "hideTopBar", used: (s) => s.topBarHidden, go: (s) => (s.showSettings = true) },
  { id: "panes", go: (s) => s.goRead() },
  { id: "present", go: (s) => (s.screen = "share") },
  { id: "share", go: (s) => (s.screen = "share") },
  { id: "hymnal", go: (s) => (s.screen = "hymnal") },
  { id: "backup", go: (s) => (s.showBackup = true) },
  { id: "modernized", used: overlayOnOrAbsent, go: (s) => (s.showSettings = true) },
  { id: "offline", go: (s) => (s.showSettings = true) },
  { id: "history", go: (s) => (s.showHistory = true) },
];

export const FEATURE_BY_ID: Record<string, Feature> = Object.fromEntries(FEATURES.map((f) => [f.id, f]));

export function weekKey(d: Date = new Date()): string {
  const t = new Date(d.getFullYear(), d.getMonth(), d.getDate());
  t.setDate(t.getDate() - ((t.getDay() + 6) % 7));
  const p = (n: number) => String(n).padStart(2, "0");
  return `${t.getFullYear()}-${p(t.getMonth() + 1)}-${p(t.getDate())}`;
}

export function nextFeature(prevId: string | null, s: Session): string | null {
  const start = prevId ? FEATURES.findIndex((f) => f.id === prevId) + 1 : 0;
  for (let k = 0; k < FEATURES.length; k++) {
    const f = FEATURES[(start + k) % FEATURES.length];
    const used = f.used ? f.used(s) : false;
    if (used === null) return null;
    if (!used) return f.id;
  }
  return FEATURES[start % FEATURES.length].id;
}
