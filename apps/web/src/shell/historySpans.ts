export interface HistoryEntry {
  readonly book: string;
  readonly chapter: number;
  readonly slot?: string;
  readonly day?: string;
}

export interface HistorySpan {
  readonly book: string;
  readonly day?: string;
  readonly slot?: string;
  readonly open: number;
  lo: number;
  hi: number;
}

export function historySpans(history: readonly HistoryEntry[]): HistorySpan[] {
  const out: HistorySpan[] = [];
  for (const h of history) {
    const run = out[out.length - 1];
    if (
      run &&
      run.book === h.book &&
      (run.slot ?? null) === (h.slot ?? null) &&
      (h.chapter === run.lo - 1 || h.chapter === run.hi + 1)
    ) {
      run.lo = Math.min(run.lo, h.chapter);
      run.hi = Math.max(run.hi, h.chapter);
      continue;
    }
    out.push({
      book: h.book,
      open: h.chapter,
      lo: h.chapter,
      hi: h.chapter,
      ...(h.slot ? { slot: h.slot } : {}),
      ...(h.day ? { day: h.day } : {}),
    });
  }
  return out;
}

export function spanLabel(span: HistorySpan, bookName: (id: string) => string): string {
  const name = bookName(span.book);
  return span.lo === span.hi ? `${name} ${span.lo}` : `${name} ${span.lo}–${span.hi}`;
}
