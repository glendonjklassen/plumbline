import { boot, engineUrl, type BootResult } from "./boot";
import { pinnedUrls, writePin } from "./pin";
import {
  assetUrl,
  alignmentEntries,
  devicePackFiles,
  hasOptional,
  fetchManifest,
  fetchPackEntries,
  fetchStage2Pack,
  fetchSuggestedWeaves,
  fetchCorpus,
  isCorpusRole,
  otherCorpora,
  corpusEntry,
  packFileUrl,
  setAssetBase,
  suggestedWeavesEntry,
  takePackTrace,
  verifyStored,
  verifierFor,
  type PackManifest,
} from "./pack";
import { depotBytes, depotDelete, depotHas, depotKeys } from "./depot";
import { PERF } from "./perf";
import { startNewHome } from "./starter";
import { backupMerge, backupOpen, backupPhrase, backupSeal } from "./backupCrypto";
import { OWN_TABLE_PATHS, ownSummary, readOwnMeta, removeOwnFiles, storeOwnFiles } from "./ownBible";
import { measureFor, readerFont, fontExtent, readerFontToken, setReaderFont } from "../reader/measure";
import {
  DEFAULT_FONT,
  FONT_CSS_FAMILY,
  FONT_FILES,
  SCRIPT_FALLBACK_BY_TOKEN,
} from "./fonts.generated";
import {
  configLoad,
  configSave,
  engineVersion,
  guideBlocks,
  routeLink,
  i18nCatalog,
  i18nSetLanguage,
  themePalette,
  shareLink,
  readingSpec,
  sessionSlot,
  sessionSlotAt,
  StudyEngine,
  nowStamp,
  type LayoutCfg,
  utcOffsetMinutes,
} from "./StudyEngine";

let booted: BootResult | null = null;
let lastTurn: [string, number][] = [];

const STALL_TICK = 50;
const STALL_FLOOR = 20;
const stall = { totalMs: 0, worstMs: 0, count: 0, hiddenMs: 0 };
let stallLast = 0;
let pageHidden = false;
let hiddenSince = 0;

function setPageHidden(hidden: boolean): void {
  if (hidden === pageHidden) return;
  const now = performance.now();
  pageHidden = hidden;
  if (hidden) {
    hiddenSince = now;
    return;
  }
  stall.hiddenMs += now - hiddenSince;
  stallLast = now;
}

function startStallMeter(): void {
  stallLast = performance.now();
  setInterval(() => {
    const now = performance.now();
    const late = now - stallLast - STALL_TICK;
    stallLast = now;
    if (pageHidden || late <= STALL_FLOOR) return;
    stall.totalMs += late;
    stall.worstMs = Math.max(stall.worstMs, late);
    stall.count++;
  }, STALL_TICK);
}

const TURN_CACHE_MAX = 16;
type LaidOut = { items: unknown[]; height: number };
const turnCache = new Map<string, LaidOut>();
let akjvOn = false;

const altEngines = new Map<string, StudyEngine>();
const originals = new Map<string, StudyEngine>();
let originalCodes: Map<string, string> | null = null;

function originalOf(book: string): StudyEngine | undefined {
  originalCodes ??= new Map(
    (i18nCatalog(booted!.wasm, "", "")?.originals ?? []).flatMap((o) => o.books.map((b) => [b, o.code] as const)),
  );
  const code = originalCodes.get(book);
  return code === undefined ? undefined : originals.get(code);
}

let corpusRoles: Map<string, string> | null = null;

function corpusRoleOf(code: string): string | undefined {
  corpusRoles ??= new Map(
    (i18nCatalog(booted!.wasm, "", "")?.languages ?? []).filter((l) => !l.menusOnly).map((l) => [l.code, l.corpusRole]),
  );
  return corpusRoles.get(code);
}

function engineFor(lang?: string | null): StudyEngine {
  if (!lang) return booted!.engine;
  const alt = altEngines.get(lang);
  if (!alt) throw new Error(`the ${lang} text is not open on this device`);
  return alt;
}

function refreshAlts(): void {
  for (const e of altEngines.values()) e.loadCoreData();
}

