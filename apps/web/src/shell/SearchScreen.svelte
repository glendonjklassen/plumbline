<script lang="ts">
  import BlockList from "../study/BlockList.svelte";
  import { dispatchLink } from "../study/links";
  import { getSession } from "../state/session.svelte";
  import ScreenBar from "../lib/ScreenBar.svelte";
  import { t } from "../lib/i18n.svelte";

  const s = getSession();

  let field = $state<HTMLInputElement | null>(null);
  $effect(() => {
    field?.focus();
  });

  const pane = $derived(s.panes[s.activePane]);
  const books = $derived(
    ((s.q("toc")?.books ?? []) as { id: string; name: string }[]).filter((b) => s.hasBook(b.id)),
  );

  let rangeOpen = $state(false);
  let fromBook = $state("");
  let fromChapter = $state(1);
  let toBook = $state("");
  let toChapter = $state(1);

  function openRange(): void {
    const here = pane?.book ?? books[0]?.id ?? "";
    if (!fromBook) {
      fromBook = here;
      fromChapter = pane?.chapter ?? 1;
      toBook = here;
      toChapter = s.chapterCount(here) || 1;
    }
    rangeOpen = !rangeOpen;
  }

  const clampChapter = (book: string, ch: number): number =>
    Math.min(Math.max(1, ch), Math.max(1, s.chapterCount(book) || 1));

  function applyRange(): void {
    if (!fromBook || !toBook) return;
    const a = clampChapter(fromBook, fromChapter);
    const z = clampChapter(toBook, toChapter);
    s.searchScope = `span:${fromBook}:${a}:${toBook}:${z}`;
    rangeOpen = false;
  }

  const presets = $derived.by(() => {
    const segs = (s.q("canonSegments")?.segments ?? []) as { label: string; first: number; last: number }[];
    return segs
      .map((seg) => {
        const a = books[seg.first];
        const z = books[seg.last];
        if (!a || !z) return null;
        return {
          label: seg.label,
          token: `span:${a.id}:1:${z.id}:${s.chapterCount(z.id) || 1}`,
          range: a.id === z.id ? a.name : `${a.name}–${z.name}`,
        };
      })
      .filter((x): x is { label: string; token: string; range: string } => x !== null);
  });

  function spanLabel(token: string): string {
    const [, fb, fc, tb, tc] = token.split(":");
    const name = (id: string) => books.find((b) => b.id === id)?.name ?? id;
    if (fb === tb) return fc === tc ? `${name(fb)} ${fc}` : `${name(fb)} ${fc}–${tc}`;
    return `${name(fb)} ${fc} – ${name(tb)} ${tc}`;
  }

  const chips = $derived.by(() => {
    const out: { token: string; label: string }[] = [{ token: "all", label: t("search.scopeAll") }];
    if (pane?.book) {
      out.push({ token: `book:${pane.book}`, label: s.bookName(pane.book) });
      if (pane.chapter) {
        out.push({
          token: `chapter:${pane.book}:${pane.chapter}`,
          label: `${s.bookName(pane.book)} ${pane.chapter}`,
        });
      }
    }
    out.push({ token: "ot", label: t("search.scopeOT") }, { token: "nt", label: t("search.scopeNT") });
    if (s.searchScope.startsWith("span:")) {
      out.push({ token: s.searchScope, label: spanLabel(s.searchScope) });
    }
    return out;
  });

  const answer = $derived.by(() => {
    void s.studyEpoch;
    if (!s.searchQuery.trim()) return null;
    return s.q("searchBlocksScoped", s.searchQuery, s.searchScope, s.searchMatch) ?? null;
  });
  const blocks = $derived(answer?.blocks ?? null);

  const matchChips = $derived.by(() => {
    const counts = answer?.counts as { exact: number; forms: number; similar: number } | undefined;
    return [
      { token: "exact", label: t("search.matchExact"), count: counts?.exact },
      { token: "forms", label: t("search.matchForms"), count: counts?.forms },
      { token: "similar", label: t("search.matchSimilar"), count: counts?.similar },
    ];
  });

  function onInput(e: Event): void {
    s.setSearch((e.currentTarget as HTMLInputElement).value);
  }

  function onKey(e: KeyboardEvent): void {
    if (e.key !== "Escape") return;
    e.stopPropagation();
    if (s.searchDraft) s.setSearch("");
    else close();
  }

  function pick(token: string): void {
    s.searchScope = token;
    rangeOpen = false;
  }

  function pickMatch(token: string): void {
    s.searchMatch = token;
  }

  function onLink(uri: string, ev: MouseEvent): void {
    void dispatchLink(s, uri, ev);
    s.screen = "read";
  }

  function close(): void {
    s.clearSearch();
    s.screen = "read";
  }
</script>

