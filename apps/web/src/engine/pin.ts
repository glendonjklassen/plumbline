import { depotGet, depotPut } from "./depot";
import { assetUrl, type PackFile, type PackManifest } from "./pack";

const BUILD_ID = typeof __BUILD_ID__ === "string" ? __BUILD_ID__ : "dev";

export function pinIsFromAnOlderBuild(pin: Pin | null): boolean {
  return pin !== null && pin.buildId !== BUILD_ID;
}

const PIN_URL = "__depot/pack-pin.json";
const PREV_URL = "__depot/pack-pin.prev.json";
const FORMAT = "pack-pin-v1";

export interface Pin {
  format: string;
  base: string;
  packVersion: string;
  buildId?: string;
  files: PackFile[];
}

function pinFrom(manifest: PackManifest, base: string, here: PackFile[]): Pin {
  const have = new Set(here.map((f) => f.path));
  return {
    format: FORMAT,
    base,
    packVersion: manifest.version,
    buildId: BUILD_ID,
    files: manifest.files.map((f) =>
      have.has(f.path) ? { ...f, url: fileUrl(f, manifest.version) } : { ...f, url: undefined },
    ),
  };
}

function fileUrl(f: PackFile, packVersion: string): string {
  return f.hash ? `pack/${f.path}.gz?h=${f.hash}` : `pack/${f.path}.gz?v=${packVersion}`;
}

export async function readPin(base: string): Promise<Pin | null> {
  for (const url of [PIN_URL, PREV_URL]) {
    try {
      const hit = await depotGet(assetUrl(url));
      if (!hit) continue;
      const pin = (await hit.json()) as Pin;
      if (pin?.format !== FORMAT || !Array.isArray(pin.files) || !pin.files.length) continue;
      if (pin.base !== base) continue;
      return pin;
    } catch {
    }
  }
  return null;
}

export async function writePin(manifest: PackManifest, base: string, here: PackFile[]): Promise<void> {
  const next = pinFrom(manifest, base, here);
  const current = await depotGet(assetUrl(PIN_URL));
  if (current) {
    const bytes = new Uint8Array(await current.arrayBuffer());
    await depotPut(assetUrl(PREV_URL), bytes, "application/json");
  }
  const body = new TextEncoder().encode(JSON.stringify(next));
  await depotPut(assetUrl(PIN_URL), body, "application/json");
}

export async function pinnedUrls(base: string): Promise<Set<string>> {
  const keep = new Set<string>([assetUrl(PIN_URL), assetUrl(PREV_URL)]);
  for (const url of [PIN_URL, PREV_URL]) {
    try {
      const hit = await depotGet(assetUrl(url));
      if (!hit) continue;
      const pin = (await hit.json()) as Pin;
      if (pin?.base !== base) continue;
      for (const f of pin.files) if (f.url) keep.add(assetUrl(f.url));
    } catch {
    }
  }
  return keep;
}

export function manifestFromPin(pin: Pin): PackManifest {
  return { formatVersion: 2, version: pin.packVersion, files: pin.files };
}
