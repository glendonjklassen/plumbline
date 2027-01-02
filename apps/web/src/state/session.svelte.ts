import type * as W from "../engine/wire.generated";
import type { EngineAnswer, EngineArgs, EngineMethod } from "../engine/StudyEngine";
import type { StaticAnswer, StaticArgs, StaticName } from "../engine/worker-client";
import type { Demo } from "../shell/spotlight";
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
import { lang, originalOf, t, readerFace } from "../lib/i18n.svelte";

export interface PaneState {
  book: string;
  chapter: number;
  targetVerse: number | null;
  pendingScroll: boolean;
  scrollY: number;
  back: { book: string; chapter: number }[];
  fwd: { book: string; chapter: number }[];
  reached?: number;
  onScreen?: { first: number; last: number; throughChapter?: number; throughVerse?: number };
  nav?: number;
  lang?: string;
  langLoading?: number | boolean;
  langError?: string;
}

export type PanelView =
  | { kind: "wordStudy"; refKey: string; tokenIndex: number; lang?: string }
  | {
      kind: "wordUsage";
      word: string;
      code?: string;
      family?: boolean;
      books?: boolean;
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

export type MapPopup = { kind: "chord" } | { kind: "constellation" };

const HISTORY_CAP = 50;
const SEATING_HISTORY_CAP = 12;

const SLOT_DISMISSED_KEY = "plumbline:serviceDismissed";
function readSlotDismissed(): string {
  try {
    return localStorage.getItem(SLOT_DISMISSED_KEY) ?? "";
  } catch {
    return "";
  }
}

const KEY_SEP = "\0";
const STATIC_NS = "static:";

function cacheKey(method: string, args: unknown[]): string {
  return `${method}${KEY_SEP}${JSON.stringify(args)}`;
}

const PINNED_READS = ["toc", "canonSegments"];

function isPinned(key: string): boolean {
  return key.startsWith(STATIC_NS) || PINNED_READS.some((m) => key.startsWith(m + KEY_SEP));
}

const MARKS_CAP = 16;

const SUNLIT_CHROME = "#fcf9f4";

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

export type Palette = W.Palette & { glowColor?: string };
const NO_PALETTE = {} as Palette;
type AuthorMethod = { [K in EngineMethod]: EngineAnswer<K> extends string | null ? K : never }[EngineMethod];

export class Session {
  rpc: EngineRpc;
  engine: { [K in EngineMethod]: (...args: EngineArgs<K>) => Promise<EngineAnswer<K>> };

  config = $state<W.WireConfigState>({} as W.WireConfigState);

  systemDark = $state(false);

  get themeChoice(): string {
    const raw = String(this.config.theme ?? "system");
    return RETIRED_THEMES[raw] ?? raw;
  }

  readonly resolvedTheme = $derived.by((): string => this.#resolveTheme(this.themeChoice));

  #resolveTheme(t: string): string {
    const system = this.systemDark ? "nord" : "nord-light";
    if (t === "system") return system;
    return Object.hasOwn(this.#palettes, t) ? t : system;
  }

  paletteOf(token: string): Palette {
    return this.#palettes[token] ?? NO_PALETTE;
  }

  readonly palette = $derived.by((): Palette => {
    const pal = this.#palettes[this.resolvedTheme] ?? NO_PALETTE;
    const glow = this.glowOf(this.resolvedTheme);
    const glowColor = this.glowColorOf(this.resolvedTheme, "text");
    if (glow === (pal.glow === true) && !glowColor) return pal;
    return glowColor ? { ...pal, glow, glowColor } : { ...pal, glow };
  });

  glowColorOf(token: string, kind: string): string | undefined {
    const c = (this.config.glowColors ?? {})[kind];
    if (typeof c !== "string" || c === "") return undefined;
    const colours: Record<string, unknown> = this.#palettes[token] ?? {};
    const hex = colours[`plan${c.charAt(0).toUpperCase()}${c.slice(1)}`];
    return typeof hex === "string" ? hex : undefined;
  }

  glowOf(token: string): boolean {
    const pal = this.#palettes[token] ?? {};
    const own = (this.config.glowThemes ?? {})[token];
    return pal.dark === true && typeof own === "boolean" ? own : pal.glow === true;
  }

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

  setGlow(on: boolean): void {
    const token = this.resolvedTheme;
    const next: Record<string, boolean> = { ...(this.config.glowThemes ?? {}) };
    if (on === ((this.#palettes[token] ?? {}).glow === true)) delete next[token];
    else next[token] = on;
    this.config.glowThemes = Object.keys(next).length > 0 ? next : undefined;
    this.saveConfig();
  }

  setGlowColor(kind: string, token: string | undefined): void {
    const next: Record<string, string> = { ...(this.config.glowColors ?? {}) };
    if (token) next[kind] = token;
    else delete next[kind];
    this.config.glowColors = Object.keys(next).length > 0 ? next : undefined;
    this.saveConfig();
  }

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
  scrollLinked = $state(false);
  panel = $state<PanelView | null>(null);
  mapPopup = $state<MapPopup | null>(null);

  static readonly SEARCH_DEBOUNCE_MS = 180;

  searchDraft = $state("");
  searchQuery = $state("");

  #searchTimer: ReturnType<typeof setTimeout> | null = null;

  setSearch(text: string): void {
    this.searchDraft = text;
    if (this.#searchTimer) clearTimeout(this.#searchTimer);
    this.#searchTimer = null;
    if (!text.trim()) {
      this.searchQuery = text;
      return;
    }
    this.#searchTimer = setTimeout(() => {
      this.#searchTimer = null;
      this.searchQuery = this.searchDraft;
    }, Session.SEARCH_DEBOUNCE_MS);
  }

  clearSearch(): void {
    if (this.#searchTimer) clearTimeout(this.#searchTimer);
    this.#searchTimer = null;
    this.searchDraft = "";
    this.searchQuery = "";
    this.searchScope = "all";
    this.searchMatch = Session.DEFAULT_SEARCH_MATCH;
  }

  searchScope = $state("all");

  static readonly DEFAULT_SEARCH_MATCH = "forms";

  searchMatch = $state(Session.DEFAULT_SEARCH_MATCH);

  studyEpoch = $state(0);
  cacheEpoch = $state(0);
  paneVerseGeom = $state<Map<number, { y: number; h: number }>[]>([]);
  toast = $state<string | null>(null);
  showShortcuts = $state(false);
  contextMenu = $state<{ x: number; y: number; refKey: string } | null>(null);
  tagPickFor = $state<string | null>(null);
  threadPickFor = $state<string | null>(null);
  tagWeaveFor = $state<number | null>(null);
  memorizePassageFrom = $state<string | null>(null);
  copyPassageFrom = $state<string | null>(null);
  memorize = $state<
    { view: "hub" } | { view: "review"; only?: string; queue?: string[] } | { view: "stats" } | null
  >(null);

  get memorizePerDay(): number {
    const n = Number(this.config?.memorizePerDay);
    return Number.isFinite(n) && n >= 0 ? Math.floor(n) : 10;
  }

  setMemorizePerDay(n: number): void {
    const v = Number.isFinite(n) && n >= 0 ? Math.min(500, Math.floor(n)) : 10;
    if (v === this.memorizePerDay) return;
    this.config.memorizePerDay = v;
    this.saveConfig();
    this.studyEpoch++;
  }

  get prayersPerDay(): number {
    const n = Number(this.config?.prayersPerDay);
    return Number.isFinite(n) && n > 0 ? Math.floor(n) : 0;
  }

  setPrayersPerDay(n: number): void {
    const v = Number.isFinite(n) && n > 0 ? Math.min(500, Math.floor(n)) : 0;
    if (v === this.prayersPerDay) return;
    this.config.prayersPerDay = v > 0 ? v : undefined;
    this.saveConfig();
    this.studyEpoch++;
  }

  get readingWordsPerMinute(): number {
    const n = Number(this.config?.readingWordsPerMinute);
    return Number.isFinite(n) && n > 0 ? Math.floor(n) : 0;
  }

  setReadingWordsPerMinute(n: number): void {
    const v = Number.isFinite(n) && n > 0 ? Math.floor(n) : 0;
    if (v === this.readingWordsPerMinute) return;
    this.config.readingWordsPerMinute = v > 0 ? v : undefined;
    this.saveConfig();
  }

  memoryToday() {
    void this.studyEpoch;
    return this.q("memoryToday", dayStamp(), this.memorizePerDay);
  }
  showHistory = $state(false);
  showSettings = $state(false);
  settingsPage = $state("");
  showBackup = $state(false);
  backupDue = $state(false);

  checkBackupReminder(): void {
    this.backupDue = backupReminderDue();
  }

  backupReminderDone(): void {
    restartBackupClock();
    this.backupDue = false;
  }
  spotlight = $state<string | null>(null);
  demo = $state<Demo | null>(null);
  prayerNew = $state(false);
  menuOpen = $state(false);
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

  sermonName = $state<string | null>(null);
  sermonFrom = $state<"explore" | "share">("share");

  openSermons(from: "explore" | "share", name: string | null = null): void {
    this.dismissTransient();
    this.sermonFrom = from;
    this.sermonName = name;
    this.screen = "sermon";
  }

  devotionalAt = $state<{ id: string; day: number } | null>(null);

  devotionals() {
    return this.q("devotionals", lang(), localDay());
  }

  openDevotional(id: string, day: number): void {
    this.dismissTransient();
    this.devotionalAt = { id, day };
    this.screen = "devotional";
  }

  hymn = $state<{ id: string; semis: number } | null>(null);
  hymnLang = $state(lang());
  hymnChords = $state(false);
  hymnSinging = $state(false);
  hymnScroll = $state(0);

  presentingThread = $state(false);

  goRead(): void {
    this.dismissTransient();
    this.screen = "read";
  }

  async openRandomVerse(): Promise<void> {
    const paneIdx = this.activePane;
    const pick = crypto.getRandomValues(new Uint32Array(1))[0];
    const refKey = await this.rpc.callIn(this.panes[paneIdx]?.lang ?? "", "randomVerse", pick);
    if (!refKey) return;
    const sp = refKey.lastIndexOf(" ");
    const [chapter, verse] = refKey.slice(sp + 1).split(":").map(Number);
    this.navigate(paneIdx, refKey.slice(0, sp), chapter, verse);
  }

  bookNavFor = $state<number | null>(null);
  markReadFor = $state<{ book: string; chapter: number } | null>(null);
  readJust = $state<{ book: string; chapter: number; at: number } | null>(null);
  answersSeenOn = $state<string | null>(null);
  showPresent = $state(false);
  presentThreadName = $state<string | null>(null);
  presentFromShare = $state(false);
  bundledOn = $state(true);
  bootTrace = $state<[string, number][]>([]);
  turnTrace = $state<[string, number][]>([]);
  sharedByChurch = $state<Church | null>(null);
  narrow = $state(matchMedia("(max-width: 700px)").matches);
  roomy = $state(matchMedia("(min-width: 1100px)").matches);
  phraseReq = $state<{ phrase: string; resolve: (ok: boolean) => void } | null>(null);
  promptReq = $state<{
    title: string;
    initial: string;
    multiline: boolean;
    numeric?: boolean;
    deleteLabel?: string;
    onDelete?: () => void;
    resolve: (v: string | null) => void;
  } | null>(null);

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

  dismissTransient(): void {
    this.cancelPrompt();
    this.cancelConfirm();
    for (const [field, closed] of Session.TRANSIENT) {
      (this as unknown as Record<string, unknown>)[field] = closed;
    }
  }

  popOneLayer(): boolean {
    if (this.menuOpen) this.menuOpen = false;
    else if (this.promptReq) this.cancelPrompt();
    else if (this.confirmReq) this.cancelConfirm();
    else if (this.phraseReq) this.cancelPhrase();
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
      this.memorize = null;
      this.screen = "explore";
    } else if (this.screen === "sermon") {
      if (this.sermonName) this.sermonName = null;
      else this.screen = this.sermonFrom;
    } else if (this.screen !== "read") {
      this.goRead();
    } else {
      return false;
    }
    return true;
  }

  get transientOpen(): boolean {
    if (this.promptReq || this.confirmReq || this.pickReq || this.phraseReq) return true;
    return Session.TRANSIENT.some(
      ([field, closed]) => (this as unknown as Record<string, unknown>)[field] !== closed,
    );
  }

  confirmReq = $state<{
    title: string;
    body: string;
    verb: string;
    resolve: (ok: boolean) => void;
  } | null>(null);

  pickReq = $state<{
    title: string;
    options: string[];
    resolve: (v: string | null) => void;
  } | null>(null);

  askPick(title: string, options: string[]): Promise<string | null> {
    this.pickReq?.resolve(null);
    return new Promise((resolve) => {
      this.pickReq = { title, options, resolve };
    });
  }

  askConfirm(title: string, body: string, verb?: string): Promise<boolean> {
    this.confirmReq?.resolve(false);
    return new Promise((resolve) => {
      this.confirmReq = { title, body, verb: verb ?? t("common.delete"), resolve };
    });
  }

  cancelConfirm(): void {
    this.confirmReq?.resolve(false);
    this.confirmReq = null;
  }

  cancelPrompt(): void {
    this.promptReq?.resolve(null);
    this.promptReq = null;
    this.pickReq?.resolve(null);
    this.pickReq = null;
  }

  askPhrase(phrase: string): Promise<boolean> {
    this.phraseReq?.resolve(false);
    return new Promise((resolve) => {
      this.phraseReq = { phrase, resolve };
    });
  }

  cancelPhrase(): void {
    this.phraseReq?.resolve(false);
    this.phraseReq = null;
  }

  askText(title: string, initial = "", multiline = false): Promise<string | null> {
    return new Promise((resolve) => {
      this.promptReq = { title, initial, multiline, resolve };
    });
  }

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
  #palettes: Record<string, Palette>;
  #paletteKeysApplied: Set<string> | null = null;

  #cache = new Map<string, unknown>();
  #pending = new Set<string>();
  #stale = new Set<string>();

  #ask(key: string, ask: () => Promise<unknown>, warn?: string): void {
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

  #hit(key: string, ask: () => Promise<unknown>, warn?: string): unknown {
    if (this.#stale.has(key) && !this.#pending.has(key)) this.#ask(key, ask, warn);
    return this.#touch(key);
  }

  static readonly CACHE_CAP = 512;

  static readonly PER_METHOD_CAP: Record<string, number> = { searchBlocks: 1, searchBlocksScoped: 1 };

  get cacheSize(): number {
    return this.#cache.size;
  }

  #methodOf(key: string): string | null {
    const at = key.indexOf(KEY_SEP);
    return at < 0 ? null : key.slice(0, at);
  }

  #trimMethod(method: string, cap: number): void {
    const mine = [...this.#cache.keys()].filter((k) => this.#methodOf(k) === method);
    for (const k of mine.slice(0, Math.max(mine.length - cap, 0))) this.#cache.delete(k);
  }

  #touch(key: string): unknown {
    const v = this.#cache.get(key);
    this.#cache.delete(key);
    this.#cache.set(key, v);
    return v;
  }

  #lastKnown = new Map<string, unknown>();

  #store(key: string, value: unknown): void {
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

  q<K extends EngineMethod>(method: K, ...args: EngineArgs<K>): EngineAnswer<K> | null {
    void this.cacheEpoch;
    const key = cacheKey(method, args);
    const ask = () => this.rpc.call(method, ...args);
    if (this.#cache.has(key)) return this.#hit(key, ask, method) as EngineAnswer<K> | null;
    if (!this.#pending.has(key)) this.#ask(key, ask, method);
    return null;
  }

  qStale<K extends EngineMethod>(method: K, ...args: EngineArgs<K>): EngineAnswer<K> | null {
    const fresh = this.q(method, ...args);
    if (fresh != null) return fresh;
    return (this.#lastKnown.get(cacheKey(method, args)) as EngineAnswer<K> | undefined) ?? null;
  }

  qIn<K extends EngineMethod>(
    lang: string | null | undefined,
    method: K,
    ...args: EngineArgs<K>
  ): EngineAnswer<K> | null {
    if (!lang) return this.q(method, ...args);
    void this.cacheEpoch;
    const key = cacheKey(`${method}@${lang}`, args);
    const ask = () => this.rpc.callIn(lang, method, ...args);
    if (this.#cache.has(key)) return this.#hit(key, ask, `${method}@${lang}`) as EngineAnswer<K> | null;
    if (!this.#pending.has(key)) this.#ask(key, ask, `${method}@${lang}`);
    return null;
  }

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
      pane.scrollY = 0;
      this.saveConfig();
    } catch (e) {
      pane.langError = e instanceof Error ? e.message : String(e);
    } finally {
      pane.langLoading = false;
      void this.releaseUnusedLangs();
    }
  }

  releaseUnusedLangs(): Promise<number> {
    const keep = [...new Set(this.panes.map((p) => p.lang).filter((l): l is string => !!l))];
    return this.rpc.releaseLangs(keep);
  }

  qs<K extends StaticName>(fn: K, ...args: StaticArgs<K>): StaticAnswer<K> | null {
    void this.cacheEpoch;
    const key = `${STATIC_NS}${fn} ${JSON.stringify(args)}`;
    if (this.#cache.has(key)) return this.#touch(key) as StaticAnswer<K> | null;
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

  async fetchQ<K extends EngineMethod>(method: K, ...args: EngineArgs<K>): Promise<EngineAnswer<K>> {
    const key = cacheKey(method, args);
    if (this.#cache.has(key) && !this.#stale.has(key)) return this.#touch(key) as EngineAnswer<K>;
    const v = await this.rpc.call(method, ...args);
    this.#store(key, v);
    this.cacheEpoch++;
    return v;
  }

  async fetchQIn<K extends EngineMethod>(
    lang: string | null | undefined,
    method: K,
    ...args: EngineArgs<K>
  ): Promise<EngineAnswer<K>> {
    if (!lang) return this.fetchQ(method, ...args);
    const key = cacheKey(`${method}@${lang}`, args);
    if (this.#cache.has(key) && !this.#stale.has(key)) return this.#touch(key) as EngineAnswer<K>;
    const v = await this.rpc.callIn(lang, method, ...args);
    this.#store(key, v);
    this.cacheEpoch++;
    return v;
  }

  syncLinkedScroll(fromIdx: number): void {
    if (!this.scrollLinked) return;
    const from = this.panes[fromIdx];
    const own = this.paneVerseGeom[fromIdx];
    if (!from || !own?.size) return;
    const top = from.scrollY;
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
      const target = g ? g.y + f * g.h : Math.min(top, firstY);
      p.pendingScroll = false;
      p.scrollY = Math.max(0, target);
    }
  }

  author<K extends AuthorMethod>(method: K, ...args: EngineArgs<K>): Promise<string | null> {
    return this.rpc.call(method, ...args).then(
      (err) => err as string | null,
      (e) => (e instanceof Error ? e.message : String(e)),
    );
  }

  async warmStudyHub(): Promise<void> {
    const day = dayStamp();
    const reads: (() => Promise<unknown>)[] = [
      () => this.fetchQ("plans", ""),
      () => this.fetchQ("memoryDue", day),
      () => this.fetchQ("suggestedWeaves"),
      () => this.fetchQ("readingBooks", day),
      () => this.fetchQ("userNotes"),
      () => this.fetchQ("threads"),
      () => this.fetchQ("tags"),
      () => this.fetchQ("weaves"),
      () => this.fetchQ("hymnal"),
      () => this.fetchQ("hymnFavourites"),
    ];
    for (const read of reads) {
      try {
        await read();
      } catch {
      }
    }
  }

  static readonly STUDY_WARM_MIN_GAP_MS = 15_000;

  #studyWarmQueued = false;
  #studyWarmLast = 0;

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

  invalidate(): void {
    for (const key of [...this.#cache.keys()]) if (!isPinned(key)) this.#cache.delete(key);
    this.#stale.clear();
    this.cacheEpoch++;
  }

  refresh(): void {
    for (const key of this.#cache.keys()) if (!isPinned(key)) this.#stale.add(key);
    this.cacheEpoch++;
  }

  invalidateOnly(...methods: EngineMethod[]): void {
    for (const key of [...this.#cache.keys()])
      if (methods.some((m) => key.startsWith(m + KEY_SEP))) {
        this.#cache.delete(key);
        this.#stale.delete(key);
      }
    this.cacheEpoch++;
  }

  #marks = new Map<string, Set<number>>();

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

  #heldMarks(key: string): Set<number> {
    return this.#markHit(key) ?? this.#putMarks(key, new Set());
  }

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

  get church(): Church {
    return cleanChurch({ ...this.config.church, service: this.config.sundayService ?? null });
  }

  churchMeets(c: Church | null | undefined): string {
    return c?.service == null ? "" : t("church.meets", { time: clockLabel(c.service, lang()) });
  }

  get shareBase(): string {
    return shareBase(this.config.shareOrigin);
  }

  get shareLink(): string {
    return shareUrl(this.shareBase, this.church);
  }

  get presentShareLink(): string {
    return shareUrl(this.shareBase, this.church);
  }

  shareDraft = $state<{
    target: ShareTarget;
    thread: string;
    devotional: string;
    at: string;
    lang: string;
    church: boolean;
  }>({ target: "app", thread: "", devotional: "", at: "", lang: "", church: true });

  get customShareLink(): string {
    const d = this.shareDraft;
    const at = d.at.trim();
    return shareUrl(this.shareBase, d.church ? this.church : null, {
      lang: d.lang || null,
      thread: d.target === "thread" ? d.thread || null : null,
      devotional: d.target === "devotional" ? d.devotional || null : null,
      at: d.target === "verse" && REF_SHAPE.test(at) ? at : null,
    });
  }

  shareOptions() {
    return this.q("shareOptions", this.shareDraft.lang || lang(), lang());
  }

  get sharePresets(): SharePreset[] {
    return (this.config.sharePresets ?? []) as SharePreset[];
  }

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
    const next = [...this.sharePresets];
    const i = next.findIndex((p) => p.name === name);
    if (i >= 0) next[i] = preset;
    else next.push(preset);
    this.config.sharePresets = next;
    return this.#writePresets();
  }

  deletePreset(name: string): Promise<void> {
    this.config.sharePresets = this.sharePresets.filter((p) => p.name !== name);
    return this.#writePresets();
  }

  async #writePresets(): Promise<void> {
    this.flushConfig();
    await this.rpc.flush();
  }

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

  async openSharedThread(name: string): Promise<boolean> {
    const threads = (await this.fetchQ("threads").catch(() => null))?.threads ?? [];
    if (!threads.some((t: { name: string }) => t.name === name)) return false;
    this.presentThreadName = name;
    this.presentFromShare = true;
    this.showPresent = true;
    return true;
  }

  async openSharedDevotional(id: string): Promise<boolean> {
    const wire = await this.fetchQ("devotionals", lang(), localDay()).catch(() => null);
    if (!(wire?.catalogue ?? []).some((b: { id: string }) => b.id === id)) return false;
    const running = (wire?.running ?? []).find((r) => r.id === id);
    if (!running) await this.author("devotionalStart", id, nowStamp());
    this.openDevotional(id, running?.today?.day ?? 1);
    return true;
  }

  setChurch(c: Church): void {
    const cleaned = cleanChurch(c);
    if (cleaned.service !== null) this.config.sundayService = cleaned.service;
    this.config.church = { ...cleaned, service: undefined };
    this.saveConfig();
  }

  bookName(book: string): string {
    return this.q("toc")?.books?.find((b) => b.id === book)?.name ?? book;
  }

  chapterCount(book: string): number {
    const b = this.q("toc")?.books?.find((x) => x.id === book);
    return Number(b?.chapters ?? 0) || 0;
  }

  hasBook(book: string): boolean {
    const books = this.q("toc")?.books;
    if (!books?.length) return true;
    return this.chapterCount(book) > 0;
  }

  seatPresentBooks(): void {
    const first = (this.q("toc")?.books ?? []).find((b) => Number(b.chapters) > 0);
    if (!first) return;
    for (const pane of this.panes) {
      if (this.hasBook(pane.book)) continue;
      pane.book = first.id;
      pane.chapter = 1;
      pane.targetVerse = null;
      pane.pendingScroll = false;
    }
  }

  constructor(rpc: EngineRpc, boot: BootInfo, palettes: Record<string, Palette>, bundledOn: boolean) {
    this.rpc = rpc;
    this.#palettes = palettes;
    this.bundledOn = bundledOn;
    this.packVersion = boot.packVersion;
    this.engineVersion = boot.version;
    this.engine = new Proxy(
      {},
      { get: (_, m: string) => (...args: unknown[]) => rpc.callNamed(m, args) },
    ) as Session["engine"];

    const loaded = boot.config ?? ({} as W.WireConfigState);
    this.config = loaded;
    try {
      const cachedTheme = localStorage.getItem("plumbline:themeChoice");
      const known = cachedTheme === "system" || (!!cachedTheme && Object.hasOwn(palettes, cachedTheme));
      if (known && cachedTheme !== this.config.theme) {
        this.config.theme = cachedTheme;
        this.saveConfig();
      }
    } catch {
    }

    void this.#reseat(true).finally(() => {
      this.seated = true;
    });

    const saved = loaded.openPanes?.length ? loaded.openPanes : [{ book: "John", chapter: 3 }];
    const wasActive = Math.min(loaded.activePane ?? 0, saved.length - 1);
    const from = saved.length <= this.maxPanes ? 0 : Math.min(wasActive, saved.length - this.maxPanes);
    const restored = saved.slice(from, from + this.maxPanes);
    this.panes = restored.map((p) => ({
      book: p.book,
      chapter: p.chapter,
      targetVerse: p.verse && p.verse > 1 ? p.verse : null,
      pendingScroll: !!(p.verse && p.verse > 1),
      scrollY: 0,
      back: [],
      fwd: [],
      lang: this.narrow ? undefined : p.lang || undefined,
      langLoading: !this.narrow && !!p.lang,
    }));
    this.activePane = Math.min(Math.max(wasActive - from, 0), this.panes.length - 1);

    for (const code of new Set(this.panes.map((p) => p.lang).filter((l): l is string => !!l))) {
      void this.rpc
        .openPaneLang(code)
        .then(() => {
          for (const p of this.panes) if (p.lang === code) p.langLoading = false;
        })
        .catch((e) => {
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

    this.systemDark = this.#systemDark.matches;
    this.#systemDark.addEventListener("change", (e) => (this.systemDark = e.matches));
    this.applyTheme();
    this.applyChrome();

    rpc.onAuthored = () => {
      this.invalidate();
      this.studyEpoch++;
      this.scheduleStudyWarm();
      this.refreshAppBadge();
    };
    rpc.onReadingWrote = () => {
      this.invalidateOnly("readingBooks", "readingChapters", "plans", "activity");
      this.scheduleStudyWarm();
    };
    rpc.onCoreReady = () => {
      this.refresh();
      this.studyEpoch++;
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
      this.refresh();
      this.studyEpoch++;
      this.scheduleStudyWarm();
    };
    (globalThis as { __plumbline?: unknown }).__plumbline = this;

    rpc.onPersistFailed = (info) => (this.persistFailed = info);
    rpc.onPersistOk = () => (this.persistFailed = null);

    document.addEventListener("visibilitychange", () => {
      if (document.visibilityState === "hidden") this.flushSession();
    });
    addEventListener("pagehide", () => this.flushSession());

    addEventListener("pageshow", () => this.applyChrome());
    this.checkBackupReminder();
    document.addEventListener("visibilitychange", () => {
      if (document.visibilityState !== "visible") return;
      this.applyChrome();
      this.checkBackupReminder();
      void this.#reseat(true);
    });
    setInterval(() => {
      if (document.visibilityState === "visible") void this.#reseat(false);
    }, 60_000);
    let chromeResize: ReturnType<typeof setTimeout> | undefined;
    addEventListener("resize", () => {
      clearTimeout(chromeResize);
      chromeResize = setTimeout(() => this.applyChrome(), 200);
    });
  }

  persistFailed = $state<{ detail: string; retrying: boolean } | null>(null);

  retryPersist(): void {
    this.rpc.flush().catch(() => {
    });
  }

  flushSession(): void {
    this.flushConfig();
    if (!this.restoring) this.retryPersist();
  }

  restoring = false;
  seated = $state(false);

  #configSnapshot(): W.WireConfigState {
    this.config.openPanes = this.panes.map((p, i) => ({
      book: p.book,
      chapter: p.chapter,
      verse: this.#firstVisibleVerse(i),
      ...(p.lang ? { lang: p.lang } : {}),
    }));
    this.config.activePane = this.activePane;
    const active = this.panes[this.activePane] ?? this.panes[0];
    if (this.slot && active) {
      const verse = this.#firstVisibleVerse(this.panes.indexOf(active));
      (this.config.slots ??= {})[this.slot] = {
        book: active.book,
        chapter: active.chapter,
        ...(verse ? { verse } : {}),
      };
    }
    this.config.firstRun = false;
    return JSON.parse(JSON.stringify(this.config));
  }

  static readonly GOSPEL_THREAD_DEFAULT = "How to Be Saved";

  gospelThread(): string {
    const chosen = String(this.config.gospelThread ?? "").trim();
    const threads = (this.q("threads")?.threads ?? []) as {
      name: string;
      lang?: string | null;
      gospelDefault?: boolean;
    }[];
    if (chosen && (!threads.length || threads.some((t) => t.name === chosen))) return chosen;
    const flagged = (l: string): string | undefined =>
      threads.find((t) => t.gospelDefault && t.lang === l)?.name;
    return flagged(lang()) ?? flagged("en") ?? Session.GOSPEL_THREAD_DEFAULT;
  }

  writeConfigOnFirstBoot(firstRun: boolean): void {
    if (firstRun) this.flushConfig();
  }

  flushConfig(): void {
    if (this.restoring) return;
    if (this.#saveTimer) clearTimeout(this.#saveTimer);
    void this.rpc.static("configSave", this.#configSnapshot());
    try {
      localStorage.setItem("plumbline:lastScroll", String(this.panes[0]?.scrollY ?? 0));
    } catch {
    }
  }

  applyTheme(): void {
    const root = document.documentElement;
    const pal = this.palette;
    if (!this.#paletteKeysApplied) {
      this.#paletteKeysApplied = new Set();
      try {
        const cached = JSON.parse(localStorage.getItem("plumbline:palette") || "null");
        for (const k in cached ?? {}) if (typeof cached[k] === "string") this.#paletteKeysApplied.add(k);
      } catch {
      }
    }
    const next = new Set<string>();
    for (const [k, v] of Object.entries(pal))
      if (typeof v === "string") {
        root.style.setProperty(`--${k}`, v);
        next.add(k);
      }
    for (const k of this.#paletteKeysApplied) if (!next.has(k)) root.style.removeProperty(`--${k}`);
    root.toggleAttribute("data-glow", pal.glow === true);
    this.#paletteKeysApplied = next;
    try {
      localStorage.setItem("plumbline:palette", JSON.stringify(pal));
      localStorage.setItem("plumbline:themeChoice", this.config.theme ?? "system");
    } catch {
    }
  }

  applyChrome(): void {
    this.#reclaimEdges();
    this.#writeChrome();
  }

  #writeChrome(): void {
    const { color, dark } = this.chrome;
    document.documentElement.style.colorScheme = dark ? "dark" : "light";
    for (const m of document.querySelectorAll('meta[name="theme-color"]')) {
      m.removeAttribute("content");
      m.setAttribute("content", color);
    }
  }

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

  applyFonts(): void {
    const chrome = readerFace(this.config.chromeFont ?? DEFAULT_FONT);
    const text = readerFace(this.config.textFont ?? DEFAULT_FONT);
    document.documentElement.style.setProperty("--chrome-font", fontStackFor(chrome));
    setReaderFont(text);
    try {
      localStorage.setItem("plumbline:chromeFont", chrome);
      localStorage.setItem("plumbline:textFont", text);
    } catch {
    }
  }

  async setTextFont(token: string): Promise<void> {
    this.config.textFont = token;
    this.saveConfig();
    const face = readerFace(token);
    setReaderFont(face);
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

  setChromeFont(token: string): void {
    this.config.chromeFont = token;
    this.applyFonts();
    this.saveConfig();
  }

  #firstVisibleVerse(idx: number): number | undefined {
    const pane = this.panes[idx];
    if (!pane) return undefined;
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

  showDemo(demo: Demo): void {
    this.goRead();
    this.demo = demo;
  }

  spotlightDone(): void {
    const sp = this.config.spotlight;
    if (!sp) return;
    this.config.spotlight = { ...sp, done: true };
    this.saveConfig();
  }

  saveConfig(): void {
    void this.#reseat(false);
    if (this.#saveTimer) clearTimeout(this.#saveTimer);
    this.#saveTimer = setTimeout(() => {
      if (this.restoring) return;
      void this.rpc.static("configSave", this.#configSnapshot());
    }, 300);
  }

  #pushHistory(book: string, chapter: number): void {
    const h = (this.config.history ??= []);
    const slot = this.slot && this.slot !== "other" ? this.slot : "";
    const without = h.filter((e) => !(e.book === book && e.chapter === chapter && (e.slot ?? "") === slot));
    const seen: Record<string, number> = {};
    this.config.history = [{ book, chapter, ...(slot ? { slot } : {}), day: localDay() }, ...without].filter((e) => {
      const k = e.slot ?? "";
      seen[k] = (seen[k] ?? 0) + 1;
      return seen[k] <= (k ? SEATING_HISTORY_CAP : HISTORY_CAP);
    });
  }

  slot = $state<string | null>(null);

  #navGen = 0;

  async #reseat(restore: boolean): Promise<void> {
    const before = this.slot;
    const gen = this.#navGen;
    const now = new Date();
    const localDate = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(now.getDate()).padStart(2, "0")}`;
    let slot: string;
    if (this.config.serviceDetectionOff === true) {
      slot = "other";
    } else {
      try {
        slot = await this.rpc.static(
          "sessionSlotAt",
          localDate,
          now.getHours() * 60 + now.getMinutes(),
          typeof this.config.sundayService === "number" ? this.config.sundayService : -1,
        );
      } catch {
        return;
      }
      if (slot !== "other" && readSlotDismissed() === `${localDate}|${slot}`) slot = "other";
    }
    this.slot = slot;
    if (!restore || slot === before) return;
    if (gen !== this.#navGen) return;
    const seat = this.config.slots?.[slot];
    if (!seat?.book || !this.hasBook(seat.book)) return;
    const pane = this.panes[this.activePane] ?? this.panes[0];
    if (!pane) return;
    const count = this.chapterCount(seat.book);
    pane.book = seat.book;
    pane.chapter = Math.max(1, count > 0 ? Math.min(seat.chapter, count) : seat.chapter);
    pane.targetVerse = seat.verse && seat.verse > 1 ? seat.verse : null;
    pane.pendingScroll = !!(seat.verse && seat.verse > 1);
    pane.scrollY = 0;
    pane.reached = 0;
    pane.onScreen = undefined;
    pane.nav = (pane.nav ?? 0) + 1;
    this.#pushHistory(pane.book, pane.chapter);
    this.saveConfig();
  }

  dismissService(): void {
    const slot = this.slot;
    if (!slot || slot === "other") return;
    try {
      localStorage.setItem(SLOT_DISMISSED_KEY, `${localDay()}|${slot}`);
    } catch {
    }
    this.slot = "other";
    this.saveConfig();
  }

  navigate(
    paneIdx: number,
    book: string,
    chapter: number,
    verse: number | null = null,
    opts: { history?: boolean } = {},
  ): void {
    const pane = this.panes[paneIdx];
    if (!pane) return;
    if (!this.hasBook(book)) {
      this.showToast(t("own.noBook", { book: this.bookName(book) }));
      return;
    }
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
    pane.reached = 0;
    pane.onScreen = undefined;
    pane.nav = (pane.nav ?? 0) + 1;
    this.screen = "read";
    this.activePane = paneIdx;
    this.#pushHistory(book, chapter);
    if (paneIdx === 0 && this.inConceptStudy) this.#sweepCurrent(book, chapter);
    this.saveConfig();
  }

  get inConceptStudy(): boolean {
    return !!this.config.conceptStudy;
  }
  get conceptStudyId(): string {
    return this.config.conceptStudy ?? "";
  }
  get conceptStudyTag(): string | null {
    const id = this.conceptStudyId;
    if (!id) return null;
    const run = (this.q("plans", "")?.running ?? []).find((p) => p.id === id);
    return run?.tag ?? null;
  }

  #sweepCurrent(book: string, chapter: number): void {
    void this.rpc.call("conceptStudySweep", this.conceptStudyId, book, chapter).catch(() => {});
  }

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
    this.goRead();
    if (this.panes[0]) this.#sweepCurrent(this.panes[0].book, this.panes[0].chapter);
    this.showToast(t("conceptStudy.entered", { tag }));
  }

  enterConceptStudy(id: string): void {
    this.config.conceptStudy = id;
    this.saveConfig();
    this.invalidate();
    this.studyEpoch++;
    this.goRead();
    if (this.panes[0]) this.#sweepCurrent(this.panes[0].book, this.panes[0].chapter);
  }

  exitConceptStudy(): void {
    this.config.conceptStudy = "";
    this.saveConfig();
  }

  async #conceptStudyTagAwaited(): Promise<string | null> {
    const cached = this.conceptStudyTag;
    if (cached) return cached;
    const id = this.conceptStudyId;
    if (!id) return null;
    const plans = await this.rpc.call("plans", "").catch(() => null);
    return plans?.running?.find((p) => p.id === id)?.tag ?? null;
  }

  async conceptStudyTagVerse(refKey: string): Promise<void> {
    if (!refKey) return;
    const tag = await this.#conceptStudyTagAwaited();
    if (!tag) {
      this.showToast(t("conceptStudy.noTag"));
      return;
    }
    const ok = await this.askConfirm(t("conceptStudy.tagAsk", { tag, verse: refKey }), "", t("conceptStudy.tagVerb", { tag }));
    if (!ok) return;
    const err = await this.author("tagAdd", tag, "verse", refKey, null, nowStamp());
    this.showToast(err ?? t("conceptStudy.tagged", { tag, verse: refKey }));
  }

  async startPlan(b: { id: string; class: string; name: string }): Promise<boolean> {
    const running = this.q("plans", "")?.running ?? [];
    const conflict = running.find((p) => p.class === b.class && p.id !== b.id);
    if (conflict) {
      const ok = await this.askConfirm(t("plans.replaceAsk", { name: b.name }), t("plans.replaceBody"), t("plans.replaceVerb"));
      if (!ok) return false;
    }
    const err = await this.author("planStart", b.id, nowStamp());
    this.showToast(err ?? t("plans.started", { name: b.name }));
    return !err;
  }

  async startCustomPlan(spans: [string, number, number][], days: number, name: string, own = ""): Promise<boolean> {
    const id = await this.rpc.call("planStartCustom", spans, days, nowStamp());
    if (typeof id !== "string" || id.startsWith("!")) {
      this.showToast(typeof id === "string" ? id.slice(1) : t("conceptStudy.startFailed"));
      return false;
    }
    if (own.trim()) await this.author("planSetName", id, own.trim());
    this.showToast(t("plans.started", { name: own.trim() || name }));
    return true;
  }

  async renamePlan(id: string, name: string, own: boolean): Promise<void> {
    const next = await this.askText(t("plans.renameTo", { name }), own ? name : "");
    if (next === null) return;
    const err = await this.author("planSetName", id, next.trim() || null);
    if (err) this.showToast(err);
  }

  async restartPlan(id: string, name: string): Promise<boolean> {
    const err = await this.author("planRestart", id, nowStamp());
    this.showToast(err ?? t("plans.started", { name }));
    return !err;
  }

  async removePlan(id: string, name: string): Promise<void> {
    const ok = await this.askConfirm(t("plans.removeAsk", { name }), "", t("plans.removeVerb"));
    if (!ok) return;
    const err = await this.author("planStop", id);
    this.showToast(err ?? t("plans.removed", { name }));
  }

  async setHymnFavourite(id: string, on: boolean): Promise<void> {
    const err = await this.author("hymnFavouriteSet", id, on, nowStamp());
    if (err) this.showToast(err);
  }

  async setPlanPaused(id: string, paused: boolean, name: string): Promise<void> {
    const err = await this.author("planSetPaused", id, paused);
    this.showToast(err ?? t(paused ? "plans.pausedToast" : "plans.resumedToast", { name }));
  }

  async setPlanAppearance(id: string, icon: string | null, color: string | null): Promise<void> {
    const err = await this.author("planSetAppearance", id, icon, color);
    if (err) this.showToast(err);
  }

  async stopPlan(id: string, name: string): Promise<void> {
    const ok = await this.askConfirm(t("plans.stopAsk", { name }), t("plans.stopBody"), t("plans.stopVerb"));
    if (!ok) return;
    if (this.conceptStudyId === id) this.exitConceptStudy();
    const err = await this.author("planStop", id);
    this.showToast(err ?? t("plans.stopped", { name }));
  }

  async startDevotional(b: { id: string; name: string }): Promise<void> {
    const err = await this.author("devotionalStart", b.id, nowStamp());
    this.showToast(err ?? t("devotional.started", { name: b.name }));
  }

  async setDevotionalPaused(id: string, paused: boolean, name: string): Promise<void> {
    const err = await this.author("devotionalSetPaused", id, paused);
    this.showToast(err ?? t(paused ? "devotional.pausedToast" : "devotional.resumedToast", { name }));
  }

  async stopDevotional(id: string, name: string): Promise<void> {
    const ok = await this.askConfirm(t("devotional.stopAsk", { name }), t("devotional.stopBody"), t("devotional.stopVerb"));
    if (!ok) return;
    if (this.devotionalAt?.id === id) this.goRead();
    const err = await this.author("devotionalStop", id);
    this.showToast(err ?? t("devotional.stopped", { name }));
  }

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
    pane.onScreen = undefined;
    pane.pendingScroll = false;
    pane.scrollY = 0;
    pane.nav = (pane.nav ?? 0) + 1;
    this.activePane = paneIdx;
    if (paneIdx === 0 && this.inConceptStudy) this.#sweepCurrent(pane.book, pane.chapter);
    this.saveConfig();
  }

  followChapter(paneIdx: number, chapter: number): void {
    const pane = this.panes[paneIdx];
    if (!pane || pane.chapter === chapter) return;
    pane.chapter = chapter;
    pane.reached = 0;
    this.#pushHistory(pane.book, chapter);
    if (paneIdx === 0 && this.inConceptStudy) this.#sweepCurrent(pane.book, chapter);
    this.saveConfig();
  }

  adjacentChapter(paneIdx: number, dir: -1 | 1): { book: string; chapter: number } | null {
    const pane = this.panes[paneIdx];
    if (!pane) return null;
    const count = this.chapterCount(pane.book) || 1;
    const chapter = pane.chapter + dir;
    if (chapter >= 1 && chapter <= count) return { book: pane.book, chapter };
    const books = this.q("toc")?.books ?? [];
    let i = books.findIndex((b) => b.id === pane.book) + dir;
    while (books[i] && !(Number(books[i].chapters) > 0)) i += dir;
    const adj = books[i];
    if (!adj) return null;
    return { book: adj.id, chapter: dir < 0 ? Number(adj.chapters) || 1 : 1 };
  }

  stepChapter(paneIdx: number, dir: -1 | 1): void {
    const to = this.adjacentChapter(paneIdx, dir);
    if (to) this.navigate(paneIdx, to.book, to.chapter);
  }

  static hashRoute(book: string, chapter: number): string {
    return `#/${book}/${chapter}`;
  }

  routeFromHash(hash: string): { book: string; chapter: number } | null {
    let raw = hash;
    try {
      raw = decodeURIComponent(hash);
    } catch {
    }
    const m = /^#\/([^/]+)\/(\d{1,3})$/.exec(raw);
    if (!m) return null;
    const want = m[1].toLowerCase().replace(/\s+/g, "");
    const books = this.q("toc")?.books ?? [];
    const hit =
      books.find((b) => String(b.id).toLowerCase() === want) ??
      books.find((b) => String(b.name).toLowerCase().replace(/\s+/g, "") === want);
    if (!hit) return null;
    const chapter = Number(m[2]);
    if (chapter < 1 || chapter > (Number(hit.chapters) || 0)) return null;
    return { book: String(hit.id), chapter };
  }

  syncUrl(): void {
    const pane = this.panes[0];
    if (!pane) return;
    const url = location.pathname + location.search + Session.hashRoute(pane.book, pane.chapter);
    if (url === location.pathname + location.search + location.hash) return;
    history.replaceState(history.state, "", url);
  }

  #surfaceEntry = false;
  #spending = false;

  pushSurfaceEntry(): void {
    if (this.#surfaceEntry || this.#spending) return;
    this.#surfaceEntry = true;
    history.pushState(null, "", location.href);
  }

  dropSurfaceEntry(): void {
    if (!this.#surfaceEntry || this.#spending) return;
    this.#spending = true;
    history.back();
  }

  installRouter(): void {
    this.syncUrl();
    addEventListener("popstate", () => {
      if (this.#spending) {
        this.#spending = false;
        this.#surfaceEntry = false;
        this.syncUrl();
        if (this.transientOpen) this.pushSurfaceEntry();
        return;
      }
      if (this.#surfaceEntry) {
        this.#surfaceEntry = false;
        this.popOneLayer();
        this.syncUrl();
        if (this.transientOpen) this.pushSurfaceEntry();
        return;
      }
      this.#routeFromUrl();
    });
    addEventListener("hashchange", () => this.#routeFromUrl());
  }

  #routeFromUrl(): void {
    const pane = this.panes[0];
    if (!pane) return;
    const to = this.routeFromHash(location.hash);
    if (!to) {
      this.syncUrl();
      return;
    }
    if (to.book === pane.book && to.chapter === pane.chapter) return;
    this.navigate(0, to.book, to.chapter);
  }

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
      keep.scrollY = 0;
      changed = true;
    }
    if (!changed) return;
    this.saveConfig();
    void this.releaseUnusedLangs();
  }

  get topBarHidden(): boolean {
    return this.config.hideTopBar ?? false;
  }

  get canonStripShown(): boolean {
    return this.config.canonStrip ?? true;
  }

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
    void this.releaseUnusedLangs();
  }

  setZoom(size: number): void {
    this.config.bodySize = Math.min(Math.max(size, 12), 48);
    this.saveConfig();
  }

  #toastTimer: ReturnType<typeof setTimeout> | null = null;
  showToast(msg: string): void {
    if (this.#toastTimer !== null) clearTimeout(this.#toastTimer);
    this.toast = msg;
    this.#toastTimer = setTimeout(() => {
      this.toast = null;
      this.#toastTimer = null;
    }, toastDuration(msg));
  }

  akjvAvailable = $state(false);
  layoutEpoch = $state(0);

  static readonly ROWS = ["bible", "greek", "roman"] as const;
  originalsReady = $state<Record<string, boolean>>({});
  #originalAsked = new Set<string>();
  static readonly ORIGINAL_RETRY_MS = [2_000, 5_000, 15_000, 60_000];
  #originalTries = 0;

  get rowTokens(): string[] {
    const on = this.config.rows ?? [];
    return on.some((r) => r !== "bible") ? Session.ROWS.filter((r) => r === "bible" || on.includes(r)) : [];
  }
  get rowsOn(): boolean {
    return this.rowTokens.length > 0;
  }
  originalReadyFor(book: string): boolean {
    const code = originalOf(book);
    return code !== null && this.originalsReady[code] === true;
  }
  ensureOriginal(book: string): void {
    const code = originalOf(book);
    if (code === null || this.#originalAsked.has(code)) return;
    this.#originalAsked.add(code);
    this.rpc
      .openOriginal(code)
      .then(() => {
        this.#originalTries = 0;
        this.originalsReady = { ...this.originalsReady, [code]: true };
      })
      .catch(() => {
        const waits = Session.ORIGINAL_RETRY_MS;
        const wait = waits[Math.min(this.#originalTries++, waits.length - 1)];
        setTimeout(() => {
          this.#originalAsked.delete(code);
          if (this.rowsOn) this.ensureOriginal(book);
        }, wait);
      });
  }
  setRow(row: "greek" | "roman", on: boolean): void {
    const now = new Set<string>(["bible", ...this.rowTokens]);
    if (on) now.add(row);
    else now.delete(row);
    const rows = Session.ROWS.filter((r) => now.has(r));
    this.config.rows = rows.some((r) => r !== "bible") ? [...rows] : [];
    this.saveConfig();
  }

  async setAkjvOverlay(on: boolean): Promise<void> {
    this.config.akjvOverlay = on;
    this.saveConfig();
    await this.rpc.call("setAkjvOverlay", on);
    this.layoutEpoch++;
    this.invalidate();
    this.studyEpoch++;
  }

  packVersion = "";
  engineVersion = "";

  async sweepCaches(): Promise<void> {
    const shell = await precacheShell();
    if (shell.length) await this.rpc.prune(shell);
  }

  updateReady = $state(false);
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

  applyUpdate(): void {
    this.updateReady = false;
    location.reload();
  }
}

export function toastDuration(msg: string): number {
  return Math.min(7000, Math.max(2500, 1200 + 60 * msg.length));
}

let session: Session | null = null;
export function initSession(
  rpc: EngineRpc,
  boot: BootInfo,
  palettes: Record<string, Palette>,
  bundledOn: boolean,
): Session {
  session = new Session(rpc, boot, palettes, bundledOn);
  return session;
}
export function getSession(): Session {
  if (!session) throw new Error("session not initialized");
  return session;
}
