type Rule = { when: RegExp; say: string };

const RULES: Rule[] = [
  { when: /^The study engine\b/, say: "boot.error.engine" },

  {
    when: /data pack format/i,
    say: "boot.error.stale",
  },

  {
    when: /QuotaExceeded|quota|storage is full|no space left/i,
    say: "boot.error.quota",
  },

  {
    when: /SecurityError|IDBFactory|access to storage|not allowed to (use|access)/i,
    say: "boot.error.storage",
  },

  {
    when: /Failed to fetch|Load failed|NetworkError|ERR_|HTTP \d{3}|data pack (manifest|file)/i,
    say: "boot.error.network",
  },

  {
    when: /WebAssembly|CompileError|LinkError|RuntimeError|out of memory/i,
    say: "boot.error.wasm",
  },

  {
    when: /engine open failed|tokenization|kjv1769/i,
    say: "boot.error.corpus",
  },
];

const FALLBACK = "boot.error.unknown";

export function bootErrorCopy(raw: string): string {
  const text = (raw ?? "").trim();
  if (!text) return FALLBACK;
  for (const r of RULES) if (r.when.test(text)) return r.say;
  return FALLBACK;
}
