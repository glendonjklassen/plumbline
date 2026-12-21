import type { WasmEngine } from "./engine";

export type BackupErrorKind = "entropy" | "notEncrypted" | "wrongPhrase" | "damaged";

export interface BackupFailure {
  kind: BackupErrorKind;
  message: string;
}

export type BackupResult = { bytes: Uint8Array; error?: undefined } | { bytes?: undefined; error: BackupFailure };

const ENTROPY_LEN = 48;
const PHRASE_ENTROPY_LEN = 8;

const AGE_MAGIC = new TextEncoder().encode("age-encryption.org/v1\n");

export function isEncryptedBackup(bytes: Uint8Array): boolean {
  if (bytes.length < AGE_MAGIC.length) return false;
  for (let i = 0; i < AGE_MAGIC.length; i++) if (bytes[i] !== AGE_MAGIC[i]) return false;
  return true;
}

function alloc(w: WasmEngine, n: number): number {
  return n === 0 ? 0 : ((w.exports.plumbline_web_alloc as (n: number) => number)(n) as number);
}
function putBytes(w: WasmEngine, data: Uint8Array): number {
  const p = alloc(w, data.length);
  if (p) new Uint8Array(w.exports.memory.buffer).set(data, p);
  return p;
}
function dropBytes(w: WasmEngine, p: number, n: number): void {
  if (p) (w.exports.plumbline_web_free as (p: number, n: number) => void)(p, n);
}
function takeBytes(w: WasmEngine, p: number, n: number): Uint8Array {
  const out = new Uint8Array(w.exports.memory.buffer, p, n).slice();
  (w.exports.plumbline_bytes_free as (p: number, n: number) => void)(p, n);
  return out;
}

function call(w: WasmEngine, f: (lenSlot: number, errSlot: number) => number): BackupResult {
  const lenSlot = alloc(w, 4);
  try {
    const [ptr, err] = w.withErrSlot((errSlot) => f(lenSlot, errSlot));
    if (!ptr) {
      let error: BackupFailure = { kind: "damaged", message: "the engine gave no answer" };
      try {
        if (err) error = JSON.parse(err);
      } catch {
        error = { kind: "damaged", message: err ?? error.message };
      }
      return { error };
    }
    const len = new DataView(w.exports.memory.buffer).getUint32(lenSlot, true);
    return { bytes: takeBytes(w, ptr, len) };
  } finally {
    dropBytes(w, lenSlot, 4);
  }
}

export function backupSeal(w: WasmEngine, zip: Uint8Array, phrase: string): BackupResult {
  const entropy = crypto.getRandomValues(new Uint8Array(ENTROPY_LEN));
  const d = putBytes(w, zip);
  const e = putBytes(w, entropy);
  const p = w.inStr(phrase);
  try {
    return call(w, (lenSlot, errSlot) =>
      (w.exports.plumbline_backup_encrypt as Function)(d, zip.length, p, e, entropy.length, lenSlot, errSlot),
    );
  } finally {
    w.freeStr(p);
    dropBytes(w, e, entropy.length);
    dropBytes(w, d, zip.length);
  }
}

export function backupOpen(w: WasmEngine, file: Uint8Array, phrase: string): BackupResult {
  const d = putBytes(w, file);
  const p = w.inStr(phrase);
  try {
    return call(w, (lenSlot, errSlot) =>
      (w.exports.plumbline_backup_decrypt as Function)(d, file.length, p, lenSlot, errSlot),
    );
  } finally {
    w.freeStr(p);
    dropBytes(w, d, file.length);
  }
}

export function backupMerge(
  w: WasmEngine,
  local: Map<string, Uint8Array>,
  incoming: Map<string, Uint8Array>,
): { write: [string, Uint8Array][]; delete: string[] } {
  const dec = new TextDecoder();
  const text = (m: Map<string, Uint8Array>) => Object.fromEntries([...m].map(([p, b]) => [p, dec.decode(b)]));
  const p = w.inStr(JSON.stringify({ local: text(local), incoming: text(incoming) }));
  try {
    const s = w.takeStr((w.exports.plumbline_backup_merge_json as Function)(p) as number);
    if (!s) throw new Error("the engine could not merge this backup");
    const r = JSON.parse(s) as { write: Record<string, string>; delete: string[] };
    const enc = new TextEncoder();
    return { write: Object.entries(r.write).map(([k, v]) => [k, enc.encode(v)]), delete: r.delete };
  } finally {
    w.freeStr(p);
  }
}

export function backupPhrase(w: WasmEngine): string {
  const entropy = crypto.getRandomValues(new Uint8Array(PHRASE_ENTROPY_LEN));
  const e = putBytes(w, entropy);
  try {
    const s = w.takeStr((w.exports.plumbline_backup_phrase as Function)(e, entropy.length) as number);
    if (!s) throw new Error("the engine made no phrase");
    return s;
  } finally {
    dropBytes(w, e, entropy.length);
  }
}
