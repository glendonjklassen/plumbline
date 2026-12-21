// The shell's shared state, over the engine worker: the engine lives in
// engine.worker.ts and never blocks this thread. Components keep synchronous
// `$derived` graphs by reading through `q()`, a reactive read-through cache — a
// miss returns null and fires the async fill; the reply bumps `cacheEpoch`,
// deriveds re-run, and the value is there. Panels tolerate a null block list, so
// "loading" is a frame or two of empty rather than a frozen UI.

import { backupReminderDue, restartBackupClock } from "../shell/backupReminder";
import { precacheShell } from "../engine/precache";
import { updateAvailable } from "../engine/update";
import { DEFAULT_FONT, FONT_CSS_FAMILY, FONT_FILES } from "../engine/fonts.generated";
import { EngineRpc, type BootInfo } from "../engine/worker-client";
import { dayStamp, localDay, nowStamp } from "../engine/StudyEngine";
import { fontStackFor, setReaderFont } from "../reader/measure";
import {
  cleanChurch,
  clockLabel,
  REF_SHAPE,
  shareBase,
  shareUrl,
  type Church,
  type SharePreset,
  type ShareTarget,
} from "../shell/church";
import { lang, t, readerFace } from "../lib/i18n.svelte";

export interface PaneState {
  book: string;
  chapter: number;
  /** Band verse — persists until this pane next navigates. */
  targetVerse: number | null;
  /** One-shot: scroll targetVerse into view once the fresh layout lands. */
  pendingScroll: boolean;
  scrollY: number;
  back: { book: string; chapter: number }[];
  fwd: { book: string; chapter: number }[];
  /** Deepest verse the reader has scrolled to in this chapter — the reading
   *  map's high-water mark (core::reading). Monotonic within a chapter: reading
   *  back up does not un-read anything. Reset on navigate. */
  reached?: number;
  /**
   * The text this pane reads, as a language code. Empty/absent = the reader's own
   * language, which is every pane until one is changed. Not the UI language:
   * German beside English without the interface moving. Persists per pane.
   */
  lang?: string;
  /** This pane's text is being fetched/opened (0..1 while downloading, or true
   *  for the open itself). The pane says so rather than going blank. */
  langLoading?: number | boolean;
  /** Why this pane could not read the language it was asked for. */
  langError?: string;
}

/** Descriptor of what the study surface is showing (sidebar or sheet). */
export type PanelView =
  // The views whose content is scripture carry the text language they were opened
  // from, so a word tapped in a German pane gives German study, and a concordance
  // opened from that study still lists German verses. Absent = the reader's text.
  | { kind: "wordStudy"; refKey: string; tokenIndex: number; lang?: string }
  // The word-usage card: opened from a tap with refKey+tokenIndex (the engine
  // resolves the word), or from a wusage: link with the word alone. `code` set =
  // the original-word lens (lusage: links). `scope` is a SearchScope token;
  // `page` counts from 0.
  | {
      kind: "wordUsage";
      word: string;
      code?: string;
      /** With `code`: the lens widened to the code's derivation family. */
      family?: boolean;
      /** The by-book distribution shown even when it is long. */
      books?: boolean;
      /** Every original-word chip shown, past the card's cap. */
      allCodes?: boolean;
      refKey?: string;
      tokenIndex?: number;
      scope: string;
      page: number;
      lang?: string;
    }
  | { kind: "codeStudy"; code: string; word: string | null; lang?: string }
  | { kind: "concordance"; code: string; lang?: string }
  | { kind: "threads" }
  | { kind: "thread"; index: number; edit?: boolean }
  | { kind: "tags" }
  | { kind: "tag"; index: number }
  | { kind: "weaves" }
  | { kind: "suggested" }
  | { kind: "compare"; index: number }
  | { kind: "guide" }
  | { kind: "about" }
  | { kind: "notesBrowser" };

/** The analytical map popups. Both are weave visualisations, not
 *  embedding-derived. */
export type MapPopup = { kind: "chord" } | { kind: "constellation" };

const HISTORY_CAP = 50; // mirrors core config::HISTORY_CAP
const SEATING_HISTORY_CAP = 12; // mirrors core config::SEATING_HISTORY_CAP

/** The service the reader removed, as `<local day>|<seating>`: see
 *  `Session.dismissService`. On this device only — it is about one sitting. */
const SLOT_DISMISSED_KEY = "plumbline:serviceDismissed";
function readSlotDismissed(): string {
  try {
    return localStorage.getItem(SLOT_DISMISSED_KEY) ?? "";
  } catch {
    return "";
  }
}

/**
 * The delimiter between an engine method name and its arguments in a cache key.
 *
 * Spelled once: every key builder and every prefix-exemption must use this exact
 * separator, or an exemption silently matches no key and the pinned reads below
 * get dropped by every invalidation.
 */
const KEY_SEP = "\0";
/** Namespace for `qs()` keys — engine-independent statics, never invalidated. */
const STATIC_NS = "static:";

/** The cache key for an engine read. The one builder; see [[KEY_SEP]]. */
function cacheKey(method: string, args: unknown[]): string {
  return `${method}${KEY_SEP}${JSON.stringify(args)}`;
}

/**
 * Reads pinned in the cache: no invalidation drops them, no eviction takes them.
 *
 * They are corpus-derived and cannot change while a session runs. Not an
 * optimisation: `navigate()` clamps the chapter against `chapterCount()` and
 * `stepChapter()` finds the adjacent book in the TOC, so a session momentarily
 * without a TOC clamps against nothing and steps nowhere.
 */
const PINNED_READS = ["toc", "canonSegments"];

function isPinned(key: string): boolean {
  return key.startsWith(STATIC_NS) || PINNED_READS.some((m) => key.startsWith(m + KEY_SEP));
}

/**
 * How many chapters' gutter marks are remembered (per kind). At most six are
 * live (three panes × weave dots + note marks); sixteen lets a pane step through
 * several chapters without evicting another pane's marks. An eviction costs one
 * extra repaint when that chapter is reopened.
 */
const MARKS_CAP = 16;

/**
 * The "sunlight" paper Present and Sing are fixed to — the one colour here not
 * read from the palette, because those two screens are deliberately unthemed
 * (they are handed across or held up in daylight).
 *
 * Restated because [[Session.applyChrome]] must name what is painted under the
 * status bar and cannot read it from a stylesheet. Keep in step with the literal
 * in `present/PresentHost.svelte` (`.present`) and `hymnal/HymnalScreen.svelte`
 * (`.sing-host`).
 */
const SUNLIT_CHROME = "#fcf9f4";

/** Theme tokens no longer offered, and what each reads as. "dark" was the
 *  warm brown dark (2026-12-08); the rest were retired 2026-12-09 as
 *  effective duplicates of a neighbour, and Signal on 2026-12-12. Keep in step with core's
 *  `ThemeChoice::parse`. */
const RETIRED_THEMES: Record<string, string> = {
  dark: "nord",
  darcula: "nord",
  "one-dark": "nord",
  "catppuccin-mocha": "tokyo-night",
  "catppuccin-latte": "nord-light",
  "everforest-light": "sage",
  "high-contrast": "newsprint",
  signal: "revelation",
};

export class Session {
  /** The RPC to the engine worker — the only line to the engine. */
  rpc: EngineRpc;
  /** e2e/console compatibility: `engine.method(...)` → a Promise via RPC. */
  engine: Record<string, (...args: unknown[]) => Promise<any>>;

  config = $state<any>({});

  /** The device's scheme, mirrored into reactive state so the theme can be
   *  derived from it. `matchMedia` is not reactive, so a derivation reading
   *  `#systemDark.matches` would never re-run; the constructor's listener is
   *  this field's only writer. */
  systemDark = $state(false);

  /** The reader's theme choice, with a retired token read as the theme that
   *  took its place (`RETIRED_THEMES`, the same table as core's
   *  `ThemeChoice::parse`). What the Settings picker marks as chosen. */
  get themeChoice(): string {
    const raw = String(this.config.theme ?? "system");
    return RETIRED_THEMES[raw] ?? raw;
  }