interface LayoutReq {
  book: string;
  chapter: number;
  font: number;
  width: number;
  lineSpacing: number;
  versePerLine: boolean;
  verseNumbers: boolean;
  chapterLabel?: boolean;
  lang?: string | null;
  rows?: string;
  marked?: number;
  greekSize?: number;
  romanSize?: number;
}

function layoutChapter(m: LayoutReq): LaidOut | null {
  const original = m.rows ? originalOf(m.book) : undefined;
  const rows = original
    ? { original, rows: m.rows!, marked: m.marked ?? 0, greekSize: m.greekSize ?? 0, romanSize: m.romanSize ?? 0 }
    : undefined;
  const key =
    `${m.book} ${m.chapter}|${m.lang ?? ""}|${readerFontToken()}|${m.font}|${m.width}|` +
    `${m.lineSpacing}|${m.versePerLine}|${m.verseNumbers}|${m.chapterLabel === true}|${akjvOn}|` +
    `${rows ? `${rows.rows}#${rows.marked}#${rows.greekSize}#${rows.romanSize}` : ""}`;
  const hit = turnCache.get(key);
  if (hit) {
    turnCache.delete(key);
    turnCache.set(key, hit);
    firstLayoutServed?.();
    firstLayoutServed = null;
    return hit;
  }

  const t0 = performance.now();
  const font = readerFont(m.font);
  const measure = measureFor(font);
  booted!.wasm.setMeasure(measure);
  const lineHeight = fontExtent(m.font) * m.lineSpacing;
  const cfg: LayoutCfg = {
    width: m.width,
    lineHeight,
    spaceWidth: measure(" "),
    verseNumGap: measure(" ") * 1.4,
    paraIndent: lineHeight * 0.9,
    paraSpacing: lineHeight * 0.45,
    versePerLine: m.versePerLine,
    verseNumbers: m.verseNumbers,
    chapterLabel: m.chapterLabel === true,
  };
  const t1 = performance.now();
  const crossings0 = PERF ? booted!.wasm.measureCalls() : 0;
  const dl = engineFor(m.lang).layoutChapter(m.book, m.chapter, cfg, rows);
  firstLayoutServed?.();
  firstLayoutServed = null;
  const t2 = performance.now();
  if (!dl) return null;
  const raw = dl.raw as LaidOut;
  dl.free();
  const t3 = performance.now();
  if (PERF)
    lastTurn = [
      ["measure setup", Math.round(t1 - t0)],
      ["core layout + text measurement", Math.round(t2 - t1)],
      ["display-list JSON → objects", Math.round(t3 - t2)],
      ["items", raw.items.length],
      ["wasm→JS measure crossings", booted!.wasm.measureCalls() - crossings0],
    ];

  turnCache.set(key, raw);
  if (turnCache.size > TURN_CACHE_MAX) turnCache.delete(turnCache.keys().next().value!);
  return raw;
}

const yieldTask = () => new Promise<void>((r) => setTimeout(r, 0));

const SLOW_CALL_MS = 30;
const SLOW_CALLS_KEPT = 25;
let slowCalls: [string, number][] = [];

function timedCall<T>(name: string, f: () => T): T {
  if (!PERF) return f();
  const t0 = performance.now();
  try {
    return f();
  } finally {
    const ms = Math.round(performance.now() - t0);
    if (ms >= SLOW_CALL_MS) {
      slowCalls.push([name, ms]);
      slowCalls.sort((a, b) => b[1] - a[1]);
      if (slowCalls.length > SLOW_CALLS_KEPT) slowCalls.length = SLOW_CALLS_KEPT;
    }
  }
}

function timedChunk<T>(label: string, f: () => T): T {
  const t0 = performance.now();
  const v = f();
  booted!.trace.push([label, Math.round(performance.now() - t0)]);
  return v;
}

let firstLayoutServed: (() => void) | null = null;
const firstLayout = new Promise<void>((r) => (firstLayoutServed = r));

let warmRun: Promise<void> | null = null;
function warmChunked(): Promise<void> {
  return (warmRun ??= (async () => {
    for (let step = 0; ; step++) {
      await yieldTask();
      const more = timedChunk(`warm step ${step}`, () => booted!.engine.warmStep(step));
      if (!more) break;
    }
    self.postMessage({ type: "warmReady" });
  })().finally(() => {
    warmRun = null;
  }));
}

