<script lang="ts">
  interface Run {
    text: string;
    size: number;
    color: string;
    bold: boolean;
    italic: boolean;
    uri?: string;
    end?: boolean;
  }
  interface Block {
    kind: "section" | "para" | "rule";
    title?: string;
    markGlyph?: string;
    markColor?: string;
    runs?: Run[];
    indent?: boolean;
    topGap?: boolean;
    drag?: string;
  }
  interface Props {
    blocks: Block[];
    onLink: (uri: string, ev: MouseEvent) => void;
    onDrag?: (from: string, to: string) => void;
  }
  let { blocks, onLink, onDrag }: Props = $props();

  const color = (role: string | undefined) => `var(--${role ?? "ink"}, var(--ink, #211f1a))`;

  let dragging = $state<string | null>(null);
  let dragOver = $state<string | null>(null);

  function rowUnder(ev: PointerEvent): string | null {
    const el = document.elementFromPoint(ev.clientX, ev.clientY);
    const id = el?.closest("[data-drag]")?.getAttribute("data-drag") ?? null;
    return id !== dragging ? id : null;
  }
  function gripDown(id: string, ev: PointerEvent): void {
    if (!onDrag) return;
    ev.preventDefault();
    dragging = id;
    dragOver = null;
    const move = (e: PointerEvent): void => {
      dragOver = rowUnder(e);
    };
    const finish = (e: PointerEvent, drop: boolean): void => {
      document.removeEventListener("pointermove", move);
      document.removeEventListener("pointerup", up);
      document.removeEventListener("pointercancel", cancel);
      const from = dragging;
      const to = drop ? rowUnder(e) : null;
      dragging = null;
      dragOver = null;
      if (drop && from !== null && to !== null && to !== from) onDrag?.(from, to);
    };
    const up = (e: PointerEvent): void => finish(e, true);
    const cancel = (e: PointerEvent): void => finish(e, false);
    document.addEventListener("pointermove", move);
    document.addEventListener("pointerup", up);
    document.addEventListener("pointercancel", cancel);
  }
</script>

<div class="blocks">
  {#each blocks as b, i (i)}
    {#if b.kind === "rule"}
      <hr />
    {:else if b.kind === "section"}
      <h3>
        <span class="title">{b.title}</span>
        {#if b.markGlyph}
          <span class="mark" style:color={color(b.markColor)}>{b.markGlyph}</span>
        {/if}
      </h3>
    {:else if b.kind === "para"}
      <p
        class:indent={b.indent}
        class:gap={b.topGap}
        class:has-trail={(b.runs ?? []).some((r) => r.end)}
        class:drag-row={b.drag !== undefined && !!onDrag}
        class:dragging={b.drag !== undefined && dragging === b.drag}
        class:drag-over={b.drag !== undefined && dragOver === b.drag}
        data-drag={b.drag}
      >
        {#if b.drag !== undefined && onDrag}
          <span
            class="drag-grip"
            role="presentation"
            aria-hidden="true"
            onpointerdown={(e) => gripDown(b.drag!, e)}>⠿</span
          >
        {/if}
        {#each b.runs ?? [] as r, j (j)}
          {#if r.uri}
            <button
              class="link"
              class:trail-start={r.end && !(b.runs ?? [])[j - 1]?.end}
              style:font-size="calc({r.size}px * var(--uiScale, 1))"
              style:color={color(r.color)}
              style:font-weight={r.bold ? 600 : 400}
              style:font-style={r.italic ? "italic" : "normal"}
              onclick={(e) => onLink(r.uri!, e)}>{r.text}</button
            >
          {:else}
            <span
              class:trail-start={r.end && !(b.runs ?? [])[j - 1]?.end}
              style:font-size="calc({r.size}px * var(--uiScale, 1))"
              style:color={color(r.color)}
              style:font-weight={r.bold ? 600 : 400}
              style:font-style={r.italic ? "italic" : "normal"}>{r.text}</span
            >
          {/if}
        {/each}
      </p>
    {/if}
  {/each}
</div>

<style>
  .blocks {
    display: flex;
    flex-direction: column;
    gap: 2px;
    overflow-wrap: break-word;
  }
  hr {
    border: none;
    border-top: 1px solid var(--rule, #d8cba8);
    margin: 10px 0 6px;
  }
  h3 {
    font-size: calc(12px * var(--uiScale, 1));
    font-weight: 600;
    letter-spacing: 0.09em;
    color: var(--section, #a0894a);
    margin: 12px 0 2px;
  }
  h3 .title {
    font-variant: small-caps;
    text-transform: lowercase;
  }
  h3 .mark {
    margin-inline-start: 6px;
    font-size: calc(12px * var(--uiScale, 1));
  }
  p {
    margin: 2px 0;
    line-height: 1.45;
  }
  p.has-trail {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    column-gap: 0.6em;
  }
  p.has-trail .trail-start {
    margin-inline-start: auto;
  }
  p.indent {
    padding-inline-start: 14px;
  }
  p.gap {
    margin-top: 10px;
  }
  .link {
    display: inline;
    text-align: start;
    padding: 0;
    text-decoration: none;
    cursor: pointer;
    min-height: 0;
    min-width: 0;
  }
  .link:hover {
    text-decoration: underline;
  }
  .drag-grip {
    display: inline-block;
    margin-inline-end: 6px;
    color: var(--faded, #8a8276);
    font-size: calc(12px * var(--uiScale, 1));
    cursor: grab;
    touch-action: none;
    user-select: none;
  }
  .drag-row.dragging {
    opacity: 0.45;
  }
  .drag-row.drag-over {
    box-shadow: 0 -2px 0 0 var(--gold, #9e7d38);
  }
</style>
