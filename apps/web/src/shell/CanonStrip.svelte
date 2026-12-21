<script lang="ts">
  import { getSession } from "../state/session.svelte";
  import { t } from "../lib/i18n.svelte";

  const s = getSession();

  let canvas: HTMLCanvasElement;
  let host: HTMLDivElement;
  let cssW = $state(0);
  let painted = $state(false);

  const HEIGHT = 30;
  const seg = $derived(s.q("canonSegments"));
  const toc = $derived(s.q("toc"));
  const bookCount: number = $derived(toc?.books?.length ?? 0);
  const orderOf = $derived(new Map<string, number>((toc?.books ?? []).map((b: any, i: number) => [b.id, i])));

  const activeOrder = $derived(orderOf.get(s.panes[s.activePane]?.book) ?? 0);
  const activeBook = $derived(toc?.books?.[activeOrder]?.name ?? "");

  $effect(() => {
    const ro = new ResizeObserver(() => (cssW = host.clientWidth));
    ro.observe(host);
    return () => ro.disconnect();
  });

  $effect(() => {
    void s.palette;
    void s.panes.map((p) => p.book).join();
    void s.activePane;
    if (!canvas || cssW <= 0) return;
    const dpr = devicePixelRatio || 1;
    canvas.width = Math.round(cssW * dpr);
    canvas.height = HEIGHT * dpr;
    const ctx = canvas.getContext("2d")!;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const p = s.palette;
    ctx.fillStyle = p.stripBg ?? "#ebe6db";
    ctx.fillRect(0, 0, cssW, HEIGHT);

    const xOf = (bookIdx: number) => (bookIdx / bookCount) * cssW;
    ctx.textBaseline = "middle";
    ctx.font = '11px "EB Garamond", Georgia, serif';
    if (!seg?.segments) return;
    painted = true;
    seg.segments.forEach((sec: any, i: number) => {
      const x0 = xOf(sec.first);
      const x1 = xOf(sec.last + 1);
      if (i % 2 === 1) {
        ctx.fillStyle = "rgba(0,0,0,0.04)";
        ctx.fillRect(x0, 0, x1 - x0, HEIGHT);
      }
      const label = sec.label as string;
      const w = ctx.measureText(label).width;
      if (w < x1 - x0 - 6) {
        ctx.fillStyle = p.faded ?? "#8a8276";
        ctx.fillText(label, (x0 + x1) / 2 - w / 2, HEIGHT / 2);
      }
    });
    ctx.strokeStyle = p.faded ?? "#8a8276";
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(xOf(seg.otNtDivide), 0);
    ctx.lineTo(xOf(seg.otNtDivide), HEIGHT);
    ctx.stroke();
    s.panes.forEach((pane, i) => {
      const order = orderOf.get(pane.book);
      if (order === undefined) return;
      const x = ((order + 0.5) / bookCount) * cssW;
      ctx.fillStyle = i === s.activePane ? (p.gold ?? "#9e7d38") : (p.faded ?? "#8a8276");
      ctx.beginPath();
      ctx.arc(x, HEIGHT / 2, 3.2, 0, Math.PI * 2);
      ctx.fill();
    });
  });

  let spoken = $state("");

  function goTo(idx: number): void {
    const book = toc?.books?.[Math.min(bookCount - 1, Math.max(0, idx))];
    if (!book) return;
    spoken = book.name ?? book.id;
    s.navigate(s.activePane, book.id, 1);
  }

  function onClick(e: MouseEvent): void {
    const rect = canvas.getBoundingClientRect();
    goTo(Math.floor(((e.clientX - rect.left) / cssW) * bookCount));
  }

  function onKeydown(e: KeyboardEvent): void {
    let idx: number;
    switch (e.key) {
      case "ArrowLeft":
        idx = activeOrder - 1;
        break;
      case "ArrowRight":
        idx = activeOrder + 1;
        break;
      case "Home":
        idx = 0;
        break;
      case "End":
        idx = bookCount - 1;
        break;
      default:
        return;
    }
    e.preventDefault();
    e.stopPropagation();
    goTo(idx);
  }
</script>

<div class="strip" bind:this={host}>
  <canvas
    bind:this={canvas}
    class:painted
    style:height="{HEIGHT}px"
    role="slider"
    tabindex="0"
    aria-label={t("canon.jumpToBook")}
    aria-valuemin="0"
    aria-valuemax={Math.max(0, bookCount - 1)}
    aria-valuenow={activeOrder}
    aria-valuetext={activeBook}
    onclick={onClick}
    onkeydown={onKeydown}
  ></canvas>
  <span class="announce" role="status" aria-live="polite">{spoken}</span>
</div>

<style>
  .strip {
    height: 30px;
    border-top: 1px solid var(--rule, #d8cba8);
    background: var(--stripBg, #ebe6db);
  }
  canvas {
    display: block;
    width: 100%;
    cursor: pointer;
    opacity: 0;
    transition: opacity 200ms ease;
  }
  canvas.painted {
    opacity: 1;
  }
  canvas:focus-visible {
    outline: 2px solid var(--gold, #9e7d38);
    outline-offset: -2px;
  }
  .announce {
    position: fixed;
    top: 0;
    left: 0;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