async function reconcilePack(): Promise<void> {
  const live = await fetchManifest();
  if (live.version === booted!.packVersion) return;
  const t0 = performance.now();
  let fetched = 0;
  const mine = devicePackFiles(live, (f) => hasOptional(booted!.home, f));
  const gating = mine.filter((f) => f.stage !== "corpus");
  for (const f of gating) {
    const url = packFileUrl(f, live.version);
    if (await depotHas(url)) continue;
    try {
      await depotBytes(url, undefined, undefined, undefined, verifierFor(f));
    } catch {
      return;
    }
    if (!(await verifyStored(f, live.version))) return;
    fetched++;
  }
  for (const f of gating) {
    if (!(await depotHas(packFileUrl(f, live.version)))) return;
  }
  await writePin(live, assetUrl(""), mine);

  booted!.manifest = live;

  booted!.trace.push([`reconciled to ${live.version} (${fetched} files)`, Math.round(performance.now() - t0)]);
}

async function backgroundLoad(): Promise<void> {
  await Promise.race([firstLayout, new Promise((r) => setTimeout(r, 2500))]);
  try {
    if (booted!.staleManifest) {
      const pinned = booted!.manifest;
      try {
        booted!.manifest = await fetchManifest();
        booted!.trace.push(["manifest refreshed (newer build than pin)", 0]);
      } catch {
      }

      const have = new Set(pinned.files.map((f) => f.path));
      const adds = booted!.manifest.files.filter(
        (f) => f.stage === "text" && !f.seedOnce && !isCorpusRole(f.role) && !have.has(f.path),
      );
      if (adds.length) {
        try {
          const tAdd = performance.now();
          const late = await fetchPackEntries(booted!.manifest.version, adds);
          booted!.trace.push([
            `stage1 additions fetch+gunzip (${adds.length})`,
            Math.round(performance.now() - tAdd),
          ]);
          await yieldTask();
          timedChunk("stage1 additions load", () => booted!.home.addFiles(late));
        } catch {
        }
      }
    }

    const t0 = performance.now();
    const files = await fetchStage2Pack(booted!.manifest);
    booted!.trace.push(["stage2 fetch+gunzip", Math.round(performance.now() - t0)]);
    await yieldTask();
    timedChunk("stage2 load (Strong's + notes)", () => {
      booted!.home.addFiles(files);
      booted!.engine.loadCoreData();
    });
    const freedCore = booted!.home.evict(["data/strongs.json", "data/akjv.akjvb", ...OWN_TABLE_PATHS]);
    if (freedCore) booted!.trace.push(["home evict after stage 2 (KB)", Math.round(freedCore / 1024)]);
    self.postMessage({ type: "coreReady" });
    await warmChunked();
    try {
      await reconcilePack();
    } catch {
    }
    await fetchOtherCorpora();
  } catch {
  }
}

async function fetchOtherCorpora(): Promise<void> {
  const rest = otherCorpora(booted!.manifest, booted!.corpusRole);
  if (!rest.length) return;
  const t0 = performance.now();
  let got = 0;
  for (const f of rest) {
    const url = packFileUrl(f, booted!.manifest.version);
    try {
      if (!(await depotHas(url))) {
        await depotBytes(url, undefined, undefined, undefined, verifierFor(f));
        got++;
      }
    } catch {
    }
    await yieldTask();
  }
  if (!got) return;
  booted!.trace.push([`other Bibles fetched (${got}/${rest.length})`, Math.round(performance.now() - t0)]);
}

async function pruneToPin(shell: string[]): Promise<number> {
  const base = assetUrl("");
  const keep = await pinnedUrls(base);
  if (keep.size <= 2 || !shell.length) return 0;
  for (const f of shell) keep.add(assetUrl(f));
  keep.add(base);
  keep.add(assetUrl("index.html"));
  keep.add(assetUrl("shell-manifest.json"));
  keep.add(assetUrl("pack/manifest.json"));
  keep.add(engineUrl());

  let gone = 0;
  for (const url of await depotKeys()) {
    if (keep.has(url)) continue;
    if (await depotDelete(url)) gone++;
  }
  return gone;
}

const PERSIST_DEBOUNCE = 50;
const PERSIST_BACKOFF = [250, 1_000, 4_000, 15_000];

