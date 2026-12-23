import type { Directory, File } from "@bjorn3/browser_wasi_shim";
import { instantiate } from "./engine";
import { ownImport, ownSummary } from "./ownBible";
import { setAssetBase } from "./pack";

self.onmessage = async (ev: MessageEvent) => {
  const m = ev.data as { base: string; zip: Uint8Array; canons: string; maps: string };
  try {
    setAssetBase(m.base);
    const wasm = await instantiate(new Map<string, Directory | File>());
    const got = ownImport(wasm, m.zip, m.canons, m.maps);
    if (got.error) {
      self.postMessage({ error: got.error });
      return;
    }
    const summary = ownSummary(wasm, got.files.meta);
    (self as unknown as Worker).postMessage({ files: got.files, summary }, [
      got.files.cache.buffer as ArrayBuffer,
      got.files.meta.buffer as ArrayBuffer,
    ]);
  } catch (e) {
    self.postMessage({
      error: { kind: "damaged", detail: "", message: e instanceof Error ? e.message : String(e) },
    });
  }
};
