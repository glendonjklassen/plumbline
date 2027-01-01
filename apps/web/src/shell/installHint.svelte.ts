import { localDay } from "../engine/StudyEngine";

const KEY = "plumbline:installHintSeen";
const EVERY_DAYS = 2;

interface InstallPrompt extends Event {
  prompt(): Promise<unknown>;
}

function isApple(): boolean {
  const ua = navigator.userAgent;
  return /iPhone|iPad|iPod/.test(ua) || (/Macintosh/.test(ua) && navigator.maxTouchPoints > 1);
}

function isInstalled(): boolean {
  return matchMedia("(display-mode: standalone)").matches || (navigator as { standalone?: boolean }).standalone === true;
}

function read(): string | null {
  try {
    return localStorage.getItem(KEY);
  } catch {
    return null;
  }
}

function daysAfter(day: string, n: number): string {
  const [y, m, d] = day.split("-").map(Number);
  const t = new Date(y, m - 1, d + n);
  const p = (v: number) => String(v).padStart(2, "0");
  return `${t.getFullYear()}-${p(t.getMonth() + 1)}-${p(t.getDate())}`;
}

let offered: InstallPrompt | null = null;

export const install = $state<{ kind: "ios" | "prompt" | null; installed: boolean; seen: string | null }>({
  kind: isApple() ? "ios" : null,
  installed: isInstalled(),
  seen: read(),
});

addEventListener("beforeinstallprompt", (e) => {
  e.preventDefault();
  offered = e as InstallPrompt;
  install.kind = "prompt";
});
addEventListener("appinstalled", () => {
  install.installed = true;
});

export function installHintDue(): boolean {
  if (!install.kind || install.installed) return false;
  const today = localDay();
  return !install.seen || today < install.seen || today >= daysAfter(install.seen, EVERY_DAYS);
}

export function installHintSeen(): void {
  install.seen = localDay();
  try {
    localStorage.setItem(KEY, install.seen);
  } catch {
    return;
  }
}

export async function promptInstall(): Promise<void> {
  const ask = offered;
  offered = null;
  installHintSeen();
  await ask?.prompt();
}