let persistTimer: ReturnType<typeof setTimeout> | null = null;
let persistRetry: ReturnType<typeof setTimeout> | null = null;
let persistTries = 0;
let persistFailing = false;

function persistReason(e: unknown): string {
  if (e instanceof Error) return `${e.name}: ${e.message}`;
  return e == null ? "the browser gave no reason" : String(e);
}

async function persistNow(): Promise<void> {
  if (persistTimer) clearTimeout(persistTimer);
  if (persistRetry) clearTimeout(persistRetry);
  persistTimer = null;
  persistRetry = null;
  try {
    await booted!.home.persistUserData();
    persistTries = 0;
    if (persistFailing) {
      persistFailing = false;
      self.postMessage({ type: "persistOk" });
    }
  } catch (e) {
    persistFailing = true;
    const more = persistTries < PERSIST_BACKOFF.length;
    self.postMessage({
      type: "persistFailed",
      detail: persistReason(e),
      retrying: more,
    });
    if (more && !persistRetry) {
      persistRetry = setTimeout(() => {
        persistRetry = null;
        void persistNow();
      }, PERSIST_BACKOFF[persistTries++]);
    }
  }
}

function schedulePersist(): void {
  if (persistTimer) return;
  persistTimer = setTimeout(() => {
    persistTimer = null;
    void persistNow();
  }, PERSIST_DEBOUNCE);
}

const fontsLoaded = new Set<string>();

async function loadFonts(base: string, token: string): Promise<number> {
  const resolved = setReaderFont(token);
  const files = FONT_FILES[resolved];
  const want = files.italic ? 2 : 1;
  const scope = self as unknown as { fonts?: FontFaceSet };
  const fonts = scope.fonts;
  if (!fonts) return 0;
  await Promise.all(
    Object.entries(SCRIPT_FALLBACK_BY_TOKEN)
      .filter(([token]) => !fontsLoaded.has(token))
      .map(async ([token, paths]) => {
        for (const path of paths) {
          try {
            const face = new FontFace(FONT_CSS_FAMILY[token], `url(${new URL(path, base).href})`, {
              style: "normal",
              weight: "400",
            });
            await face.load();
            fonts.add(face);
            fontsLoaded.add(token);
          } catch {
          }
        }
      }),
  );
  if (fontsLoaded.has(resolved)) return want;
  let loaded = 0;
  for (const [path, style] of [
    [files.normal, "normal"],
    [files.italic, "italic"],
  ] as const) {
    if (!path) continue;
    try {
      const face = new FontFace(FONT_CSS_FAMILY[resolved], `url(${new URL(path, base).href})`, {
        style,
        weight: "400 700",
      });
      await face.load();
      fonts.add(face);
      loaded++;
    } catch {
    }
  }
  if (loaded === want) fontsLoaded.add(resolved);
  return loaded;
}

export function statics() {
  const w = booted!.wasm;
  return {
    routeLink: (uri: string) => routeLink(w, uri),
    configLoad: () => configLoad(w),
    configSave: (cfg: unknown) => configSave(w, cfg),
    themePalette: (theme: string) => themePalette(w, theme),
    i18nCatalog: (chosen: string, device: string) => i18nCatalog(w, chosen, device),
    i18nSetLanguage: (chosen: string, device: string) => i18nSetLanguage(w, chosen, device),
    guideBlocks: (rows: string) => guideBlocks(w, rows),
    engineVersion: () => engineVersion(w),
    shareLink: (request: unknown) => shareLink(w, request as Parameters<typeof shareLink>[1]),
    readingSpec: () => readingSpec(w),
    sessionSlot: (date: string, hour: number) => sessionSlot(w, date, hour),
    sessionSlotAt: (date: string, minute: number, sundayService: number) =>
      sessionSlotAt(w, date, minute, sundayService),
  };
}

let zoneSent: number | null = null;
function syncZone(): void {
  const set = booted?.wasm.exports.plumbline_set_utc_offset_minutes as ((m: number) => void) | undefined;
  const now = utcOffsetMinutes();
  if (!set || now === zoneSent) return;
  set(now);
  zoneSent = now;
}

