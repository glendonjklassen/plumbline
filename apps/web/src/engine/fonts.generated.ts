export type FontFiles = { readonly normal: string; readonly italic?: string };

export const FONT_FILES: Readonly<Record<string, FontFiles>> = {
  "eb-garamond": { normal: "fonts/EBGaramond-12d2a64e.woff2", italic: "fonts/EBGaramond-Italic-74dbff24.woff2" },
  "literata": { normal: "fonts/Literata-4d7dcb71.woff2", italic: "fonts/Literata-Italic-d38ec0f7.woff2" },
  "inter": { normal: "fonts/Inter-8366ba8a.woff2", italic: "fonts/Inter-Italic-46b982a6.woff2" },
  "fira-code": { normal: "fonts/FiraCode-909ef859.woff2" },
  "atkinson-hyperlegible": { normal: "fonts/AtkinsonHyperlegible-Regular-4327a45b.woff2", italic: "fonts/AtkinsonHyperlegible-Italic-e0777042.woff2" },
  "amiri": { normal: "fonts/Amiri-Regular-cf168c16.woff2" },
  "noto-serif-gurmukhi": { normal: "fonts/NotoSerifGurmukhi-7331db85.woff2" },
  "noto-serif-devanagari": { normal: "fonts/NotoSerifDevanagari-27c0afd2.woff2" },
  "noto-serif-tc": { normal: "fonts/NotoSerifTC-e9e0c620.woff2" },
};

export const FONT_CSS_FAMILY: Readonly<Record<string, string>> = {
  "eb-garamond": "EB Garamond",
  "literata": "Literata",
  "inter": "Inter",
  "fira-code": "Fira Code",
  "atkinson-hyperlegible": "Atkinson Hyperlegible",
  "amiri": "Amiri",
  "noto-serif-gurmukhi": "Noto Serif Gurmukhi",
  "noto-serif-devanagari": "Noto Serif Devanagari",
  "noto-serif-tc": "Noto Serif TC",
};

export const DEFAULT_FONT = "eb-garamond";

export const FONT_FALLBACK: Readonly<Record<string, string>> = {
  "eb-garamond": "\"Amiri\", \"Noto Serif Gurmukhi\", \"Noto Serif Devanagari\", \"Noto Serif TC\", Georgia, serif",
  "literata": "\"Amiri\", \"Noto Serif Gurmukhi\", \"Noto Serif Devanagari\", \"Noto Serif TC\", Georgia, serif",
  "inter": "\"Amiri\", \"Noto Serif Gurmukhi\", \"Noto Serif Devanagari\", \"Noto Serif TC\", system-ui, sans-serif",
  "fira-code": "\"Amiri\", \"Noto Serif Gurmukhi\", \"Noto Serif Devanagari\", \"Noto Serif TC\", ui-monospace, monospace",
  "atkinson-hyperlegible": "\"Amiri\", \"Noto Serif Gurmukhi\", \"Noto Serif Devanagari\", \"Noto Serif TC\", system-ui, sans-serif",
  "amiri": "serif",
  "noto-serif-gurmukhi": "serif",
  "noto-serif-devanagari": "serif",
  "noto-serif-tc": "serif",
};

export const FONT_SCRIPT: Readonly<Record<string, string>> = {
  "eb-garamond": "latin",
  "literata": "latin",
  "inter": "latin",
  "fira-code": "latin",
  "atkinson-hyperlegible": "latin",
  "amiri": "arabic",
  "noto-serif-gurmukhi": "gurmukhi",
  "noto-serif-devanagari": "devanagari",
  "noto-serif-tc": "han",
};

export const SCRIPT_FACE: Readonly<Record<string, string>> = {
  latin: "eb-garamond",
  "arabic": "amiri",
  "gurmukhi": "noto-serif-gurmukhi",
  "devanagari": "noto-serif-devanagari",
  "han": "noto-serif-tc",
};

export const SCRIPT_FALLBACK_FILES: readonly string[] = ["fonts/Amiri-Regular-cf168c16.woff2","fonts/NotoSerifGurmukhi-7331db85.woff2","fonts/NotoSerifDevanagari-27c0afd2.woff2","fonts/NotoSerifTC-e9e0c620.woff2"];

export const SCRIPT_FALLBACK_BY_TOKEN: Readonly<Record<string, readonly string[]>> = {
  "amiri": ["fonts/Amiri-Regular-cf168c16.woff2"],
  "noto-serif-gurmukhi": ["fonts/NotoSerifGurmukhi-7331db85.woff2"],
  "noto-serif-devanagari": ["fonts/NotoSerifDevanagari-27c0afd2.woff2"],
  "noto-serif-tc": ["fonts/NotoSerifTC-e9e0c620.woff2"],
};

export const FONT_SCALE: Readonly<Record<string, number>> = {
  "eb-garamond": 1,
  "literata": 0.89,
  "inter": 0.87,
  "fira-code": 0.88,
  "atkinson-hyperlegible": 0.9,
  "amiri": 1.06,
  "noto-serif-gurmukhi": 0.82,
  "noto-serif-devanagari": 0.82,
  "noto-serif-tc": 0.95,
};

export const FONT_ALL_FILES: readonly string[] = [
  "fonts/EBGaramond-12d2a64e.woff2",
  "fonts/EBGaramond-Italic-74dbff24.woff2",
  "fonts/Literata-4d7dcb71.woff2",
  "fonts/Literata-Italic-d38ec0f7.woff2",
  "fonts/Inter-8366ba8a.woff2",
  "fonts/Inter-Italic-46b982a6.woff2",
  "fonts/FiraCode-909ef859.woff2",
  "fonts/AtkinsonHyperlegible-Regular-4327a45b.woff2",
  "fonts/AtkinsonHyperlegible-Italic-e0777042.woff2",
  "fonts/AtkinsonHyperlegible-Bold-d14a069b.woff2",
  "fonts/AtkinsonHyperlegible-BoldItalic-26c11fe2.woff2",
  "fonts/Amiri-Regular-cf168c16.woff2",
  "fonts/NotoSerifGurmukhi-7331db85.woff2",
  "fonts/NotoSerifDevanagari-27c0afd2.woff2",
  "fonts/NotoSerifTC-e9e0c620.woff2",
];
