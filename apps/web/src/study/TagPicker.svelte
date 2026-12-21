<script lang="ts">
  import type * as W from "../engine/wire.generated";
  import { getSession } from "../state/session.svelte";
  import { modal } from "../lib/modal";
  import { keyboardInset } from "../lib/keyboardInset";
  import { nowStamp } from "../engine/StudyEngine";
  import { refDisplay } from "../reader/refname";
  import { t } from "../lib/i18n.svelte";
  import { recentTags, removeVerseFromTag } from "./tagActions";

  const s = getSession();

  const shown = $derived(s.tagPickFor ? refDisplay(s, s.tagPickFor) : "");

  const tags = $derived.by(() => {
    void s.studyEpoch;
    if (!s.tagPickFor) return [];
    const all = s.q("tags")?.tags ?? [];
    return [...all].sort((a, b) => a.name.toLowerCase().localeCompare(b.name.toLowerCase()));
  });

  let newName = $state("");
  const typed = $derived(newName.trim().toLocaleLowerCase());
  const matching = $derived(typed ? tags.filter((x) => String(x.name).toLocaleLowerCase().includes(typed)) : tags);
  const exact = $derived(typed ? (tags.find((x) => String(x.name).toLocaleLowerCase() === typed) ?? null) : null);
  const RECENT = 8;
  const RECENT_FROM = 9;
  const recent = $derived(!typed && tags.length >= RECENT_FROM ? recentTags(tags).slice(0, RECENT) : []);

  const groups = $derived.by((): { label: string | null; tags: W.WireTag[] }[] => {
    if (!tags.some((x) => x.category)) return [{ label: null, tags: matching }];
    const by = new Map<string, W.WireTag[]>();
    for (const tg of matching) {
      const k = String(tg.category ?? "");
      if (!by.has(k)) by.set(k, []);
      by.get(k)!.push(tg);
    }
    const labels = [...by.keys()].filter(Boolean).sort((a, b) => a.toLowerCase().localeCompare(b.toLowerCase()));
    const out = labels.map((l) => ({ label: l, tags: by.get(l)! }));
    if (by.has("")) out.push({ label: t("tags.uncategorized"), tags: by.get("")! });
    return out;
  });

  const carried = $derived.by((): Set<string> => {
    const ref = s.tagPickFor;
    const out = new Set<string>();
    if (!ref) return out;
    for (const tg of tags) {
      if ((tg.members ?? []).some((m) => m.kind === "verse" && m.verse === ref)) out.add(tg.name);
    }
    return out;
  });

  function close(): void {
    s.tagPickFor = null;
    newName = "";
  }
  function pick(name: string): void {
    const ref = s.tagPickFor!;
    const said = shown;
    void s.author("tagAdd", name, "verse", ref, null, nowStamp()).then((err) =>
      s.showToast(err ?? t("tag.tagged", { passage: said, tag: name })),
    );
    close();
  }

  async function untag(name: string): Promise<void> {
    const ref = s.tagPickFor!;
    await removeVerseFromTag(s, name, ref);
  }
  const toggle = (name: string): void => (carried.has(name) ? void untag(name) : pick(name));
  function submit(): void {
    const name = newName.trim();
    if (!name) return;
    if (exact && carried.has(exact.name)) {
      close();
      return;
    }
    pick(exact ? exact.name : name);
  }
</script>

