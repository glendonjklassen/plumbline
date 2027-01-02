import type { LayoutItem } from "../reader/paint";
import type * as W from "./wire.generated";
import type { EngineAnswer, EngineArgs, EngineMethod } from "./StudyEngine";
import { DEFAULT_FONT } from "./fonts.generated";
import type { BackupResult } from "./backupCrypto";
import type { PackFileTrace } from "./pack";
import type { OwnFiles } from "./ownBible";

export type OwnImported =
  | { files: OwnFiles; summary: W.WireOwnBible | null; error?: undefined }
  | { files?: undefined; summary?: undefined; error: W.WireOwnError };

type Statics = ReturnType<typeof import("./engine.worker").statics>;
export type StaticName = keyof Statics;
export type StaticArgs<K extends StaticName> = Parameters<Statics[K]>;
export type StaticAnswer<K extends StaticName> = ReturnType<Statics[K]>;

export interface BootInfo {
  packVersion: string;
  config: W.WireConfigState | null;
  version: string;
  bundledOn: boolean;
  fontFaces: number;
  palettes: Record<string, W.Palette>;
  toc: W.Toc | null;
  i18n: W.WireCatalog | null;
}

const BOOT_READS = ["toc"] as const;

export interface WorkerDiagnostics {
  trace: [string, number][];
  turn: [string, number][];
  stall: { totalMs: number; worstMs: number; count: number; hiddenMs: number };
  slowCalls: [string, number][];
  packFiles: PackFileTrace[];
  packVersion: string | null;
  fromPin: boolean | null;
}

export interface WorkerProgress {
  phase: "download" | "prepare" | "open" | "warm";
  fraction?: number;
  detail?: string;
}

const BOOT_SILENCE_MS = 60_000;

const STAGE_WORDS: Record<WorkerProgress["phase"], string> = {
  download: "fetching the scripture data",
  prepare: "preparing the study engine",
  open: "opening the text",
  warm: "building the analytics",
};

export class EngineRpc {
  #w: Worker;
  #next = 1;
  #waiting = new Map<number, { resolve: (v: unknown) => void; reject: (e: Error) => void }>();
  #dead: Error | null = null;
  #watchdog: ReturnType<typeof setTimeout> | null = null;
  #silenceMs: number;
  #stage: WorkerProgress["phase"] | null = null;
  #bootReads = new Map<string, unknown>();
  onProgress: (p: WorkerProgress) => void = () => {};
  onAuthored: () => void = () => {};
  onReadingWrote: () => void = () => {};
  onCoreReady: () => void = () => {};
  onWarmReady: () => void = () => {};
  onLangPackProgress: (fraction: number) => void = () => {};
  onPaneLangProgress: (code: string, fraction: number) => void = () => {};
  onPersistFailed: (info: { detail: string; retrying: boolean }) => void = () => {};
  onPersistOk: () => void = () => {};
  onFatal: (e: Error) => void = () => {};

  constructor(opts: { workerUrl?: string | URL; bootSilenceMs?: number } = {}) {
    this.#silenceMs = opts.bootSilenceMs ?? BOOT_SILENCE_MS;
    this.#w = opts.workerUrl
      ? new Worker(opts.workerUrl, { type: "module" })
      : new Worker(new URL("./engine.worker.ts", import.meta.url), { type: "module" });
    if (typeof document !== "undefined") {
      const send = () => this.#w.postMessage({ op: "visibility", hidden: document.hidden });
      send();
      document.addEventListener("visibilitychange", send);
      addEventListener("pagehide", () => this.#w.postMessage({ op: "visibility", hidden: true }));
      addEventListener("pageshow", () => this.#w.postMessage({ op: "visibility", hidden: false }));
    }
    this.#w.onerror = (ev: ErrorEvent) => {
      this.#die(new Error(`The study engine stopped unexpectedly — ${ev.message || "no reason given"}.`));
    };
    this.#w.onmessageerror = () => {
      this.#die(new Error("The study engine sent a reply this browser could not read."));
    };
    this.#w.onmessage = (ev: MessageEvent) => {
      if (this.#watchdog) this.#rearm();
      const m = ev.data;
      if (m.type === "progress") {
        this.#stage = m.phase;
        return this.onProgress(m);
      }
      if (m.type === "langPackProgress") return this.onLangPackProgress(m.fraction ?? 0);
      if (m.type === "paneLangProgress") return this.onPaneLangProgress(m.code ?? "", m.fraction ?? 0);
      if (m.type === "authored") return this.onAuthored();
      if (m.type === "readingWrote") return this.onReadingWrote();
      if (m.type === "coreReady") return this.onCoreReady();
      if (m.type === "warmReady") return this.onWarmReady();
      if (m.type === "persistFailed")
        return this.onPersistFailed({ detail: String(m.detail ?? ""), retrying: m.retrying === true });
      if (m.type === "persistOk") return this.onPersistOk();
      const p = this.#waiting.get(m.id);
      if (!p) return;
      this.#waiting.delete(m.id);
      if (m.error != null) p.reject(new Error(m.error));
      else p.resolve(m.result);
    };
  }

