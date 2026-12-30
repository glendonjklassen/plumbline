import type * as W from "../engine/wire.generated";
import { BOOT_STRINGS } from "./i18n.generated";
import { shippedBase } from "./locale";
import { DEFAULT_FONT, FONT_SCRIPT, SCRIPT_FACE } from "../engine/fonts.generated";

const LAST_LANG = "plumbline.lang";

export function lastLang(): string {
  try {
    return localStorage.getItem(LAST_LANG) ?? "";
  } catch {
    return "";
  }
}

const LANG_CHOSEN = "plumbline.langChosen";

export function langChosen(): boolean {
  try {
    return localStorage.getItem(LANG_CHOSEN) === "1";
  } catch {
    return false;
  }
}

export function rememberLangChosen(chosen: boolean): void {
  try {
    if (chosen) localStorage.setItem(LANG_CHOSEN, "1");
    else localStorage.removeItem(LANG_CHOSEN);
  } catch {
  }
}

const OWN_ACTIVE = "plumbline.own";

export function ownHint(): boolean {
  try {
    return localStorage.getItem(OWN_ACTIVE) === "1";
  } catch {
    return false;
  }
}

export function rememberOwn(active: boolean): void {
  try {
    if (active) localStorage.setItem(OWN_ACTIVE, "1");
    else localStorage.removeItem(OWN_ACTIVE);
  } catch {
  }
}

export function deviceLocale(): string {
  return navigator.languages?.[0] || navigator.language || "en";
}

function shipped(tag: string | null | undefined): string | null {
  const base = shippedBase(tag);
  return base && BOOT_STRINGS[base] ? base : null;
}

function seed(): { code: string; strings: Record<string, string> } {
  let code = "en";
  try {
    code = shipped(localStorage.getItem(LAST_LANG)) ?? shipped(deviceLocale()) ?? "en";
  } catch {
    code = shipped(deviceLocale()) ?? "en";
  }
  return { code, strings: { ...BOOT_STRINGS.en, ...(BOOT_STRINGS[code] ?? {}) } };
}

const initial = seed();
let strings = $state<Record<string, string>>(initial.strings);
let code = $state<string>(initial.code);
export interface LanguageChoice {
  code: string;
  endonym: string;
  preview: boolean;
  menusOnly: boolean;
  name: string;
  bible: string;
  corpusRole: string;
  rtl: boolean;
  script: string;
}

let choices = $state<LanguageChoice[]>([]);
let originals = $state<{ code: string; books: string[] }[]>([]);

export function originalOf(book: string): string | null {
  return originals.find((o) => o.books.includes(book))?.code ?? null;
}

export function setCatalog(
  cat: {
    lang?: string;
    strings?: Record<string, string>;
    languages?: W.WireLanguage[];
    originals?: W.WireOriginal[];
  } | null,
): void {
  if (!cat?.strings) return;
  strings = cat.strings;
  code = cat.lang ?? "en";
  originals = (cat.originals ?? []).map((o) => ({ code: String(o.code), books: o.books.map(String) }));
  choices = (cat.languages ?? []).map((l) => ({
    code: String(l.code),
    endonym: String(l.endonym),
    preview: l.preview === true,
    menusOnly: l.menusOnly === true,
    name: String(l.name ?? ""),
    bible: String(l.bible ?? ""),
    corpusRole: String(l.corpusRole ?? "corpusCache"),
    rtl: l.rtl === true,
    script: String(l.script ?? "latin"),
  }));
  try {
    const el = document.documentElement;
    el.lang = code;
    el.dir = choices.find((l) => l.code === code)?.rtl ? "rtl" : "ltr";
  } catch {
  }
  try {
    localStorage.setItem(LAST_LANG, code);
  } catch {
  }
}

export function lang(): string {
  return code;
}

export function dateLocale(): string {
  return code === "zhs" ? "zh-Hans" : code === "zht" ? "zh-Hant" : code;
}

export function languages(): LanguageChoice[] {
  return choices;
}

export function languageLabel(l: LanguageChoice): string {
  const mine = t(`lang.${l.code}`);
  if (!mine || mine === `lang.${l.code}` || mine === l.endonym) return l.endonym;
  return `${l.endonym} (${mine})`;
}

export function isRtl(): boolean {
  return choices.find((l) => l.code === code)?.rtl === true;
}

export function script(): string {
  return choices.find((l) => l.code === code)?.script ?? "latin";
}

export function readerFace(token: string): string {
  const want = script();
  if (FONT_SCRIPT[token] === want) return token;
  return SCRIPT_FACE[want] ?? DEFAULT_FONT;
}

export function hasOwnBible(code: string): boolean {
  const role = choices.find((l) => l.code === code)?.corpusRole;
  return role !== undefined && role !== "corpusCache";
}

export type Arg = string | number | null | undefined;

export function fill(template: string, args?: Record<string, Arg>): string {
  if (!template.includes("{")) return template;
  return template.replace(/\{(\w+)\}/g, (whole, name) => {
    const v = args?.[name];
    return v === undefined || v === null ? whole : String(v);
  });
}

export function t(id: string, args?: Record<string, Arg>): string {
  const s = strings[id];
  return s === undefined ? id : fill(s, args);
}

export function plural(idOne: string, idOther: string, n: number, args?: Record<string, Arg>): string {
  return t(n === 1 ? idOne : idOther, { n, ...args });
}
