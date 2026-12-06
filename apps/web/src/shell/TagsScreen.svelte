<script lang="ts">
  // TAGS — a page of its own under Study.
  //
  // BROWSING IS THE PAGE (maintainer, 2026-08-24): the tags themselves render
  // right here, and tapping one opens its detail card.
  //
  // What can be done to a tag starts FROM the tag (maintainer, 2026-12-06):
  // each row has a menu — rename, category, merge, delete. It was three buttons
  // after the list, each of which first asked which tag in a second list. The
  // list can be searched, and sorted by name (under the category headings),
  // by the most verses, or by the most recently used (both flat: a heading
  // every few rows is in the way of a ranking).
  import { getSession } from "../state/session.svelte";
  import ScreenBar from "../lib/ScreenBar.svelte";
  import { plural, t } from "../lib/i18n.svelte";
  import { categorizeTag, deleteTag, mergeTag, recentTags, renameTag } from "../study/tagActions";

  const s = getSession();

  const tagObjs = $derived((s.q("tags")?.tags ?? []) as any[]);
  const tags = $derived(tagObjs.map((x) => String(x.name)));

  type Row = { name: string; members: number; category: string; index: number };
  type Sort = "name" | "size" | "recent";
  const SORTS: { id: Sort; key: string }[] = [
    { id: "name", key: "tags.sortName" },
    { id: "size", key: "tags.sortSize" },
    { id: "recent", key: "tags.sortRecent" },
  ];
  // The sort last chosen, kept on this device: a per-viewer convenience, so a
  // failure to store it is harmless.
  const SORT_KEY = "plumbline:tagSort";
  function readSort(): Sort {
    try {
      const v = localStorage.getItem(SORT_KEY);
      return v === "size" || v === "recent" ? v : "name";
    } catch {
      return "name";
    }
  }
  let sort = $state<Sort>(readSort());
  function pickSort(id: Sort): void {
    sort = id;
    try {
      localStorage.setItem(SORT_KEY, id);
    } catch {
      /* per-viewer convenience only */
    }
  }
  let find = $state("");
  /** A find box and a sort earn their place once the list is longer than a glance. */
  const TOOLS_FROM = 9;

  /** `index` is the tag's position in the wire's own order — the ordinal
   *  `{kind:"tag"}` aims at — so no sort, search or grouping can re-aim a tap. */
  const rows = $derived.by((): Row[] => {
    const typed = find.trim().toLocaleLowerCase();
    const all = tagObjs.map((x, index) => ({ tag: x, index }));
    const kept = typed ? all.filter((r) => String(r.tag.name).toLocaleLowerCase().includes(typed)) : all;
    const order =
      sort === "recent"
        ? recentTags(kept.map((r) => ({ ...r.tag, index: r.index }))).map((x: any) => ({ tag: x, index: x.index as number }))
        : sort === "size"
          ? [...kept].sort((a, b) => (b.tag.members?.length ?? 0) - (a.tag.members?.length ?? 0))
          : kept;
    return order.map((r) => ({
      name: String(r.tag.name),
      members: ((r.tag.members ?? []) as any[]).length,
      category: String(r.tag.category ?? "").trim(),
      index: r.index,
    }));
  });

  /** By name, the list is grouped exactly the way the core groups the library
   *  panel (`panel::tags_list`): headings the moment ANY tag has a category,
   *  dead flat until then; categories alphabetical; the uncategorized bring up
   *  the rear under "No category". Any other sort is one flat list. */
  const grouped = $derived.by(() => {
    if (sort !== "name" || !tagObjs.some((x) => String(x.category ?? "").trim())) return [{ heading: null as string | null, rows }];
    const cats = [...new Set(rows.map((r) => r.category).filter(Boolean))].sort((a, b) =>
      a.toLowerCase().localeCompare(b.toLowerCase()),
    );
    const groups = cats.map((c) => ({ heading: c as string | null, rows: rows.filter((r) => r.category === c) }));
    const un = rows.filter((r) => !r.category);
    if (un.length) groups.push({ heading: t("tags.uncategorized"), rows: un });
    return groups;
  });

  const close = (): void => {
    s.screen = "explore";
  };

  /** A tag's menu: what can be done to it, as a list to tap. Merge needs a
   *  second tag to merge INTO, so it is not offered to the only one. */
  async function more(name: string): Promise<void> {
    const acts: { label: string; go: () => unknown }[] = [
      { label: t("tags.actRename"), go: () => renameTag(s, name) },
      { label: t("tags.actCategory"), go: () => categorizeTag(s, name, tagObjs) },
      ...(tags.length > 1 ? [{ label: t("tags.actMerge"), go: () => mergeTag(s, name, tags) }] : []),
      { label: t("tag.deleteVerb"), go: () => deleteTag(s, name) },
    ];
    const picked = await s.askPick(name, acts.map((a) => a.label));
    await acts.find((a) => a.label === picked)?.go();
  }
