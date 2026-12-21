<script lang="ts">
  import { t } from "./i18n.svelte";

  interface Props {
    title: string;
    onBack: () => void;
    backLabel?: string;
    actions?: import("svelte").Snippet;
    onMenu?: () => void;
    top?: boolean;
  }
  const { title, onBack, backLabel, actions, onMenu, top = false }: Props = $props();
</script>

<div class="bar" class:top>
  <button class="back" onclick={onBack} aria-label={backLabel ?? t("bar.backToReading")}>‹</button>
  <h2>{title}</h2>
  <span class="spacer"></span>
  {#if actions}{@render actions()}{/if}
  {#if onMenu}
    <button class="menu" onclick={onMenu} aria-label={t("common.menu")}>≡</button>
  {/if}
</div>

<style>
  @media (min-width: 701px) {
    .bar.top {
      display: none;
    }
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 10px 14px;
    padding-top: calc(10px + var(--screenBarTop, 0px));
    min-height: 52px;
    background: var(--paneNavBg, #efeae1);
    border-bottom: 1px solid var(--rule, #d8cba8);
    flex-wrap: wrap;
  }
  .back {
    font-size: calc(22px * var(--uiScale, 1));
    line-height: 1;
    padding: 8px 14px;
    border-radius: 6px;
    color: var(--gold, #9e7d38);
  }
  .back:hover {
    background: color-mix(in srgb, var(--gold, #9e7d38) 14%, transparent);
  }
  .menu {
    font-size: calc(20px * var(--uiScale, 1));
    line-height: 1;
    padding: 8px 12px;
    border-radius: 6px;
    color: var(--gold, #9e7d38);
  }
  .menu:hover {
    background: color-mix(in srgb, var(--gold, #9e7d38) 14%, transparent);
  }
  @media (min-width: 701px) {
    .menu {
      display: none;
    }
  }
  h2 {
    margin: 0;
    font-size: calc(18px * var(--uiScale, 1));
    font-weight: 600;
    color: var(--ink, #211f1a);
  }
  .spacer {
    flex: 1;
  }
</style>
