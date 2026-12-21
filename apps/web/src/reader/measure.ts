import { DEFAULT_FONT, FONT_CSS_FAMILY, FONT_FALLBACK, FONT_FILES, FONT_SCALE } from "../engine/fonts.generated";

const ctx = (typeof document !== "undefined"
  ? document.createElement("canvas").getContext("2d")
  : new OffscreenCanvas(2, 2).getContext("2d"))! as CanvasRenderingContext2D;
const caches = new Map<string, Map<string, number>>();

ctx.textAlign = "left";
ctx.direction = "ltr";

let fontToken: string = DEFAULT_FONT;
let fontStack: string = fontStackFor(DEFAULT_FONT);
let fontScale: number = FONT_SCALE[DEFAULT_FONT] ?? 1;

export function fontStackFor(token: string): string {
  const css = FONT_CSS_FAMILY[token] ?? FONT_CSS_FAMILY[DEFAULT_FONT];
  const fallback = FONT_FALLBACK[token] ?? FONT_FALLBACK[DEFAULT_FONT];
  return `"${css}", ${fallback}`;
}

export function setReaderFont(token: string): string {
  fontToken = FONT_FILES[token] ? token : DEFAULT_FONT;
  fontStack = fontStackFor(fontToken);
  fontScale = FONT_SCALE[fontToken] ?? 1;
  return fontToken;
}

export function readerFontToken(): string {
  return fontToken;
}

export function readerFontHasItalic(): boolean {
  return FONT_FILES[fontToken]?.italic !== undefined;
}

export function readerFontFamily(): string {
  return fontStack;
}

export function readerFontPx(px: number): number {
  return Math.round(px * fontScale * 100) / 100;
}

export function readerFont(px: number): string {
  return `${readerFontPx(px)}px ${fontStack}`;
}

export function measureFor(font: string): (text: string) => number {
  let cache = caches.get(font);
  if (!cache) {
    cache = new Map();
    caches.set(font, cache);
  }
  return (text) => {
    let w = cache.get(text);
    if (w === undefined) {
      if (ctx.font !== font) ctx.font = font;
      w = ctx.measureText(text).width;
      cache.set(text, w);
    }
    return w;
  };
}

export function fontExtent(px: number): number {
  ctx.font = readerFont(px);
  const m = ctx.measureText("Mg");
  return m.fontBoundingBoxAscent + m.fontBoundingBoxDescent;
}