<div class="screen">
  <ScreenBar title={t("search.title")} onBack={close} onMenu={() => (s.menuOpen = true)} />

  <div class="body">
    <input
      class="field"
      type="search"
      bind:this={field}
      value={s.searchDraft}
      oninput={onInput}
      onkeydown={onKey}
      placeholder={t("search.placeholder")}
      aria-label={t("common.search")}
    />

    <div class="chips" role="group" aria-label={t("search.scopeLabel")}>
      {#each chips as c (c.token)}
        <button class="chip" class:on={s.searchScope === c.token} onclick={() => pick(c.token)}>{c.label}</button>
      {/each}
      <button class="chip range" class:on={rangeOpen} onclick={openRange} aria-expanded={rangeOpen}>
        {t("search.scopeRange")}
      </button>
    </div>

    <div class="chips match" role="group" aria-label={t("search.matchLabel")}>
      {#each matchChips as c (c.token)}
        <button class="chip" class:on={s.searchMatch === c.token} onclick={() => pickMatch(c.token)}>
          {c.label}{#if c.count !== undefined}<span class="count">{c.count.toLocaleString()}</span>{/if}
        </button>
      {/each}
    </div>

    {#if rangeOpen}
      <div class="range-panel">
        <div class="presets">
          {#each presets as p (p.label)}
            <button class="preset" onclick={() => pick(p.token)} title={p.range}>
              <span class="preset-name">{p.label}</span>
              <span class="preset-range">{p.range}</span>
            </button>
          {/each}
        </div>

        <div class="ends">
          <label class="end">
            <span class="end-label">{t("search.rangeFrom")}</span>
            <select bind:value={fromBook} onchange={() => (fromChapter = 1)}>
              {#each books as b (b.id)}<option value={b.id}>{b.name}</option>{/each}
            </select>
            <select bind:value={fromChapter}>
              {#each Array.from({ length: s.chapterCount(fromBook) || 1 }, (_, i) => i + 1) as n (n)}
                <option value={n}>{n}</option>
              {/each}
            </select>
          </label>
          <label class="end">
            <span class="end-label">{t("search.rangeTo")}</span>
            <select bind:value={toBook} onchange={() => (toChapter = s.chapterCount(toBook) || 1)}>
              {#each books as b (b.id)}<option value={b.id}>{b.name}</option>{/each}
            </select>
            <select bind:value={toChapter}>
              {#each Array.from({ length: s.chapterCount(toBook) || 1 }, (_, i) => i + 1) as n (n)}
                <option value={n}>{n}</option>
              {/each}
            </select>
          </label>
          <button class="apply" onclick={applyRange}>{t("search.rangeApply")}</button>
        </div>
      </div>
    {/if}

    <div class="results" data-surface="search results">
      {#if blocks}
        <BlockList {blocks} {onLink} />
      {:else if s.searchQuery.trim()}
        <p class="hint">{t("search.searching")}</p>
      {:else}
        <p class="hint">{t("search.hint")}</p>
      {/if}
    </div>
  </div>
</div>

<style>
  .screen {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    background: var(--paper, #fcf9f4);
  }
  .body {
    display: flex;
    flex-direction: column;
    min-height: 0;
    flex: 1;
    padding: 12px 14px 0;
    width: 100%;
    max-width: 720px;
    margin: 0 auto;
  }
  .field {
    width: 100%;
    box-sizing: border-box;
    font-size: calc(17px * var(--uiScale, 1));
    font-family: inherit;
    padding: 10px 12px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 8px;
    background: var(--popupPaper, #f2eee6);
    color: var(--ink, #211f1a);
  }
  .field:focus {
    outline: 2px solid var(--gold, #9e7d38);
    outline-offset: -1px;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 10px 0 8px;
  }
  .chip {
    font-size: calc(13px * var(--uiScale, 1));
    padding: 6px 12px;
    border-radius: 999px;
    border: 1px solid var(--rule, #d8cba8);
    color: var(--faded, #6c665d);
    background: transparent;
  }
  .chip:hover {
    background: color-mix(in srgb, var(--gold, #9e7d38) 10%, transparent);
  }
  .chip.on {
    color: var(--paper, #fcf9f4);
    background: var(--gold, #9e7d38);
    border-color: var(--gold, #9e7d38);
  }
  .chips.match {
    padding-top: 0;
  }
  .chip .count {
    margin-left: 6px;
    font-variant-numeric: tabular-nums;
    opacity: 0.8;
  }
  .range-panel {
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 10px;
    background: var(--popupPaper, #f2eee6);
    padding: 10px;
    margin-bottom: 10px;
  }
  .presets {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding-bottom: 10px;
    margin-bottom: 10px;
    border-bottom: 1px solid var(--rule, #d8cba8);
  }
  .preset {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 1px;
    padding: 6px 10px;
    border-radius: 8px;
    border: 1px solid var(--rule, #d8cba8);
    text-align: start;
  }
  .preset:hover {
    background: color-mix(in srgb, var(--gold, #9e7d38) 12%, transparent);
  }
  .preset-name {
    font-size: calc(13px * var(--uiScale, 1));
    color: var(--ink, #211f1a);
  }
  .preset-range {
    font-size: calc(11px * var(--uiScale, 1));
    color: var(--faded, #6c665d);
  }
  .ends {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 8px;
  }
  .end {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .end-label {
    font-size: calc(12px * var(--uiScale, 1));
    color: var(--faded, #6c665d);
    min-width: 3.2em;
  }
  .end select {
    font-family: inherit;
    font-size: calc(13px * var(--uiScale, 1));
    padding: 6px 8px;
    border-radius: 6px;
    border: 1px solid var(--rule, #d8cba8);
    background: var(--paper, #fcf9f4);
    color: var(--ink, #211f1a);
  }
  .apply {
    margin-inline-start: auto;
    padding: 8px 16px;
    border-radius: 8px;
    background: var(--gold, #9e7d38);
    color: var(--paper, #fcf9f4);
    font-size: calc(13px * var(--uiScale, 1));
  }
  .results {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding-bottom: 24px;
  }
  .hint {
    color: var(--faded, #6c665d);
    font-size: calc(14px * var(--uiScale, 1));
    padding: 8px 2px;
  }
</style>
