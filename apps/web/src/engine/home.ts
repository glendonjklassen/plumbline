import { Directory, File } from "@bjorn3/browser_wasi_shim";
import { idbApply, idbEntries, idbGet } from "./idb";
import { NEW_HOME_ONLY } from "./starter";

const USER_DIRS = ["tags", "threads", "weaves", "notes", "memory", "reading", "plans", "devotionals", "hymnal", "prayers", "deleted", ".config"];
const IDXCACHE = "data/kjv.jsonl.idxcache";

const IDXCACHE_VERSION = "meta:idxcacheVersion";

export async function dropLegacyIdxcache(): Promise<number> {
  const existing = await idbGet("cache", IDXCACHE);
  if (!existing) return 0;
  await idbApply("cache", new Map(), [IDXCACHE, IDXCACHE_VERSION]);
  return existing.byteLength;
}

export interface VirtualHome {
  root: Map<string, Directory | File>;
  isNew: boolean;
  hadIdxcache: boolean;
  addFiles(files: Map<string, Uint8Array>): void;
  evict(paths: string[]): number;
  persistUserData(): Promise<void>;
  persistUserDir(dir: string): Promise<void>;
  exportUserData(): Map<string, Uint8Array>;
  freeze(): void;
  bundledOn: boolean;
  setBundled(on: boolean): Promise<void>;
  suggestedInstalled: boolean;
  langsInstalled: Set<string>;
  installLangCorpus(code: string, cachePath: string, cache: Uint8Array): Promise<void>;
  installSuggestedWeaves(bundle: Uint8Array): Promise<number>;
}

const STOCK_SEEDED = "meta:stockSeeded";
const STOCK_SEEDED_PATHS = "meta:stockSeededPaths";
const LEGACY_STOCK_PATHS: readonly string[] = [
  "tags/false-teaching.json",
  "threads/romans-road.json",
  "weaves/a-priest-after-the-order-of-melchizedek.json",
  "weaves/a-royal-priesthood.json",
  "weaves/abraham-believed-god.json",
  "weaves/be-ye-holy-for-i-am-holy.json",
  "weaves/born-in-bethlehem.json",
  "weaves/cyrus-decree.json",
  "weaves/davids-mighty-men.json",
  "weaves/davids-song-twice.json",
  "weaves/honour-thy-father-and-mother.json",
  "weaves/jairus-daughter-and-the-woman-with-the-issue-of-blood.json",
  "weaves/naaman-in-the-jordan.json",
  "weaves/rejoice-thou-barren.json",
  "weaves/stephens-witness.json",
  "weaves/surely-blessing-i-will-bless-thee.json",
  "weaves/swords-into-plowshares.json",
  "weaves/the-centurions-servant.json",
  "weaves/the-cross-foretold.json",
  "weaves/the-father-of-many-nations.json",
  "weaves/the-first-and-the-last-adam.json",
  "weaves/the-fool-hath-said.json",
  "weaves/the-generations-from-adam.json",
  "weaves/the-just-shall-live-by-faith.json",
  "weaves/the-other-sons-of-abraham.json",
  "weaves/the-sons-of-esau.json",
  "weaves/the-sons-of-levi.json",
  "weaves/the-twelve-sons-of-israel.json",
  "weaves/the-two-creation-accounts.json",
  "weaves/the-two-shall-be-one-flesh.json",
];
const BUNDLED = "meta:bundled";
const SUGGESTED_INSTALLED = "meta:suggestedInstalled";
const LANGS_INSTALLED = "meta:langsInstalled";
const GERMAN_INSTALLED_LEGACY = "meta:germanInstalled";
const enc = new TextEncoder();
const dec = new TextDecoder();

function ensureDir(root: Map<string, Directory | File>, path: string): Directory {
  let contents = root;
  let dir: Directory | undefined;
  for (const part of path.split("/")) {
    let next = contents.get(part);
    if (!(next instanceof Directory)) {
      next = new Directory(new Map());
      contents.set(part, next);
    }
    dir = next;
    contents = next.contents as Map<string, Directory | File>;
  }
  return dir!;
}

