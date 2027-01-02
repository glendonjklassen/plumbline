import { instantiate, type WasmEngine } from "./engine";
import { depotAvailable, depotHas, depotResponse } from "./depot";
import { buildHome, dropLegacyIdxcache, installedOptional, type VirtualHome } from "./home";
import {
  assetUrl,
  corpusRoleFor,
  devicePackFiles,
  hasOptional,
  isCorpusRole,
  isOtherCorpus,
  type PackFile,
  fetchManifest,
  fetchPack,
  fetchPackEntries,
  fetchStageLocal,
  type PackManifest,
} from "./pack";
import { manifestFromPin, pinIsFromAnOlderBuild, readPin, writePin } from "./pin";
import { isOwnChoice, OWN_CORPUS_PATH, OWN_META_PATH, readOwnFiles } from "./ownBible";
import { configLoad, i18nSetLanguage, StudyEngine } from "./StudyEngine";

export function engineUrl(): string {
  return assetUrl(`plumbline_ffi.wasm?v=${__BUILD_ID__}`);
}

async function prefetchEngine(): Promise<boolean> {
  if (!depotAvailable()) return false;
  const url = engineUrl();
  if (await depotHas(url)) return true;
  await depotResponse(url);
  return depotHas(url);
}

export interface BootPhase {
  phase: "download" | "prepare" | "open" | "warm";
  fraction?: number;
  detail?: string;
}

export interface BootResult {
  engine: StudyEngine;
  wasm: WasmEngine;
  home: VirtualHome;
  manifest: PackManifest;
  packVersion: string;
  trace: [string, number][];
  fromPin: boolean;
  corpusRole: string;
  staleManifest: boolean;
}

function manifestHasCorpus(manifest: PackManifest, role: string): boolean {
  return manifest.files.some((f) => f.role === role);
}

async function reconcileCorpus(
  manifest: PackManifest,
  home: VirtualHome,
  resolved: string,
  inflated: string,
  stale: boolean,
  trace: [string, number][],
): Promise<{ role: string; manifest: PackManifest }> {
  let m = manifest;
  const wantIn = (mm: PackManifest) => corpusRoleFor(resolved, "", (role) => manifestHasCorpus(mm, role));
  let want = wantIn(m);
  if (want === "corpusCache" && resolved !== "en" && stale) {
    try {
      const live = await fetchManifest();
      if (wantIn(live) !== "corpusCache") m = live;
      want = wantIn(m);
    } catch {
    }
  }
  if (want === inflated) return { role: want, manifest: m };
  const entry = m.files.find((f) => f.role === want);
  if (!entry) return { role: inflated, manifest: m };
  const got = await fetchPackEntries(m.version, [entry]);
  const bytes = got.get(entry.path);
  if (!bytes) return { role: inflated, manifest: m };
  home.addFiles(new Map([[entry.path, bytes]]));
  trace.push([`corpus reconciled (${want}; the hint said ${inflated})`, 1]);
  return { role: want, manifest: m };
}

