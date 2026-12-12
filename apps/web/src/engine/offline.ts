// "Is all of it on this device?" — the survey and the repair behind
// Settings → Offline. Most of the app is local after a first visit, but
// downloads fail and browsers evict under pressure — neither of which announces
// itself. So this checks every file
// of this device's pack against the depot and re-fetches what is missing.

import { depotBytes, depotHas, requestPersistence } from "./depot";
import { installedOptional } from "./home";
import { devicePackFiles, fetchManifest, hasOptional, packFileUrl, verifierFor } from "./pack";

export interface OfflineSurvey {
  /** Pack files not in the offline cache, with their download size. */
  missing: { url: string; gzBytes: number; verify?: (bytes: Uint8Array) => Promise<void> }[];
  /** Bytes still to fetch for a complete offline copy. */
  missingBytes: number;
  /** Files this device's pack consists of. */
  totalFiles: number;
  /** What the app currently occupies on the device (caches + IndexedDB),
   *  when the browser will tell us. */
  bytesOnDevice?: number;
  /** Whether the browser has promised not to evict us under pressure — shown
   *  because "it's all downloaded" and "it will still be there" are different
   *  claims. */
  persisted?: boolean;
}

/** Everything THIS device's pack consists of, as depot keys: every stage but
 *  `optional`, and the optional files the reader asked for (`devicePackFiles`,
 *  the set the pin names and the update sweep fetches).
 *
 *  It was every file in the manifest. A dictionary the reader never asked for
 *  is not pinned, so the prune reclaimed it after "Download everything" had
 *  fetched it, and Settings asked for the same 0.7 MB again at every visit
 *  (maintainer, 2026-12-12). */
async function packEntries(): Promise<OfflineSurvey["missing"]> {
  const [manifest, taken] = await Promise.all([fetchManifest(), installedOptional()]);
  return devicePackFiles(manifest, (f) => hasOptional(taken, f)).map((f) => ({
    url: packFileUrl(f, manifest.version),
    gzBytes: f.gzBytes,
    verify: verifierFor(f),
  }));
}

export async function surveyOffline(): Promise<OfflineSurvey> {
  const entries = await packEntries();
  const missing: OfflineSurvey["missing"] = [];
  for (const e of entries) if (!(await depotHas(e.url))) missing.push(e);
  const est = await navigator.storage?.estimate?.().catch(() => undefined);
  return {
    missing,
    missingBytes: missing.reduce((n, m) => n + m.gzBytes, 0),
    totalFiles: entries.length,
    bytesOnDevice: est?.usage,
    persisted: await navigator.storage?.persisted?.().catch(() => undefined),
  };
}

/** Fetch every missing pack file into the offline cache, reporting 0..1.
 *  Sequential on purpose: this is background completeness, not a boot path,
 *  and it should not fight the reader for bandwidth. */
export async function completeOffline(onProgress: (fraction: number) => void): Promise<OfflineSurvey> {
  const { missing, missingBytes } = await surveyOffline();
  const total = missingBytes || 1;
  let done = 0;
  // The reader has just said they want this to work with no signal, which is the
  // engagement signal browsers grant persistence on.
  void requestPersistence();
  for (const m of missing) {
    try {
      await depotBytes(m.url, undefined, undefined, undefined, m.verify); // read-through stores it, once verified
    } catch {
      /* offline mid-repair: the next run picks up where this left off */
    }
    done += m.gzBytes;
    onProgress(Math.min(1, done / total));
  }
  return surveyOffline();
}
