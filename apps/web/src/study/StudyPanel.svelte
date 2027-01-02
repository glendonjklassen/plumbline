<script lang="ts">
  import BlockList from "./BlockList.svelte";
  import { deleteNote, dispatchLink, dragEntry } from "./links";
  import { getSession } from "../state/session.svelte";
  import { t } from "../lib/i18n.svelte";
  import VerseBox from "../lib/VerseBox.svelte";

  const s = getSession();

  const notes = $derived.by(() => {
    void s.studyEpoch;
    return s.panel?.kind === "notesBrowser" ? ((s.q("userNotes")?.notes ?? [])) : [];
  });

  const blocks = $derived.by(() => {
    void s.studyEpoch;
    const p = s.panel;
    if (!p) return null;
    switch (p.kind) {
      case "wordStudy":
        return s.qIn(p.lang, "wordStudyBlocks", p.refKey, p.tokenIndex)?.blocks;
      case "wordUsage":
        return s.qIn(
          p.lang,
          "wordUsageBlocks",
          p.word,
          p.code ?? "",
          p.refKey ?? "",
          p.tokenIndex ?? 0,
          p.scope,
          p.page,
          p.family === true,
          p.books === true,
          p.allCodes === true,
        )?.blocks;
      case "codeStudy":
        return s.qIn(p.lang, "codeStudyBlocks", p.code)?.blocks;
      case "concordance":
        return s.qIn(p.lang, "concordanceBlocks", p.code)?.blocks;
      case "threads":
        return s.q("threadsBlocks")?.blocks;
      case "thread":
        return s.q("threadBlocks", p.index, p.edit ?? false)?.blocks;
      case "tags":
        return s.q("tagsBlocks")?.blocks;
      case "tag":
        return s.q("tagBlocks", p.index)?.blocks;
      case "weaves":
        return s.q("weavesBlocks")?.blocks;
      case "suggested":
        return s.q("suggestedBlocks")?.blocks;
      case "compare":
        return s.q("compareBlocks", p.index)?.blocks;
      case "guide":
        return s.qs("guideBlocks", s.rowTokens.join(","))?.blocks;
      case "about":
        return s.q("aboutBlocks")?.blocks;
      default:
        return null;
    }
  });

  const akjvWord = $derived.by(() => {
    const p = s.panel;
    if (!s.config.akjvOverlay) return null;
    if (p?.kind === "wordStudy") return s.q("akjvToken", p.refKey, p.tokenIndex);
    if (p?.kind === "wordUsage" && p.refKey != null) return s.q("akjvToken", p.refKey, p.tokenIndex ?? 0);
    return null;
  });

  function onLink(uri: string, ev: MouseEvent): void {
    void dispatchLink(s, uri, ev);
  }

  function onDrag(from: string, to: string): void {
    void dragEntry(s, from, to);
  }

  const goUri = (refKey: string): string => `go:${refKey.replace(/ (?=\S*$)/, ":")}`;

</script>

