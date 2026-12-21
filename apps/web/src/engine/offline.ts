import { depotBytes, depotHas, requestPersistence } from "./depot";
import { installedOptional } from "./home";
import { devicePackFiles, fetchManifest, hasOptional, packFileUrl, verifierFor } from "./pack";

export interface OfflineSurvey {
  missing: { url: string; gzBytes: number; verify?: (bytes: Uint8Array) => Promise<void> }[];
  missingBytes: number;
  totalFiles: number;
  bytesOnDevice?: number;
  persisted?: boolean;
}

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

export async function completeOffline(onProgress: (fraction: number) => void): Promise<OfflineSurvey> {
  const { missing, missingBytes } = await surveyOffline();
  const total = missingBytes || 1;
  let done = 0;
  void requestPersistence();
  for (const m of missing) {
    try {
      await depotBytes(m.url, undefined, undefined, undefined, m.verify);
    } catch {
    }
    done += m.gzBytes;
    onProgress(Math.min(1, done / total));
  }
  return surveyOffline();
}