export function stampStock(bytes: Uint8Array, at: Date): Uint8Array {
  const text = dec.decode(bytes);
  if (!text.includes("{now}") && !text.includes("{today}")) return bytes;
  const day = `${at.getFullYear()}-${String(at.getMonth() + 1).padStart(2, "0")}-${String(at.getDate()).padStart(2, "0")}`;
  const now = at.toISOString().replace(/\.\d{3}Z$/, "Z");
  return enc.encode(text.replaceAll("{now}", now).replaceAll("{today}", day));
}

function insertFile(root: Map<string, Directory | File>, path: string, bytes: Uint8Array): void {
  const slash = path.lastIndexOf("/");
  const contents =
    slash < 0 ? root : (ensureDir(root, path.slice(0, slash)).contents as Map<string, Directory | File>);
  contents.set(path.slice(slash + 1), new File(bytes));
}

function locate(
  root: Map<string, Directory | File>,
  path: string,
): { contents: Map<string, Directory | File>; name: string } | undefined {
  const parts = path.split("/");
  const name = parts.pop();
  if (!name) return undefined;
  let contents = root;
  for (const part of parts) {
    const next = contents.get(part);
    if (!(next instanceof Directory)) return undefined;
    contents = next.contents as Map<string, Directory | File>;
  }
  return { contents, name };
}

function readFile(root: Map<string, Directory | File>, path: string): Uint8Array | undefined {
  const at = locate(root, path);
  const node = at?.contents.get(at.name);
  return node instanceof File ? (node as File).data : undefined;
}

function removeFile(root: Map<string, Directory | File>, path: string): void {
  const at = locate(root, path);
  if (at && at.contents.get(at.name) instanceof File) at.contents.delete(at.name);
}

function sameBytes(a: Uint8Array, b: Uint8Array): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}

const TEMP_NAME = /^\.[^/]+\.[0-9]+\.tmp$/;

function collectFiles(prefix: string, dir: Directory, out: Map<string, Uint8Array>): void {
  for (const [name, node] of dir.contents as Map<string, Directory | File>) {
    const path = `${prefix}/${name}`;
    if (node instanceof Directory) collectFiles(path, node, out);
    else if (node instanceof File && !TEMP_NAME.test(name)) out.set(path, (node as File).data);
  }
}

function fingerprint(bytes: Uint8Array): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < bytes.length; i++) {
    h ^= bytes[i];
    h = Math.imul(h, 0x01000193);
  }
  return `${bytes.length}:${h >>> 0}`;
}

function changedFiles(
  current: Map<string, Uint8Array>,
  synced: Map<string, string>,
): { puts: Map<string, Uint8Array>; prints: Map<string, string> } {
  const puts = new Map<string, Uint8Array>();
  const prints = new Map<string, string>();
  for (const [path, bytes] of current) {
    const print = fingerprint(bytes);
    if (synced.get(path) !== print) {
      puts.set(path, bytes);
      prints.set(path, print);
    }
  }
  return { puts, prints };
}

export async function installedOptional(): Promise<{ suggestedInstalled: boolean; langsInstalled: Set<string> }> {
  const [suggested, langs, german] = await Promise.all([
    idbGet("cache", SUGGESTED_INSTALLED),
    idbGet("cache", LANGS_INSTALLED),
    idbGet("cache", GERMAN_INSTALLED_LEGACY),
  ]);
  return { suggestedInstalled: suggested !== undefined, langsInstalled: decodeLangs(langs, german) };
}

function decodeLangs(langs: Uint8Array | undefined, german: Uint8Array | undefined): Set<string> {
  const out = new Set<string>(
    langs
      ? dec
          .decode(langs)
          .split(",")
          .map((s) => s.trim())
          .filter(Boolean)
      : [],
  );
  if (german !== undefined) out.add("de");
  return out;
}