export async function boot(
  onPhase: (p: BootPhase) => void,
  locale = "",
  lang = "",
  sharedLang = "",
  starters = true,
): Promise<BootResult> {
  const trace: [string, number][] = [];
  const timed = async <T>(label: string, f: () => T | Promise<T>): Promise<T> => {
    const t0 = performance.now();
    const v = await f();
    trace.push([label, Math.round(performance.now() - t0)]);
    return v;
  };

  const engineBytes = prefetchEngine();
  void engineBytes.catch(() => {});

  onPhase({ phase: "prepare" });
  const base = assetUrl("");
  const taken = await timed("optional markers (idb)", installedOptional);
  const mine = (f: PackFile) => hasOptional(taken, f);
  const corpusFor = (m: PackManifest) =>
    corpusRoleFor(lang || sharedLang, locale, (role) => manifestHasCorpus(m, role));
  const stage1 = (m: PackManifest) => {
    const want = corpusFor(m);
    return {
      want,
      also: (f: PackFile) => mine(f) || (f.role !== undefined && f.role === want),
      skip: (f: PackFile) => isOtherCorpus(f, want),
    };
  };
  let pinned = await timed("pin read (depot)", () => readPin(base));
  let manifest: PackManifest | null = null;
  let pack: Map<string, Uint8Array> | null = null;
  let fromPin = false;
  let wantCorpus = "corpusCache";

  if (pinned) {
    const m = manifestFromPin(pinned);
    const { want, also, skip } = stage1(m);
    const local = await timed("stage1 read (depot, no network)", () => fetchStageLocal(m, "text", also, skip));
    if (local) {
      manifest = m;
      pack = local;
      fromPin = true;
      wantCorpus = want;
    }
  }

  if (!manifest || !pack) {
    onPhase({ phase: "download", fraction: 0 });
    const live = await timed("manifest (network)", fetchManifest);
    manifest = live;
    const { want, also, skip } = stage1(live);
    wantCorpus = want;
    pack = await timed("stage1 fetch+gunzip (text)", () =>
      fetchPack(live, (p) => onPhase({ phase: "download", fraction: p.fraction, detail: p.currentFile }), {
        also,
        skip,
      }),
    );
    pinned = null;
  }

  trace.push([`corpus loaded (${wantCorpus})`, 1]);

  onPhase({ phase: "prepare" });
  const stockPaths = new Set(manifest.files.filter((f) => f.seedOnce).map((f) => f.path));
  const home = await timed("virtual home build", () =>
    buildHome(pack, stockPaths, starters),
  );
  const handedOff = await timed("engine bytes wait (overlapped)", () => engineBytes);
  if (!handedOff) trace.push(["engine bytes not stored — instantiate refetches", 1]);
  const wasm = await timed("wasm compile+instantiate", () => instantiate(home.root));

  const cfg = configLoad(wasm);
  const chosen = cfg?.language ?? "";
  const resolved = i18nSetLanguage(wasm, chosen || sharedLang, locale);
  let ownLoaded = false;
  if (isOwnChoice(chosen)) {
    const own = await timed("own Bible read (idb)", () => readOwnFiles().catch(() => null));
    if (own) {
      ownLoaded = true;
      home.addFiles(
        new Map([
          [OWN_CORPUS_PATH, own.cache],
          [OWN_META_PATH, own.meta],
        ]),
      );
    }
  }

  const stale = fromPin && pinIsFromAnOlderBuild(pinned);
  const loaded: PackManifest = manifest;
  const settled = ownLoaded
    ? { role: wantCorpus, manifest: loaded }
    : await timed("corpus reconcile", () => reconcileCorpus(loaded, home, resolved, wantCorpus, stale, trace));
  manifest = settled.manifest;
  wantCorpus = settled.role;

  onPhase({ phase: "open" });
  await new Promise((r) =>
    typeof requestAnimationFrame !== "undefined" ? requestAnimationFrame(() => r(null)) : setTimeout(r, 0),
  );
  const engine = await timed(
    home.hadIdxcache ? "engine open (idxcache fast path)" : "engine open (cold corpus parse)",
    () => StudyEngine.open(wasm, "/home"),
  );

  engine.deferBuilds(true);

  if (!fromPin) await writePin(manifest, base, devicePackFiles(manifest, mine));

  const freed = home.evict([
    ...manifest.files.filter((f) => isCorpusRole(f.role)).map((f) => f.path),
    OWN_CORPUS_PATH,
  ]);
  if (freed) trace.push(["home evict after open (KB)", Math.round(freed / 1024)]);

  void dropLegacyIdxcache().then((n) => {
    if (n) trace.push(["legacy IDB idxcache dropped (KB)", Math.round(n / 1024)]);
  });

  return {
    engine,
    wasm,
    home,
    manifest,
    packVersion: manifest.version,
    trace,
    fromPin,
    corpusRole: wantCorpus,
    staleManifest: stale,
  };
}
