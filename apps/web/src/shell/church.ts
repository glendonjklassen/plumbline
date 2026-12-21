export const PWA_URL = "https://plumblinebible.org/";

export const MIRRORS: readonly string[] = [PWA_URL, "https://plumblinebible.ch/"];

export function shareBase(origin: unknown): string {
  return typeof origin === "string" && MIRRORS.includes(origin) ? origin : PWA_URL;
}

export interface Church {
  name: string;
  service: number | null;
  url: string;
}

export const hasChurch = (c: Church | undefined | null): c is Church =>
  !!c && c.name.trim().length > 0;

export function cleanChurch(c: Partial<Church> | undefined | null): Church {
  const cut = (v: unknown, max: number) =>
    typeof v === "string" ? [...v.trim()].slice(0, max).join("") : "";
  return {
    name: cut(c?.name, 80),
    service:
      typeof c?.service === "number" && Number.isInteger(c.service) && c.service >= 0 && c.service < 24 * 60
        ? c.service
        : null,
    url: cut(c?.url, 200),
  };
}

export function churchFromQuery(search: string): Church | null {
  const q = new URLSearchParams(search);
  const c = cleanChurch({
    name: q.get("church") ?? "",
    service: Number.parseInt(q.get("churchService") ?? "", 10),
    url: q.get("churchUrl") ?? "",
  });
  return hasChurch(c) ? c : null;
}

export const PRESET_CAP = 24;

export interface SharePreset {
  name: string;
  thread?: string;
  devotional?: string;
  at?: string;
  lang?: string;
  church?: boolean;
}

export type ShareTarget = "app" | "thread" | "devotional" | "verse";

export const REF_SHAPE = /^[1-3]?[A-Za-z]{2,6} \d{1,3}:\d{1,3}$/;

export interface ShareOpts {
  at?: string | null;
  lang?: string | null;
  thread?: string | null;
  devotional?: string | null;
}

const TARGET_MAX = 120;

export function shareUrl(
  base: string,
  church: Church | undefined | null,
  opts: ShareOpts = {},
): string {
  const u = new URL(base);
  const c = cleanChurch(church);
  if (hasChurch(c)) {
    u.searchParams.set("church", c.name);
    if (c.service !== null) u.searchParams.set("churchService", String(c.service));
    if (c.url) u.searchParams.set("churchUrl", c.url);
  }
  const at = (opts.at ?? "").trim();
  if (at) u.searchParams.set("at", at);
  const lang = (opts.lang ?? "").trim();
  if (lang) u.searchParams.set("lang", lang);
  const thread = (opts.thread ?? "").trim();
  if (thread) u.searchParams.set("thread", thread);
  const devotional = (opts.devotional ?? "").trim();
  if (devotional) u.searchParams.set("devotional", devotional);
  return u.href;
}

export function sharedAtRef(search: string): string | null {
  const raw = new URLSearchParams(search).get("at")?.trim();
  if (!raw) return null;
  return REF_SHAPE.test(raw) ? raw : null;
}

export function sharedLang(search: string): string | null {
  const raw = new URLSearchParams(search).get("lang")?.trim();
  if (!raw) return null;
  return /^[a-z]{2,3}(-[A-Za-z0-9]{2,8})?$/i.test(raw) ? raw : null;
}

export const sharedThread = (search: string): string | null => sharedTarget(search, "thread");

export const sharedDevotional = (search: string): string | null => sharedTarget(search, "devotional");

function sharedTarget(search: string, key: string): string | null {
  const raw = new URLSearchParams(search).get(key)?.trim();
  if (!raw || [...raw].length > TARGET_MAX) return null;
  return raw;
}

export type LaunchDestination = "review" | "memorize" | "hymnal";

export function launchDestination(search: string): LaunchDestination | null {
  const raw = new URLSearchParams(search).get("open");
  return raw === "review" || raw === "memorize" || raw === "hymnal" ? raw : null;
}

export function safeChurchUrl(url: string | null | undefined): string | null {
  const t = (url ?? "").trim();
  if (!t || t.length > 800) return null;
  // eslint-disable-next-line no-control-regex
  if (/[\u0000-\u001f\u007f]/.test(t)) return null;
  const scheme = schemeOf(t);
  if (scheme !== null && !/^https?$/i.test(scheme)) return null;
  const full = scheme === null ? `https://${t}` : t;
  const m = /^(https?):\/\/([^/?#]*)/i.exec(full);
  if (!m) return null;
  const host = (m[2].split("@").pop() ?? "").split(":")[0];
  if (!host || !host.includes(".") || host.includes(" ")) return null;
  return full;
}

function schemeOf(t: string): string | null {
  const i = t.indexOf(":");
  if (i <= 0) return null;
  const head = t.slice(0, i);
  if (!/^[A-Za-z][A-Za-z0-9+.-]*$/.test(head)) return null;
  if (/^[0-9]/.test(t.slice(i + 1))) return null;
  return head;
}

export function churchTitle(church: Church | undefined | null, fallback = "", meets = ""): string {
  const c = cleanChurch(church);
  return [c.name, c.service !== null ? meets : ""].filter(Boolean).join(": ") || fallback;
}

export function clockLabel(minutes: number, lang: string): string {
  const m = ((minutes % (24 * 60)) + 24 * 60) % (24 * 60);
  const h = Math.floor(m / 60);
  const min = String(m % 60).padStart(2, "0");
  if (lang !== "en") return `${String(h).padStart(2, "0")}:${min}`;
  return `${h % 12 === 0 ? 12 : h % 12}:${min} ${h < 12 ? "AM" : "PM"}`;
}

export function visitChurch(
  church: Church | undefined | null,
  onNoSite: (title: string) => void,
  fallback = "",
): void {
  const url = safeChurchUrl(church?.url);
  if (url) window.open(url, "_blank", "noopener,noreferrer");
  else onNoSite(churchTitle(church, fallback));
}