{#if s.tagPickFor}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="backdrop" onclick={close}></div>
  <div
    class="sheet"
    role="dialog"
    aria-modal="true"
    aria-label={t("tag.title")}
    data-surface="tag picker"
    use:modal={{ close }}
    use:keyboardInset
  >
    <h2>{t("tag.heading", { passage: shown })}</h2>
    <form
      class="new"
      onsubmit={(e) => {
        e.preventDefault();
        submit();
      }}
    >
      <input placeholder={t("tag.find")} aria-label={t("tag.find")} bind:value={newName} />
      <button type="submit" disabled={!newName.trim()} aria-label={t("tag.addVerb")} title={t("tag.addVerb")}>{t("tag.add")}</button>
    </form>
    {#if recent.length > 0}
      <div class="recent" data-surface="tag recent" role="group" aria-label={t("tag.recent")}>
        {#each recent as tg (tg.name)}
          <button class="chip" class:on={carried.has(tg.name)} aria-pressed={carried.has(tg.name)} onclick={() => toggle(tg.name)}>
            {tg.name}
          </button>
        {/each}
      </div>
    {/if}
    <div class="list">
      {#each groups as g (g.label ?? "")}
        {#if g.label !== null}
          <div class="ghead">{g.label}</div>
        {/if}
        {#each g.tags as tg (tg.name)}
          <div class="row">
            <button class="tag" class:on={carried.has(tg.name)} aria-pressed={carried.has(tg.name)} onclick={() => toggle(tg.name)}>
              <span class="check" aria-hidden="true">{carried.has(tg.name) ? "✓" : ""}</span>
              {tg.name}
              <span class="count">{tg.members?.length ?? 0}</span>
            </button>
          </div>
        {/each}
      {/each}
      {#if tags.length === 0}
        <p class="empty">{t("tag.empty")}</p>
      {:else if typed && !exact}
        <button class="tag create" data-surface="tag create" onclick={submit}>
          <span class="check" aria-hidden="true">＋</span>
          {t("tag.create", { tag: newName.trim() })}
        </button>
      {/if}
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(20, 16, 8, 0.35);
    z-index: 44;
  }
  .sheet {
    position: fixed;
    z-index: 45;
    left: 50%;
    top: 24vh;
    transform: translateX(-50%);
    width: min(380px, 92vw);
    max-height: 60vh;
    display: flex;
    flex-direction: column;
    background: var(--popupPaper, #f2eee6);
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 10px;
    padding: 14px;
    box-shadow: 0 12px 48px rgba(0, 0, 0, 0.25);
  }
  @media (max-width: 900px) {
    .sheet {
      --gap: var(--bottomNavH, 0px);
      top: var(--vvTop, 0px);
      bottom: auto;
      max-height: min(60vh, calc(var(--vvH, 100dvh) - var(--gap) - 8px));
      left: 0;
      transform: translateY(calc(var(--vvH, 100dvh) - var(--gap) - 100%));
      transition: transform 0.18s ease-out;
      width: 100%;
      border-radius: 14px 14px 0 0;
    }
  }
  @media (max-width: 900px) {
    .sheet:global([data-kb]) {
      --gap: 0px;
      max-height: min(calc(var(--vvH, 100dvh) - 8px), max(220px, calc(var(--vvH, 100dvh) * 0.6)));
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .sheet {
      transition: none;
    }
  }
  h2 {
    font-size: calc(15px * var(--uiScale, 1));
    font-weight: 600;
    margin-bottom: 10px;
  }
  .list {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .tag {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    text-align: start;
    padding: 6px 8px;
    border-radius: 6px;
  }
  .tag:hover {
    background: color-mix(in srgb, var(--gold, #9e7d38) 12%, transparent);
  }
  .tag.on {
    color: var(--gold, #9e7d38);
    font-weight: 600;
  }
  .check {
    display: inline-block;
    width: 1.1em;
    text-align: center;
  }
  .create {
    flex: none;
    color: var(--gold, #9e7d38);
  }
  .recent {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 8px;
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
    font-weight: 600;
  }
  .count {
    margin-inline-start: auto;
    font-size: calc(12px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .empty {
    color: var(--faded, #8a8276);
    font-size: calc(13.5px * var(--uiScale, 1));
    padding: 6px 8px;
  }
  .new {
    display: flex;
    gap: 8px;
    margin-bottom: 10px;
  }
  .new input {
    flex: 1;
    background: var(--paper, #fcf9f4);
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 6px;
    padding: 5px 8px;
  }
  .new button {
    padding: 5px 12px;
    border: 1px solid var(--gold, #9e7d38);
    color: var(--gold, #9e7d38);
    border-radius: 6px;
  }
  .new button:disabled {
    opacity: 0.4;
  }
  .ghead {
    font-size: calc(12.5px * var(--uiScale, 1));
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--faded, #8a8276);
    margin: 8px 2px 0;
  }
</style>
