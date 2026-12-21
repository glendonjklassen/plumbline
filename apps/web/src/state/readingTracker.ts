const SAMPLE_MS = 1000;

export interface ReadingTargetSource {
  target(): { book: string; chapter: number } | null;
  onScreen(): { first: number; last: number };
  tick(
    book: string | null,
    chapter: number,
    first: number,
    last: number,
    stepSeconds: number,
    interacted: boolean,
  ): Promise<{ completed: boolean; pct: number; book?: string; chapter?: number } | null>;
  onCompleted?(book: string, chapter: number): void;
}

export function startReadingTracker(src: ReadingTargetSource): () => void {
  let stopped = false;
  let interacted = false;

  const bump = (): void => {
    interacted = true;
  };
  const opts = { passive: true, capture: true } as const;
  for (const ev of ["scroll", "pointerdown", "keydown", "wheel", "touchmove"])
    addEventListener(ev, bump, opts);

  function sample(book: string | null, chapter: number, step: number): void {
    const was = interacted;
    interacted = false;
    const { first, last } = src.onScreen();
    void src.tick(book, chapter, first, last, step, was).then((out) => {
      if (out?.completed && out.book) src.onCompleted?.(out.book, out.chapter ?? chapter);
    });
  }

  const onHidden = (): void => {
    if (document.visibilityState !== "hidden") return;
    sample(null, 0, 0);
  };
  addEventListener("visibilitychange", onHidden);
  addEventListener("pagehide", onHidden);

  const timer = setInterval(() => {
    if (stopped || document.visibilityState === "hidden") return;
    const t = src.target();
    sample(t?.book ?? null, t?.chapter ?? 0, SAMPLE_MS / 1000);
  }, SAMPLE_MS);

  return () => {
    stopped = true;
    clearInterval(timer);
    for (const ev of ["scroll", "pointerdown", "keydown", "wheel", "touchmove"])
      removeEventListener(ev, bump, opts);
    removeEventListener("visibilitychange", onHidden);
    removeEventListener("pagehide", onHidden);
    sample(null, 0, 0);
  };
}