  /** A theme token the palette table actually carries — never one it does not.
   *
   *  A miss is reachable (the boot reconcile copies `plumbline:themeChoice` out
   *  of localStorage, which anything on this origin can write) and would paint an
   *  empty palette: every `--*` var keeps its old value while the chrome reads
   *  `palette.dark` off `{}`, leaving a dark page under a light bar. So an unknown
   *  token resolves to the device's scheme, as core's `ThemeChoice::parse` does,
   *  including the one legacy alias. */
  readonly resolvedTheme = $derived.by((): string => this.#resolveTheme(this.themeChoice));

  /** The theme a choice paints: itself, or the device's light or dark for
   *  "system" and for a token this build has no palette for. */
  #resolveTheme(t: string): string {
    const system = this.systemDark ? "nord" : "nord-light";
    if (t === "system") return system;
    return Object.hasOwn(this.#palettes, t) ? t : system;
  }

  /** One theme's palette by token, for a surface that shows a theme other
   *  than the one painted (the Settings theme cards). `{}` for an unknown
   *  token. */
  paletteOf(token: string): any {
    return this.#palettes[token] ?? {};
  }

  /** The resolved palette. Derived, so [[applyTheme]] paints it rather than
   *  deciding it. */
  readonly palette = $derived.by((): any => {
    const pal = this.#palettes[this.resolvedTheme] ?? {};
    const glow = this.glowOf(this.resolvedTheme);
    const glowColor = this.glowColorOf(this.resolvedTheme, "text");
    if (glow === (pal.glow === true) && !glowColor) return pal;
    return glowColor ? { ...pal, glow, glowColor } : { ...pal, glow };
  });

  /** The colour the theme `token` draws one kind of glow in ("text", "tagged"
   *  or "notes"): the reader's choice for that kind (`config.glowColors`, one
   *  of the six plan colours) as that theme has it, or undefined for each
   *  text's own colour. The theme's own glow rides the palette as
   *  `glowColor`. */
  glowColorOf(token: string, kind: string): string | undefined {
    const c = (this.config.glowColors ?? {})[kind];
    if (typeof c !== "string" || c === "") return undefined;
    const hex = (this.#palettes[token] ?? {})[`plan${c.charAt(0).toUpperCase()}${c.slice(1)}`];
    return typeof hex === "string" ? hex : undefined;
  }

  /** Whether the theme `token` glows: the reader's own choice for it
   *  (`config.glowThemes`), else its palette's. Only a dark theme can be lit:
   *  the halo is each text's own colour, and dark ink haloed on light paper
   *  is a smudge. */
  glowOf(token: string): boolean {
    const pal = this.#palettes[token] ?? {};
    const own = (this.config.glowThemes ?? {})[token];
    return pal.dark === true && typeof own === "boolean" ? own : pal.glow === true;
  }

  /** Choose a theme. A change of theme puts every glow back to where a new
   *  home has it (maintainer, 2026-12-14): the theme's own to what its
   *  palette says, the one on tagged verses on for a theme that comes with
   *  the glow (Phosphor, Synthwave, Revelation) and off for every other, and
   *  the ones on verses with a note and verses being memorized on in every
   *  theme, which is their default since 2026-12-20. The switches are for the
   *  theme the reader is looking at. The theme's own was kept per theme, so a
   *  glow turned on once came back with that theme weeks later. The colours
   *  and the strength are not the theme's and stay. Picking the theme already
   *  chosen changes nothing. */
  setTheme(token: string): void {
    if (token !== this.themeChoice) {
      const lit = (this.#palettes[this.#resolveTheme(token)] ?? {}).glow === true ? true : undefined;
      this.config.glowThemes = undefined;
      this.config.glowTagged = lit;
      this.config.glowNotesOff = undefined;
      this.config.glowMemorizedOff = undefined;
    }
    this.config.theme = token;
    this.saveConfig();
  }

  /** Switch the glow for the theme on screen. A choice that is the theme's
   *  own default is not kept. */
  setGlow(on: boolean): void {
    const token = this.resolvedTheme;
    const next: Record<string, boolean> = { ...(this.config.glowThemes ?? {}) };
    if (on === ((this.#palettes[token] ?? {}).glow === true)) delete next[token];
    else next[token] = on;
    this.config.glowThemes = Object.keys(next).length > 0 ? next : undefined;
    this.saveConfig();
  }

  /** Choose one kind of glow's colour, or clear it with no token. */
  setGlowColor(kind: string, token: string | undefined): void {
    const next: Record<string, string> = { ...(this.config.glowColors ?? {}) };
    if (token) next[kind] = token;
    else delete next[kind];
    this.config.glowColors = Object.keys(next).length > 0 ? next : undefined;
    this.saveConfig();
  }

  /** The colour under the system bar and the icon polarity that goes with it, as
   *  one value so the two can never be written from different answers.
   *
   *  It names what is painted under the bar, which is not the reader's paper: the
   *  header, the ScreenBar and the bottom nav are all `--paneNavBg`. Two surfaces
   *  cover the bar instead — Present and Sing, both `position: fixed` past
   *  `--safeTop`. Sing and a running presentation are fixed-light; Present's
   *  picker paints the palette's own `--paper`.
   *
   *  Every input is read before the first branch: choosing with `?:` would leave
   *  the palette unread while a presentation is up, dropping the theme from this
   *  derivation's dependencies until something unrelated moved. */
  readonly chrome = $derived.by((): { color: string; dark: boolean } => {
    const present = this.showPresent;
    const presenting = this.presentingThread;
    const singing = this.hymnSinging;
    const pal = this.palette;
    if (singing || (present && presenting)) return { color: SUNLIT_CHROME, dark: false };
    if (present) return { color: pal.paper ?? SUNLIT_CHROME, dark: !!pal.dark };
    return { color: pal.paneNavBg ?? pal.paper ?? SUNLIT_CHROME, dark: !!pal.dark };
  });
  panes = $state<PaneState[]>([]);
  activePane = $state(0);
  /** The ⛓ toggle: panes on the SAME chapter scroll together (verse-aligned).
   *  Session-only on purpose — a link is a reading posture, not a setting. */
  scrollLinked = $state(false);
  panel = $state<PanelView | null>(null);
  mapPopup = $state<MapPopup | null>(null);

  // ── search: what is typed, and what the engine is asked ─────────────────────
  //
  // Two fields, because search is live and the engine is one thread: without a
  // debounce every keystroke is a full query (four ranked tiers over the corpus,
  // then up to 200 hits with their verse text, then JSON across the worker
  // boundary), and each answer queues in front of the layout and tap RPCs of the
  // chapter underneath.

  /**
   * How long the field waits after the last keystroke before the engine hears
   * about it. Above the ~120–160 ms a fast typist leaves between characters, so a
   * word typed straight through is one query; below the ~200 ms at which a pause
   * starts to read as lag.
   */
  static readonly SEARCH_DEBOUNCE_MS = 180;

  /** What the reader has typed. The field shows this, so it never lags a
   *  keystroke behind the keyboard. */
  searchDraft = $state("");
  /** The query the study panel actually asks the engine for: [[searchDraft]]
   *  once it has stopped moving. While the wait runs, the panel keeps showing
   *  the last answer rather than blanking. */
  searchQuery = $state("");

  #searchTimer: ReturnType<typeof setTimeout> | null = null;

  /** A keystroke in the search field. */
  setSearch(text: string): void {
    this.searchDraft = text;
    if (this.#searchTimer) clearTimeout(this.#searchTimer);
    this.#searchTimer = null;
    // Emptying the field is a dismissal, not a query: waiting would leave the old
    // hits up for a fifth of a second after the reader wiped the field.
    if (!text.trim()) {
      this.searchQuery = text;
      return;
    }
    this.#searchTimer = setTimeout(() => {
      this.#searchTimer = null;
      this.searchQuery = this.searchDraft;
    }, Session.SEARCH_DEBOUNCE_MS);
  }

  /** Close the search field — both halves, at once. A pending wait is dropped:
   *  its query would otherwise land after the field it came from is gone. */
  clearSearch(): void {
    if (this.#searchTimer) clearTimeout(this.#searchTimer);
    this.#searchTimer = null;
    this.searchDraft = "";
    this.searchQuery = "";
    this.searchScope = "all";
    this.searchMatch = Session.DEFAULT_SEARCH_MATCH;
  }

  /**
   * Where the search screen looks, as `core::search::SearchScope::token` spells
   * it — `all` | `ot` | `nt` | `book:<osis>` | `chapter:<osis>:<ch>`.
   *
   * The two narrow chips resolve against the active pane when the reader picks
   * them and store the concrete book/chapter, not "this book": a scope that
   * re-aimed when the pane moved would change what a shown result list means.
   */
  searchScope = $state("all");

  /** The engine's own default (`core::search::SearchMatch::default`): a word
   *  and its other forms. Spelled here so the shell can reset to it without
   *  asking the engine. */
  static readonly DEFAULT_SEARCH_MATCH = "forms";

  /**
   * How closely the search matches, as `core::search::SearchMatch::token`
   * spells it — `exact` | `forms` | `similar`. Kept with the query and the
   * scope across Back, since all three say what the shown results are.
   */
  searchMatch = $state(Session.DEFAULT_SEARCH_MATCH);

  /** Refreshed after any authoring write (worker reload → shell re-fetch). */
  studyEpoch = $state(0);
  /** Bumped whenever an async cache fill lands — deriveds re-read q(). */
  cacheEpoch = $state(0);
  /** Per-pane verse-number geometry (verse → line box, layout coords), kept
   *  fresh by each ReaderPane for the connectors overlay + canon pins. */
  paneVerseGeom = $state<Map<number, { y: number; h: number }>[]>([]);
  toast = $state<string | null>(null);
  showShortcuts = $state(false);
  /** Open context menu (verse actions), positioned at client coords. */
  contextMenu = $state<{ x: number; y: number; refKey: string } | null>(null);
  /** Tag-picker sheet target (refKey). */
  tagPickFor = $state<string | null>(null);
  /** Thread-picker sheet target (refKey). */
  threadPickFor = $state<string | null>(null);
  /** Tag→weave sheet target (tag ordinal) — the makeweave: verb. */
  tagWeaveFor = $state<number | null>(null);
  /** Passage-memorize picker: the start verse, whose chapter's later verse
   *  numbers the reader taps to set the end. */
  memorizePassageFrom = $state<string | null>(null);
  /** The same picker, ending a run of verses to copy. */
  copyPassageFrom = $state<string | null>(null);
  /** Memorization surface (hub / review drill / coverage+activity stats). */
  memorize = $state<
    { view: "hub" } | { view: "review"; only?: string; queue?: string[] } | { view: "stats" } | null
  >(null);

  /** Memory cards the plans surface schedules a day; `0` is no limit. The
   *  config value, clamped to a whole non-negative number, default 10 (the
   *  core's default, `config::Config::memorize_per_day`). */
  get memorizePerDay(): number {
    const n = Number(this.config?.memorizePerDay);
    return Number.isFinite(n) && n >= 0 ? Math.floor(n) : 10;
  }

  setMemorizePerDay(n: number): void {
    const v = Number.isFinite(n) && n >= 0 ? Math.min(500, Math.floor(n)) : 10;
    if (v === this.memorizePerDay) return;
    this.config.memorizePerDay = v;
    this.saveConfig();
    // The cap is part of the read's cache key, so the tiles re-ask on their own;
    // the epoch bump is for anything holding the previous answer.
    this.studyEpoch++;
  }

  /** Prayers the prayer list shows a day; `0` is no limit, and the default
   *  (`config::Config::prayers_per_day`). */
  get prayersPerDay(): number {
    const n = Number(this.config?.prayersPerDay);
    return Number.isFinite(n) && n > 0 ? Math.floor(n) : 0;
  }

  setPrayersPerDay(n: number): void {
    const v = Number.isFinite(n) && n > 0 ? Math.min(500, Math.floor(n)) : 0;
    if (v === this.prayersPerDay) return;
    // No limit is the absent key, as the core writes it.
    this.config.prayersPerDay = v > 0 ? v : undefined;
    this.saveConfig();
    this.studyEpoch++;
  }

  /** Today's memorization queue under the cap — the plans surface's tile and the
   *  bookmark row's chip read this; a review launched from either walks `refs`.
   *  Null while the worker answers (callers hold their last answer). */
  memoryToday(): any {
    void this.studyEpoch;
    return this.q("memoryToday", dayStamp(), this.memorizePerDay);
  }
  /** Reading-history sheet (recents from the shared config). */
  showHistory = $state(false);
  /** The one Settings dialog. */
  showSettings = $state(false);
  /** Which page of Settings is open: "" is the list of pages. The dialog
   *  puts it back to the list whenever it closes. */
  settingsPage = $state("");
  /** Backup and restore (BackupDialog), raised from the ≡ menu. */
  showBackup = $state(false);
  /** This device has gone a month without a backup (`shell/backupReminder.ts`):
   *  the sticky notice in the shell. Asked at boot and on a return to the
   *  foreground, since an installed app can stay open for weeks. */
  backupDue = $state(false);

  /** Ask again whether the backup reminder is owed. */
  checkBackupReminder(): void {
    this.backupDue = backupReminderDue();
  }

  /** A backup was handed over, or the reminder was dismissed: a month from now. */
  backupReminderDone(): void {
    restartBackupClock();
    this.backupDue = false;
  }
  /** The weekly feature card (shell/spotlight.ts): the feature id it is open
   *  on, or null. The chip itself reads `config.spotlight`. */
  spotlight = $state<string | null>(null);
  /** The ≡ utilities menu (Settings · History · Backup, then Guide · shortcuts · About).
   *  Session state, not Shell-local, so every destination's ScreenBar can raise
   *  the same menu — Settings must not cost a trip back to Read. */
  menuOpen = $state(false);
  /**
   * Which destination is on screen. A destination replaces the reader rather than
   * hovering over it: Explore and Memorize are full screens, not sheets over the
   * verse you were reading. `"read"` is the absence of a destination.
   */
  screen = $state<
    | "read"
    | "explore"
    | "memorize"
    | "plans"
    | "conceptStudy"
    | "viz"
    | "tags"
    | "weaves"
    | "hymnal"
    | "prayer"
    | "share"
    | "search"
    | "devotional"
    | "sermon"
  >("read");

  // ── the sermon editor ───────────────────────────────────────────────────────

  /** Which thread the sermon editor has open; null is its list of sermons. */
  sermonName = $state<string | null>(null);
  /** The hub the editor was entered from — Study and Share both offer it — and
   *  where its ‹ returns. */
  sermonFrom = $state<"explore" | "share">("share");

  /** Open the sermon editor from `from`, on `name` or on the list. */
  openSermons(from: "explore" | "share", name: string | null = null): void {
    this.dismissTransient();
    this.sermonFrom = from;
    this.sermonName = name;
    this.screen = "sermon";
  }

  // ── devotionals ─────────────────────────────────────────────────────────────

  /** Which devotional day is open, when `screen === "devotional"`. A full page,
   *  not a study-panel block: a devotional is a place you go to read, like a
   *  hymn.
   *
   *  `day` is held explicitly rather than always meaning "the open one", so
   *  browsing back to day 3 is the same screen with a different number — and so
   *  the page a reader left survives a re-render that lands mid-refetch. */
  devotionalAt = $state<{ id: string; day: number } | null>(null);

  /** The reader's booklets and the catalogue, keyed by the local day, so the
   *  cache key changes at midnight when the answer does. */
  devotionals(): any {
    return this.q("devotionals", lang(), localDay());
  }

  /** Open a devotional day as a full page. */
  openDevotional(id: string, day: number): void {
    this.dismissTransient();
    this.devotionalAt = { id, day };
    this.screen = "devotional";
  }

  // ── the hymnal ──────────────────────────────────────────────────────────────

  /** The hymn being read, and how far its chords are transposed. `semis` lives
   *  with the id because it is about this hymn: a singer who dropped one hymn a
   *  tone has said nothing about the next one. */
  hymn = $state<{ id: string; semis: number } | null>(null);
  /** Which language the hymnal shows where a hymn has more than one. A
   *  preference, not a promise — a German-only hymn still shows German.
   *
   *  Seeded from `lang()`, not `"en"`, so a German interface does not open onto
   *  English hymn texts. Still its own field, because a bilingual singer picking
   *  the German text of one hymn has not asked for a German interface. */
  hymnLang = $state(lang());
  /** Whether chords are drawn above the words. Off by default: most people
   *  singing are not playing, and a chart over every line is noise to them. */
  hymnChords = $state(false);
  /** Sing mode: the fullscreen sunlight surface. */
  hymnSinging = $state(false);
  /** Auto-scroll speed in sing mode, 0 (hold) to 9. */
  hymnScroll = $state(0);

  /** Whether Present has a thread actually up, as opposed to its picker.
   *
   *  The two halves of that screen paint differently: the picker is theme-aware
   *  (`.present.picking` restates the palette), the presentation keeps the fixed
   *  sunlight paper. So `showPresent` alone is too coarse to say what is under
   *  the status bar.
   *
   *  A projection of PresentHost's `thread`, and that component's effect is its
   *  only writer — which is why it is not in [[Session.TRANSIENT]]: a back-peel
   *  closes Present without the component's `close()` running, PresentHost resets
   *  `thread` when `showPresent` goes false, and this flag follows. Always read
   *  with `showPresent`. */
  presentingThread = $state(false);

  /** Back to the text from anywhere — what every screen's ‹ does. */
  goRead(): void {
    this.dismissTransient();
    this.screen = "read";
  }

  /** Passage navigator (OT/NT → book → chapter → verse grids); pane index. */
  bookNavFor = $state<number | null>(null);
  /** "Mark chapter read…" dialog target — the by-hand date for a paper-Bible
   *  read (core::reading::mark_read). */
  markReadFor = $state<{ book: string; chapter: number } | null>(null);
  /** The chapter whose reading pass was completed in this visit, most recent
   *  only, and when (`performance.now()`): the reader says so under its last
   *  verse, and a plan day closed by it is named in a toast (Shell.svelte). */
  readJust = $state<{ book: string; chapter: number; at: number } | null>(null);
  /** The day (`dayStamp()`) on which the Pray screen was last opened in this
   *  visit: the reader has then seen the answers remembered that day, and
   *  the reader's chip for them retires until the next. */
  answersSeenOn = $state<string | null>(null);
  /** Present mode — fullscreen, high-contrast thread presentation. */
  showPresent = $state(false);
  /** Present opens straight into this thread when set (first-run "Sharing
   *  the gospel" → the Romans Road); consumed on open. */
  presentThreadName = $state<string | null>(null);
  /** Whether the walk Present is showing arrived by a shared link. The end card
   *  reads it to offer the next step (the new-believer devotional) — an offer
   *  that only makes sense on the recipient's own device, not on a phone being
   *  handed across, which is why the owner's picker path never sets it. Set by
   *  [[openSharedThread]]; PresentHost clears it whenever the walk it described
   *  ends (✕, back-peel, or backing out to the picker). */
  presentFromShare = $state(false);
  /** Whether the bundled stock set is on (worker home state, mirrored). */
  bundledOn = $state(true);
  /** Per-stage boot timings ([label, ms]) from the engine worker — the
   *  on-device numbers behind Settings → boot diagnostics. */
  bootTrace = $state<[string, number][]>([]);
  /** Cost split of the last chapter turn (same diagnostics section). */
  turnTrace = $state<[string, number][]>([]);
  /** The church whose shared link opened this session, if any — the welcome names
   *  them. Not persisted: it describes this arrival, while `config.church` is the
   *  reader's own (see shell/church.ts). */
  sharedByChurch = $state<Church | null>(null);
  /** Narrow (phone-shaped) viewport — mirrors the CSS 700px breakpoint. One pane
   *  only there: splits are hidden and links never open "beside". */
  narrow = $state(matchMedia("(max-width: 700px)").matches);
  /** Wide enough for a third reading pane. Between this and `narrow` sits the
   *  foldable/small-laptop band, where the shell is the desktop one but there is
   *  room for two: an unfolded Pixel Fold is ~840px, which three panes cut into
   *  280px columns — before the 380px study sidebar beside them. */
  roomy = $state(matchMedia("(min-width: 1100px)").matches);
  /** The backup phrase on show (rendered by PhraseDialog); resolves whether the
   *  reader went on with it — false from Escape, the backdrop or Back. */
  phraseReq = $state<{ phrase: string; resolve: (ok: boolean) => void } | null>(null);
  /** Active text prompt (rendered by PromptDialog); resolves null on cancel. */
  promptReq = $state<{
    title: string;
    initial: string;
    multiline: boolean;
    /** Ask for a number: the field carries `inputmode="numeric"`, which raises a
     *  phone's numpad. Still a text field — `type="number"` brings spinners and
     *  the browser's own validation UI to a dialog that has an OK button. */
    numeric?: boolean;
    /** Offer a Delete button too, labelled this; `onDelete` is what it does. */
    deleteLabel?: string;
    onDelete?: () => void;
    resolve: (v: string | null) => void;
  } | null>(null);

  /**
   * Every transient surface, as field → the value that means closed. Add a
   * `$state` surface above without adding it here and it becomes a modal the
   * Read tab cannot dismiss.
   *
   * A table rather than a run of assignments because two questions are asked of
   * this set: [[dismissTransient]] closes them all, [[transientOpen]] asks
   * whether any is open (what the phone's Back button needs).
   *
   * `keyof Session` is the point of the `satisfies`: a typo'd field name would
   * otherwise assign a brand-new property and silently stop closing a surface.
   *
   */
  static readonly TRANSIENT = [
    ["screen", "read"],
    ["sermonName", null],
    ["panel", null],
    ["mapPopup", null],
    ["memorize", null],
    ["hymn", null],
    ["hymnSinging", false],
    ["contextMenu", null],
    ["tagPickFor", null],
    ["threadPickFor", null],
    ["tagWeaveFor", null],
    ["memorizePassageFrom", null],
    ["copyPassageFrom", null],
    ["markReadFor", null],
    ["bookNavFor", null],
    ["showHistory", false],
    ["showSettings", false],
    ["showBackup", false],
    ["spotlight", null],
    ["showShortcuts", false],
    ["showPresent", false],
    ["menuOpen", false],
  ] as const satisfies readonly (readonly [keyof Session, unknown])[];

  /**
   * Close every transient surface — dialogs, sheets, pickers, popups, the study
   * panel. What a destination tap does before it opens anything, and what the
   * Back button does on a phone.
   *
   * `promptReq` is resolved, not just nulled: `askText` handed a promise to a
   * caller that is still awaiting it.
   */
  dismissTransient(): void {
    this.cancelPrompt();
    // A pending confirmation resolves no — anything else leaves a caller awaiting
    // a promise that never settles, or destroys something because the reader
    // navigated away.
    this.cancelConfirm();
    for (const [field, closed] of Session.TRANSIENT) {
      (this as unknown as Record<string, unknown>)[field] = closed;
    }
  }

  /**
   * Peel one transient layer, outermost first — the ladder Escape climbs, in the
   * session so the phone's Back button climbs the same one ([[installRouter]]).
   * Not [[dismissTransient]], which would collapse the whole stack in one press.
   *
   * Returns whether anything was peeled: Back re-arms its history entry when
   * layers remain, and stops spending presses when nothing is left.
   *
   * The order is containment. Dialogs first (modal, so on top by construction —
   * and while one is open `use:modal` stops Escape at the dialog, leaving these
   * rungs as the fallback for Back and for a press with focus elsewhere); then
   * popups and pickers; then the surfaces that nest (Sing inside a hymn, a drill
   * inside the Memorize hub); then the study panel; last the screens, each up to
   * the same parent its own ‹ names.
   */
  popOneLayer(): boolean {
    if (this.menuOpen) this.menuOpen = false;
    else if (this.promptReq) this.cancelPrompt();
    else if (this.confirmReq) this.cancelConfirm();
    else if (this.phraseReq) this.cancelPhrase();
    // cancelPrompt is also the pick's cancel — the two share it (one question
    // at a time, so they are never open together).
    else if (this.pickReq) this.cancelPrompt();
    else if (this.contextMenu) this.contextMenu = null;
    else if (this.mapPopup) this.mapPopup = null;
    else if (this.bookNavFor !== null) this.bookNavFor = null;
    else if (this.markReadFor) this.markReadFor = null;
    else if (this.threadPickFor) this.threadPickFor = null;
    else if (this.tagPickFor) this.tagPickFor = null;
    else if (this.tagWeaveFor !== null) this.tagWeaveFor = null;
    else if (this.memorizePassageFrom) this.memorizePassageFrom = null;
    else if (this.copyPassageFrom) this.copyPassageFrom = null;
    else if (this.showSettings) this.showSettings = false;
    else if (this.showBackup) this.showBackup = false;
    else if (this.spotlight) this.spotlight = null;
    else if (this.showHistory) this.showHistory = false;
    else if (this.showShortcuts) this.showShortcuts = false;
    else if (this.hymnSinging) this.hymnSinging = false;
    else if (this.hymn) this.hymn = null;
    else if (this.showPresent) this.showPresent = false;
    else if (this.memorize && this.memorize.view !== "hub") this.memorize = { view: "hub" };
    else if (this.panel) {
      this.panel = null;
      this.clearSearch();
    } else if (
      this.screen === "tags" ||
      this.screen === "weaves" ||
      this.screen === "viz" ||
      this.screen === "plans" ||
      this.screen === "conceptStudy"
    ) {
      this.screen = "explore";
    } else if (this.screen === "memorize") {
      // Same shape as MemorizeHost's own close(): leaving `screen` on
      // "memorize" with no view would render an empty screen with no way out.
      this.memorize = null;
      this.screen = "explore";
    } else if (this.screen === "sermon") {
      // Up one: an open sermon closes to the list, the list to the hub it came from.
      if (this.sermonName) this.sermonName = null;
      else this.screen = this.sermonFrom;
    } else if (this.screen !== "read") {
      this.goRead();
    } else {
      return false;
    }
    return true;
  }

  /** Whether anything [[dismissTransient]] would close is on screen — the
   *  question the phone's Back button asks (see [[installRouter]]). */
  get transientOpen(): boolean {
    if (this.promptReq || this.confirmReq || this.pickReq || this.phraseReq) return true;
    return Session.TRANSIENT.some(
      ([field, closed]) => (this as unknown as Record<string, unknown>)[field] !== closed,
    );
  }

  /** An open confirmation. One mechanism for every destructive action, so "does
   *  this ask first?" is answered in one place instead of per button. */
  confirmReq = $state<{
    title: string;
    body: string;
    verb: string;
    resolve: (ok: boolean) => void;
  } | null>(null);

  /** Active list picker (rendered by PickDialog); resolves null on cancel. */
  pickReq = $state<{
    title: string;
    options: string[];
    resolve: (v: string | null) => void;
  } | null>(null);

  /**
   * Ask the reader to choose one of `options`. A picker rather than a text field:
   * callers are choosing among things that already exist (tags), and retyping a
   * name is how a typo creates a second tag.
   */
  askPick(title: string, options: string[]): Promise<string | null> {
    // One question at a time: a second ask while one is open cancels the first
    // rather than leaving it forever pending.
    this.pickReq?.resolve(null);
    return new Promise((resolve) => {
      this.pickReq = { title, options, resolve };
    });
  }

  /**
   * Ask before destroying something. Resolves true only if the reader says so.
   *
   * `verb` is the button's label and should name the act rather than say "OK" —
   * "Delete thread", "Remove card" — so a reader who half-read the sentence still
   * knows what the button does.
   */
  askConfirm(title: string, body: string, verb?: string): Promise<boolean> {
    // One question at a time: a second ask while one is open answers the first
    // with "no", rather than leaving that caller awaiting forever.
    this.confirmReq?.resolve(false);
    return new Promise((resolve) => {
      this.confirmReq = { title, body, verb: verb ?? t("common.delete"), resolve };
    });
  }

  /** Dismiss an open confirmation as a "no" — the promise must always settle. */
  cancelConfirm(): void {
    this.confirmReq?.resolve(false);
    this.confirmReq = null;
  }

  /** Dismiss an open text prompt, resolving its promise so the caller that is
   *  awaiting it does not hang. */
  cancelPrompt(): void {
    this.promptReq?.resolve(null);
    this.promptReq = null;
    this.pickReq?.resolve(null);
    this.pickReq = null;
  }

  /** Show the backup phrase and wait: true when the reader goes on with it. */
  askPhrase(phrase: string): Promise<boolean> {
    this.phraseReq?.resolve(false);
    return new Promise((resolve) => {
      this.phraseReq = { phrase, resolve };
    });
  }

  /** Dismiss the phrase dialog as a "no", so its asker does not hang. */
  cancelPhrase(): void {
    this.phraseReq?.resolve(false);
    this.phraseReq = null;
  }

  /** Ask the user for text. */
  askText(title: string, initial = "", multiline = false): Promise<string | null> {
    return new Promise((resolve) => {
      this.promptReq = { title, initial, multiline, resolve };
    });
  }

  /** Ask for text in an editor that can also delete what it edits: resolves
   *  the text, null on cancel, or `"delete"` when the reader chose Delete.
   *  Whatever deleting means, and whether it asks first, is the caller's. */
  askTextOrDelete(
    title: string,
    initial: string,
    deleteLabel: string,
  ): Promise<{ text: string } | "delete" | null> {
    return new Promise((resolve) => {
      this.promptReq = {
        title,
        initial,
        multiline: true,
        deleteLabel,
        onDelete: () => resolve("delete"),
        resolve: (v) => resolve(v === null ? null : { text: v }),
      };
    });
  }

  /** Ask for a whole number, with a phone's numpad rather than its keyboard.
   *  Answers null on cancel or on anything that is not a number. */
  askNumber(title: string, initial = ""): Promise<number | null> {
    return new Promise((resolve) => {
      this.promptReq = {
        title,
        initial,
        multiline: false,
        numeric: true,
        resolve: (v) => {
          if (v === null) return resolve(null);
          const n = Number.parseInt(v.trim(), 10);
          resolve(Number.isFinite(n) && n >= 0 ? n : null);
        },
      };
    });
  }

  #saveTimer: ReturnType<typeof setTimeout> | null = null;
  #systemDark = matchMedia("(prefers-color-scheme: dark)");
  /** Palettes per theme, prefetched at boot (applyTheme stays synchronous). */
  #palettes: Record<string, any>;
  /** The `--*` roles currently written inline on `<html>` — this session's, and
   *  on the first call the pre-paint script's, seeded from the same cache it
   *  read. [[applyTheme]] clears whatever the next palette does not carry. */
  #paletteKeysApplied: Set<string> | null = null;

  // ── the read-through cache ──────────────────────────────────────────────────

  #cache = new Map<string, any>();
  #pending = new Set<string>();
  /** Keys [[refresh]] marked: still answered from the cache, and asked again
   *  on their next read. */
  #stale = new Set<string>();

  /** Ask the worker for `key` and keep the answer. An answer equal to the one
   *  already held keeps the held object and wakes nobody: after [[refresh]]
   *  most answers come back as they were, and a new object for each would
   *  redraw every list on screen for nothing. */
  #ask(key: string, ask: () => Promise<any>, warn?: string): void {
    this.#pending.add(key);
    ask()
      .then((v) => {
        this.#pending.delete(key);
        const refreshed = this.#stale.delete(key);
        if (refreshed && this.#cache.has(key) && JSON.stringify(this.#cache.get(key)) === JSON.stringify(v)) return;
        this.#store(key, v);
        this.cacheEpoch++;
      })
      .catch((e) => {
        this.#pending.delete(key);
        if (warn) console.warn(`[plumbline] ${warn} failed:`, e);
      });
  }

  /** A cache hit, asked again in the background when [[refresh]] marked it. */
  #hit(key: string, ask: () => Promise<any>, warn?: string): any {
    if (this.#stale.has(key) && !this.#pending.has(key)) this.#ask(key, ask, warn);
    return this.#touch(key);
  }

  /**
   * How many engine reads the cache may hold at once. Several call sites mint a
   * key per interaction rather than per screen (`verse` by refKey — the
   * passage-memorize preview asks one per verse, 176 for Psalm 119 — and
   * `memoryDue`/`memoryCoverage` by a second-granularity stamp), so without a
   * bound the cache grows for the life of the tab.
   *
   * 512 sits above the largest working set that can legitimately be live at once
   * (that preview, the navigator's day-keyed reading map, three panes and a study
   * panel — under 300), so eviction cannot take an answer out from under
   * something on screen and cost a null frame.
   *
   * It bounds the count, not the bytes: one `concordanceBlocks` for a common
   * Strong's code dwarfs one `verse`. This stops unbounded growth; it is not a
   * memory budget.
   */
  static readonly CACHE_CAP = 512;

  /**
   * Reads whose answers are too big to keep more than a few of, method → how
   * many — the exemption for entries [[CACHE_CAP]]'s count bound cannot hold.
   *
   * A search answer is up to 200 hits carrying their verse text, the largest
   * single thing this cache holds, and its key is the query and scope, so typing
   * a word leaves one behind per keystroke. Only the query on screen is readable,
   * so only it is kept.
   *
   * Both names are capped: `searchBlocksScoped` is what the search screen calls,
   * `searchBlocks` the unscoped endpoint an older cached answer sits under.
   */
  static readonly PER_METHOD_CAP: Record<string, number> = { searchBlocks: 1, searchBlocksScoped: 1 };

  /** Live cache size — what the e2e bound test measures. */
  get cacheSize(): number {
    return this.#cache.size;
  }

  /** The engine method a cache key belongs to; null for a `qs()` static. */
  #methodOf(key: string): string | null {
    const at = key.indexOf(KEY_SEP);
    return at < 0 ? null : key.slice(0, at);
  }

  /** Drop this method's oldest answers until only `cap` of them are left. */
  #trimMethod(method: string, cap: number): void {
    const mine = [...this.#cache.keys()].filter((k) => this.#methodOf(k) === method);
    for (const k of mine.slice(0, Math.max(mine.length - cap, 0))) this.#cache.delete(k);
  }

  /** Read a hit and move it to the young end of the LRU order. A Map iterates in
   *  insertion order, so re-inserting is the reordering. */
  #touch(key: string): any {
    const v = this.#cache.get(key);
    this.#cache.delete(key);
    this.#cache.set(key, v);
    return v;
  }

  /** The last real answer per key, surviving `invalidate()` — the stale side of
   *  [[qStale]]'s stale-while-revalidate. Same LRU discipline as the cache. */
  #lastKnown = new Map<string, any>();

  /** Store a fresh answer, then evict from the old end until the cache is back
   *  inside [[CACHE_CAP]]. Pinned reads are skipped: evicting the TOC breaks
   *  navigation (see [[PINNED_READS]]). */
  #store(key: string, value: any): void {
    this.#lastKnown.delete(key);
    this.#lastKnown.set(key, value);
    if (this.#lastKnown.size > Session.CACHE_CAP) {
      this.#lastKnown.delete(this.#lastKnown.keys().next().value!);
    }
    this.#cache.set(key, value);
    this.#stale.delete(key);
    const method = this.#methodOf(key);
    const own = method === null ? undefined : Session.PER_METHOD_CAP[method];
    if (method !== null && own !== undefined) this.#trimMethod(method, own);
    if (this.#cache.size <= Session.CACHE_CAP) return;
    for (const k of this.#cache.keys()) {
      if (this.#cache.size <= Session.CACHE_CAP) break;
      if (!isPinned(k)) this.#cache.delete(k);
    }
  }

  /** Read an engine method through the cache: the cached value, or null while
   *  the worker answers (the reply bumps cacheEpoch → callers re-run). */
  q(method: string, ...args: unknown[]): any {
    void this.cacheEpoch; // register the dependency
    const key = cacheKey(method, args);
    const ask = () => this.rpc.call(method, ...args);
    if (this.#cache.has(key)) return this.#hit(key, ask, method);
    if (!this.#pending.has(key)) this.#ask(key, ask, method);
    return null;
  }

  /**
   * [[q]], except a cache miss serves the last real answer while the refetch is
   * in flight — stale-while-revalidate.
   *
   * For surfaces showing counts and summaries (the Study hub's band and card
   * counts): `invalidate()` runs on every authoring write and `q` answers null
   * until the refetch lands, so those surfaces would redraw empty and pop back
   * one answer at a time, shifting the grid under the reader's thumb.
   *
   * Opt-in, never a change to `q`: a stale list whose ordinals aim taps (threads
   * / tags / weaves panels) must keep using `q`, or a tap during the refetch
   * window acts on the wrong row.
   */
  qStale(method: string, ...args: unknown[]): any {
    const fresh = this.q(method, ...args);
    if (fresh != null) return fresh;
    return this.#lastKnown.get(cacheKey(method, args)) ?? null;
  }

  /**
   * [[q]] against another language's text — a German pane's word study, verse
   * text, chapter counts.
   *
   * The language is part of the cache key, not just the call: two panes on John 3
   * in two languages ask the same method with the same arguments and must not
   * answer each other. A falsy language is the reader's own text and shares the
   * ordinary key.
   */
  qIn(lang: string | null | undefined, method: string, ...args: unknown[]): any {
    if (!lang) return this.q(method, ...args);
    void this.cacheEpoch;
    const key = cacheKey(`${method}@${lang}`, args);
    const ask = () => this.rpc.callIn(lang, method, ...args);
    if (this.#cache.has(key)) return this.#hit(key, ask, `${method}@${lang}`);
    if (!this.#pending.has(key)) this.#ask(key, ask, `${method}@${lang}`);
    return null;
  }

  /**
   * Point a pane at a language's text, fetching and opening it if this device
   * has not got it yet.
   *
   * No reload — the pane shows its own progress and the panes beside it keep
   * reading, unlike the settings language switch. An empty code puts the pane
   * back on the reader's own text, which never needs downloading.
   */
  async setPaneLang(index: number, code: string): Promise<void> {
    const pane = this.panes[index];
    if (!pane || (pane.lang ?? "") === code) return;
    pane.langError = undefined;
    if (!code) {
      pane.lang = undefined;
      pane.langLoading = false;
      this.saveConfig();
      void this.releaseUnusedLangs();
      return;
    }
    pane.langLoading = true;
    try {
      await this.rpc.openPaneLang(code);
      pane.lang = code;
      // The chapter is laid out again in the new text; the marks and geometry
      // the pane cached belong to the old one.
      pane.scrollY = 0;
      this.saveConfig();
    } catch (e) {
      // The reader asked for a Bible and did not get one: say so on the pane
      // rather than silently leaving it in the language it was already in.
      pane.langError = e instanceof Error ? e.message : String(e);
    } finally {
      pane.langLoading = false;
      void this.releaseUnusedLangs();
    }
  }

  /** Hand back the Bibles no pane is reading. Each open text costs its cache in
   *  the engine's heap. */
  releaseUnusedLangs(): Promise<number> {
    const keep = [...new Set(this.panes.map((p) => p.lang).filter((l): l is string => !!l))];
    return this.rpc.releaseLangs(keep);
  }

  /** An engine-independent static fn through the same cache (guide/about…). */
  qs(fn: string, ...args: unknown[]): any {
    void this.cacheEpoch;
    const key = `${STATIC_NS}${fn} ${JSON.stringify(args)}`;
    if (this.#cache.has(key)) return this.#touch(key);
    if (!this.#pending.has(key)) {
      this.#pending.add(key);
      this.rpc
        .static(fn, ...args)
        .then((v) => {
          this.#store(key, v);
          this.#pending.delete(key);
          this.cacheEpoch++;
        })
        .catch(() => this.#pending.delete(key));
    }
    return null;
  }

  /** Await an engine read AND leave it in the cache (prefetch / imperative). */
  async fetchQ(method: string, ...args: unknown[]): Promise<any> {
    const key = cacheKey(method, args);
    if (this.#cache.has(key) && !this.#stale.has(key)) return this.#touch(key);
    const v = await this.rpc.call(method, ...args);
    this.#store(key, v);
    this.cacheEpoch++;
    return v;
  }

  /** [[fetchQ]] against another language's text. */
  async fetchQIn(lang: string | null | undefined, method: string, ...args: unknown[]): Promise<any> {
    if (!lang) return this.fetchQ(method, ...args);
    const key = cacheKey(`${method}@${lang}`, args);
    if (this.#cache.has(key) && !this.#stale.has(key)) return this.#touch(key);
    const v = await this.rpc.callIn(lang, method, ...args);
    this.#store(key, v);
    this.cacheEpoch++;
    return v;
  }

  /** Chained panes scroll together, verse-aligned rather than offset-copied: the
   *  same chapter in two languages runs to different heights, so the only sync
   *  that stays true down the column is "the verse under your eye is the verse
   *  under theirs". Geometry is what each pane publishes for the connectors
   *  overlay (verse number → line box). Partners get their `scrollY` written —
   *  each pane's mirror effect moves the real scroller with its programmatic flag
   *  up, so a linked move never echoes back as a user scroll. Only panes on the
   *  same book+chapter follow. */
  syncLinkedScroll(fromIdx: number): void {
    if (!this.scrollLinked) return;
    const from = this.panes[fromIdx];
    const own = this.paneVerseGeom[fromIdx];
    if (!from || !own?.size) return;
    const top = from.scrollY;
    // The verse under the top edge, and how far through its line box we are.
    let verse: number | null = null;
    let vg: { y: number; h: number } | null = null;
    let firstY = Infinity;
    for (const [v, g] of own) {
      firstY = Math.min(firstY, g.y);
      if (g.y <= top && (vg === null || g.y >= vg.y)) {
        verse = v;
        vg = g;
      }
    }
    const f = vg && vg.h > 0 ? Math.min(1, Math.max(0, (top - vg.y) / vg.h)) : 0;
    for (let j = 0; j < this.panes.length; j++) {
      if (j === fromIdx) continue;
      const p = this.panes[j];
      if (!p || p.book !== from.book || p.chapter !== from.chapter) continue;
      const geom = this.paneVerseGeom[j];
      if (!geom?.size) continue;
      const g = verse !== null ? geom.get(verse) : undefined;
      // Above the first verse sits only the chapter heading — mirror the raw
      // offset there rather than snapping the partner to its verse 1.
      const target = g ? g.y + f * g.h : Math.min(top, firstY);
      p.pendingScroll = false;
      p.scrollY = Math.max(0, target);
    }
  }

  /** An authoring call: resolves to null on success, else the error string
   *  (the worker's `authored` event refreshes study data by itself). */
  author(method: string, ...args: unknown[]): Promise<string | null> {
    return this.rpc.call(method, ...args).then(
      (err) => err,
      (e) => (e instanceof Error ? e.message : String(e)),
    );
  }

  /**
   * The Study hub's eight reads, warmed in the background so opening the hub
   * paints its numbers instead of a placeholder. The answers land in the ordinary
   * read-through cache under the ordinary keys, so the hub asks for nothing.
   *
   * Sequentially, not in parallel: the engine is one worker thread, so eight
   * reads fired at once sit in front of whatever the reader does next. Awaiting
   * each in turn leaves gaps for a chapter turn or a tap to be answered in.
   *
   * Failures are ignored — the hub still asks for itself when it opens.
   */
  async warmStudyHub(): Promise<void> {
    const day = dayStamp();
    const reads: [string, ...unknown[]][] = [
      // The progress band first: it is what the reader sees drawn.
      ["plans", ""],
      ["memoryDue", day],
      ["suggestedWeaves"],
      ["readingBooks", day],
      // Then the counts on the cards below it.
      ["userNotes"],
      ["threads"],
      ["tags"],
      ["weaves"],
      // And the hymn list, so its tab opens drawn.
      ["hymnal"],
      ["hymnFavourites"],
    ];
    for (const [method, ...args] of reads) {
      try {
        await this.fetchQ(method, ...args);
      } catch {
        /* the hub asks for itself when it opens */
      }
    }
  }

  /**
   * The floor between two warms.
   *
   * The reads are cheap on a settled engine, so the constraint is when they run,
   * not what they cost. Never at boot: eight reads queued on the one worker
   * thread that is still opening the corpus and laying out the first chapter
   * delay the text itself. And the triggers include `onReadingWrote`, whose dwell
   * reports land about once a second while somebody reads, so without a floor the
   * warm re-runs every second in front of chapter turns and taps. Fifteen seconds
   * is longer than a burst of writes and shorter than a trip to the Study tab.
   */
  static readonly STUDY_WARM_MIN_GAP_MS = 15_000;

  #studyWarmQueued = false;
  #studyWarmLast = 0;

  /**
   * Warm the Study hub when the thread is next free, and not more often than
   * [[STUDY_WARM_MIN_GAP_MS]].
   *
   * Coalesced, because the callers are the moments that invalidate the cache:
   * boot stages land in a burst, a run of authoring writes is one gesture, and
   * dwell reports never stop while the page is being read.
   *
   * Skipped while the hub is on screen — it is fetching for itself, and a warm
   * racing it would ask the same questions twice.
   */
  scheduleStudyWarm(): void {
    if (this.#studyWarmQueued || this.screen === "explore") return;
    this.#studyWarmQueued = true;
    const idle = globalThis.requestIdleCallback ?? ((f: () => void) => setTimeout(f, 1200));
    const run = (): void =>
      void idle(() => {
        this.#studyWarmQueued = false;
        this.#studyWarmLast = Date.now();
        void this.warmStudyHub();
      });
    const wait = this.#studyWarmLast + Session.STUDY_WARM_MIN_GAP_MS - Date.now();
    if (wait <= 0) run();
    else setTimeout(run, wait);
  }

  /** Mirror the due-card count onto the installed icon (the Badging API).
   *
   *  Feature-detected, fire-and-forget, errors swallowed: a badge the OS refuses
   *  is not a state the reader can act on, and an un-installed tab resolves the
   *  call while painting nothing. The count can only move while the app runs (no
   *  server pushes), so the call sites are boot, resume and authoring writes. */
  refreshAppBadge(): void {
    const nav = navigator as Navigator & {
      setAppBadge?: (n: number) => Promise<void>;
      clearAppBadge?: () => Promise<void>;
    };
    if (typeof nav.setAppBadge !== "function") return;
    this.rpc
      .call("memoryDue", nowStamp())
      .then((due) => {
        const n = ((due?.refs ?? []) as string[]).length;
        return n > 0 ? nav.setAppBadge!(n) : nav.clearAppBadge?.();
      })
      .catch(() => {});
  }

  /** Drop cached study reads (authoring landed / the study pack arrived). The
   *  corpus-derived immutables survive — wiping them makes navigation clamp
   *  against an empty TOC mid-refill. Which reads those are, and the delimiter
   *  that decides it, live in [[PINNED_READS]] and [[KEY_SEP]]; never hand-write
   *  the prefix here. */
  invalidate(): void {
    for (const key of [...this.#cache.keys()]) if (!isPinned(key)) this.#cache.delete(key);
    this.#stale.clear();
    this.cacheEpoch++;
  }

  /** Ask for every cached read again, keeping each answer on screen until its
   *  new one lands (2026-12-20). For the moments the ENGINE has more to say and
   *  the reader has changed nothing: the dictionary arriving, the indexes
   *  finishing, the overlay switching on. [[invalidate]] there emptied every
   *  open surface three times in the first seconds of a visit, and the
   *  navigator's reading map and the hymn list blinked out and back each time.
   *  Never after a write: a list whose rows moved must not be answered from
   *  before the move, which is what `invalidate` is for. */
  refresh(): void {
    for (const key of this.#cache.keys()) if (!isPinned(key)) this.#stale.add(key);
    this.cacheEpoch++;
  }

  /** Drop cached reads for named engine methods only.
   *
   *  `invalidate()` wipes everything but the immutables, which is right after an
   *  authoring write and wrong on a timer: the reading map reports dwell every 30
   *  seconds while somebody reads, and their open word study must not be thrown
   *  away for a bookkeeping tick. */
  invalidateOnly(...methods: string[]): void {
    for (const key of [...this.#cache.keys()])
      if (methods.some((m) => key.startsWith(m + KEY_SEP))) {
        this.#cache.delete(key);
        this.#stale.delete(key);
      }
    this.cacheEpoch++;
  }

  // ── gutter marks, memoized by content ───────────────────────────────────────
  //
  // A pane's paint effect tracks the identity of these sets, so a freshly built
  // Set holding the same verse numbers repaints the whole canvas to draw marks
  // already on it — once per invalidation, and study data is invalidated on every
  // boot stage and authoring write. Memoized here rather than in the pane: one
  // memo however many panes are open, and the epoch dependency travels with the
  // mechanism rather than having to be remembered at each call site.

  /** Last set returned per (kind, book, chapter) — LRU, [[MARKS_CAP]] deep. */
  #marks = new Map<string, Set<number>>();

  /** Read a memoized set, moving it to the young end of the LRU order. */
  #markHit(key: string): Set<number> | undefined {
    const prev = this.#marks.get(key);
    if (prev === undefined) return undefined;
    this.#marks.delete(key);
    this.#marks.set(key, prev);
    return prev;
  }

  #putMarks(key: string, set: Set<number>): Set<number> {
    this.#marks.set(key, set);
    for (const k of this.#marks.keys()) {
      if (this.#marks.size <= MARKS_CAP) break;
      this.#marks.delete(k);
    }
    return set;
  }

  /** The marks last drawn for this key — a stable empty set when there are none
   *  yet, so the frames before the read lands share one identity as well. */
  #heldMarks(key: string): Set<number> {
    return this.#markHit(key) ?? this.#putMarks(key, new Set());
  }

  /** `next`, or the previous set when it holds exactly the same verses. */
  #memoMarks(key: string, next: Set<number>): Set<number> {
    const prev = this.#markHit(key);
    if (prev && prev.size === next.size) {
      let same = true;
      for (const v of next)
        if (!prev.has(v)) {
          same = false;
          break;
        }
      if (same) return prev;
    }
    return this.#putMarks(key, next);
  }

  /**
   * Verses in a chapter that have a weave partner — the gold gutter dot.
   *
   * The same Set comes back while the content is unchanged, including across the
   * gap where an invalidation has dropped `linkPairs` and the refetch has not
   * landed, so the marks are not blinked off and drawn again a frame later.
   *
   * Read-only: it is shared between callers and across frames, so a mutation
   * would be a mutation of every pane's dots at once.
   */
  weaveDots(book: string, chapter: number): Set<number> {
    void this.studyEpoch;
    const key = `weaveDots${KEY_SEP}${book} ${chapter}`;
    const pairs = this.q("linkPairs")?.pairs;
    if (!pairs) return this.#heldMarks(key);
    const set = new Set<number>();
    for (const p of pairs) {
      if (p.aBook === book && p.aChapter === chapter) set.add(p.aVerse);
      if (p.bBook === book && p.bChapter === chapter) set.add(p.bVerse);
    }
    return this.#memoMarks(key, set);
  }

  /** Verses in a chapter carrying one of the reader's own notes — the square
   *  gutter mark. Content-memoized and read-only, exactly like [[weaveDots]]. */
  noteVerses(book: string, chapter: number): Set<number> {
    void this.studyEpoch;
    const key = `noteVerses${KEY_SEP}${book} ${chapter}`;
    const notes = this.q("userNotes")?.notes;
    if (!notes) return this.#heldMarks(key);
    const prefix = `${book} ${chapter}:`;
    const set = new Set<number>();
    for (const n of notes)
      if (typeof n.verse === "string" && n.verse.startsWith(prefix))
        set.add(Number(n.verse.slice(n.verse.lastIndexOf(":") + 1)) || 0);
    return this.#memoMarks(key, set);
  }

  /** The reader's home church — what their own shared links carry.
   *
   *  The meeting time is read from `config.sundayService` rather than stored a
   *  second time on the church: there is one such number, the one Settings and
   *  the Share pane edit and the Sunday bookmark reads. A church arriving from
   *  someone else's link carries its own, which is why `Church` has the field. */
  get church(): Church {
    return cleanChurch({ ...this.config.church, service: this.config.sundayService ?? null });
  }

  /** "Meets Sundays at 10:00 AM" — a church's meeting time, written the
   *  reader's way. The clock is `church.ts`'s (12-hour for English, 24-hour
   *  otherwise); the words around it are the catalogue's, kept out of that
   *  module because it has to stay importable from Node for the parity test. */
  churchMeets(c: Church | null | undefined): string {
    return c?.service == null ? "" : t("church.meets", { time: clockLabel(c.service, lang()) });
  }

  /** The address share links name — see `church.ts`'s `shareBase`. Every share
   *  surface builds on this, so a reader who picked the .ch is never handed a
   *  .org link from some other corner of the app. */
  get shareBase(): string {
    return shareBase(this.config.shareOrigin);
  }

  /** The link this reader hands over, wherever they share from — the app plus
   *  their church. Every share surface reads this, so they cannot drift apart. */
  get shareLink(): string {
    return shareUrl(this.shareBase, this.church);
  }

  /** The link Present hands over — the same one Share does. Present used to mark
   *  it "for a new believer"; personas are gone, so a link handed over face to
   *  face is an ordinary link. */
  get presentShareLink(): string {
    return shareUrl(this.shareBase, this.church);
  }

  /** The palette's live draft on the Share screen: what the custom link will
   *  carry. Not persisted — a share is a thing you do once, and a remembered
   *  half-built link is one you hand over by accident on the next visit.
   *
   *  `target` is single-valued because a recipient lands on ONE thing. The value
   *  fields are kept alongside it rather than collapsed into one, so switching
   *  from a thread to a verse and back does not make the sender re-pick the
   *  thread; only the field `target` names reaches the link. */
  shareDraft = $state<{
    target: ShareTarget;
    thread: string;
    devotional: string;
    at: string;
    lang: string;
    church: boolean;
  }>({ target: "app", thread: "", devotional: "", at: "", lang: "", church: true });

  /** What the palette's draft builds — the QR, the share sheet and the readout
   *  all read this one derived value, so they cannot show three different links.
   *  A default draft is exactly [[shareLink]]. */
  get customShareLink(): string {
    const d = this.shareDraft;
    const at = d.at.trim();
    return shareUrl(this.shareBase, d.church ? this.church : null, {
      lang: d.lang || null,
      thread: d.target === "thread" ? d.thread || null : null,
      devotional: d.target === "devotional" ? d.devotional || null : null,
      // A verse travels only once it is SHAPED like one: a half-typed "John 3"
      // must not quietly become part of the link behind the QR.
      at: d.target === "verse" && REF_SHAPE.test(at) ? at : null,
    });
  }

  /** What a shared link may carry, for the language the draft is aimed at.
   *
   *  Two languages: the draft's (what is AVAILABLE) and this reader's (what the
   *  labels are IN). The sender is the one reading this list, so it comes back in
   *  their language whatever language they are aiming the link at. */
  shareOptions(): any {
    return this.q("shareOptions", this.shareDraft.lang || lang(), lang());
  }

  /** The reader's saved share-link presets, newest last. Stored in the config —
   *  the same file the church and the gospel thread live in — so they survive a
   *  relaunch and ride along in a backup. */
  get sharePresets(): SharePreset[] {
    return (this.config.sharePresets ?? []) as SharePreset[];
  }

  /** Save the current draft under `name`, replacing any preset of that name.
   *
   *  Stores the CHOICES, not the built link: a stored URL would freeze the church
   *  as it read today, and freeze availability as it stands today. Only the
   *  destination the draft is actually pointing at is kept — the draft holds the
   *  other two so switching back and forth does not lose them, but a preset that
   *  remembered all three would be a preset with no single answer. */
  savePreset(name: string): Promise<void> {
    const d = this.shareDraft;
    const at = d.at.trim();
    const preset: SharePreset = {
      name,
      thread: d.target === "thread" ? d.thread : "",
      devotional: d.target === "devotional" ? d.devotional : "",
      at: d.target === "verse" && REF_SHAPE.test(at) ? at : "",
      lang: d.lang,
      church: d.church,
    };
    // Replaced IN PLACE when the name already exists, so re-saving a preset does
    // not shuffle the row the reader is looking at.
    const next = [...this.sharePresets];
    const i = next.findIndex((p) => p.name === name);
    if (i >= 0) next[i] = preset;
    else next.push(preset);
    this.config.sharePresets = next;
    return this.#writePresets();
  }

  /** Forget a preset by name. */
  deletePreset(name: string): Promise<void> {
    this.config.sharePresets = this.sharePresets.filter((p) => p.name !== name);
    return this.#writePresets();
  }

  /** Persist a preset edit NOW, and answer when the worker has it.
   *
   *  Not the debounced [[saveConfig]]: the reader pressed a button called Save,
   *  and a 300 ms window in which closing the tab loses it is not what that word
   *  means. Awaited by the caller so the "saved" toast is the truth. */
  async #writePresets(): Promise<void> {
    this.flushConfig();
    await this.rpc.flush();
  }

  /** Load a preset into the draft. The target is DERIVED from which destination
   *  the preset carries rather than stored beside it: two fields that must agree
   *  are one fact, and a preset whose stored target named an empty field would
   *  restore a palette pointing at nothing. */
  applyPreset(p: SharePreset): void {
    this.shareDraft = {
      target: p.thread ? "thread" : p.devotional ? "devotional" : p.at ? "verse" : "app",
      thread: p.thread ?? "",
      devotional: p.devotional ?? "",
      at: p.at ?? "",
      lang: p.lang ?? "",
      church: p.church !== false,
    };
  }

  /** Open a thread a shared link named, if this install has it.
   *
   *  Present, not the study screen: a shared thread is one someone meant to be
   *  walked through a passage at a time. The name is resolved against the LOADED
   *  threads exactly as [[gospelThread]] resolves a configured one, so a
   *  stranger's `?thread=` cannot put the reader on an empty surface. */
  async openSharedThread(name: string): Promise<boolean> {
    const threads = (await this.fetchQ("threads").catch(() => null))?.threads ?? [];
    // False, not silence: the caller (App.svelte) can tell the difference between
    // a thread this install lacks and one a release behind would supply.
    if (!threads.some((t: { name: string }) => t.name === name)) return false;
    this.presentThreadName = name;
    this.presentFromShare = true;
    this.showPresent = true;
    return true;
  }

  /** Open a devotional a shared link named, starting it if it is not running.
   *
   *  Handing someone a booklet STARTS it for them — this is what the welcome's
   *  new-believer path used to do, and a shared link is now how a booklet is put
   *  into someone's hands. Checked against the CATALOGUE, which the engine has
   *  already filtered to the booklets written in this reader's language, so a
   *  link naming an untranslated one lands them in the app rather than on pages
   *  they cannot read. Already running is left alone: restarting would throw
   *  away their banked days. */
  async openSharedDevotional(id: string): Promise<boolean> {
    const wire = await this.fetchQ("devotionals", lang(), localDay()).catch(() => null);
    if (!(wire?.catalogue ?? []).some((b: { id: string }) => b.id === id)) return false;
    const running = ((wire?.running ?? []) as { id: string; day?: number }[]).find((r) => r.id === id);
    if (!running) await this.author("devotionalStart", id, nowStamp());
    this.openDevotional(id, typeof running?.day === "number" ? running.day : 1);
    return true;
  }

  setChurch(c: Church): void {
    const cleaned = cleanChurch(c);
    // One stored number: the church's meeting time IS `config.sundayService`, so
    // it is written there rather than kept a second time on the church, and
    // [[church]] reads it back on the way out. Adopting a church from someone's
    // link therefore adopts its time too.
    if (cleaned.service !== null) this.config.sundayService = cleaned.service;
    this.config.church = { ...cleaned, service: null };
    this.saveConfig();
  }

  /** A book's display name ("Hebrews", not the OSIS id "Heb"). Everything the
   *  reader sees goes through this — refKeys and layout calls keep the id,
   *  which is the frozen wire form. Falls back to the id if the TOC hasn't
   *  landed (it is prefetched at boot, so that is a first-frame edge only). */
  bookName(book: string): string {
    return this.q("toc")?.books?.find((b: any) => b.id === book)?.name ?? book;
  }

  /** Chapter count from the cached TOC (prefetched at boot); 0 = unknown. */
  chapterCount(book: string): number {
    const b = this.q("toc")?.books?.find((x: any) => x.id === book);
    return Number(b?.chapters ?? 0) || 0;
  }

  constructor(rpc: EngineRpc, boot: BootInfo, palettes: Record<string, any>, bundledOn: boolean) {
    this.rpc = rpc;
    this.#palettes = palettes;
    this.bundledOn = bundledOn;
    this.packVersion = boot.packVersion;
    this.engineVersion = boot.version;
    this.engine = new Proxy(
      {},
      { get: (_, m: string) => (...args: unknown[]) => rpc.call(m, ...args) },
    ) as Session["engine"];

    const loaded = boot.config ?? {};
    this.config = loaded;
    // Trust the close-safe theme cache over the home config: if the last change
    // never reached the worker's IndexedDB write (a frozen debounce on a
    // backgrounded tab), the home still says the old theme while localStorage
    // holds the reader's actual last choice. Re-persist so the home and the
    // backup catch up. Cleared on restore (SettingsDialog), so a restored
    // backup's theme still wins over a stale cache.
    try {
      const cachedTheme = localStorage.getItem("plumbline:themeChoice");
      // Validated before it is trusted: this comes off an origin-wide store, so
      // it is the one theme input nothing in this app necessarily wrote, and
      // adopting an unknown token would persist the damage. [[resolvedTheme]] is
      // the second line of that defence.
      const known = cachedTheme === "system" || (!!cachedTheme && Object.hasOwn(palettes, cachedTheme));
      if (known && cachedTheme !== this.config.theme) {
        this.config.theme = cachedTheme;
        this.saveConfig();
      }
    } catch {
      /* no storage: the home config stands as loaded */
    }

    // Which seating is this? Asked of the engine with the reader's own local date
    // and minute, and answered by reopening that seating's saved place, so
    // arriving at a Sunday service reopens last Sunday's service rather than
    // Saturday night's study. Asked again on every return to the foreground —
    // see #reseat, which is also why the answer is not awaited here.
    void this.#reseat(true).finally(() => {
      this.seated = true;
    });

    const saved = loaded.openPanes?.length ? loaded.openPanes : [{ book: "John", chapter: 3 }];
    // Restore no more panes than fit — `addPane` guards the button, but a config
    // written by a wider window (or an older build) can still carry more than
    // this window has room for. When they all fit, restore them untouched; when
    // they do not, keep the one the reader was last in and fill forward, so a
    // phone opening a three-pane desktop config lands on what they were reading
    // rather than on whatever happened to be leftmost.
    const wasActive = Math.min(loaded.activePane ?? 0, saved.length - 1);
    const from = saved.length <= this.maxPanes ? 0 : Math.min(wasActive, saved.length - this.maxPanes);
    const restored = saved.slice(from, from + this.maxPanes);
    this.panes = restored.map((p: any) => ({
      book: p.book,
      chapter: p.chapter,
      // Reopen mid-chapter: the saved first-visible verse becomes the
      // scroll target once the first layout lands.
      targetVerse: p.verse && p.verse > 1 ? p.verse : null,
      pendingScroll: !!(p.verse && p.verse > 1),
      scrollY: 0,
      back: [],
      fwd: [],
      // A phone drops the override: the chip that sets a pane's language is on
      // the pane strip, which is `display: none` under 700px (Shell.svelte), so a
      // pane restored into German there is one the reader cannot change. The app
      // language in Settings is the phone-width control.
      lang: this.narrow ? undefined : p.lang || undefined,
      // A restored language pane holds its layout until its engine is open
      // again — see the reopen loop below.
      langLoading: !this.narrow && !!p.lang,
    }));
    this.activePane = Math.min(Math.max(wasActive - from, 0), this.panes.length - 1);

    // Reopen the language engines the restored panes read. A pane's language
    // survives in `openPanes`, but the engine it needs lives and dies with the
    // worker: without this the first layout for a restored German pane throws
    // "the de text is not open on this device" and the pane sits blank. The depot
    // still holds the text, so this is normally an open, not a download; each
    // pane holds its layout (`langLoading`, which the layout effect waits on)
    // until the open lands.
    for (const code of new Set(this.panes.map((p) => p.lang).filter((l): l is string => !!l))) {
      void this.rpc
        .openPaneLang(code)
        .then(() => {
          for (const p of this.panes) if (p.lang === code) p.langLoading = false;
        })
        .catch((e) => {
          // The text could not be opened (offline, with the depot's copy
          // evicted): keep the reader's choice and say why the pane is empty,
          // rather than silently painting English under a Luther label.
          for (const p of this.panes) {
            if (p.lang !== code) continue;
            p.langLoading = false;
            p.langError = e instanceof Error ? e.message : String(e);
          }
        });
    }

    const mq = matchMedia("(max-width: 700px)");
    mq.addEventListener("change", () => {
      this.narrow = mq.matches;
      if (mq.matches) this.#collapseToPhone();
    });
    const wide = matchMedia("(min-width: 1100px)");
    wide.addEventListener("change", () => (this.roomy = wide.matches));

    // The device's scheme, then every later change of it, unconditionally —
    // listening only while the theme is "system" leaves this stale when the phone
    // flips to dark under an explicit theme, and switching back to System then
    // resolves against the stale answer.
    this.systemDark = this.#systemDark.matches;
    this.#systemDark.addEventListener("change", (e) => (this.systemDark = e.matches));
    // First paint. Everything after this is the two $effects in App.svelte and
    // the re-asserts below — there is no third path.
    this.applyTheme();
    this.applyChrome();

    rpc.onAuthored = () => {
      this.invalidate();
      this.studyEpoch++;
      // The write just emptied the cache the hub reads from. Re-warm at idle,
      // or the next visit to Study waits again for numbers this write changed.
      this.scheduleStudyWarm();
      // Any write can change what is due (a card added, graded, or removed —
      // and the rest cost one cheap read on a path that just paid a file write).
      this.refreshAppBadge();
    };
    // A dwell report changed the reading map and nothing else. Without this the
    // per-day cache key hides a chapter finished mid-session until the next
    // launch. "plans" rides along because plan completion is derived from the
    // reading store: a chapter finishing is the event that moves a plan's day on,
    // and a stale `read` flag leaves the chip pointing at the chapter just read.
    rpc.onReadingWrote = () => {
      this.invalidateOnly("readingBooks", "readingChapters", "plans");
      // Finishing a chapter moves the map and the plans — the two numbers the
      // hub's band leads with.
      this.scheduleStudyWarm();
    };
    rpc.onCoreReady = () => {
      // Strong's + margin notes just arrived — panels re-fetch.
      this.refresh();
      this.studyEpoch++;
      // The overlay rides in on the same stage: only now is it known whether this
      // home has one, and only now can the reader's saved preference be handed to
      // the engine, which always opens with the overlay off.
      void this.rpc.call("akjvAvailable").then((yes) => {
        this.akjvAvailable = !!yes;
        if (yes && this.config.akjvOverlay === true) {
          void this.rpc.call("setAkjvOverlay", true).then(() => {
            this.layoutEpoch++;
            this.refresh();
            this.studyEpoch++;
          });
        }
      });
    };
    rpc.onWarmReady = () => {
      // A study opened while the warm was still running answers with only the
      // sections whose indexes existed — the engine will not build one inside a
      // tap, which froze the worker for 22 seconds on a phone. They exist now, so
      // re-fetch and the panel fills in.
      this.refresh();
      this.studyEpoch++;
      // This stage wipes the cache, so it is also where the hub's warm has to
      // be re-taken — a warm from before it would have been thrown away.
      this.scheduleStudyWarm();
    };
    // Debug handle for the console (and the repo's headless probes).
    (globalThis as any).__plumbline = this;

    rpc.onPersistFailed = (info) => (this.persistFailed = info);
    // Whatever went wrong has stopped going wrong — take the notice down rather
    // than leaving the reader to wonder whether their note is safe.
    rpc.onPersistOk = () => (this.persistFailed = null);

    // Flush the session (including the scroll verse) when the tab hides or
    // unloads.
    document.addEventListener("visibilitychange", () => {
      if (document.visibilityState === "hidden") this.flushSession();
    });
    addEventListener("pagehide", () => this.flushSession());

    // The moments a UA can have re-derived the bar with nothing in our DOM
    // moving: a bfcache restore, a return to the foreground, and the activity
    // re-creation a foldable performs when it is opened or closed. No state of
    // ours changed, so no $effect re-runs and nothing puts the tags back — a dark
    // page under a light bar, and it stays there.
    //
    // The moment these cannot reach: a re-creation that RELOADS the page with the
    // bar still wrong, where the UA is on the theme colour baked into the WebAPK
    // at install time and no longer consults the DOM. That half lives in the
    // manifest, which declares no `theme_color` at all, so these tags are the only
    // claim in existence.
    //
    // A list on purpose: a fourth moment gets added here rather than becoming a
    // fourth mechanism. `applyChrome` carries the page's edge-to-edge opt-in
    // too ([[reclaimEdges]]) — the home indicator's bar is lost the same way and
    // at the same moments as the status bar's colour.
    addEventListener("pageshow", () => this.applyChrome());
    this.checkBackupReminder();
    document.addEventListener("visibilitychange", () => {
      if (document.visibilityState !== "visible") return;
      this.applyChrome();
      this.checkBackupReminder();
      // The same moment is when the SEATING can have changed under a page that
      // never reloaded: Saturday night's app, brought back in the pew. Boot's
      // question, asked again — with the restore, because a different seating
      // on the way back in is exactly "opening the app at church". Only here,
      // not on pageshow: a bfcache restore raises this event as well, and a
      // fresh load has just asked in the constructor.
      void this.#reseat(true);
    });
    // And the moment that raises no event at all: the service window opening
    // or closing under an app left open on the lectern. Until a save or a
    // lock-and-unlock re-asked, the seating was whatever it had been — and
    // with it the Sunday verse numbers and the bar's service mark
    // (maintainer, 2026-11-29: "today at church my time-sensitive verse
    // numbers didn't work"). Write-side only, as a save's ask is: the reader
    // is already here and must not be moved. Not while hidden — a background
    // tick would move the seating before the return to the foreground could
    // find it changed, and that return is what reopens the seating's place.
    setInterval(() => {
      if (document.visibilityState === "visible") void this.#reseat(false);
    }, 60_000);
    // Trailing-debounced: a fold sweeps through dozens of intermediate sizes and
    // only the one it settles at is worth a write.
    let chromeResize: ReturnType<typeof setTimeout> | undefined;
    addEventListener("resize", () => {
      clearTimeout(chromeResize);
      chromeResize = setTimeout(() => this.applyChrome(), 200);
    });
  }

  /** A save to this device's storage failed. Sticky rather than a toast that
   *  fades while the reader looks away — their note exists only in this tab until
   *  it lands. Deliberately absent from `dismissTransient`: it is a warning about
   *  their data, not a surface they navigated into. */
  persistFailed = $state<{ detail: string; retrying: boolean } | null>(null);

  /** Try the failed save again — what the notice's button does. Resets the
   *  worker's backoff ladder, so a reader who has just freed some space gets a
   *  full set of attempts rather than the tail of the last set. */
  retryPersist(): void {
    this.rpc.flush().catch(() => {
      /* a dead worker already has its own report; this is not the place */
    });
  }

  /** Everything that must reach the disk before this tab may be frozen: the
   *  config snapshot, then the authored data the worker is still holding behind
   *  its 50 ms debounce. `flushConfig` alone left a note written moments ago in
   *  memory only — a hidden page's timers are frozen, so the debounce may never
   *  fire, and a discarded tab takes the note with it. */
  flushSession(): void {
    this.flushConfig();
    // After flushConfig, and the order matters: the RPC is ordered, so the
    // configSave message is already queued when the flush arrives and the flush's
    // persist carries it too.
    if (!this.restoring) this.retryPersist();
  }

  /** A restore is pending reload — nothing may persist over it. */
  restoring = false;
  /** Boot's seating question has been answered (`#reseat(true)` in the
   *  constructor, whichever way it returned). Nothing that saves the config
   *  may run before it: a save's snapshot files the live pane under the current
   *  seating, and a save that lands before the stored seating has reopened
   *  overwrites that seating with the plain last position (session-slots.spec,
   *  red in CI 2026-10-30 when the weekly feature tile's first pick saved at
   *  boot — it no longer saves at all, and waits for this anyway). */
  seated = $state(false);

  #configSnapshot(): any {
    this.config.openPanes = this.panes.map((p, i) => ({
      book: p.book,
      chapter: p.chapter,
      verse: this.#firstVisibleVerse(i),
      // Additive both ways: an unset language writes no key, so a reader who
      // never used the feature keeps writing the file they always did.
      ...(p.lang ? { lang: p.lang } : {}),
    }));
    this.config.activePane = this.activePane;
    // This seating's slot carries the same live position as openPanes, verse
    // included: the boot restore prefers the slot, so a chapter-only slot would
    // win the restore with no verse in hand and reopen at the top of the chapter.
    // The active pane, not pane 0, or folding a desktop's panes reopens on the
    // leftmost reference instead of the passage under the reader's eye.
    const active = this.panes[this.activePane] ?? this.panes[0];
    if (this.slot && active) {
      const verse = this.#firstVisibleVerse(this.panes.indexOf(active));
      (this.config.slots ??= {})[this.slot] = {
        book: active.book,
        chapter: active.chapter,
        ...(verse ? { verse } : {}),
      };
    }
    this.config.firstRun = undefined;
    return JSON.parse(JSON.stringify(this.config));
  }

  /**
   * The stock thread "share the gospel" opens when the reader has not chosen
   * another. The name of the shipped thread, and the fallback for a chosen one
   * that has since been renamed or deleted.
   */
  static readonly GOSPEL_THREAD_DEFAULT = "How to Be Saved";

  /**
   * The thread the Share screen's gospel button (and the first-run path of the
   * same name) opens.
   *
   * An empty setting means the default rather than "none", and so does one naming
   * a thread that no longer exists — deleting the thread you chose leaves the
   * button working. Checked against the loaded threads when they are known;
   * before they load the name is handed over as-is and PresentHost falls back to
   * its picker.
   */
  gospelThread(): string {
    const chosen = String(this.config.gospelThread ?? "").trim();
    const threads = (this.q("threads")?.threads ?? []) as {
      name: string;
      lang?: string | null;
      gospelDefault?: boolean;
    }[];
    if (chosen && (!threads.length || threads.some((t) => t.name === chosen))) return chosen;
    // Nothing chosen (or the choice is gone): the per-language default —
    // core::thread::gospel_default's rule, applied to the flags the threads
    // wire carries. The stock thread flagged for the reader's language, else
    // the one flagged for English, else the constant while threads load.
    const flagged = (l: string): string | undefined =>
      threads.find((t) => t.gospelDefault && t.lang === l)?.name;
    return flagged(lang()) ?? flagged("en") ?? Session.GOSPEL_THREAD_DEFAULT;
  }

  /** Write the reader's config once, on the boot that found none.
   *
   *  The welcome used to do this: choosing a path wrote the config on the way
   *  out, so a fresh install always had one. With no first run nothing writes it
   *  until the reader changes a setting, which left a brand-new install with no
   *  config file at all, and no record of its defaults. Written once so the defaults this build
   *  chose are the ones a later build reads back, instead of being re-derived
   *  from whatever the defaults have become by then. */
  writeConfigOnFirstBoot(firstRun: boolean): void {
    if (firstRun) this.flushConfig();
  }

  /** Save immediately (tab hide/close) — no debounce. */
  flushConfig(): void {
    if (this.restoring) return;
    if (this.#saveTimer) clearTimeout(this.#saveTimer);
    void this.rpc.static("configSave", this.#configSnapshot());
    // The boot snapshot resumes at this scroll (localStorage: synchronous,
    // safe in pagehide).
    try {
      localStorage.setItem("plumbline:lastScroll", String(this.panes[0]?.scrollY ?? 0));
    } catch {
      /* fine — the snapshot starts at the top */
    }
  }

  /** Paint the resolved palette onto the document. One of the two writers at the
   *  end of the pipeline (state → derived → writer); the other is
   *  [[applyChrome]]. Neither decides anything — see [[palette]].
   *
   *  Roles the next palette does not carry are removed rather than left behind:
   *  an inline `--*` on `<html>` outranks the stylesheet, so a var written once
   *  and never cleared keeps painting under every theme after it. That includes
   *  the ones the pre-paint script wrote from last session's cache, which is why
   *  the first set is seeded from that cache rather than from an empty set. */
  applyTheme(): void {
    const root = document.documentElement;
    const pal = this.palette;
    if (!this.#paletteKeysApplied) {
      this.#paletteKeysApplied = new Set();
      try {
        const cached = JSON.parse(localStorage.getItem("plumbline:palette") || "null");
        for (const k in cached ?? {}) if (typeof cached[k] === "string") this.#paletteKeysApplied.add(k);
      } catch {
        /* nothing cached: there is nothing stranded to clear */
      }
    }
    const next = new Set<string>();
    for (const [k, v] of Object.entries(pal))
      if (typeof v === "string") {
        root.style.setProperty(`--${k}`, v);
        next.add(k);
      }
    for (const k of this.#paletteKeysApplied) if (!next.has(k)) root.style.removeProperty(`--${k}`);
    // A theme that glows (`palette.glow`): app.css draws the halo off this.
    root.toggleAttribute("data-glow", pal.glow === true);
    this.#paletteKeysApplied = next;
    // The boot snapshot paints before the engine exists — it needs last
    // session's palette without asking the worker.
    try {
      localStorage.setItem("plumbline:palette", JSON.stringify(pal));
      // The theme CHOICE, close-safe. The config save that carries it to the
      // home is debounced and posted to the worker, so a mobile background that
      // freezes the timer and then discards the tab can lose it — the reader
      // picks a theme and it is gone next launch. localStorage is synchronous
      // and survives pagehide, so this write always lands; the
      // boot reconcile trusts it over a home config that may not have caught up.
      localStorage.setItem("plumbline:themeChoice", this.config.theme ?? "system");
    } catch {
      /* storage full/blocked: the snapshot just paints in default light */
    }
  }

  /** Point the browser/OS chrome at WHATEVER IS PAINTED UNDER IT.
   *
   *  Two separate things ride on this, and both are the UA's to draw, not ours:
   *
   *  `theme-color` — in an installed PWA the bar is transparent and the page
   *  paints through it, so the tag no longer colours the bar; it only decides
   *  whether the clock and battery come out light or dark. EVERY tag, not the
   *  first: index.html ships a light-scoped and a dark-scoped pair for the
   *  pre-script paint, and a UA takes the first whose media MATCHES, so on a
   *  dark-mode phone the SECOND is the live one (2026-08-25).
   *
   *  `color-scheme` — the controls the browser draws out of our reach: the
   *  scrollbars, and Settings' Sunday-service `<input type="time">`, whose clock
   *  glyph and spinner are UA-drawn and follow this and nothing else. It was
   *  declared exactly once in the tree, inside index.html's `<noscript>`, which
   *  (as the comment there says) a scripting browser never parses — so the app
   *  had never set it, the UA assumed light, and the clock came out near-black
   *  on a dark theme's `--popup`: invisible, on a control whose icon IS the
   *  affordance (maintainer, 2026-08-26).
   *
   *  And the input is NOT simply the reader's theme. Present and Sing are
   *  `position: fixed` OVER the status bar — they carry `--safeTop` as their own
   *  padding for exactly that reason — and both are deliberately fixed-light,
   *  because they are the screens you hand across or hold up in daylight. So
   *  while either is open, the cream THEY paint is what sits under the clock,
   *  and the chrome has to follow them rather than the theme. It did not: on a
   *  dark theme the tags still named a dark paper, Chrome picked white icons to
   *  suit it, and drew a white clock and battery onto that cream — washed out,
   *  intermittently, because it only happens on those two screens (maintainer,
   *  2026-08-26). This is the half of that report which 09262db did not reach:
   *  that fix made the tags agree with the READER'S THEME, and these two screens
   *  deliberately do not follow it.
   *
   *  All of that is ONE derivation now — [[chrome]] — because three fixes in a
   *  row moved WHICH tag was written and never when, or from what. That is the
   *  answer; this is only the writer. */
  applyChrome(): void {
    // The edges first, the colour second: the colour write is also what makes
    // Chrome look again at whether the page is drawing under the bars, so the
    // opt-in has to be on the wire before it (see [[reclaimEdges]]). Both are
    // reported over the frame's own channel, in order, so the synchronous
    // sequence is the ordering — and there is deliberately NO deferred second
    // write: a rewrite on a timer is a rewrite without an event behind it,
    // which is the one thing chrome-reassert.spec.ts's control step forbids
    // (it failed CI on the v0.74.0 tag for exactly that, 2026-09-23).
    this.#reclaimEdges();
    this.#writeChrome();
  }

  #writeChrome(): void {
    // ONE pair, written together. Which colour and which polarity is
    // [[chrome]]'s question, not this function's — this only puts the answer in
    // the DOM, and always both halves of it.
    const { color, dark } = this.chrome;
    document.documentElement.style.colorScheme = dark ? "dark" : "light";
    for (const m of document.querySelectorAll('meta[name="theme-color"]')) {
      // REMOVE then set, even when the value is unchanged. A UA that has
      // re-derived the bar on its own (see the re-assert listeners in the
      // constructor) is holding an answer that did not come from these tags,
      // and writing the same string back is not a mutation it has to notice.
      // Taking the attribute away is.
      m.removeAttribute("content");
      m.setAttribute("content", color);
    }
  }

  /** THE HOME INDICATOR'S BAR IS WHITE, sometimes (maintainer, 2026-09-23: Nord,
   *  portrait, "intermittent depending on when I open the app vs switch to it").
   *
   *  White is no colour of ours, and the page cannot have painted it: in
   *  portrait the destination bar carries the inset in `--paneNavBg`, and the
   *  palette is on the root before the shell mounts. It is Android's navigation
   *  bar, drawn OPAQUE by Chrome in the platform default — white on a light-mode
   *  phone — instead of transparent with the page showing through. Chrome's
   *  `BaseCustomTabActivity.updateNavigationBarColor` has exactly two states: while
   *  the window draws edge-to-edge the bar is transparent and follows the page;
   *  when it does not, the bar takes the manifest's baked `theme_color` and never
   *  the live one — and this manifest bakes none (manifest.spec.ts, 2026-08-28),
   *  so "we leave the navigation bar to the platform default".
   *
   *  Edge-to-edge is what `viewport-fit=cover` in index.html asks for, and the
   *  intermittency is the ask going unheard: Blink reports the value to the
   *  browser ONCE, when it changes (`ViewportData::UpdateViewportDescription`),
   *  and a cold launch can have the report land before Chrome's tab is listening.
   *  Nothing in our DOM moved, so nothing re-sends it — until a switch back to the
   *  app re-creates the state, which is why switching to it "fixes" it. The same
   *  shape as the theme-color tags (constructor, the re-assert list), and the
   *  same remedy: at each of those moments, and once at boot, take the opt-in
   *  away and put it back, which is a change Blink has to report.
   *
   *  Only while the BOTTOM inset reads 0px — and the bottom alone, which the
   *  first cut of this got wrong (v0.74.0 gated on all four). The screenshot
   *  that came back the same day showed the page under the status bar, so the
   *  top inset was present, and a strip of `#fcf9f4` under the home indicator:
   *  the manifest's `background_color`, the window behind a transparent bar
   *  that the page had not been extended under. Chrome does the two edges
   *  through two mechanisms — the cutout controller takes the top on the
   *  viewport-fit report, the tab's edge-to-edge controller takes the bottom —
   *  so a launch can land half extended, and a gate on "any inset" sat silent
   *  in exactly that state. A page already under the home indicator has a
   *  bottom inset on any phone (gesture bar or button bar), and flipping its
   *  opt-in would drop it out of edge-to-edge and back for nothing; a bottom of
   *  0 with a status bar above is the half-extended launch, and on a desktop
   *  the viewport tag means nothing at all. `e2e/chrome-reassert.spec.ts`. */
  #reclaimEdges(): void {
    const root = document.documentElement;
    const inset = getComputedStyle(root);
    const px = (name: string): number => parseFloat(inset.getPropertyValue(name)) || 0;
    if (px("--safeBottom") > 0) return;
    const meta = document.querySelector<HTMLMetaElement>('meta[name="viewport"]');
    const content = meta?.getAttribute("content") ?? "";
    if (!meta || !content.includes("viewport-fit=cover")) return;
    meta.setAttribute("content", content.replace("viewport-fit=cover", "viewport-fit=auto"));
    meta.setAttribute("content", content);
  }

  /** Point the DOCUMENT at the chrome face and THIS THREAD's canvas at the
   *  scripture face. Synchronous and safe to call before the faces have
   *  downloaded — CSS swaps the chrome in when it lands, and the reader canvas
   *  is only painted after [[setTextFont]] has awaited the face.
   *
   *  Type and colour are independent axes: this is the twin of [[applyTheme]]
   *  and neither one consults the other. */
  applyFonts(): void {
    // THROUGH `readerFace`, both of them: an RTL language reads its script face
    // whatever the config holds — see lib/i18n.svelte.ts. The config is not
    // rewritten, so the reader's own choice survives a round trip through
    // Arabic; only what is APPLIED (and hinted to the next boot) is resolved.
    const chrome = readerFace(this.config.chromeFont ?? DEFAULT_FONT);
    const text = readerFace(this.config.textFont ?? DEFAULT_FONT);
    document.documentElement.style.setProperty("--chrome-font", fontStackFor(chrome));
    setReaderFont(text);
    try {
      // The boot snapshot paints chrome before the engine exists, for the same
      // reason the palette is cached here; and the NEXT boot guesses the
      // scripture face from this, so the worker can start downloading it
      // alongside the pack instead of after the config arrives (App.svelte
      // `hintedTextFont`). The RESOLVED face, so an Arabic session's next boot
      // measures with the face it will actually read.
      localStorage.setItem("plumbline:chromeFont", chrome);
      localStorage.setItem("plumbline:textFont", text);
    } catch {
      /* storage full/blocked: the snapshot paints in the default face */
    }
  }

  /** The scripture face. Both threads have to hold it BEFORE anything re-lays:
   *  the worker measures and this thread paints, and a layout measured against
   *  the fallback and painted in the chosen face wraps where it is not drawn. */
  async setTextFont(token: string): Promise<void> {
    this.config.textFont = token;
    this.saveConfig();
    // The face APPLIED is the resolved one (see applyFonts): the config carries
    // the choice, both threads carry what the current language reads.
    const face = readerFace(token);
    setReaderFont(face);
    // ORDER MATTERS, as in `setAkjvOverlay`: both sides first, relayout after.
    // `document.fonts.load` is what makes the main thread's canvas paint the
    // real face rather than the fallback it would otherwise have cached.
    const family = FONT_CSS_FAMILY[face] ?? FONT_CSS_FAMILY[DEFAULT_FONT];
    await Promise.all([
      this.rpc.setTextFont(face),
      document.fonts.load(`18px "${family}"`),
      document.fonts.load(`bold 18px "${family}"`),
      FONT_FILES[face]?.italic ? document.fonts.load(`italic 18px "${family}"`) : Promise.resolve(),
    ]);
    this.layoutEpoch++;
    this.invalidate();
  }

  /** The chrome face. No relayout: nothing the ENGINE measured changes, only
   *  what CSS paints the controls with. */
  setChromeFont(token: string): void {
    this.config.chromeFont = token;
    this.applyFonts();
    this.saveConfig();
  }

  /** A pane's first visible verse (for cross-session scroll restore). */
  #firstVisibleVerse(idx: number): number | undefined {
    const pane = this.panes[idx];
    if (!pane) return undefined;
    // A scroll target not yet consumed IS the position — the pane just hasn't
    // laid out yet. Without this, a flush in the sub-second between boot (or a
    // navigation) and the first layout reads geometry that isn't there, writes
    // the position verse-less, and loses the very place it was restoring to.
    if (pane.pendingScroll && pane.targetVerse && pane.targetVerse > 1) return pane.targetVerse;
    const geom = this.paneVerseGeom[idx];
    if (!geom) return undefined;
    let best: number | undefined;
    let bestY = Infinity;
    for (const [v, g] of geom)
      if (g.y + g.h > pane.scrollY && g.y < bestY) {
        bestY = g.y;
        best = v;
      }
    return best && best > 1 ? best : undefined;
  }

  /** Persist config (debounced) — pane set, zoom, theme, history. */
  /** The week's feature tile is dealt with — Done, or Open — and the chip
   *  stands down until the next week picks another. */
  spotlightDone(): void {
    const sp = this.config.spotlight;
    if (!sp) return;
    this.config.spotlight = { ...sp, done: true };
    this.saveConfig();
  }

  saveConfig(): void {
    // The seating first — write-side only, no restore — so the snapshot 300 ms
    // from now is filed under the seating it is being made in. The answer is a
    // few ms away; the debounce is the rest. See #reseat for why this ordering
    // is what keeps a mid-service resume from restoring last week's passage.
    void this.#reseat(false);
    if (this.#saveTimer) clearTimeout(this.#saveTimer);
    this.#saveTimer = setTimeout(() => {
      if (this.restoring) return;
      void this.rpc.static("configSave", this.#configSnapshot());
    }, 300);
  }

  #pushHistory(book: string, chapter: number): void {
    const h: any[] = (this.config.history ??= []);
    // WHERE it was read, for the History sheet (historySpans.ts): a named
    // seating only — the everyday one is the absence of a mark. A stored field
    // (`config::PaneRef::slot`), and part of what an entry IS: a psalm read at
    // church and the same psalm on a Tuesday are two lines, so the dedupe is by
    // seating too. Otherwise checking a reference midweek re-files last
    // Sunday's passage as everyday reading.
    const slot = this.slot && this.slot !== "other" ? this.slot : "";
    const without = h.filter((e) => !(e.book === book && e.chapter === chapter && (e.slot ?? "") === slot));
    // Capped as the core caps it (`config::cap_history`): everyday entries and
    // each seating apart, so a week of reading cannot push Sunday off the list.
    const seen: Record<string, number> = {};
    // WHEN, as the reader's own day, for the sheet's date. An extra key the
    // core's config round trip keeps, as `slot` was before it was a field.
    this.config.history = [{ book, chapter, ...(slot ? { slot } : {}), day: localDay() }, ...without].filter((e) => {
      const k = e.slot ?? "";
      seen[k] = (seen[k] ?? 0) + 1;
      return seen[k] <= (k ? SEATING_HISTORY_CAP : HISTORY_CAP);
    });
  }

  /** The seating this session is in, resolved from the reader's own local
   *  clock (`core::session_slot`, asked through the engine so no shell can
   *  drift on when a service is). Null until boot's first answer lands, a few
   *  ms in — a save before then simply does not mark a slot, and the plain last
   *  position still covers it. The slot's passage is written by every
   *  `#configSnapshot`, so the next Sunday morning reopens THIS Sunday morning
   *  rather than Saturday night's study.
   *
   *  NOT once per launch. It was, and an installed PWA is almost never
   *  launched — it is brought back — so on Sunday in the pew the app was still
   *  in Saturday night's seating: nothing restored, and the whole service was
   *  saved to the everyday slot (maintainer, 2026-09-21: "when I'm at church on
   *  Sunday morning, it's not working"). It is asked at boot, on every return
   *  to the foreground, before every save, and once a minute while the app is
   *  on screen — see [[#reseat]]. */
  slot = $state<string | null>(null);

  /** Bumped by every navigation. A seating restore is answered by the engine a
   *  few ms after it is asked, and it must never yank someone away from a
   *  passage they chose in the meantime: the asker notes the count, the answer
   *  compares. A counter rather than a latch, because the question is now asked
   *  more than once a session. */
  #navGen = 0;

  /** Ask the core which seating NOW is, in the reader's own local date and
   *  minute, and adopt the answer as [[slot]].
   *
   *  With `restore`, a seating that DIFFERS from the one this session was in
   *  also reopens its saved place — what boot has always done, and now also
   *  what a return to the foreground does, so opening the app in the pew finds
   *  last Sunday's passage whether or not the process survived the week.
   *  Without it the answer only redirects the WRITES: every save asks first, so
   *  a service window that opens while the reader is already here moves the
   *  slot without moving them. That is what keeps a lock-and-unlock mid-sermon
   *  from restoring last week's passage over this week's — by the time the
   *  foreground asks, the slot has already moved and "unchanged" restores
   *  nothing. The two are one method on purpose, because that ordering is the
   *  whole rule.
   *
   *  Fire-and-forget at every call site: the panes are built now, the answer
   *  applies when it lands and only if the reader has not moved since. A slot
   *  never used falls through to the position already on screen. */
  async #reseat(restore: boolean): Promise<void> {
    const before = this.slot;
    const gen = this.#navGen;
    const now = new Date();
    const localDate = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(now.getDate()).padStart(2, "0")}`;
    let slot: string;
    // Service detection turned off (Settings › Advanced): every moment is the
    // everyday seating, which is what stands down all that hangs off a named
    // one — its saved place, the Sunday verse numbers, the bar's mark.
    if (this.config.serviceDetectionOff === true) {
      slot = "other";
    } else {
      try {
        slot = await this.rpc.static(
          "sessionSlotAt",
          localDate,
          now.getHours() * 60 + now.getMinutes(),
          // The configured Sunday service start (minutes since midnight), or -1
          // for "never set", which keeps the before-noon rule in the core.
          typeof this.config.sundayService === "number" ? this.config.sundayService : -1,
        );
      } catch {
        return; // no answer: the seating stands as it was
      }
      // Removed by the reader for this service (a double tap on the bar's
      // mark): the rest of this window is the everyday seating. Another
      // service, or the same one on another day, is detected as usual.
      if (slot !== "other" && readSlotDismissed() === `${localDate}|${slot}`) slot = "other";
    }
    this.slot = slot;
    if (!restore || slot === before) return;
    // The reader has gone somewhere in the few ms this took: their tap wins.
    if (gen !== this.#navGen) return;
    const seat = (this.config.slots as Record<string, any> | undefined)?.[slot];
    if (!seat?.book) return;
    // Reseed, never navigate(): this is seeding arriving with better data, not a
    // move the reader made. navigate() also claims the screen — it always lands
    // in the reader — which would stomp the destination a launch shortcut
    // (?open=review) chose on this same boot, and would stamp history for a page
    // nobody turned. The active pane, because that is the pane the seat was
    // recorded from.
    const pane = this.panes[this.activePane] ?? this.panes[0];
    if (!pane) return;
    const count = this.chapterCount(seat.book);
    pane.book = seat.book;
    pane.chapter = Math.max(1, count > 0 ? Math.min(seat.chapter, count) : seat.chapter);
    pane.targetVerse = seat.verse && seat.verse > 1 ? seat.verse : null;
    pane.pendingScroll = !!(seat.verse && seat.verse > 1);
    pane.scrollY = 0;
    pane.reached = 0;
    // The place the seating reopened goes on the seating's own history, so it
    // can be found again after the reader steps away to check a reference
    // (maintainer, 2026-11-22). Stamped with the seating, so it joins that
    // list and does not reorder everyday reading.
    this.#pushHistory(pane.book, pane.chapter);
    this.saveConfig();
  }

  /** Take the reader out of the service the app detected, until that service's
   *  window is over. The window runs up to three and a half hours and the mark
   *  had no way out short of turning detection off for good (maintainer,
   *  2026-12-06). Kept on this device, so a reload inside the window does not
   *  bring the service back. Nothing moves: the reader stays where they are,
   *  and from here their place is saved as everyday reading. */
  dismissService(): void {
    const slot = this.slot;
    if (!slot || slot === "other") return;
    try {
      localStorage.setItem(SLOT_DISMISSED_KEY, `${localDay()}|${slot}`);
    } catch {
      // No storage: it holds until the next time the seating is asked.
    }
    this.slot = "other";
    this.saveConfig();
  }

  /** Navigate a pane, recording per-pane back/forward + recents history. */
  navigate(
    paneIdx: number,
    book: string,
    chapter: number,
    verse: number | null = null,
    opts: { history?: boolean } = {},
  ): void {
    const pane = this.panes[paneIdx];
    if (!pane) return;
    // Any navigation means the reader is no longer where a seating restore in
    // flight would put them — see #reseat, which compares this count.
    this.#navGen++;
    const count = this.chapterCount(book);
    if (count > 0) chapter = Math.min(chapter, count);
    chapter = Math.max(chapter, 1);
    if (opts.history !== false && (pane.book !== book || pane.chapter !== chapter)) {
      pane.back.push({ book: pane.book, chapter: pane.chapter });
      pane.fwd = [];
    }
    pane.book = book;
    pane.chapter = chapter;
    pane.targetVerse = verse;
    pane.pendingScroll = verse != null;
    pane.scrollY = 0;
    pane.reached = 0; // a new chapter is a new reading pass
    // Going to a passage means going to the TEXT. Every route into the reader
    // funnels through here — a weave tapped in Explore, a search hit, a
    // cross-reference, the navigator — so this is the one place that has to know
    // it, rather than each caller remembering (which is how Explore-as-a-screen
    // first shipped a weave that navigated a pane nobody could see).
    this.screen = "read";
    this.activePane = paneIdx;
    this.#pushHistory(book, chapter);
    // Concept-study sweeps are generous by design (docs/READING-PLANS.md §Concept Study):
    // opening a chapter in the mode marks it swept — no dwell, any order — so
    // progress is breadth of the sweep, not time in it. Pane 0 only, the one
    // the reader is actually paging through.
    if (paneIdx === 0 && this.inConceptStudy) this.#sweepCurrent(book, chapter);
    this.saveConfig();
  }

  // ── the concept study (a concept sweep with its own reader mode) ────────────────
  /** Whether the reader is in concept-study mode — verse taps tag, the reading
   *  tracker is suspended (Shell.svelte's `target` guards on this). */
  get inConceptStudy(): boolean {
    return !!this.config.conceptStudy;
  }
  get conceptStudyId(): string {
    return this.config.conceptStudy ?? "";
  }
  /** The active concept study's preset tag, from the plans view-model — null when
   *  not in the mode, or before the plans read has landed. */
  get conceptStudyTag(): string | null {
    const id = this.conceptStudyId;
    if (!id) return null;
    const run = (this.q("plans", "")?.running ?? []).find((p: any) => p.id === id);
    return run?.tag ?? null;
  }

  #sweepCurrent(book: string, chapter: number): void {
    void this.rpc.call("conceptStudySweep", this.conceptStudyId, book, chapter).catch(() => {});
  }

  /** Start (or resume) a concept study for `tag` and enter the mode. */
  async startConceptStudy(tag: string): Promise<void> {
    const id = await this.rpc.call("conceptStudyStart", tag, nowStamp());
    if (typeof id !== "string" || id.startsWith("!")) {
      this.showToast(t("conceptStudy.startFailed"));
      return;
    }
    this.config.conceptStudy = id;
    this.saveConfig();
    this.invalidate();
    this.studyEpoch++;
    // Into the text, where the sweep happens; the current chapter counts.
    this.goRead();
    if (this.panes[0]) this.#sweepCurrent(this.panes[0].book, this.panes[0].chapter);
    this.showToast(t("conceptStudy.entered", { tag }));
  }

  /** Re-enter an existing concept study (from the Concept Study screen) without re-seeding. */
  enterConceptStudy(id: string): void {
    this.config.conceptStudy = id;
    this.saveConfig();
    // Drop the cached plans read like startConceptStudy does: the epoch alone
    // re-ran deriveds into the SAME cached object, so a resume could show the
    // run's stale tag and swept count until some other write invalidated.
    this.invalidate();
    this.studyEpoch++;
    this.goRead();
    if (this.panes[0]) this.#sweepCurrent(this.panes[0].book, this.panes[0].chapter);
  }

  /** Leave concept-study mode — the run and its gathered tag stay; taps go back to
   *  word study and the reading tracker resumes. */
  exitConceptStudy(): void {
    this.config.conceptStudy = "";
    this.saveConfig();
  }

  /** The active run's preset tag, awaited past a cold cache. A relaunch lands
   *  straight in the mode with the plans query unfetched, and a tap that
   *  silently did nothing until it warmed would swallow the reader's first
   *  gather — so this asks the engine rather than trusting the cache. */
  async #conceptStudyTagAwaited(): Promise<string | null> {
    const cached = this.conceptStudyTag;
    if (cached) return cached;
    const id = this.conceptStudyId;
    if (!id) return null;
    const plans = await this.rpc.call("plans", "").catch(() => null);
    return (plans as any)?.running?.find((p: any) => p.id === id)?.tag ?? null;
  }

  /** A verse tapped in concept-study mode: confirm, then tag it with the preset tag
   *  (creating the tag on the first one). The chapter is already swept by
   *  navigation; this is the gather. */
  async conceptStudyTagVerse(refKey: string): Promise<void> {
    if (!refKey) return;
    const tag = await this.#conceptStudyTagAwaited();
    if (!tag) {
      // A tap that silently does nothing reads as a broken mode. This happens
      // when the run behind config.conceptStudy has no record (removed
      // out-of-band, or the plans read failed) — say so and point at the fix.
      this.showToast(t("conceptStudy.noTag"));
      return;
    }
    const ok = await this.askConfirm(t("conceptStudy.tagAsk", { tag, verse: refKey }), "", t("conceptStudy.tagVerb", { tag }));
    if (!ok) return;
    const err = await this.author("tagAdd", tag, "verse", refKey, null, nowStamp());
    this.showToast(err ?? t("conceptStudy.tagged", { tag, verse: refKey }));
  }

  /** Start a built-in schedule. Its class holds one plan at a time, so a
   *  conflicting one is confirmed-then-replaced (the FFI replaces; the ask is
   *  the shell's, per the house rule about destroying a running plan). */
  async startPlan(b: { id: string; class: string; name: string }): Promise<boolean> {
    const running = (this.q("plans", "")?.running ?? []) as any[];
    const conflict = running.find((p) => p.class === b.class && p.id !== b.id);
    if (conflict) {
      const ok = await this.askConfirm(t("plans.replaceAsk", { name: b.name }), t("plans.replaceBody"), t("plans.replaceVerb"));
      if (!ok) return false;
    }
    const err = await this.author("planStart", b.id, nowStamp());
    this.showToast(err ?? t("plans.started", { name: b.name }));
    return !err;
  }

  /** Start a custom schedule built on the Plans screen. No class and no
   *  confirm: it runs beside anything, and nothing is replaced. The engine
   *  answers the new id, or an error prefixed with `!`. */
  async startCustomPlan(spans: [string, number, number][], days: number, name: string, own = ""): Promise<boolean> {
    const id = await this.rpc.call("planStartCustom", spans, days, nowStamp());
    if (typeof id !== "string" || id.startsWith("!")) {
      this.showToast(typeof id === "string" ? id.slice(1) : t("conceptStudy.startFailed"));
      return false;
    }
    // The reader's own name is a second write: the start endpoint predates it.
    if (own.trim()) await this.author("planSetName", id, own.trim());
    this.showToast(t("plans.started", { name: own.trim() || name }));
    return true;
  }

  /** Name a plan. Asked in a prompt; a blank answer clears the name back to
   *  the plan's default. */
  async renamePlan(id: string, name: string, own: boolean): Promise<void> {
    const next = await this.askText(t("plans.renameTo", { name }), own ? name : "");
    if (next === null) return;
    const err = await this.author("planSetName", id, next.trim() || null);
    if (err) this.showToast(err);
  }

  /** Start a finished plan again from day 1. No confirm: a finished plan has
   *  no place to lose. */
  async restartPlan(id: string, name: string): Promise<boolean> {
    const err = await this.author("planRestart", id, nowStamp());
    this.showToast(err ?? t("plans.started", { name }));
    return !err;
  }

  /** Remove a finished plan, confirmed: it takes the plan off the list. */
  async removePlan(id: string, name: string): Promise<void> {
    const ok = await this.askConfirm(t("plans.removeAsk", { name }), "", t("plans.removeVerb"));
    if (!ok) return;
    const err = await this.author("planStop", id);
    this.showToast(err ?? t("plans.removed", { name }));
  }

  /** Star or unstar a hymn. The favourites live in the home, so the write is an
   *  ordinary authoring call and the list re-reads through the cache. */
  async setHymnFavourite(id: string, on: boolean): Promise<void> {
    const err = await this.author("hymnFavouriteSet", id, on, nowStamp());
    if (err) this.showToast(err);
  }

  /** Pause or resume a plan. No confirm: nothing is lost either way, and the
   *  Plans screen states the plan's standing right where the button sits. */
  async setPlanPaused(id: string, paused: boolean, name: string): Promise<void> {
    const err = await this.author("planSetPaused", id, paused);
    this.showToast(err ?? t(paused ? "plans.pausedToast" : "plans.resumedToast", { name }));
  }

  /** Set a plan's icon and colour. No confirm and no toast: the card the
   *  picker sits in repaints with the choice, which is the confirmation. */
  async setPlanAppearance(id: string, icon: string | null, color: string | null): Promise<void> {
    const err = await this.author("planSetAppearance", id, icon, color);
    if (err) this.showToast(err);
  }

  /** Stop a plan (schedule or concept study) — confirmed, since it removes the
   *  plan's record. A concept study's gathered tag is untouched. */
  async stopPlan(id: string, name: string): Promise<void> {
    const ok = await this.askConfirm(t("plans.stopAsk", { name }), t("plans.stopBody"), t("plans.stopVerb"));
    if (!ok) return;
    // Leaving the mode too, if this is the concept study we are in.
    if (this.conceptStudyId === id) this.exitConceptStudy();
    const err = await this.author("planStop", id);
    this.showToast(err ?? t("plans.stopped", { name }));
  }

  /** Start a devotional. No class exclusivity and no confirm: booklets do not
   *  compete for a slot the way whole-Bible schedules do, and starting one
   *  already running keeps its banked days (the engine's no-op). */
  async startDevotional(b: { id: string; name: string }): Promise<void> {
    const err = await this.author("devotionalStart", b.id, nowStamp());
    this.showToast(err ?? t("devotional.started", { name: b.name }));
  }

  /** Pause or resume a devotional. No confirm: nothing is lost either way. */
  async setDevotionalPaused(id: string, paused: boolean, name: string): Promise<void> {
    const err = await this.author("devotionalSetPaused", id, paused);
    this.showToast(err ?? t(paused ? "devotional.pausedToast" : "devotional.resumedToast", { name }));
  }

  /** Stop a devotional — confirmed, because it removes the record of which days
   *  were read, and a reader 20 days in cannot get that back. */
  async stopDevotional(id: string, name: string): Promise<void> {
    const ok = await this.askConfirm(t("devotional.stopAsk", { name }), t("devotional.stopBody"), t("devotional.stopVerb"));
    if (!ok) return;
    if (this.devotionalAt?.id === id) this.goRead();
    const err = await this.author("devotionalStop", id);
    this.showToast(err ?? t("devotional.stopped", { name }));
  }

  /** Bank a day — the Done at the foot of the page, and the ONLY signal that a
   *  devotional day was read (nothing observable says a reflection was
   *  reflected on). The local day is what holds tomorrow's entry back. */
  async markDevotionalDone(id: string, day: number): Promise<string | null> {
    const err = await this.author("devotionalDone", id, day, localDay());
    if (!err) this.showToast(t("devotional.doneToast"));
    else this.showToast(err);
    return err;
  }

  historyStep(paneIdx: number, dir: -1 | 1): void {
    const pane = this.panes[paneIdx];
    if (!pane) return;
    const from = { book: pane.book, chapter: pane.chapter };
    const entry = dir < 0 ? pane.back.pop() : pane.fwd.pop();
    if (!entry) return;
    (dir < 0 ? pane.fwd : pane.back).push(from);
    pane.book = entry.book;
    pane.chapter = entry.chapter;
    pane.targetVerse = null;
    pane.reached = 0;
    pane.pendingScroll = false;
    pane.scrollY = 0;
    this.activePane = paneIdx;
    // History is navigation too: arriving at a chapter sweeps it, same as
    // navigate() — mouse-button 4/5 steps were the one route into a chapter
    // that left no mark on a concept study's coverage.
    if (paneIdx === 0 && this.inConceptStudy) this.#sweepCurrent(pane.book, pane.chapter);
    this.saveConfig();
  }

  /** The chapter one step from a pane's, crossing into the adjacent book of
   *  the canon; null at either end of the Bible. */
  adjacentChapter(paneIdx: number, dir: -1 | 1): { book: string; chapter: number } | null {
    const pane = this.panes[paneIdx];
    if (!pane) return null;
    const count = this.chapterCount(pane.book) || 1;
    const chapter = pane.chapter + dir;
    if (chapter >= 1 && chapter <= count) return { book: pane.book, chapter };
    const books: any[] = this.q("toc")?.books ?? [];
    const i = books.findIndex((b) => b.id === pane.book);
    const adj = books[i + dir];
    if (!adj) return null;
    return { book: adj.id, chapter: dir < 0 ? Number(adj.chapters) || 1 : 1 };
  }

  /** ±1 chapter with cross-book stepping (canon-adjacent, like the desktops). */
  stepChapter(paneIdx: number, dir: -1 | 1): void {
    const to = this.adjacentChapter(paneIdx, dir);
    if (to) this.navigate(paneIdx, to.book, to.chapter);
  }

  // ── the address bar: one bookmarkable address per chapter ───────────────────
  //
  // Nothing was bookmarkable before this (audit item D-05): every chapter in the
  // Bible lived at `/`, so a reader could not send anyone a passage without
  // going through the verse-share menu, and a browser reload was the only way
  // back to where they were.

  /** Pane 0's chapter as a hash route — `#/John/3`.
   *
   *  The book travels as its OSIS ID (`John`, `1John`, `Song`), never as the
   *  display name: the id is the frozen wire form, it is a single word so nothing
   *  in it needs escaping, and it is the form `public/404.html` already forwards
   *  intact (e2e/entry.spec.ts). */
  static hashRoute(book: string, chapter: number): string {
    return `#/${book}/${chapter}`;
  }

  /**
   * The chapter an address asks for, or null when it asks for nothing we have.
   *
   * Liberal on the way IN — `#/john/3` and `#/1 John/3` both resolve, because
   * these get hand-typed and forwarded through mail clients — and strict about
   * the answer: an unknown book or an out-of-range chapter returns null so every
   * caller falls back to the restored session. A blank reader is the one thing a
   * bad link must never produce.
   *
   * Resolved against the TOC, so callers need it loaded — it is prefetched at
   * boot and pinned in the cache ([[PINNED_READS]]).
   */
  routeFromHash(hash: string): { book: string; chapter: number } | null {
    let raw = hash;
    try {
      raw = decodeURIComponent(hash);
    } catch {
      /* a stray % is simply an address we don't understand */
    }
    const m = /^#\/([^/]+)\/(\d{1,3})$/.exec(raw);
    if (!m) return null;
    const want = m[1].toLowerCase().replace(/\s+/g, "");
    const books: any[] = this.q("toc")?.books ?? [];
    const hit =
      books.find((b) => String(b.id).toLowerCase() === want) ??
      books.find((b) => String(b.name).toLowerCase().replace(/\s+/g, "") === want);
    if (!hit) return null;
    const chapter = Number(m[2]);
    if (chapter < 1 || chapter > (Number(hit.chapters) || 0)) return null;
    return { book: String(hit.id), chapter };
  }

  /**
   * Mirror pane 0 into `location.hash`.
   *
   * REPLACE, never push. A reader flicking through Psalms would otherwise need
   * forty Back presses to get out of the app; pushing is reserved for surfaces,
   * where Back means "close this" ([[pushSurfaceEntry]]).
   *
   * The search string is carried through untouched: App.svelte strips `?at=` /
   * `?church=` on purpose, and this must neither resurrect them nor drop a query
   * it was not asked to drop. `history.state` is carried through for the same
   * reason — see [[pushSurfaceEntry]].
   */
  syncUrl(): void {
    const pane = this.panes[0];
    if (!pane) return;
    const url = location.pathname + location.search + Session.hashRoute(pane.book, pane.chapter);
    if (url === location.pathname + location.search + location.hash) return;
    history.replaceState(history.state, "", url);
  }

  /**
   * Whether a history entry we pushed for an open surface is still on the stack.
   *
   * An instance flag rather than a marker in `history.state`, because
   * `history.state` outlives a reload and an open sheet does not: a reader who
   * reloads while the marker is current would come back to a claim that a
   * surface is open when the app has just booted with nothing on screen.
   */
  #surfaceEntry = false;
  /** A `history.back()` WE asked for is in flight, to hand back an entry whose
   *  surface has already closed some other way. It must not be mistaken for the
   *  reader pressing Back — see [[dropSurfaceEntry]]. */
  #spending = false;

  /** Give an open surface its own history entry, so the phone's Back button
   *  closes the surface instead of leaving the PWA — the behaviour Android has
   *  had since it shipped (BackHandler in StudyScreen / Memorize / Present). One
   *  entry for the whole stack, because `dismissTransient` closes the stack. */
  pushSurfaceEntry(): void {
    // Never while a spend is in flight: `history.back()` is queued as a delta, so
    // pushing under it would send the traversal somewhere nobody asked for. The
    // spend lands in a task and re-pushes then if a surface has re-opened.
    if (this.#surfaceEntry || this.#spending) return;
    this.#surfaceEntry = true;
    history.pushState(null, "", location.href);
  }

  /** The surface closed some other way (Escape, its own ✕, a destination tap):
   *  hand the entry back now, or the reader's next Back press does nothing at
   *  all. Not `#surfaceEntry = false` on the spot — the popstate handler has to
   *  be able to tell our own traversal from the reader's. */
  dropSurfaceEntry(): void {
    if (!this.#surfaceEntry || this.#spending) return;
    this.#spending = true;
    history.back();
  }

  /**
   * Wire the address bar to this session. Called once, after the TOC is in.
   */
  installRouter(): void {
    this.syncUrl();
    addEventListener("popstate", () => {
      // Neither branch below ROUTES, and that is the whole reason the flags
      // exist. Because chapter turns replace instead of pushing, the entry under
      // a surface entry still holds whatever address it was last stamped with,
      // which can be several chapters stale — a weave tapped in Explore moves the
      // reader while the surface entry is the current one. Routing from that
      // stale address would drag them back to the chapter they left, so both
      // branches re-stamp the entry they land on instead.
      if (this.#spending) {
        this.#spending = false;
        this.#surfaceEntry = false;
        this.syncUrl();
        // Something re-opened while the traversal was in flight (a menu action
        // that closes itself and then awaits the engine before raising a prompt).
        // It gets its own entry now rather than inheriting a spent one.
        if (this.transientOpen) this.pushSurfaceEntry();
        return;
      }
      if (this.#surfaceEntry) {
        this.#surfaceEntry = false;
        // ONE layer, not the stack: the same ladder Escape climbs. While layers
        // remain the entry is re-armed, so the next press peels the next layer —
        // Back walks down exactly the way the reader walked up.
        this.popOneLayer();
        this.syncUrl();
        if (this.transientOpen) this.pushSurfaceEntry();
        return;
      }
      this.#routeFromUrl();
    });
    // Editing the fragment in the address bar is a navigation rather than a
    // traversal, so it arrives here and not as a popstate.
    addEventListener("hashchange", () => this.#routeFromUrl());
  }

  /** Take the current address as a navigation request. An address we cannot read
   *  is answered by putting the real one back, never by moving the reader. */
  #routeFromUrl(): void {
    const pane = this.panes[0];
    if (!pane) return;
    const to = this.routeFromHash(location.hash);
    if (!to) {
      this.syncUrl();
      return;
    }
    // Already there: do NOTHING. `navigate` resets the scroll offset and the
    // banded verse, so answering a no-op traversal with it would throw a reader
    // who is halfway down a chapter back to verse 1.
    if (to.book === pane.book && to.chapter === pane.chapter) return;
    this.navigate(0, to.book, to.chapter);
  }

  /** Fold a foldable, and the reader must land somewhere they can steer from.
   *
   *  `maxPanes` was only ever enforced where panes are CREATED (`addPane`) and
   *  where they are RESTORED at boot — never when the width changed under a
   *  running app. So a foldable opened to two panes and then shut kept both, on
   *  a layout that assumes one: the connector overlay mounts (its own comment
   *  says a phone never has one), and the pane strip that would let you close
   *  the extra pane is hidden at that width.
   *
   *  The language is the half that stranded the maintainer (2026-08-26): they
   *  opened the fold, split a pane, switched it to German, and folded — and the
   *  passage was "basically stuck on German", because the chip that sets a
   *  pane's language is ON that hidden strip. A phone's language control is the
   *  app-wide one in Settings, so collapsing hands the pane back to it rather
   *  than leaving an override with no way to undo it.
   *
   *  The pane KEPT is the active one, not the first — the same choice the boot
   *  restore makes, and for the same reason: you should still be looking at
   *  what you were reading. */
  #collapseToPhone(): void {
    const keep = this.panes[this.activePane] ?? this.panes[0];
    if (!keep) return;
    let changed = false;
    if (this.panes.length > 1) {
      this.panes = [keep];
      this.activePane = 0;
      changed = true;
    }
    if (keep.lang) {
      keep.lang = undefined;
      keep.langLoading = false;
      keep.langError = undefined;
      // The chapter is about to be laid out in a different text; the geometry
      // cached for the old one is not this one's (the `setPaneLang` stance).
      keep.scrollY = 0;
      changed = true;
    }
    if (!changed) return;
    this.saveConfig();
    void this.releaseUnusedLangs();
  }

  /** How many reading panes fit: one on a phone, two on a foldable or a small
   *  laptop, three when there is real room. The split control reads the same
   *  number, so what the button offers and what `addPane` allows cannot drift. */
  get maxPanes(): number {
    return this.narrow ? 1 : this.roomy ? 3 : 2;
  }

  addPane(afterIdx: number): void {
    if (this.panes.length >= this.maxPanes) return;
    const src = this.panes[afterIdx];
    this.panes.splice(afterIdx + 1, 0, {
      book: src.book,
      chapter: src.chapter,
      targetVerse: null,
      pendingScroll: false,
      scrollY: 0,
      back: [],
      fwd: [],
    });
    this.activePane = afterIdx + 1;
    this.saveConfig();
  }

  closePane(idx: number): void {
    if (this.panes.length <= 1) return;
    this.panes.splice(idx, 1);
    this.activePane = Math.min(this.activePane, this.panes.length - 1);
    this.saveConfig();
    // Closing the only German pane hands that Bible back.
    void this.releaseUnusedLangs();
  }

  setZoom(size: number): void {
    this.config.bodySize = Math.min(Math.max(size, 12), 48);
    this.saveConfig();
  }

  /** The one transient toast. ONE AT A TIME, AND THE NEWEST WINS ITS WHOLE
   *  STAY: a second message replaces the first and the clock restarts. This
   *  used to arm a fresh timer without disarming the last, so a toast raised
   *  inside the previous one's 2.2 s was cleared by the PREVIOUS timer — a
   *  "Tagged…" that came 1.5 s after a "Copied" showed for 0.7 s (the flash
   *  the maintainer reported, 2026-08-25). */
  #toastTimer: ReturnType<typeof setTimeout> | null = null;
  showToast(msg: string): void {
    if (this.#toastTimer !== null) clearTimeout(this.#toastTimer);
    this.toast = msg;
    this.#toastTimer = setTimeout(() => {
      this.toast = null;
      this.#toastTimer = null;
    }, toastDuration(msg));
  }

  /** Whether this home carries a usable overlay — the toggle hides without it
   *  rather than offering a switch that does nothing. Set once stage 2 lands. */
  akjvAvailable = $state(false);
  /** Bumped when something that changes the WORDS on the page changes. The
   *  reader's layout effect tracks it; `studyEpoch` only refreshes panels. */
  layoutEpoch = $state(0);

  /** Turn the plain-English overlay on or off. Engine state, so two panes can
   *  never disagree; persisted like any other reader preference; and the layout
   *  is dropped so the chapter re-lays with the new words. Reader ONLY —
   *  memorize, Present, copy and share stay KJV (core::akjv). */
  async setAkjvOverlay(on: boolean): Promise<void> {
    this.config.akjvOverlay = on;
    this.saveConfig();
    // ORDER MATTERS. The engine flag has to be set before anything re-lays, or
    // the new layout is measured against the old setting and the page keeps the
    // words it already had.
    // The reader deliberately does NOT track `config.akjvOverlay`: doing that
    // would fire a layout the instant the line above runs, which is one RPC
    // AHEAD of the call below, and it would race to the worker first.
    await this.rpc.call("setAkjvOverlay", on);
    this.layoutEpoch++;
    this.invalidate();
    this.studyEpoch++;
  }

  /** The data pack version this session booted on — half of what `?v=` stamps
   *  mean, and what the cache sweep keeps. Shown in About: the DATA moves
   *  independently of the code, so a bug report needs both. */
  packVersion = "";
  /** The wasm engine's own version string (About / boot diagnostics). */
  engineVersion = "";

  /** Re-store this build's shell and sweep every superseded version. Runs at
   *  idle after boot; also the seam the e2e sweep test drives. */
  async sweepCaches(): Promise<void> {
    // Store the shell first, then let the WORKER reclaim: it holds the pin, which
    // is the authority on which pack files this device should still have.
    const shell = await precacheShell();
    if (shell.length) await this.rpc.prune(shell);
  }

  /** A newer build is deployed and this session is still on the old one. Shown
   *  as a toast the reader can act on or ignore — never an automatic reload,
   *  which would yank the page out from under someone mid-verse. */
  updateReady = $state(false);
  /** Don't re-ask within this long of the last check (visibility fires often). */
  #lastUpdateCheck = 0;

  async checkForUpdate(force = false): Promise<boolean> {
    const now = performance.now();
    if (!force && this.#lastUpdateCheck && now - this.#lastUpdateCheck < 15 * 60_000) {
      return this.updateReady;
    }
    this.#lastUpdateCheck = now;
    if (await updateAvailable()) this.updateReady = true;
    return this.updateReady;
  }

  /** Take the update: the new index.html and its bundles are fetched on the
   *  way back up (index.html is network-first), so a plain reload is enough. */
  applyUpdate(): void {
    this.updateReady = false;
    location.reload();
  }
}

/** How long a toast stays: long enough to READ, which depends on how much it
 *  says. A flat 2.2 s fitted "Copied" and lost "Backed up 12 files as
 *  plumbline-backup-2026-08-25.zip" before the eye reached the name. 60 ms a
 *  character is a comfortable reading pace over a 1.2 s settle; floored at
 *  2.5 s (Android's LENGTH_SHORT is 2 s, LENGTH_LONG 3.5 s) and capped at 7 s
 *  so an engine's error sentence cannot squat on the screen. */
export function toastDuration(msg: string): number {
  return Math.min(7000, Math.max(2500, 1200 + 60 * msg.length));
}

let session: Session | null = null;
export function initSession(
  rpc: EngineRpc,
  boot: BootInfo,
  palettes: Record<string, any>,
  bundledOn: boolean,
): Session {
  session = new Session(rpc, boot, palettes, bundledOn);
  return session;
}
export function getSession(): Session {
  if (!session) throw new Error("session not initialized");
  return session;
}