export async function buildHome(
  pack: Map<string, Uint8Array>,
  stockPaths: Set<string> = new Set(),
  starters = true,
): Promise<VirtualHome> {
  const root = new Map<string, Directory | File>();
  const [userFiles, seededFlag, seededPathsFlag, bundledFlag, suggestedFlag, langsFlag, germanFlag] =
    await Promise.all([
      idbEntries("user"),
      idbGet("cache", STOCK_SEEDED),
      idbGet("cache", STOCK_SEEDED_PATHS),
      idbGet("cache", BUNDLED),
      idbGet("cache", SUGGESTED_INSTALLED),
      idbGet("cache", LANGS_INSTALLED),
      idbGet("cache", GERMAN_INSTALLED_LEGACY),
    ]);
  const bundledOn = bundledFlag ? dec.decode(bundledFlag) !== "off" : true;
  let suggestedOn = suggestedFlag !== undefined;
  const langsOn = decodeLangs(langsFlag, germanFlag);
  const seededPaths = new Set<string>(
    seededPathsFlag
      ? (JSON.parse(dec.decode(seededPathsFlag)) as string[])
      : seededFlag
        ? LEGACY_STOCK_PATHS
        : [],
  );
  const isNew = starters && userFiles.size === 0 && !seededFlag && !seededPathsFlag;
  const toSeed = new Set<string>();
  const held = new Set<string>();
  if (bundledOn) {
    for (const p of stockPaths) {
      if (!pack.has(p) || seededPaths.has(p)) continue;
      if (isNew || !NEW_HOME_ONLY.some((dir) => p.startsWith(dir))) toSeed.add(p);
      else held.add(p);
    }
  }

  const pristineStock = new Map<string, Uint8Array>();
  for (const [path, bytes] of pack) if (stockPaths.has(path)) pristineStock.set(path, bytes);

  for (const [path, bytes] of pack) {
    if (stockPaths.has(path) && !toSeed.has(path)) continue;
    insertFile(root, path, toSeed.has(path) ? stampStock(bytes, new Date()) : bytes);
  }

  for (const d of USER_DIRS) ensureDir(root, d);
  ensureDir(root, "weaves/suggested");

  for (const [path, bytes] of userFiles) insertFile(root, path, bytes);

  const synced = new Map<string, string>();
  for (const [path, bytes] of userFiles) synced.set(path, fingerprint(bytes));
  let frozen = false;

  let chain: Promise<unknown> = Promise.resolve();
  function serial<T>(f: () => Promise<T>): Promise<T> {
    const run = chain.then(f, f);
    chain = run.catch(() => {});
    return run;
  }

  if (toSeed.size > 0 || held.size > 0 || (seededFlag && !seededPathsFlag)) {
    const seeded = new Map<string, Uint8Array>();
    for (const p of toSeed) {
      const bytes = readFile(root, p);
      if (bytes) seeded.set(p, bytes);
    }
    if (seeded.size > 0) await idbApply("user", seeded);
    for (const p of toSeed) seededPaths.add(p);
    for (const p of held) seededPaths.add(p);
    await idbApply("cache", new Map([[STOCK_SEEDED_PATHS, enc.encode(JSON.stringify([...seededPaths].sort()))]]));
    for (const [path, bytes] of seeded) synced.set(path, fingerprint(bytes));
  }

  return {
    root,
    isNew,
    hadIdxcache: [...pack.keys()].some((p) => p.endsWith(".idxcache")),
    addFiles(files: Map<string, Uint8Array>) {
      for (const [path, bytes] of files) insertFile(root, path, bytes);
    },
    evict(paths: string[]): number {
      const dataDir = root.get("data");
      if (!(dataDir instanceof Directory)) return 0;
      const contents = dataDir.contents as Map<string, Directory | File>;
      let freed = 0;
      for (const path of paths) {
        const [dir, ...rest] = path.split("/");
        if (dir !== "data" || rest.length !== 1) continue;
        const node = contents.get(rest[0]);
        if (!(node instanceof File)) continue;
        freed += (node as File).data.byteLength;
        contents.delete(rest[0]);
      }
      return freed;
    },
    exportUserData() {
      const out = new Map<string, Uint8Array>();
      for (const d of USER_DIRS) {
        const dir = root.get(d);
        if (dir instanceof Directory) collectFiles(d, dir, out);
      }
      return out;
    },
    bundledOn,
    get suggestedInstalled() {
      return suggestedOn;
    },
    get langsInstalled() {
      return langsOn;
    },
    async installLangCorpus(code: string, cachePath: string, cache: Uint8Array) {
      if (frozen) return;
      await serial(async () => {
        if (frozen) return;
        insertFile(root, cachePath, cache);
        langsOn.add(code);
        await idbApply("cache", new Map([[LANGS_INSTALLED, enc.encode([...langsOn].join(","))]]));
      });
    },
    async installSuggestedWeaves(bundle: Uint8Array) {
      if (frozen) return 0;
      const parsed: unknown = JSON.parse(dec.decode(bundle));
      if (typeof parsed !== "object" || parsed === null) throw new Error("suggested-weave bundle is not an object");

      const fresh = new Map<string, Uint8Array>();
      for (const [name, text] of Object.entries(parsed as Record<string, unknown>)) {
        if (typeof text !== "string" || name.includes("/") || name.startsWith(".")) continue;
        const path = `weaves/suggested/${name}`;
        if (readFile(root, path)) continue;
        fresh.set(path, enc.encode(text));
      }

      return serial(async () => {
        if (frozen) return 0;
        for (const [path, bytes] of fresh) {
          insertFile(root, path, bytes);
          pristineStock.set(path, bytes);
        }
        await idbApply("user", fresh);
        await idbApply("cache", new Map([[SUGGESTED_INSTALLED, enc.encode("1")]]));
        for (const [path, bytes] of fresh) synced.set(path, fingerprint(bytes));
        suggestedOn = true;
        return fresh.size;
      });
    },
    async setBundled(on: boolean) {
      if (frozen) return;
      await idbApply("cache", new Map([[BUNDLED, enc.encode(on ? "on" : "off")]]));
      if (on) {
        await idbApply("cache", new Map(), [STOCK_SEEDED, STOCK_SEEDED_PATHS]);
        return;
      }
      await serial(async () => {
        if (frozen) return;
        const stored = await idbEntries("user");
        const removable: string[] = [];
        for (const [path, pristine] of pristineStock) {
          const live = readFile(root, path);
          if (live && !sameBytes(live, pristine)) continue;
          const saved = stored.get(path);
          if (saved && !sameBytes(saved, pristine)) continue;
          removable.push(path);
        }
        if (removable.length === 0) return;
        await idbApply("user", new Map(), removable);
        for (const path of removable) {
          synced.delete(path);
          removeFile(root, path);
        }
      });
    },
    freeze() {
      frozen = true;
    },
    persistUserData() {
      return serial(async () => {
        if (frozen) return;
        const current = new Map<string, Uint8Array>();
        for (const d of USER_DIRS) {
          const dir = root.get(d);
          if (dir instanceof Directory) collectFiles(d, dir, current);
        }
        const { puts, prints } = changedFiles(current, synced);
        const deletes = [...synced.keys()].filter((k) => !current.has(k));
        if (puts.size === 0 && deletes.length === 0) return;
        await idbApply("user", puts, deletes);
        for (const k of deletes) synced.delete(k);
        for (const [k, p] of prints) synced.set(k, p);
      });
    },
    persistUserDir(d: string) {
      return serial(async () => {
        if (frozen) return;
        if (!USER_DIRS.includes(d)) return;
        const current = new Map<string, Uint8Array>();
        const dir = root.get(d);
        if (dir instanceof Directory) collectFiles(d, dir, current);
        const { puts, prints } = changedFiles(current, synced);
        if (puts.size === 0) return;
        await idbApply("user", puts);
        for (const [k, p] of prints) synced.set(k, p);
      });
    },
  };
}