{#if s.panel}
  <aside class="panel" data-surface="study panel">
    <div class="bar">
      <div class="grip" aria-hidden="true"></div>
      <button class="close" onclick={() => (s.panel = null)} aria-label={t("panel.close")}>✕</button>
    </div>
    <div class="content">
      {#if s.panel.kind === "notesBrowser"}
        <h2 class="nb-title">{t("panel.yourNotes", { n: notes.length })}</h2>
        <VerseBox
          id="notes-add"
          label={t("notes.addLabel")}
          action={t("notes.addButton")}
          onverse={(ref) => void dispatchLink(s, `addnote:${ref}`)}
        />
        {#if notes.length === 0}
          <p class="nb-empty">{t("panel.noNotes")}</p>
        {/if}
        {#each notes as n (n.id)}
          <div class="nb-note">
            <div class="nb-head">
              <button class="nb-ref" onclick={(e) => onLink(goUri(n.verse), e)}>
                {n.display ?? n.verse}
              </button>
              <button class="nb-edit" onclick={(e) => onLink(`editnote:${n.id}`, e)}>✎ {t("panel.edit")}</button>
              <button
                class="nb-del"
                onclick={() => void deleteNote(s, n.id, n.display ?? n.verse)}
                aria-label={t("notes.deleteVerb")}
                title={t("notes.deleteVerb")}>✕</button>
            </div>
            <p class="nb-text">{n.text}</p>
          </div>
        {/each}
      {:else}
        {#if akjvWord}
          <p class="akjv">
            <span class="akjv-now">{akjvWord.akjv}</span>
            <span class="akjv-was">{t("panel.akjvWas", { word: akjvWord.kjv })}</span>
          </p>
        {/if}
        {#if blocks?.length}
          <BlockList {blocks} {onLink} {onDrag} />
          {#if s.panel.kind === "about"}
            <p class="version">
              Plumbline <strong>{__APP_VERSION__}</strong><br />
              <span class="vsub">engine {s.engineVersion} · data {s.packVersion.slice(0, 8)} · build {__BUILD_ID__}</span>
            </p>
          {/if}
        {:else}
          <p class="loading" aria-live="polite">{t("panel.loading")}</p>
        {/if}
      {/if}
    </div>
  </aside>
{/if}

<style>
  .panel {
    display: flex;
    flex-direction: column;
    background: var(--popupPaper, #f2eee6);
    border-inline-start: 1px solid var(--rule, #d8cba8);
    width: min(calc(380px * var(--uiScale, 1)), 40vw);
    min-width: min(calc(380px * var(--uiScale, 1)), 40vw);
    font-size: calc(16px * var(--uiScale, 1));
  }
  .bar {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    padding: 4px 8px 0;
  }
  .grip {
    display: none;
  }
  .close {
    color: var(--faded, #8a8276);
    font-size: calc(15px * var(--uiScale, 1));
    padding: 2px 6px;
    border-radius: 4px;
  }
  .close:hover {
    background: color-mix(in srgb, var(--gold, #9e7d38) 14%, transparent);
  }
  .content {
    flex: 1;
    overflow-y: auto;
    padding: 4px 16px 24px;
  }
  .loading {
    color: var(--faded, #8a8276);
    text-align: center;
    padding: 22px 0;
    font-size: calc(13.5px * var(--uiScale, 1));
    animation: loadpulse 1.1s ease-in-out infinite;
  }
.version {
    margin-top: 18px;
    padding-top: 12px;
    border-top: 1px solid var(--rule, #d8cba8);
    font-size: calc(13px * var(--uiScale));
    color: var(--faded, #8a8276);
    user-select: text;
  }
  .version strong {
    color: var(--ink, #211f1a);
    font-weight: 600;
  }
  .vsub {
    font-size: calc(11.5px * var(--uiScale));
    font-variant-numeric: tabular-nums;
  }
  .akjv {
    margin-bottom: 10px;
    padding-bottom: 8px;
    border-bottom: 1px dotted var(--gold, #9e7d38);
    font-size: calc(15px * var(--uiScale));
  }
  .akjv-now {
    font-weight: 600;
  }
  .akjv-was {
    margin-inline-start: 8px;
    color: var(--faded, #8a8276);
  }
  @keyframes loadpulse {
    0%,
    100% {
      opacity: 0.35;
    }
    50% {
      opacity: 0.9;
    }
  }
  .nb-title {
    font-size: calc(17px * var(--uiScale, 1));
    font-weight: 600;
    margin: 4px 0 8px;
  }
  .nb-empty {
    color: var(--faded, #8a8276);
    font-size: calc(13.5px * var(--uiScale, 1));
  }
  .nb-note {
    border-bottom: 1px solid color-mix(in srgb, var(--rule, #d8cba8) 55%, transparent);
    padding: 6px 0;
  }
  .nb-head {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  .nb-ref {
    color: var(--gold, #9e7d38);
    font-weight: 600;
  }
  .nb-ref:hover {
    text-decoration: underline;
  }
  .nb-edit {
    font-size: calc(12px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .nb-del {
    font-size: calc(12px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
    margin-inline-start: auto;
  }
  .nb-del:hover {
    color: var(--tierResearch, #b04a3a);
  }
  .nb-text {
    font-size: calc(14.5px * var(--uiScale, 1));
    margin-top: 2px;
    white-space: pre-wrap;
  }
  @media (max-width: 700px) {
    .panel {
      position: fixed;
      left: 0;
      right: 0;
      bottom: var(--bottomNavH, 0px);
      top: auto;
      width: auto;
      min-width: 0;
      max-height: 88dvh;
      height: 62dvh;
      z-index: 20;
      border-inline-start: none;
      border-top: 1px solid var(--rule, #d8cba8);
      border-radius: 14px 14px 0 0;
      box-shadow: 0 -8px 32px rgba(0, 0, 0, 0.18);
    }
    .bar {
      justify-content: space-between;
    }
    .grip {
      display: block;
      width: 42px;
      height: 4px;
      border-radius: 2px;
      background: var(--rule, #d8cba8);
      margin: 4px auto 0;
    }
  }
</style>