</script>

<section class="screen" aria-label={t("explore.tags")}>
  <ScreenBar title={t("explore.tags")} onBack={close} backLabel={t("nav.study")} onMenu={() => (s.menuOpen = true)} />
  <div class="content">
    <p class="lede">{t("explore.tags.desc")}</p>
    {#if tagObjs.length === 0}
      <p class="empty">{t("tags.empty")}</p>
    {:else}
      {#if tagObjs.length >= TOOLS_FROM}
        <input
          class="find"
          type="search"
          data-surface="tags-find"
          placeholder={t("tags.find")}
          aria-label={t("tags.find")}
          bind:value={find}
        />
        <div class="sorts" role="group" aria-label={t("tags.sort")} data-surface="tags-sort">
          {#each SORTS as o (o.id)}
            <button class="chip" class:on={sort === o.id} aria-pressed={sort === o.id} data-sort={o.id} onclick={() => pickSort(o.id)}>
              {t(o.key)}
            </button>
          {/each}
        </div>
      {/if}
      {#if rows.length === 0}
        <p class="empty">{t("tags.noMatch")}</p>
      {/if}
      <div class="list">
        {#each grouped as g (g.heading ?? "")}
          {#if g.heading !== null}
            <p class="ghead">{g.heading}</p>
          {/if}
          {#each g.rows as r (r.index)}
            <div class="trow" data-tag={r.name}>
              <button class="tag-row" onclick={() => (s.panel = { kind: "tag", index: r.index })}>
                <span class="tname">{r.name}</span>
                <span class="tcount">{plural("panel.members.one", "panel.members.other", r.members)}</span>
              </button>
              <button class="more" aria-label={t("tags.more", { name: r.name })} title={t("tags.more", { name: r.name })} onclick={() => void more(r.name)}>⋯</button>
            </div>
          {/each}
        {/each}
      </div>
    {/if}
  </div>
</section>

<style>
  .screen {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--paper, #fcf9f4);
  }
  .content {
    flex: 1;
    overflow-y: auto;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .lede {
    margin: 0;
    font-size: calc(14.5px * var(--uiScale, 1));
    line-height: 1.45;
    color: var(--faded, #8a8276);
  }
  .empty {
    margin: 0;
    font-size: calc(14.5px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .list {
    display: flex;
    flex-direction: column;
    align-content: start;
  }
  .ghead {
    margin: 10px 0 2px;
    font-size: calc(12px * var(--uiScale, 1));
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--sectionGold, #a0894a);
  }
  .trow {
    display: flex;
    align-items: center;
    border-bottom: 1px solid var(--rule, #d8cba8);
  }
  .tag-row {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: baseline;
    gap: 10px;
    text-align: start;
    padding: 10px 6px;
    border: none;
    background: none;
  }
  .more {
    padding: 6px 12px;
    color: var(--faded, #8a8276);
    font-size: calc(18px * var(--uiScale, 1));
    border-radius: 6px;
  }
  .more:hover {
    color: var(--gold, #9e7d38);
  }
  .find {
    padding: 7px 10px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 7px;
    background: var(--paper, #fcf9f4);
    color: var(--ink, #211f1a);
    font-size: calc(14px * var(--uiScale, 1));
  }
  .sorts {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chip {
    padding: 4px 11px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 999px;
    font-size: calc(13px * var(--uiScale, 1));
  }
  .chip.on {
    border-color: var(--gold, #9e7d38);
    color: var(--gold, #9e7d38);
  }
  .tag-row:hover .tname {
    text-decoration: underline;
  }
  .tname {
    font-size: calc(16px * var(--uiScale, 1));
    color: var(--gold, #9e7d38);
    font-weight: 600;
  }
  .tcount {
    font-size: calc(12.5px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
</style>
