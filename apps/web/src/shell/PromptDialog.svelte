<script lang="ts">
  import { getSession } from "../state/session.svelte";
  import { modal } from "../lib/modal";
  import { t } from "../lib/i18n.svelte";

  const s = getSession();

  let value = $state("");

  $effect(() => {
    if (s.promptReq) value = s.promptReq.initial;
  });

  function finish(v: string | null): void {
    s.promptReq?.resolve(v);
    s.promptReq = null;
  }
  function onKeydown(e: KeyboardEvent): void {
    if (e.key === "Enter" && (!s.promptReq?.multiline || e.ctrlKey)) {
      e.preventDefault();
      finish(value);
    }
  }
</script>

{#if s.promptReq}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="backdrop" onclick={() => finish(null)}></div>
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-label={s.promptReq.title}
    tabindex="-1"
    onkeydown={onKeydown}
    use:modal={{ close: () => finish(null) }}
  >
    <h2>{s.promptReq.title}</h2>
    {#if s.promptReq.multiline}
      <textarea data-modal-focus bind:value rows="5"></textarea>
      <p class="hint">{t("prompt.hint")}</p>
    {:else if s.promptReq.numeric}
      <input data-modal-focus bind:value inputmode="numeric" pattern="[0-9]*" />
    {:else}
      <input data-modal-focus bind:value />
    {/if}
    <div class="actions">
      {#if s.promptReq.deleteLabel}
        <button
          class="danger"
          onclick={() => {
            const r = s.promptReq;
            s.promptReq = null;
            r?.onDelete?.();
          }}>{s.promptReq.deleteLabel}</button
        >
      {/if}
      <button onclick={() => finish(null)}>{t("common.cancel")}</button>
      <button class="primary" onclick={() => finish(value)}>{t("common.ok")}</button>
    </div>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(20, 16, 8, 0.35);
    z-index: 50;
  }
  .dialog {
    position: fixed;
    z-index: 51;
    top: 24vh;
    left: 50%;
    transform: translateX(-50%);
    width: min(440px, 92vw);
    background: var(--popupPaper, #f2eee6);
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 10px;
    padding: 16px;
    box-shadow: 0 12px 48px rgba(0, 0, 0, 0.25);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  h2 {
    font-size: calc(15px * var(--uiScale, 1));
    font-weight: 600;
  }
  input,
  textarea {
    width: 100%;
    background: var(--paper, #fcf9f4);
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 6px;
    padding: 6px 8px;
    resize: vertical;
  }
  .hint {
    font-size: calc(11.5px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .actions button {
    padding: 5px 14px;
    border-radius: 6px;
    border: 1px solid var(--rule, #d8cba8);
  }
  .actions .danger {
    margin-right: auto;
    border-color: var(--tierResearch, #b04a3a);
    color: var(--tierResearch, #b04a3a);
    font-weight: 600;
  }
  .actions .primary {
    background: var(--gold, #9e7d38);
    color: #fff;
    border-color: var(--gold, #9e7d38);
  }
</style>
