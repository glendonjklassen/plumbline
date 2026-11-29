<script lang="ts">
  // Set the date a chapter was last read — the by-hand entry for reading done in
  // a paper Bible. The Android twin is MarkReadDialog in ui/VerseActions.kt.
  //
  // A native <input type="date"> rather than a hand-built calendar: it is the
  // control every phone and desktop already knows how to show, it is keyboard
  // and screen-reader accessible for free, and `max` closes off the future
  // (nobody read anything tomorrow). Shortcuts cover the answers people actually
  // give — "today", "yesterday", "last week" — so the common case is one tap.
  //
  // Clearing lives here too, because this dialog is the only way back out of a
  // date set by mistake.
  import { getSession } from "../state/session.svelte";
  import { modal } from "../lib/modal";
  import { localDay } from "../engine/StudyEngine";
  import { t } from "../lib/i18n.svelte";

  const s = getSession();

  const target = $derived(s.markReadFor);
  // The reader's own day, and the days before it counted on their calendar:
  // the UTC date is tomorrow all evening west of Greenwich.
  const today = localDay();
  let date = $state(today);

  $effect(() => {
    if (target) date = today;
  });

  const label = $derived(target ? `${s.bookName(target.book)} ${target.chapter}` : "");

  function close(): void {
    s.markReadFor = null;
  }

  function daysAgo(n: number): string {
    const d = new Date();
    d.setDate(d.getDate() - n);
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  }

  async function set(when: string): Promise<void> {
    // `at`, not `t`: the catalogue lookup is called `t` and this shadowed it.
    const at = target;
    close();
    if (!at) return;
    const err = await s.author("readingMarkRead", at.book, at.chapter, when);
    s.showToast(err ?? t("markRead.marked", { when }));
  }

  async function clear(): Promise<void> {
    const at = target;
    if (!at) return;
    const ok = await s.askConfirm(
      t("markRead.clearAsk", { chapter: label }),
      t("markRead.clearBody"),
      t("markRead.clear"),
    );
    if (!ok) return;
    close();
    const err = await s.author("readingForget", at.book, at.chapter);
    s.showToast(err ?? t("markRead.cleared"));
  }
</script>

{#if target}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="backdrop" onclick={close}></div>
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-label={t("markRead.title")}
    data-surface="mark read"
    use:modal={{ close }}
  >
    <h2>{t("markRead.question", { chapter: label })}</h2>
    <p class="sub">{t("markRead.sub")}</p>
    <div class="quick">
      <button onclick={() => set(daysAgo(0))}>{t("markRead.today")}</button>
      <button onclick={() => set(daysAgo(1))}>{t("markRead.yesterday")}</button>
      <button onclick={() => set(daysAgo(7))}>{t("markRead.lastWeek")}</button>
    </div>
    <label class="pick">
      <span>{t("markRead.orPickDate")}</span>
      <input type="date" bind:value={date} max={today} />
    </label>
    <div class="row">
      <button class="clear" onclick={clear}>{t("markRead.clear")}</button>
      <span class="spacer"></span>
      <button onclick={close}>{t("common.cancel")}</button>
      <button class="primary" onclick={() => set(date)}>{t("markRead.set")}</button>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(20, 16, 8, 0.35);
    z-index: 46;
  }
  .dialog {
    position: fixed;
    z-index: 47;
    top: 14vh;
    left: 50%;
    transform: translateX(-50%);
    width: min(420px, 94vw);
    /* Auto height, but never past the destination bar — the Set/Clear/Cancel row
       lives at the bottom and has to stay tappable. */
    max-height: calc(86vh - var(--bottomNavH, 0px));
    overflow-y: auto;
    padding: 18px 20px 14px;
    background: var(--popupPaper, #f2eee6);
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 12px;
    box-shadow: 0 14px 56px rgba(0, 0, 0, 0.3);
  }
  h2 {
    font-size: calc(18px * var(--uiScale, 1));
    font-weight: 600;
    color: var(--ink, #211f1a);
    margin: 0 0 6px;
  }
  .sub {
    font-size: calc(14px * var(--uiScale, 1));
    line-height: 1.45;
    color: var(--faded, #8a8276);
    margin: 0 0 14px;
  }
  .quick {
    display: flex;
    gap: 8px;
    margin-bottom: 14px;
    flex-wrap: wrap;
  }
  .quick button {
    padding: 8px 14px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 999px;
    background: var(--paper, #fcf9f4);
    color: var(--gold, #9e7d38);
    font-size: calc(14px * var(--uiScale, 1));
  }
  .quick button:hover {
    border-color: var(--gold, #9e7d38);
  }
  .pick {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    font-size: calc(14px * var(--uiScale, 1));
    color: var(--ink, #211f1a);
    padding-bottom: 14px;
    border-bottom: 1px solid var(--rule, #d8cba8);
  }
  .pick input {
    padding: 7px 10px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 7px;
    background: var(--paper, #fcf9f4);
    color: var(--ink, #211f1a);
    font-size: calc(14px * var(--uiScale, 1));
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-top: 12px;
  }
  .spacer {
    flex: 1;
  }
  .row button {
    padding: 8px 14px;
    border-radius: 7px;
    font-size: calc(14px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .row .clear {
    color: var(--tierResearch, #b04a3a);
  }
  .row .primary {
    border: 1px solid var(--gold, #9e7d38);
    color: var(--gold, #9e7d38);
    font-weight: 600;
  }
</style>
