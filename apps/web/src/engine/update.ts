import { assetUrl } from "./pack";
import type { ShellManifest } from "./precache";

async function deployedBuildId(): Promise<string | null> {
  try {
    const res = await fetch(assetUrl("shell-manifest.json"), { cache: "no-store" });
    if (!res.ok) return null;
    const m = (await res.json()) as ShellManifest;
    return typeof m.buildId === "string" ? m.buildId : null;
  } catch {
    return null;
  }
}

export async function updateAvailable(): Promise<boolean> {
  const theirs = await deployedBuildId();
  return !!theirs && theirs !== __BUILD_ID__;
}
