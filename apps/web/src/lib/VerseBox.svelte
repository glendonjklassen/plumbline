<script lang="ts">
  import { getSession } from "../state/session.svelte";
  import { t } from "./i18n.svelte";

  interface Props {
    id: string;
    label: string;
    action: string;
    onverse: (refKey: string, display: string) => void | Promise<void>;
  }
  let { id, label, action, onverse }: Props = $props();

  const s = getSession();
  let typed = $state("");
  let missed = $state(false);

  async function submit(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    const text = typed.trim();
    if (!text) return;
    const hit = await s.rpc.callIn(s.panes[s.activePane]?.lang ?? "", "search", text);
    if (hit?.kind !== "goto" || hit.verse == null) {
      missed = true;
      return;
    }
    typed = "";
    await onverse(`${hit.book} ${hit.chapter}:${hit.verse}`, hit.display);
  }
</script>

<form class="verse-box" data-surface={id} onsubmit={submit}>
  <label for={id}>{label}</label>
  <div class="row">
    <input
      {id}
      type="text"
      enterkeyhint="done"
      autocomplete="off"
      placeholder={t("memorize.addExample")}
      bind:value={typed}
      oninput={() => (missed = false)}
    />
    <button type="submit" disabled={!typed.trim()}>{action}</button>
  </div>
  {#if missed}<p class="missed" role="status">{t("memorize.addNone")}</p>{/if}
</form>

<style>
  .verse-box {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-bottom: 14px;
  }
  label {
    font-size: calc(14px * var(--uiScale, 1));
    font-weight: 600;
    color: var(--ink, #211f1a);
  }
  .row {
    display: flex;
    gap: 8px;
  }
  input {
    flex: 1 1 auto;
    min-width: 0;
    padding: 10px 12px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 7px;
    background: var(--paper, #fcf9f4);
    color: var(--ink, #211f1a);
    font-size: calc(16px * var(--uiScale, 1));
  }
  button {
    flex: 0 0 auto;
    padding: 10px 18px;
    border: 1px solid var(--gold, #9e7d38);
    border-radius: 7px;
    background: var(--gold, #9e7d38);
    color: #fff;
    font-size: calc(15px * var(--uiScale, 1));
  }
  button:disabled {
    opacity: 0.45;
  }
  .missed {
    margin: 0;
    color: var(--faded, #8a8276);
    font-size: calc(14px * var(--uiScale, 1));
  }
</style>
