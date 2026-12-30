import type { Palette } from "../state/session.svelte";
import { readerFontFamily, readerFontHasItalic, readerFontPx } from "./measure";

export const MARGIN = 28;

export const FLAG_ADDED = 1;
export const FLAG_DIVINE = 2;
export const FLAG_TITLE = 4;
export const FLAG_RERENDERED = 16;

export interface LayoutItem {
  readonly x: number;
  readonly y: number;
  readonly w: number;
  readonly h: number;
  readonly text: string;
  readonly kind: "verseNumber" | "word" | "mark";
  readonly verse: string | null;
  readonly verseDisplay: string | null;
  readonly tokenIndex: number | null;
  readonly verseNumber: number | null;
  readonly flags: number;
  readonly strongs: readonly string[];
  readonly row?: "greek" | "roman";
  readonly links?: readonly number[];
  readonly part?: string;
}

export const MATCH_FILL: Readonly<Record<string, number>> = { whole: 0.34, helper: 0.13 };
export const ALONE_DASH: readonly number[] = [3, 2.5];

export interface WordMatch {
  readonly verse: number;
  readonly links: ReadonlySet<number>;
  readonly row?: "greek" | "roman";
  readonly tokenIndex: number;
}

export function matchedAlone(it: LayoutItem, match: WordMatch | null | undefined): boolean {
  if (!match || match.links.size > 0 || it.kind !== "word") return false;
  return it.row === match.row && it.tokenIndex === match.tokenIndex && itemVerse(it) === match.verse;
}

export function matches(it: LayoutItem, match: WordMatch | null | undefined): boolean {
  if (!match || it.kind !== "word" || !it.links?.length) return false;
  if (itemVerse(it) !== match.verse) return false;
  return it.links.some((n) => match.links.has(n));
}

export interface PaintOverlays {
  bandVerse?: number | null;
  hitVerses?: Set<number>;
  weaveDotVerses?: Set<number>;
  noteVerses?: Set<number>;
  glowVerses?: Map<number, string | null>;
  match?: WordMatch | null;
}

export interface PaintOpts {
  palette: Palette;
  fontPx: number;
  marginX: number;
  columnWidth: number;
  scrollY: number;
  viewportW: number;
  viewportH: number;
  addedItalics?: boolean;
  glowStrong?: boolean;
  rtl?: boolean;
  keepPaper?: boolean;
  markScale?: number;
  greekScale?: number;
  romanScale?: number;
}

export function itemVerse(it: LayoutItem): number | null {
  if (it.verseNumber !== null) return it.verseNumber;
  if (it.verse) {
    const i = it.verse.lastIndexOf(":");
    if (i >= 0) return Number(it.verse.slice(i + 1)) || null;
  }
  return null;
}

export function hitTest(
  items: readonly LayoutItem[],
  x: number,
  y: number,
): {
  verse: string;
  tokenIndex: number;
  strongs: readonly string[];
  row?: "greek" | "roman";
  links: readonly number[];
} | null {
  for (const it of items) {
    if (it.kind !== "word" || it.verse == null || it.tokenIndex == null) continue;
    if (x >= it.x && x <= it.x + it.w && y >= it.y && y <= it.y + it.h)
      return { verse: it.verse, tokenIndex: it.tokenIndex, strongs: it.strongs ?? [], row: it.row, links: it.links ?? [] };
  }
  return null;
}

export function verseNumberAt(items: readonly LayoutItem[], x: number, y: number, reach: number): number | null {
  for (const it of items) {
    if (it.kind !== "verseNumber" || it.verseNumber === null) continue;
    if (x >= it.x - reach && x <= it.x + it.w + reach && y >= it.y && y <= it.y + it.h) return it.verseNumber;
  }
  return null;
}

export interface VerseExtent {
  readonly top: number;
  readonly bottom: number;
  readonly firstY: number;
}
export type VerseExtents = ReadonlyMap<number, VerseExtent>;

export interface PaintProbe {
  paints: number;
  layouts: number;
  extentsCalls: number;
  extentsComputed: number;
  items: WeakRef<readonly LayoutItem[]> | null;
  extents: VerseExtents | null;
  bodyFont: string | null;
  reset(): void;
}

export const paintProbe: PaintProbe = {
  paints: 0,
  layouts: 0,
  extentsCalls: 0,
  extentsComputed: 0,
  items: null,
  extents: null,
  bodyFont: null,
  reset(): void {
    this.paints = 0;
    this.layouts = 0;
    this.extentsCalls = 0;
    this.extentsComputed = 0;
  },
};
(globalThis as { __plumblinePaint?: unknown }).__plumblinePaint = paintProbe;

