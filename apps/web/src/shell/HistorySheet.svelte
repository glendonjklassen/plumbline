<script lang="ts">
  import { dayLabel, daysBetween } from "../lib/day";
  import { getSession } from "../state/session.svelte";
  import { modal } from "../lib/modal";
  import { historySpans, spanLabel } from "./historySpans";
  import { SEATING_ICONS, SEATING_LABEL_KEY } from "./seatingIcons";
  import { t } from "../lib/i18n.svelte";
  import { localDay } from "../engine/StudyEngine";

  const s = getSession();
  const history = $derived((s.config.history ?? []) as { book: string; chapter: number; slot?: string; day?: string }[]);

  function when(day: string): string {
    const today = localDay();
    const ago = daysBetween(day, today);
    if (ago === null) return "";
    if (ago === 0) return t("markRead.today");
    if (ago === 1) return t("markRead.yesterday");
    return dayLabel(day, day.slice(0, 4) !== today.slice(0, 4));
  }
  const seating = $derived(s.slot && SEATING_LABEL_KEY[s.slot] ? s.slot : null);
  const SEATING_LINES = 4;
  const seatSpans = $derived(
    seating ? historySpans(history.filter((h) => h.slot === seating)).slice(0, SEATING_LINES) : [],
  );
  const spans = $derived(historySpans(seating ? history.filter((h) => h.slot !== seating) : history));

  function open(book: string, chapter: number): void {
    s.showHistory = false;
    s.navigate(s.activePane, book, chapter);
  }
</script>

{#if s.showHistory}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="backdrop" onclick={() => (s.showHistory = false)}></div>
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-label={t("history.title")}
    data-surface="history"
    use:modal={{ close: () => (s.showHistory = false) }}
  >
    <h2>{t("history.title")}</h2>
    {#if history.length === 0}
      <p class="empty">{t("history.empty")}</p>
    {/if}
    {#if seating && seatSpans.length > 0}
      <h3>{t(SEATING_LABEL_KEY[seating])}</h3>
      <div class="list" data-list="seating">
        {#each seatSpans as sp, i (i)}
          <button onclick={() => open(sp.book, sp.open)}>
            <span>{spanLabel(sp, (b) => s.bookName(b))}</span>
            {#if sp.day}<span class="when">{when(sp.day)}</span>{/if}
          </button>
        {/each}
      </div>
      {#if spans.length > 0}<h3>{t("history.other")}</h3>{/if}
    {/if}
    <div class="list" data-list="recent">
      {#each spans as sp, i (i)}
        <button onclick={() => open(sp.book, sp.open)}>
          <span>{spanLabel(sp, (b) => s.bookName(b))}</span>
          {#if sp.day}<span class="when">{when(sp.day)}</span>{/if}
          {#if sp.slot && SEATING_ICONS[sp.slot]}
            <svg
              class="seat"
              viewBox="0 0 24 24"
              role="img"
              aria-label={t(SEATING_LABEL_KEY[sp.slot])}
              data-slot={sp.slot}
            >
              <path d={SEATING_ICONS[sp.slot]} />
            </svg>
          {/if}
        </button>
      {/each}
    </div>
  </div>
{/if}

<style>
  h3 {
    margin: 8px 0 2px;
    font-size: calc(12px * var(--uiScale, 1));
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--section, #776537);
  }
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(20, 16, 8, 0.35);
    z-index: 38;
  }
  .dialog {
    position: fixed;
    z-index: 39;
    top: 20vh;
    left: 50%;
    transform: translateX(-50%);
    width: min(320px, 90vw);
    max-height: calc(60vh - var(--bottomNavH, 0px));
    overflow-y: auto;
    background: var(--popupPaper, #f2eee6);
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 10px;
    padding: 14px;
    box-shadow: 0 12px 48px rgba(0, 0, 0, 0.25);
  }
  h2 {
    font-size: calc(15px * var(--uiScale, 1));
    font-weight: 600;
    margin-bottom: 8px;
  }
  .empty {
    color: var(--faded, #8a8276);
    font-size: calc(13.5px * var(--uiScale, 1));
  }
  .list {
    display: flex;
    flex-direction: column;
  }
  .list button {
    display: flex;
    align-items: center;
    gap: 8px;
    text-align: start;
    padding: 5px 8px;
    border-radius: 5px;
  }
  .when {
    flex: none;
    margin-inline-start: auto;
    font-size: calc(12.5px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .when + .seat {
    margin-inline-start: 0;
  }
  .seat {
    flex: none;
    margin-inline-start: auto;
    width: calc(16px * var(--uiScale, 1));
    height: calc(16px * var(--uiScale, 1));
    fill: var(--gold, #9e7d38);
  }
  .list button:hover {
    background: color-mix(in srgb, var(--gold, #9e7d38) 12%, transparent);
  }
</style>