  #send<T>(msg: Record<string, unknown>): Promise<T> {
    if (this.#dead) return Promise.reject(this.#dead);
    const id = this.#next++;
    return new Promise((resolve, reject) => {
      this.#waiting.set(id, { resolve: resolve as (v: unknown) => void, reject });
      this.#w.postMessage({ id, ...msg });
    });
  }

  #rearm(): void {
    if (this.#silenceMs <= 0) return;
    if (this.#watchdog) clearTimeout(this.#watchdog);
    this.#watchdog = setTimeout(() => {
      this.#watchdog = null;
      const where = this.#stage ? ` It got as far as ${STAGE_WORDS[this.#stage]}.` : "";
      this.#die(
        new Error(
          `The study engine went quiet for ${Math.round(this.#silenceMs / 1000)}s ` +
            `and never finished starting.${where}`,
        ),
      );
    }, this.#silenceMs);
  }

  #disarm(): void {
    if (this.#watchdog) clearTimeout(this.#watchdog);
    this.#watchdog = null;
  }

  #die(e: Error): void {
    if (this.#dead) return;
    this.#dead = e;
    this.#disarm();
    const pending = [...this.#waiting.values()];
    this.#waiting.clear();
    for (const p of pending) p.reject(e);
    console.error("[plumbline]", e.message);
    this.onFatal(e);
  }

  boot(
    opts: { locale?: string; lang?: string; sharedLang?: string; textFont?: string; starters?: boolean } = {},
  ): Promise<BootInfo> {
    const base = new URL(import.meta.env.BASE_URL, location.href).href;
    this.#rearm();
    return this.#send<BootInfo>({
      op: "boot",
      base,
      textFont: opts.textFont ?? DEFAULT_FONT,
      locale: opts.locale ?? "",
      sharedLang: opts.sharedLang ?? "",
      lang: opts.lang ?? "",
      starters: opts.starters ?? true,
    })
      .then((info: BootInfo) => {
        for (const m of BOOT_READS) {
          const v = info?.[m];
          if (v != null) this.#bootReads.set(m, v);
        }
        return info;
      })
      .finally(() => this.#disarm());
  }
  call<K extends EngineMethod>(method: K, ...args: EngineArgs<K>): Promise<EngineAnswer<K>> {
    if (!this.#dead && !args.length && this.#bootReads.has(method)) {
      return Promise.resolve(this.#bootReads.get(method) as EngineAnswer<K>);
    }
    return this.#send({ op: "call", method, args });
  }
  callIn<K extends EngineMethod>(
    lang: string | null | undefined,
    method: K,
    ...args: EngineArgs<K>
  ): Promise<EngineAnswer<K>> {
    if (!lang) return this.call(method, ...args);
    return this.#send({ op: "callIn", lang, method, args });
  }
  callNamed(method: string, args: unknown[]): Promise<unknown> {
    return this.#send({ op: "call", method, args });
  }
  static<K extends StaticName>(fn: K, ...args: StaticArgs<K>): Promise<StaticAnswer<K>> {
    return this.#send({ op: "static", fn, args });
  }
  layout(
    book: string,
    chapter: number,
    o: {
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
    },
  ): Promise<{ items: LayoutItem[]; height: number; rtl?: boolean; markScale?: number; greekScale?: number; romanScale?: number } | null> {
    return this.#send({ op: "layout", book, chapter, ...o });
  }
  prefetch(
    book: string,
    chapter: number,
    o: {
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
    },
  ): Promise<void> {
    return this.#send({ op: "prefetch", book, chapter, ...o });
  }
  fontExtent(px: number): Promise<number> {
    return this.#send({ op: "fontExtent", px });
  }

  setTextFont(token: string): Promise<number> {
    const base = new URL(import.meta.env.BASE_URL, location.href).href;
    return this.#send({ op: "setTextFont", base, token });
  }
  prune(shell: string[]): Promise<number> {
    return this.#send({ op: "prune", shell });
  }
  bootTrace(): Promise<[string, number][]> {
    return this.#send({ op: "bootTrace" });
  }
  layoutTrace(): Promise<[string, number][]> {
    return this.#send({ op: "layoutTrace" });
  }
  diagnostics(): Promise<WorkerDiagnostics> {
    return this.#send({ op: "diagnostics" });
  }
  exportUserData(): Promise<[string, Uint8Array][]> {
    return this.#send({ op: "export" });
  }
  flush(): Promise<void> {
    return this.#send({ op: "flush" });
  }
  freeze(): Promise<void> {
    return this.#send({ op: "freeze" });
  }
  backupSeal(zip: Uint8Array, phrase: string): Promise<BackupResult> {
    return this.#send({ op: "backupSeal", zip, phrase });
  }
  backupOpen(file: Uint8Array, phrase: string): Promise<BackupResult> {
    return this.#send({ op: "backupOpen", file, phrase });
  }
  backupPhrase(): Promise<string> {
    return this.#send({ op: "backupPhrase" });
  }
  backupMerge(incoming: [string, Uint8Array][]): Promise<{ write: [string, Uint8Array][]; delete: string[] }> {
    return this.#send({ op: "backupMerge", incoming });
  }
  setBundled(on: boolean): Promise<void> {
    return this.#send({ op: "setBundled", on });
  }
  suggestedState(): Promise<{ available: boolean; installed: boolean; gzBytes: number }> {
    return this.#send({ op: "suggestedState" });
  }
  installSuggested(): Promise<number> {
    return this.#send({ op: "installSuggested" });
  }

  releaseLangs(keep: string[]): Promise<number> {
    return this.#send({ op: "releaseLangs", keep });
  }
  wasmMemoryBytes(): Promise<number> {
    return this.#send({ op: "wasmMemoryBytes" });
  }
  langPackState(code: string): Promise<{ available: boolean; installed: boolean; gzBytes: number }> {
    return this.#send({ op: "langPackState", code });
  }

  openPaneLang(code: string): Promise<{ ready: boolean }> {
    return this.#send({ op: "openPaneLang", code });
  }
  copy(from: string, through: string | null, kind: string, original = false): Promise<string | null> {
    return this.#send({ op: "copy", from, through, kind, original });
  }
  openOriginal(code: string): Promise<{ ready: boolean }> {
    return this.#send({ op: "openOriginal", code });
  }
  installLangPack(code: string): Promise<boolean> {
    return this.#send({ op: "installLangPack", code });
  }
  ownTables(): Promise<{ canons: string; maps: string }> {
    return this.#send({ op: "ownTables" });
  }
  ownStore(files: OwnFiles): Promise<void> {
    return this.#send({ op: "ownStore", cache: files.cache, meta: files.meta });
  }
  ownRemove(): Promise<void> {
    return this.#send({ op: "ownRemove" });
  }
  ownState(): Promise<{ stored: W.WireOwnBible | null; active: W.WireOwnBible | null }> {
    return this.#send({ op: "ownState" });
  }
  async ownImport(zip: Uint8Array): Promise<OwnImported> {
    const tables = await this.ownTables().catch(() => null);
    if (!tables) return { error: { kind: "tables", detail: "", message: "" } };
    const base = new URL(import.meta.env.BASE_URL, location.href).href;
    const worker = new Worker(new URL("./ownBible.worker.ts", import.meta.url), { type: "module" });
    try {
      return await new Promise<OwnImported>((resolve) => {
        worker.onmessage = (ev: MessageEvent) => resolve(ev.data as OwnImported);
        worker.onerror = (ev) => resolve({ error: { kind: "damaged", detail: "", message: ev.message ?? "" } });
        worker.postMessage({ base, zip, canons: tables.canons, maps: tables.maps }, [zip.buffer as ArrayBuffer]);
      });
    } finally {
      worker.terminate();
    }
  }
}