let lastPainted: WeakRef<readonly LayoutItem[]> | null = null;

const extentsMemo = new WeakMap<readonly LayoutItem[], VerseExtents>();

export function verseExtents(items: readonly LayoutItem[]): VerseExtents {
  paintProbe.extentsCalls++;
  const memo = extentsMemo.get(items);
  if (memo) return memo;
  paintProbe.extentsComputed++;
  const out = new Map<number, { top: number; bottom: number; firstY: number }>();
  for (const it of items) {
    const v = itemVerse(it);
    if (v === null) continue;
    const e = out.get(v);
    if (!e) out.set(v, { top: it.y, bottom: it.y + it.h, firstY: it.y });
    else {
      e.top = Math.min(e.top, it.y);
      e.bottom = Math.max(e.bottom, it.y + it.h);
      e.firstY = Math.min(e.firstY, it.y);
    }
  }
  extentsMemo.set(items, out);
  return out;
}

function withAlpha(hex: string, alpha: number): string {
  const n = parseInt(hex.slice(1), 16);
  return `rgba(${(n >> 16) & 255},${(n >> 8) & 255},${n & 255},${alpha})`;
}

export function paintChapter(
  ctx: CanvasRenderingContext2D,
  items: readonly LayoutItem[],
  o: PaintOpts,
  ov: PaintOverlays,
): void {
  const { palette: p, marginX, columnWidth, scrollY, viewportW, viewportH } = o;
  const fontPx = readerFontPx(o.fontPx);
  if (!o.keepPaper) {
    ctx.fillStyle = p.paper ?? "#fcf9f4";
    ctx.fillRect(0, 0, viewportW, viewportH);
  }

  const yOf = (layoutY: number) => MARGIN + layoutY - scrollY;
  const visible = (top: number, bottom: number) => yOf(bottom) >= 0 && yOf(top) <= viewportH;
  const extents = verseExtents(items);

  paintProbe.paints++;
  if (lastPainted?.deref() !== items) {
    lastPainted = new WeakRef(items);
    paintProbe.layouts++;
    paintProbe.items = lastPainted;
    paintProbe.extents = extents;
  }

  const bandRect = (e: { top: number; bottom: number }) =>
    [marginX - 6, yOf(e.top), columnWidth + 12, e.bottom - e.top] as const;

  const gold = p.gold ?? "#9e7d38";
  const bandVerses = new Set<number>(ov.hitVerses ?? []);
  if (ov.bandVerse != null) bandVerses.add(ov.bandVerse);
  for (const v of bandVerses) {
    const e = extents.get(v);
    if (e && visible(e.top, e.bottom)) {
      ctx.fillStyle = withAlpha(gold, 0.12);
      ctx.fillRect(...bandRect(e));
    }
  }

  for (const [v, e] of extents) {
    const cy = yOf(e.firstY) + fontPx * 0.55;
    if (cy < -10 || cy > viewportH + 10) continue;
    if (ov.weaveDotVerses?.has(v)) {
      ctx.fillStyle = withAlpha(gold, 0.75);
      ctx.beginPath();
      ctx.arc(marginX - 9, cy, 2.3, 0, Math.PI * 2);
      ctx.fill();
    }
    if (ov.noteVerses?.has(v)) {
      ctx.fillStyle = withAlpha(p.ink ?? "#211f1a", 0.55);
      ctx.fillRect(marginX - 16.5, cy - 2.25, 4.5, 4.5);
    }
  }

  ctx.textBaseline = "top";
  ctx.textAlign = "left";
  ctx.direction = o.rtl ? "rtl" : "ltr";
  const family = readerFontFamily();
  const bodyFont = `${fontPx}px ${family}`;
  paintProbe.bodyFont = bodyFont;
  const italicFont =
    readerFontHasItalic() && o.addedItalics !== false ? `italic ${fontPx}px ${family}` : bodyFont;
  const boldFont = `bold ${fontPx}px ${family}`;
  const markFont = `${fontPx * (o.markScale ?? 1)}px ${family}`;
  const baseDirection: CanvasDirection = o.rtl ? "rtl" : "ltr";
  const rowFonts = {
    greek: `${fontPx * (o.greekScale ?? 1)}px ${family}`,
    roman: `${fontPx * (o.romanScale ?? 1)}px ${family}`,
  };
  const themeGlow = p.glow === true;
  const litVerses = ov.glowVerses?.size ? ov.glowVerses : null;
  const anyGlow = themeGlow || litVerses !== null;
  const strong = o.glowStrong === true;
  const glowBlur = fontPx * (strong ? 0.8 : 0.5);
  const themeColor: string | null = typeof p.glowColor === "string" ? p.glowColor : null;
  const verseDefault: string | null = p.dark === true ? null : gold;
  const halo = (on: boolean, color: string | null = null): void => {
    if (!anyGlow) return;
    ctx.shadowBlur = on ? glowBlur : 0;
    ctx.shadowColor = on ? (color ?? String(ctx.fillStyle)) : "transparent";
  };
  for (const it of items) {
    if (!visible(it.y, it.y + it.h)) continue;
    const x = marginX + it.x;
    const y = yOf(it.y);
    const v = litVerses === null ? null : itemVerse(it);
    const litVerse = v !== null && litVerses!.has(v);
    const haloColor = litVerse ? (litVerses!.get(v!) ?? verseDefault) : themeColor;
    if (it.kind === "verseNumber") {
      ctx.font = boldFont;
      ctx.fillStyle = gold;
      halo(themeGlow || litVerse, haloColor);
      const labelled = !o.rtl && it.text !== String(it.verseNumber);
      const numberX = labelled ? x + it.w : x;
      if (labelled) ctx.textAlign = "right";
      ctx.fillText(it.text, numberX, y);
      if (strong && (themeGlow || litVerse)) ctx.fillText(it.text, numberX, y);
      ctx.textAlign = "left";
      halo(false);
      continue;
    }
    if (it.kind === "mark") {
      ctx.direction = "ltr";
      ctx.font = markFont;
      ctx.fillStyle = gold;
      ctx.fillText(it.text, x, y);
      ctx.direction = baseDirection;
      continue;
    }
    ctx.direction = it.row ? "ltr" : baseDirection;
    const tappedAlone = matchedAlone(it, ov.match);
    const matched = matches(it, ov.match);
    if (tappedAlone || matched) {
      const scale = it.row === "greek" ? (o.greekScale ?? 1) : it.row === "roman" ? (o.romanScale ?? 1) : 1;
      const tall = fontPx * scale * 1.2;
      if (tappedAlone || it.part === "alone") {
        ctx.save();
        ctx.strokeStyle = withAlpha(gold, it.part === "alone" ? 0.9 : 0.7);
        ctx.lineWidth = 1;
        ctx.setLineDash(it.part === "alone" ? [...ALONE_DASH] : []);
        ctx.strokeRect(x - 2.5, y - 1.5, it.w + 5, tall + 3);
        ctx.restore();
      } else {
        ctx.fillStyle = withAlpha(gold, MATCH_FILL[it.part ?? "whole"] ?? MATCH_FILL.whole);
        ctx.fillRect(x - 2, y - 1, it.w + 4, tall + 2);
      }
    }
    if (it.row === "roman") {
      ctx.font = rowFonts.roman;
      ctx.fillStyle = p.added ?? "#6b6862";
    } else if (it.row === "greek") {
      ctx.font = rowFonts.greek;
      ctx.fillStyle = p.ink ?? "#211f1a";
    } else if (it.flags & FLAG_ADDED) {
      ctx.font = italicFont;
      ctx.fillStyle = p.added ?? "#6b6862";
    } else if (it.flags & FLAG_DIVINE) {
      ctx.font = bodyFont;
      ctx.fillStyle = p.divine ?? "#4d3326";
    } else if (it.flags & FLAG_TITLE) {
      ctx.font = bodyFont;
      ctx.fillStyle = p.titleInk ?? "#665c4d";
    } else {
      ctx.font = bodyFont;
      ctx.fillStyle = p.ink ?? "#211f1a";
    }
    const lit = litVerse || (themeGlow && (it.flags & (FLAG_DIVINE | FLAG_TITLE)) !== 0);
    if (lit) halo(true, haloColor);
    ctx.fillText(it.text, x, y);
    if (lit && strong) ctx.fillText(it.text, x, y);
    if (lit) halo(false);
    if (it.flags & FLAG_RERENDERED) {
      ctx.save();
      ctx.strokeStyle = withAlpha(gold, 0.75);
      ctx.lineWidth = 1;
      ctx.setLineDash([1.5, 2.5]);
      ctx.beginPath();
      const dy = y + fontPx + 2.5;
      ctx.moveTo(x, dy);
      ctx.lineTo(x + it.w, dy);
      ctx.stroke();
      ctx.restore();
    }
  }
}
