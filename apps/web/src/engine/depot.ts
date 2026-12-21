export const DEPOT = "plumbline-v1";

const MATCH: CacheQueryOptions = { ignoreVary: true };

export function depotAvailable(): boolean {
  return typeof caches !== "undefined";
}

async function bucket(): Promise<Cache | null> {
  if (!depotAvailable()) return null;
  try {
    return await caches.open(DEPOT);
  } catch {
    return null;
  }
}

export async function depotGet(url: string): Promise<Response | undefined> {
  const c = await bucket();
  if (!c) return undefined;
  try {
    return await c.match(url, MATCH);
  } catch {
    return undefined;
  }
}

export async function depotHas(url: string): Promise<boolean> {
  return (await depotGet(url)) !== undefined;
}

export async function depotPut(url: string, bytes: Uint8Array, contentType: string): Promise<boolean> {
  const c = await bucket();
  if (!c) return false;
  try {
    const body = bytes.slice().buffer as ArrayBuffer;
    await c.put(
      url,
      new Response(body, {
        headers: { "content-type": contentType, "content-length": String(bytes.length) },
      }),
    );
    return true;
  } catch {
    return false;
  }
}

export async function depotDelete(url: string): Promise<boolean> {
  const c = await bucket();
  if (!c) return false;
  try {
    return await c.delete(url, MATCH);
  } catch {
    return false;
  }
}

export async function depotKeys(): Promise<string[]> {
  const c = await bucket();
  if (!c) return [];
  try {
    return (await c.keys()).map((r) => r.url);
  } catch {
    return [];
  }
}

export async function depotBytes(
  url: string,
  onChunk?: (bytes: number) => void,
  contentType = "application/octet-stream",
  source?: { fromDepot: boolean },
  verify?: (bytes: Uint8Array) => Promise<void>,
): Promise<Uint8Array> {
  const hit = await depotGet(url);
  if (hit) {
    if (source) source.fromDepot = true;
    const bytes = new Uint8Array(await hit.arrayBuffer());
    onChunk?.(bytes.length);
    return bytes;
  }
  if (source) source.fromDepot = false;

  const res = await fetch(url);
  if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);

  const reader = res.body?.getReader();
  let bytes: Uint8Array;
  if (!reader) {
    bytes = new Uint8Array(await res.arrayBuffer());
    onChunk?.(bytes.length);
  } else {
    const chunks: Uint8Array[] = [];
    let size = 0;
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      chunks.push(value);
      size += value.length;
      onChunk?.(value.length);
    }
    bytes = new Uint8Array(size);
    let at = 0;
    for (const ch of chunks) {
      bytes.set(ch, at);
      at += ch.length;
    }
  }

  await verify?.(bytes);
  void depotPut(url, bytes, contentType);
  return bytes;
}

export async function depotResponse(url: string): Promise<Response> {
  const hit = await depotGet(url);
  if (hit) return hit;
  const res = await fetch(url);
  if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);
  const bytes = new Uint8Array(await res.arrayBuffer());
  await depotPut(url, bytes, "application/wasm");
  return (await depotGet(url)) ?? new Response(bytes.slice().buffer as ArrayBuffer, {
    headers: { "content-type": "application/wasm" },
  });
}

export async function requestPersistence(): Promise<boolean> {
  try {
    const s = navigator.storage;
    if (!s?.persist) return false;
    if (await s.persisted?.()) return true;
    return await s.persist();
  } catch {
    return false;
  }
}
