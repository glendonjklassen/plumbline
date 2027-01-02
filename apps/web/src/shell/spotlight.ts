import { Session } from "../state/session.svelte";
import { dayStamp } from "../engine/StudyEngine";
import { install, installHintSeen, promptInstall } from "./installHint.svelte";

export interface SpotlightState {
  week: string;
  id: string;
  done: boolean;
  count?: number;
  last?: string;
}

export type Demo = "word" | "menu";

type Signal = (s: Session) => boolean | null;

export interface Feature {
  id: string;
  used?: Signal;
  go: (s: Session) => void;
  actions?: readonly { id: string; label: string; run: (s: Session) => void; when?: () => boolean }[];
  where?: () => string;
  done?: () => void;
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
  return cards == null ? null : cards.length > 1 || cards.some((c) => c.reps > 0);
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

export const BASICS: Feature = {
  id: "wordStudy",
  go: (s) => s.goRead(),
  actions: [
    { id: "word", label: "spotlight.showWord", run: (s) => s.showDemo("word") },
    { id: "menu", label: "spotlight.showMenu", run: (s) => s.showDemo("menu") },
  ],
};

export const INSTALL: Feature = {
  id: "install",
  go: () => undefined,
  where: () => `spotlight.install.${install.kind ?? "ios"}`,
  done: installHintSeen,
  actions: [
    { id: "install", label: "spotlight.installNow", when: () => install.kind === "prompt", run: () => void promptInstall() },
  ],
};

export const FEATURES: Feature[] = [
  {
    id: "textSize",
    go: (s) => {
      s.settingsPage = "appearance";
      s.showSettings = true;
    },
  },
  {
    id: "search",
    go: (s) => {
      s.searchScope = "all";
      s.searchMatch = Session.DEFAULT_SEARCH_MATCH;
      s.screen = "search";
    },
  },
  { id: "notes", used: hasNotes, go: notesBrowser },
  { id: "plans", used: hasPlans, go: (s) => (s.screen = "plans") },
  {
    id: "memorize",
    used: hasCards,
    go: (s) => {
      s.screen = "memorize";
      s.memorize = { view: "hub" };
    },
  },
  {
    id: "originals",
    used: (s) => s.rowsOn,
    go: (s) => {
      s.settingsPage = "reading";
      s.showSettings = true;
    },
  },
  { id: "tags", used: hasOwnTags, go: (s) => (s.screen = "tags") },
  { id: "backup", go: (s) => (s.showBackup = true) },
  { id: "readingMap", go: (s) => (s.bookNavFor = s.activePane) },
  { id: "history", go: (s) => (s.showHistory = true) },
  { id: "continuousScroll", used: (s) => s.config.continuousScroll === true, go: (s) => (s.showSettings = true) },
  { id: "panes", go: (s) => s.goRead() },
  { id: "threads", used: hasOwnThreads, go: threads },
  { id: "weaves", used: hasOwnWeaves, go: (s) => (s.screen = "weaves") },
  { id: "conceptStudy", used: hasConceptStudy, go: (s) => (s.screen = "conceptStudy") },
  { id: "share", go: (s) => (s.screen = "share") },
  { id: "present", go: (s) => (s.screen = "share") },
  { id: "sermons", used: hasOwnSermons, go: (s) => s.openSermons("explore") },
  { id: "hymnal", go: (s) => (s.screen = "hymnal") },
  { id: "hideTopBar", used: (s) => s.topBarHidden, go: (s) => (s.showSettings = true) },
  { id: "modernized", used: overlayOnOrAbsent, go: (s) => (s.showSettings = true) },
  { id: "offline", go: (s) => (s.showSettings = true) },
];

export const FEATURE_BY_ID: Record<string, Feature> = Object.fromEntries([BASICS, INSTALL, ...FEATURES].map((f) => [f.id, f]));

const BASICS_EVERY = 4;
const PACE: readonly { before: number; days: number }[] = [
  { before: 7, days: 1 },
  { before: 11, days: 3 },
];
const SETTLED_DAYS = 7;
const SETTLED_COUNT = 12;

function shownSoFar(spot: SpotlightState | null): number {
  return spot ? (spot.count ?? SETTLED_COUNT) : 0;
}

function daysAfter(day: string, n: number): string {
  const [y, m, d] = day.split("-").map(Number);
  const t = new Date(y, m - 1, d + n);
  const p = (v: number) => String(v).padStart(2, "0");
  return `${t.getFullYear()}-${p(t.getMonth() + 1)}-${p(t.getDate())}`;
}

export function tipDue(spot: SpotlightState | null, today: string): boolean {
  if (!spot || today < spot.week) return true;
  const count = shownSoFar(spot);
  const days = PACE.find((p) => count < p.before)?.days ?? SETTLED_DAYS;
  return today >= daysAfter(spot.week, days);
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

export function nextTip(spot: SpotlightState | null, today: string, s: Session): SpotlightState | null {
  const count = shownSoFar(spot);
  const last = spot?.last || (spot && spot.id !== BASICS.id ? spot.id : "");
  if (count % BASICS_EVERY === 0) return { week: today, id: BASICS.id, done: false, count: count + 1, last };
  const id = nextFeature(last || null, s);
  return id == null ? null : { week: today, id, done: false, count: count + 1, last: id };
}
