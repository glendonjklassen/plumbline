import { depotBytes, depotDelete, depotGet, depotPut } from "./depot";
import { PERF } from "./perf";
import { shippedBase } from "../lib/locale";

export type PackStage =
  | "text"
  | "study"
  | "corpus"
  | "optional";

export interface PackFile {
  path: string;
  bytes: number;
  gzBytes: number;
  hash: string;
  stage: PackStage;
  seedOnce?: true;
  role?: "corpusCache" | "suggestedWeaves" | `corpus:${string}` | `align:${string}`;
  url?: string;
}

export interface PackManifest {
  formatVersion: number;
  version: string;
  files: PackFile[];
}

const SUPPORTED_FORMAT = 2;

export interface PackProgress {
  fraction: number;
  currentFile: string;
}

let assetBase = typeof document !== "undefined" ? new URL(import.meta.env.BASE_URL, location.href).href : "";
export function setAssetBase(url: string): void {
  assetBase = url;
}
export function packUrl(path: string): string {
  return new URL(`pack/${path}`, assetBase).href;
}
export function assetUrl(path: string): string {
  return new URL(path, assetBase).href;
}

export async function fetchManifest(): Promise<PackManifest> {
  const url = new URL("pack/manifest.json", assetBase).href;
  try {
    const res = await fetch(url, { cache: "no-cache" });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const bytes = new Uint8Array(await res.arrayBuffer());
    void depotPut(url, bytes, "application/json");
    return checked(JSON.parse(new TextDecoder().decode(bytes)));
  } catch (e) {
    const hit = await depotGet(url);
    if (!hit) throw new Error(`data pack manifest: ${e instanceof Error ? e.message : String(e)}`);
    return checked(await hit.json());
  }
}

function checked(m: PackManifest): PackManifest {
  if (m.formatVersion !== SUPPORTED_FORMAT) {
    throw new Error(
      `data pack format ${m.formatVersion} — this build understands ${SUPPORTED_FORMAT}. ` +
        `Rebuild the pack (npm run pack:data) or update the app.`,
    );
  }
  return m;
}

async function gunzip(body: ArrayBuffer): Promise<Uint8Array> {
  const bytes = new Uint8Array(body);
  if (bytes.length < 2 || bytes[0] !== 0x1f || bytes[1] !== 0x8b) return bytes;
  const stream = new Blob([body]).stream().pipeThrough(new DecompressionStream("gzip"));
  return new Uint8Array(await new Response(stream).arrayBuffer());
}

export interface PackFileTrace {
  path: string;
  gzBytes: number;
  ms: number;
  from: "depot" | "network";
  netMs?: number;
  transferBytes?: number;
}

let packTrace: PackFileTrace[] = [];
export function takePackTrace(): PackFileTrace[] {
  return [...packTrace];
}

function netTiming(url: string): { netMs?: number; transferBytes?: number } {
  try {
    const e = performance.getEntriesByName(url).at(-1) as PerformanceResourceTiming | undefined;
    if (!e) return {};
    return { netMs: Math.round(e.duration), transferBytes: e.transferSize };
  } catch {
    return {};
  }
}

async function fetchFiles(
  version: string,
  files: PackFile[],
  onProgress?: (p: PackProgress) => void,
): Promise<Map<string, Uint8Array>> {
  const totalGz = files.reduce((s, f) => s + f.gzBytes, 0);
  let received = 0;
  const out = new Map<string, Uint8Array>();
  const queue = [...files];
  const workers = Array.from({ length: 4 }, async () => {
    for (let f = queue.shift(); f; f = queue.shift()) {
      const url = packFileUrl(f, version);
      const src = { fromDepot: false };
      const t0 = performance.now();
      let verified: Uint8Array | undefined;
      const body = await depotBytes(
        url,
        (n) => {
          received += n;
          onProgress?.({ fraction: Math.min(1, received / totalGz), currentFile: f.path });
        },
        undefined,
        PERF ? src : undefined,
        verifierFor(f, (raw) => (verified = raw)),
      ).catch((e) => {
        throw new Error(`data pack file ${f.path}: ${e instanceof Error ? e.message : String(e)}`);
      });
      out.set(f.path, verified ?? (await gunzip(body.buffer as ArrayBuffer)));
      if (PERF) {
        packTrace.push({
          path: f.path,
          gzBytes: f.gzBytes,
          ms: Math.round(performance.now() - t0),
          from: src.fromDepot ? "depot" : "network",
          ...netTiming(url),
        });
      }
    }
  });
  await Promise.all(workers);
  return out;
}

export function packFileUrl(f: PackFile, version: string): string {
  if (f.url) return assetUrl(f.url);
  return f.hash ? `${packUrl(f.path)}.gz?h=${f.hash}` : `${packUrl(f.path)}.gz?v=${version}`;
}

export async function sha16(raw: Uint8Array): Promise<string | null> {
  try {
    const buf = raw.slice().buffer as ArrayBuffer;
    const d = await crypto.subtle.digest("SHA-256", buf);
    return [...new Uint8Array(d)].map((b) => b.toString(16).padStart(2, "0")).join("").slice(0, 16);
  } catch {
    return null;
  }
}