self.onmessage = async (ev: MessageEvent) => {
  const m = ev.data;
  syncZone();
  const reply = (result: unknown) => self.postMessage({ id: m.id, result });
  const fail = (e: unknown) => self.postMessage({ id: m.id, error: e instanceof Error ? e.message : String(e) });
  try {
    switch (m.op) {
      case "boot": {
        setAssetBase(m.base);
        if (PERF) startStallMeter();
        const t0 = performance.now();
        let fontsMs = 0;
        const fonts = loadFonts(m.base, m.textFont ?? DEFAULT_FONT).then((n) => {
          fontsMs = Math.round(performance.now() - t0);
          return n;
        });
        void fonts.catch(() => {});
        booted = await boot(
          (p) => self.postMessage({ type: "progress", ...p }),
          m.locale ?? "",
          m.lang ?? "",
          m.sharedLang ?? "",
          m.starters !== false,
        );
        syncZone();
        const w0 = performance.now();
        const fontFaces = await fonts;
        booted.trace.unshift(
          ["worker fonts", fontsMs],
          ["worker font faces", fontFaces],
          ["worker fonts wait after boot", Math.round(performance.now() - w0)],
        );
        booted.engine.onAuthored = () => {
          schedulePersist();
          refreshAlts();
          self.postMessage({ type: "authored" });
        };
        if (booted.home.isNew) startNewHome(booted.engine, nowStamp());
        booted.engine.onReadingWrite = () => {
          void booted!.home.persistUserDir("reading").catch((e) => {
            persistFailing = true;
            self.postMessage({
              type: "persistFailed",
              detail: persistReason(e),
              retrying: false,
            });
          });
          self.postMessage({ type: "readingWrote" });
        };
        const cfg = configLoad(booted.wasm);
        const x0 = performance.now();
        const THEME_TOKENS = [
          "light",
          "night",
          "solarized-light",
          "solarized-dark",
          "gruvbox",
          "nord",
          "nord-light",
          "sepia",
          "tokyo-night",
          "rose-pine",
          "synthwave",
          "gruvbox-light",
          "rose-pine-dawn",
          "plain-light",
          "plain-dark",
          "sage",
          "blush",
          "lilac",
          "mulberry",
          "amber",
          "ember",
          "lagoon",
          "legal-pad",
          "riso",
          "newsprint",
          "mint",
          "revelation",
          "everforest",
          "kanagawa",
          "matte-black",
          "osaka-jade",
          "ristretto",
          "scriptorium",
          "blueprint",
          "phosphor",
        ];
        const palettes: Record<string, unknown> = {};
        for (const tk of THEME_TOKENS) palettes[tk] = themePalette(booted.wasm, tk);
        const toc = booted.engine.toc();
        const chosenLang = cfg?.language || (m.sharedLang ?? "");
        const i18n = i18nCatalog(booted.wasm, chosenLang, m.locale ?? "");
        booted.trace.push(["boot reply extras (palettes + toc + i18n)", Math.round(performance.now() - x0)]);
        void backgroundLoad();
        reply({
          packVersion: booted.packVersion,
          config: cfg,
          version: engineVersion(booted.wasm),
          bundledOn: booted.home.bundledOn,
          fontFaces,
          palettes,
          toc,
          i18n,
        });
        break;
      }
      case "call": {
        const e = booted!.engine as unknown as Record<string, (...a: unknown[]) => unknown>;
        reply(timedCall(m.method, () => e[m.method](...m.args)));
        if (m.method === "setAkjvOverlay") akjvOn = m.args[0] === true;
        break;
      }
      case "callIn": {
        const e = engineFor(m.lang as string) as unknown as Record<string, (...a: unknown[]) => unknown>;
        reply(timedCall(`${m.method}@${m.lang}`, () => e[m.method](...m.args)));
        break;
      }
      case "static": {
        reply(timedCall(m.fn, () => (statics() as Record<string, (...a: unknown[]) => unknown>)[m.fn](...m.args)));
        if (m.fn === "configSave") void persistNow();
        break;
      }
      case "layout": {
        reply(timedCall(`layout ${m.book} ${m.chapter}`, () => layoutChapter(m)));
        break;
      }
      case "prefetch": {
        layoutChapter(m);
        reply(null);
        break;
      }
      case "copy": {
        const e = m.original ? originalOf(String(m.from).split(" ")[0]) : booted!.engine;
        reply(
          timedCall("copy", () =>
            e ? (m.through ? e.copyRangeText(m.from, m.through, m.kind) : e.copyText(m.from, m.kind)) : null,
          ),
        );
        break;
      }
      case "layoutTrace": {
        reply(lastTurn);
        break;
      }
      case "setTextFont": {
        reply(await loadFonts(m.base, m.token));
        break;
      }
      case "fontExtent": {
        reply(fontExtent(m.px));
        break;
      }
      case "measure": {
        reply(measureFor(readerFont(m.px))(m.text));
        break;
      }
      case "prune": {
        reply(await pruneToPin(m.shell ?? []));
        break;
      }
      case "bootTrace": {
        reply(booted ? [...booted.trace] : []);
        break;
      }
      case "visibility": {
        setPageHidden(m.hidden === true);
        return;
      }
      case "diagnostics": {
        reply({
          trace: booted ? [...booted.trace] : [],
          turn: [...lastTurn],
          stall: { ...stall },
          slowCalls: [...slowCalls],
          packFiles: takePackTrace(),
          packVersion: booted?.packVersion ?? null,
          fromPin: booted?.fromPin ?? null,
        });
        break;
      }
      case "export": {
        reply([...booted!.home.exportUserData()]);
        break;
      }
      case "backupSeal": {
        reply(backupSeal(booted!.wasm, m.zip, m.phrase));
        break;
      }
      case "backupOpen": {
        reply(backupOpen(booted!.wasm, m.file, m.phrase));
        break;
      }
      case "backupPhrase": {
        reply(backupPhrase(booted!.wasm));
        break;
      }
      case "backupMerge": {
        reply(backupMerge(booted!.wasm, booted!.home.exportUserData(), new Map(m.incoming)));
        break;
      }
      case "flush": {
        if (!booted) {
          reply(null);
          break;
        }
        persistTries = 0;
        await persistNow();
        reply(null);
        break;
      }
      case "freeze": {
        booted!.home.freeze();
        reply(null);
        break;
      }
      case "setBundled": {
        await booted!.home.setBundled(m.on);
        reply(null);
        break;
      }
      case "suggestedState": {
        const entry = suggestedWeavesEntry(booted!.manifest);
        reply({
          available: entry !== null,
          installed: booted!.home.suggestedInstalled,
          gzBytes: entry?.gzBytes ?? 0,
        });
        break;
      }
      case "installSuggested": {
        const bundle = await fetchSuggestedWeaves(booted!.manifest);
        if (!bundle) {
          fail("this build has no suggested-weave bundle");
          break;
        }
        const written = await booted!.home.installSuggestedWeaves(bundle);
        booted!.engine.loadCoreData();
        self.postMessage({ type: "authored" });
        reply(written);
        break;
      }
      case "releaseLangs": {
        const keep = new Set((m.keep as string[]) ?? []);
        let freed = 0;
        for (const [code, engine] of [...altEngines]) {
          if (keep.has(code)) continue;
          engine.free();
          altEngines.delete(code);
          freed++;
        }
        if (freed) turnCache.clear();
        reply(freed);
        break;
      }
      case "wasmMemoryBytes": {
        reply(booted!.wasm.exports.memory.buffer.byteLength);
        break;
      }
      case "langPackState": {
        let entry = corpusEntry(booted!.manifest, corpusRoleOf(m.code as string));
        if (!entry) {
          try {
            booted!.manifest = await fetchManifest();
            entry = corpusEntry(booted!.manifest, corpusRoleOf(m.code as string));
          } catch {
          }
        }
        const bytesHere = !!entry && (await depotHas(packFileUrl(entry, booted!.manifest.version)));
        reply({
          available: !!entry,
          installed: bytesHere,
          gzBytes: entry?.gzBytes ?? 0,
        });
        break;
      }
      case "openPaneLang":
      case "openOriginal": {
        const code = m.code as string;
        const original = m.op === "openOriginal";
        const held = original ? originals : altEngines;
        if (held.has(code)) {
          reply({ ready: true });
          break;
        }
        const role = original ? `corpus:${code}` : corpusRoleOf(code);
        const open = original ? StudyEngine.openOriginal : StudyEngine.openLang;
        let entry = corpusEntry(booted!.manifest, role);
        if (!entry) {
          try {
            const live = await fetchManifest();
            if (corpusEntry(live, role)) booted!.manifest = live;
            entry = corpusEntry(booted!.manifest, role);
          } catch {
          }
        }
        if (!entry) {
          fail(`this build has no ${code} corpus`);
          break;
        }
        const supply = async (): Promise<boolean> => {
          const cache = await fetchCorpus(booted!.manifest, role, (p) =>
            self.postMessage({ type: "paneLangProgress", code, fraction: p.fraction }),
          );
          if (!cache) return false;
          await booted!.home.installLangCorpus(code, entry.path, cache);
          return true;
        };

        if (!booted!.home.langsInstalled.has(code) && !(await supply())) {
          fail(`the ${code} text could not be downloaded`);
          break;
        }
        const joined = original ? alignmentEntries(booted!.manifest, code) : [];
        if (joined.length) {
          try {
            booted!.home.addFiles(await fetchPackEntries(booted!.manifest.version, joined));
          } catch {
          }
        }
        let opened: StudyEngine;
        try {
          opened = timedCall(`open ${code} engine`, () => open(booted!.wasm, "/home", code));
        } catch {
          if (!(await supply())) {
            fail(`the ${code} text could not be restored`);
            break;
          }
          try {
            opened = timedCall(`reopen ${code} engine`, () => open(booted!.wasm, "/home", code));
          } catch (e) {
            fail(e);
            break;
          }
        }
        held.set(code, opened);
        if (original) turnCache.clear();
        const freed = booted!.home.evict([entry.path, ...joined.map((f) => f.path)]);
        if (freed) booted!.trace.push([`home evict after opening ${code} (KB)`, Math.round(freed / 1024)]);
        reply({ ready: true });
        break;
      }
      case "installLangPack": {
        const code = m.code as string;
        let entry = corpusEntry(booted!.manifest, corpusRoleOf(code));
        if (!entry) {
          try {
            booted!.manifest = await fetchManifest();
            entry = corpusEntry(booted!.manifest, corpusRoleOf(code));
          } catch {
          }
        }
        const cache = await fetchCorpus(booted!.manifest, corpusRoleOf(code), (p) =>
          self.postMessage({ type: "langPackProgress", fraction: p.fraction }),
        );
        if (!cache || !entry) {
          fail(`this build has no ${code} corpus`);
          break;
        }
        await booted!.home.installLangCorpus(code, entry.path, cache);
        await writePin(booted!.manifest, assetUrl(""), devicePackFiles(booted!.manifest, (f) => hasOptional(booted!.home, f)));
        reply(true);
        break;
      }
      case "ownTables": {
        const wanted = (mm: PackManifest) =>
          OWN_TABLE_PATHS.map((path) => mm.files.find((f) => f.path === path)).filter((f) => f !== undefined);
        let entries = wanted(booted!.manifest);
        if (entries.length !== OWN_TABLE_PATHS.length) {
          booted!.manifest = await fetchManifest();
          entries = wanted(booted!.manifest);
        }
        if (entries.length !== OWN_TABLE_PATHS.length) {
          fail("this build has no numbering tables");
          break;
        }
        const got = await fetchPackEntries(booted!.manifest.version, entries);
        const text = (path: string) => new TextDecoder().decode(got.get(path) ?? new Uint8Array());
        reply({ canons: text(OWN_TABLE_PATHS[0]), maps: text(OWN_TABLE_PATHS[1]) });
        break;
      }
      case "ownStore": {
        await storeOwnFiles({ cache: m.cache as Uint8Array, meta: m.meta as Uint8Array });
        reply(null);
        break;
      }
      case "ownRemove": {
        await removeOwnFiles();
        reply(null);
        break;
      }
      case "ownState": {
        const meta = await readOwnMeta().catch(() => undefined);
        reply({
          stored: meta ? ownSummary(booted!.wasm, meta) : null,
          active: booted!.engine.own(),
        });
        break;
      }
      default:
        fail(`unknown op ${m.op}`);
    }
  } catch (e) {
    fail(e);
  }
};
