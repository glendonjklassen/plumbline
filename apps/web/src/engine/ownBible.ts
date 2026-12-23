import type * as W from "./wire.generated";
import type { WasmEngine } from "./engine";
import { idbApply, idbGet } from "./idb";

export const OWN_PREFIX = "own:";
export const OWN_CORPUS_PATH = "data/own.jsonl.idxcache";
export const OWN_META_PATH = "data/own.json";
export const OWN_TABLE_PATHS = ["data/sword-canons.json", "data/versification-maps.json"] as const;

const CORPUS_KEY = "own:corpus";
const META_KEY = "own:meta";

export interface OwnFiles {
  cache: Uint8Array;
  meta: Uint8Array;
}

export type OwnImportResult = { files: OwnFiles; error?: undefined } | { files?: undefined; error: W.WireOwnError };

export function isOwnChoice(language: string | null | undefined): boolean {
  return !!language && language.startsWith(OWN_PREFIX);
}

export function ownInterface(language: string | null | undefined): string {
  return isOwnChoice(language) ? language!.slice(OWN_PREFIX.length) : (language ?? "");
}

export function ownChoice(interfaceCode: string): string {
  return `${OWN_PREFIX}${interfaceCode}`;
}

export async function readOwnFiles(): Promise<OwnFiles | null> {
  const [cache, meta] = await Promise.all([idbGet("cache", CORPUS_KEY), idbGet("cache", META_KEY)]);
  return cache && meta ? { cache, meta } : null;
}

export function readOwnMeta(): Promise<Uint8Array | undefined> {
  return idbGet("cache", META_KEY);
}

export function storeOwnFiles(files: OwnFiles): Promise<void> {
  return idbApply(
    "cache",
    new Map([
      [CORPUS_KEY, files.cache],
      [META_KEY, files.meta],
    ]),
  );
}

export function removeOwnFiles(): Promise<void> {
  return idbApply("cache", new Map(), [CORPUS_KEY, META_KEY]);
}

function alloc(w: WasmEngine, n: number): number {
  return n === 0 ? 0 : ((w.exports.plumbline_web_alloc as (n: number) => number)(n) as number);
}

export function ownImport(w: WasmEngine, zip: Uint8Array, canons: string, maps: string): OwnImportResult {
  const data = alloc(w, zip.length);
  if (data) new Uint8Array(w.exports.memory.buffer).set(zip, data);
  const lenSlot = alloc(w, 4);
  const c = w.inStr(canons);
  const m = w.inStr(maps);
  try {
    const [ptr, err] = w.withErrSlot(
      (errSlot) => (w.exports.plumbline_own_import as Function)(data, zip.length, c, m, lenSlot, errSlot) as number,
    );
    if (!ptr) {
      let error: W.WireOwnError = { kind: "damaged", detail: "", message: "the engine gave no answer" };
      try {
        if (err) error = JSON.parse(err) as W.WireOwnError;
      } catch {
        error = { kind: "damaged", detail: "", message: err ?? error.message };
      }
      return { error };
    }
    const len = new DataView(w.exports.memory.buffer).getUint32(lenSlot, true);
    const all = new Uint8Array(w.exports.memory.buffer, ptr, len).slice();
    (w.exports.plumbline_bytes_free as (p: number, n: number) => void)(ptr, len);
    const metaLen = new DataView(all.buffer).getUint32(0, true);
    return { files: { meta: all.slice(4, 4 + metaLen), cache: all.slice(4 + metaLen) } };
  } finally {
    w.freeStr(c);
    w.freeStr(m);
    if (lenSlot) (w.exports.plumbline_web_free as (p: number, n: number) => void)(lenSlot, 4);
    if (data) (w.exports.plumbline_web_free as (p: number, n: number) => void)(data, zip.length);
  }
}

export function ownSummary(w: WasmEngine, meta: Uint8Array): W.WireOwnBible | null {
  const p = w.inStr(new TextDecoder().decode(meta));
  try {
    const s = w.takeStr((w.exports.plumbline_own_summary_json as Function)(p) as number);
    return s ? (JSON.parse(s) as W.WireOwnBible) : null;
  } finally {
    w.freeStr(p);
  }
}
