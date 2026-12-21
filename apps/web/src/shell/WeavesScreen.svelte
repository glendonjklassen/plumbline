<script lang="ts">
  import { getSession } from "../state/session.svelte";
  import ScreenBar from "../lib/ScreenBar.svelte";
  import { t } from "../lib/i18n.svelte";

  const s = getSession();

  const weaveCount = $derived(((s.qStale("weaves")?.weaves ?? []) as any[]).length);
  const suggestedCount = $derived(((s.qStale("suggestedWeaves")?.suggested ?? []) as any[]).length);

  const close = (): void => {
    s.screen = "explore";
  };

  const actions = $derived([
    { id: "browse", go: () => (s.panel = { kind: "weaves" }), have: weaveCount, need: 0 },
    { id: "review", go: () => (s.panel = { kind: "suggested" }), have: suggestedCount, need: 1 },
  ]);
</script>

<section class="screen" aria-label={t("explore.weaves")}>
  <ScreenBar title={t("explore.weaves")} onBack={close} backLabel={t("nav.study")} onMenu={() => (s.menuOpen = true)} />
  <div class="content">
    <p class="lede">{t("explore.weaves.desc")}</p>
    <div class="grid">
      {#each actions as a (a.id)}
        <button class="ex-card" disabled={a.have < a.need} onclick={a.go}>
          <span class="ex-name">{t(`weaves.${a.id}`)}</span>
          <span class="ex-desc">
            {a.have < a.need ? t(`weaves.${a.id}.needs`) : t(`weaves.${a.id}.desc`)}
          </span>
        </button>
      {/each}
    </div>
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
  .grid {
    display: grid;
    gap: 10px;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    align-content: start;
  }
  .ex-card {
    min-height: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
    text-align: start;
    padding: 16px 18px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 10px;
    background: var(--popupPaper, #f2eee6);
  }
  .ex-card:hover:not(:disabled) {
    border-color: var(--gold, #9e7d38);
  }
  .ex-card:disabled {
    opacity: 0.55;
  }
  .ex-name {
    font-size: calc(17px * var(--uiScale, 1));
    font-weight: 600;
    color: var(--ink, #211f1a);
  }
  .ex-desc {
    font-size: calc(14.5px * var(--uiScale, 1));
    line-height: 1.4;
    color: var(--faded, #8a8276);
  }
</style>
