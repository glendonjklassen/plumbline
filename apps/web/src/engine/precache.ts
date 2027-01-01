import { DEPOT, depotAvailable, depotHas, requestPersistence } from "./depot";
import { assetUrl } from "./pack";

export interface ShellManifest {
  buildId: string;
  files: string[];
}

async function fetchShellManifest(): Promise<ShellManifest | null> {
  const url = assetUrl("shell-manifest.json");
  try {
    const res = await fetch(url);
    if (res.ok) return (await res.json()) as ShellManifest;
  } catch {
  }
  try {
    const hit = await caches.match(url, { ignoreVary: true });
    return hit ? ((await hit.json()) as ShellManifest) : null;
  } catch {
    return null;
  }
}

export async function precacheShell(): Promise<string[]> {
  if (!depotAvailable()) return [];
  try {
    const manifest = await fetchShellManifest();
    const base = new URL("./", location.href).href;
    const indexUrl = assetUrl("index.html");
    const docs = [base, indexUrl];
    const assets = new Set<string>([assetUrl("shell-manifest.json")]);
    for (const f of manifest?.files ?? []) if (assetUrl(f) !== indexUrl) assets.add(assetUrl(f));

    const cache = await caches.open(DEPOT);
    await Promise.all(
      [...assets].map(async (url) => {
        if (await depotHas(url)) return;
        await cache.add(url).catch(() => {
        });
      }),
    );

    const missing: string[] = [];
    for (const url of assets) if (!(await depotHas(url))) missing.push(url);
    const complete = missing.length === 0;

    if (!complete || !manifest) return [];

    const res = await fetch(base, { cache: "no-store" });
    if (!res.ok) return [];
    const html = await res.arrayBuffer();
    const headers = new Headers(res.headers);
    headers.delete("content-encoding");
    headers.delete("content-length");
    for (const key of docs) await cache.put(key, new Response(html.slice(0), { headers }));

    void requestPersistence();

    return manifest.files;
  } catch {
    return [];
  }
}