export function verifierFor(
  f: PackFile,
  keep?: (raw: Uint8Array) => void,
): ((gz: Uint8Array) => Promise<void>) | undefined {
  if (!f.hash) return undefined;
  return async (gz) => {
    const raw = await gunzip(gz.slice().buffer as ArrayBuffer);
    const got = await sha16(raw);
    if (got !== null && got !== f.hash) {
      throw new Error(`${f.path} did not match its hash (got ${got}, want ${f.hash}): an incomplete download, or a page that is not the file`);
    }
    keep?.(raw);
  };
}

export async function verifyStored(f: PackFile, version: string): Promise<boolean> {
  if (!f.hash) return true;
  const url = packFileUrl(f, version);
  const hit = await depotGet(url);
  if (!hit) return false;
  const raw = await gunzip(await hit.arrayBuffer());
  const got = await sha16(raw);
  if (got === null) return true;
  if (got === f.hash) return true;
  await depotDelete(url);
  return false;
}

export async function fetchStageLocal(
  manifest: PackManifest,
  stage: PackFile["stage"],
  also: (f: PackFile) => boolean = () => false,
  skip: (f: PackFile) => boolean = () => false,
): Promise<Map<string, Uint8Array> | null> {
  const out = new Map<string, Uint8Array>();
  for (const f of manifest.files) {
    if (f.stage !== stage && !also(f)) continue;
    if (skip(f)) continue;
    const hit = await depotGet(packFileUrl(f, manifest.version));
    if (!hit) return null;
    out.set(f.path, await gunzip(await hit.arrayBuffer()));
  }
  return out;
}

export function fetchPack(
  manifest: PackManifest,
  onProgress?: (p: PackProgress) => void,
  opts: { needText?: boolean; also?: (f: PackFile) => boolean; skip?: (f: PackFile) => boolean } = {},
): Promise<Map<string, Uint8Array>> {
  const also = opts.also ?? (() => false);
  const skip = opts.skip ?? (() => false);
  return fetchFiles(
    manifest.version,
    manifest.files.filter(
      (f) =>
        !skip(f) && ((f.stage === "text" && (opts.needText !== false || f.role !== "corpusCache")) || also(f)),
    ),
    onProgress,
  );
}

export function fetchStage2Pack(
  manifest: PackManifest,
  onProgress?: (p: PackProgress) => void,
): Promise<Map<string, Uint8Array>> {
  return fetchFiles(
    manifest.version,
    manifest.files.filter((f) => f.stage === "study"),
    onProgress,
  );
}

export function fetchPackEntries(
  version: string,
  files: PackFile[],
  onProgress?: (p: PackProgress) => void,
): Promise<Map<string, Uint8Array>> {
  return fetchFiles(version, files, onProgress);
}

export function hasOptional(home: { suggestedInstalled: boolean; langsInstalled: Set<string> }, f: PackFile): boolean {
  if (f.role === "suggestedWeaves") return false;
  if (isCorpusRole(f.role)) return false;
  void home;
  return false;
}

export function langOfRole(role: string | undefined): string | null {
  if (!role) return null;
  const at = role.indexOf(":");
  if (at < 0) return null;
  const kind = role.slice(0, at);
  return kind === "corpus" ? role.slice(at + 1) : null;
}

export function isCorpusRole(role: string | undefined): boolean {
  return role === "corpusCache" || (!!role && role.startsWith("corpus:"));
}

export function corpusRoleFor(lang: string | null, locale: string | null, has: (role: string) => boolean): string {
  const wants = shippedBase(lang) || shippedBase(locale);
  const role = `corpus:${wants}`;
  return wants && wants !== "en" && has(role) ? role : "corpusCache";
}

export function isOtherCorpus(f: PackFile, want: string): boolean {
  return isCorpusRole(f.role) && f.role !== want;
}

export function otherCorpora(manifest: PackManifest, want: string): PackFile[] {
  return manifest.files
    .filter((f) => f.stage === "corpus" && f.role !== want)
    .sort((a, b) => a.gzBytes - b.gzBytes);
}

export function devicePackFiles(manifest: PackManifest, has: (f: PackFile) => boolean): PackFile[] {
  return manifest.files.filter((f) => f.stage !== "optional" || has(f));
}

export function alignmentEntries(manifest: PackManifest, code: string): PackFile[] {
  return manifest.files.filter((f) => f.role === `align:${code}`);
}

export function suggestedWeavesEntry(manifest: PackManifest): PackFile | null {
  return manifest.files.find((f) => f.role === "suggestedWeaves") ?? null;
}

export function corpusEntry(manifest: PackManifest, role: string | undefined): PackFile | null {
  return role ? (manifest.files.find((f) => f.role === role) ?? null) : null;
}

export async function fetchCorpus(
  manifest: PackManifest,
  role: string | undefined,
  onProgress?: (p: PackProgress) => void,
): Promise<Uint8Array | null> {
  const entry = corpusEntry(manifest, role);
  if (!entry) return null;
  const got = await fetchFiles(manifest.version, [entry], onProgress);
  return got.get(entry.path) ?? null;
}

export async function fetchSuggestedWeaves(
  manifest: PackManifest,
  onProgress?: (p: PackProgress) => void,
): Promise<Uint8Array | null> {
  const entry = suggestedWeavesEntry(manifest);
  if (!entry) return null;
  const got = await fetchFiles(manifest.version, [entry], onProgress);
  return got.get(entry.path) ?? null;
}
