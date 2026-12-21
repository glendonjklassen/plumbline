<script lang="ts">
  import { getSession } from "../state/session.svelte";
  import { MARGIN } from "../reader/paint";

  const LINK_INSET = 14;
  const YINSET = 5;

  const s = getSession();

  let canvas: HTMLCanvasElement;
  let host: HTMLDivElement;
  let cssW = $state(0);
  let cssH = $state(0);
  let chromeEpoch = $state(0);

  $effect(() => {
    void s.panes.length;
    const ro = new ResizeObserver(() => {
      cssW = host.clientWidth;
      cssH = host.clientHeight;
      chromeEpoch++;
    });
    ro.observe(host);
    for (const port of scrollports()) ro.observe(port);
    return () => ro.disconnect();
  });

  function scrollports(): HTMLElement[] {
    return [...(host.parentElement?.querySelectorAll<HTMLElement>(".pane .scroll") ?? [])];
  }

  function paneTextTops(): number[] {
    const top = host.getBoundingClientRect().top;
    return scrollports().map((port) => port.getBoundingClientRect().top - top);
  }

  const pairs = $derived.by(() => {
    void s.studyEpoch;
    return (s.q("linkPairs")?.pairs ?? []).filter((p: any) => p.resolved);
  });

  let rafId = 0;
  $effect(() => {
    void pairs;
    void s.palette;
    for (let i = 0; i < s.panes.length; i++) void s.paneVerseGeom[i];
    void s.panes.map((p) => `${p.book}:${p.chapter}:${p.scrollY}`).join();
    void cssW;
    void cssH;
    void chromeEpoch;
    cancelAnimationFrame(rafId);
    rafId = requestAnimationFrame(draw);
  });

  let painted = false;

  function wipe(): void {
    const ctx = canvas?.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    painted = false;
  }

  function draw(): void {
    if (!canvas || cssW <= 0) return;
    const n = s.panes.length;

    if (n < 2) {
      if (painted) wipe();
      return;
    }

    const paneFor = new Map<string, number>();
    s.panes.forEach((p, i) => paneFor.set(`${p.book}|${p.chapter}`, i));

    const crossing: { li: number; lv: number; ri: number; rv: number }[] = [];
    for (const pr of pairs) {
      const ia = paneFor.get(`${pr.aBook}|${pr.aChapter}`);
      const ib = paneFor.get(`${pr.bBook}|${pr.bChapter}`);
      if (ia === undefined || ib === undefined || ia === ib) continue;
      crossing.push(
        ia < ib
          ? { li: ia, lv: pr.aVerse, ri: ib, rv: pr.bVerse }
          : { li: ib, lv: pr.bVerse, ri: ia, rv: pr.aVerse },
      );
    }
    if (crossing.length === 0) {
      if (painted) wipe();
      return;
    }

    const textTop = paneTextTops();
    if (textTop.length < n) return;

    const dpr = devicePixelRatio || 1;
    const bw = Math.round(cssW * dpr);
    const bh = Math.round(cssH * dpr);
    if (canvas.width !== bw) canvas.width = bw;
    if (canvas.height !== bh) canvas.height = bh;
    const ctx = canvas.getContext("2d")!;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, cssW, cssH);
    painted = false;

    const paneW = cssW / n;

    const endpointY = (paneIdx: number, verse: number): number | null => {
      const geom = s.paneVerseGeom[paneIdx]?.get(verse);
      if (!geom) return null;
      const top = textTop[paneIdx];
      const y = top + MARGIN + geom.y + geom.h / 2 - s.panes[paneIdx].scrollY;
      return Math.min(Math.max(y, top + YINSET), cssH - YINSET);
    };

    const gold = s.palette.gold ?? "#9e7d38";
    for (const { li, lv, ri, rv } of crossing) {
      const y1 = endpointY(li, lv);
      const y2 = endpointY(ri, rv);
      if (y1 === null || y2 === null) continue;
      painted = true;
      const x1 = (li + 1) * paneW - LINK_INSET;
      const x2 = ri * paneW + LINK_INSET;
      const dx = x2 - x1;
      ctx.strokeStyle = withAlpha(gold, 0.35);
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      ctx.moveTo(x1, y1);
      ctx.bezierCurveTo(x1 + dx * 0.4, y1, x2 - dx * 0.4, y2, x2, y2);
      ctx.stroke();
      ctx.fillStyle = withAlpha(gold, 0.7);
      for (const [x, y] of [
        [x1, y1],
        [x2, y2],
      ] as const) {
        ctx.beginPath();
        ctx.arc(x, y, 2, 0, Math.PI * 2);
        ctx.fill();
      }
    }
  }

  function withAlpha(hex: string, alpha: number): string {
    const v = parseInt(hex.slice(1), 16);
    return `rgba(${(v >> 16) & 255},${(v >> 8) & 255},${v & 255},${alpha})`;
  }
</script>

<div class="overlay" bind:this={host}>
  <canvas bind:this={canvas}></canvas>
</div>

<style>
  .overlay {
    position: absolute;
    inset: 0;
    pointer-events: none;
    z-index: 5;
  }
  canvas {
    width: 100%;
    height: 100%;
    display: block;
  }
</style>
