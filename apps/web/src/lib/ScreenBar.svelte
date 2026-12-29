<script lang="ts">
  import { t } from "./i18n.svelte";
  import { getSession } from "../state/session.svelte";

  interface Props {
    title: string;
    onBack: () => void;
    backLabel?: string;
    actions?: import("svelte").Snippet;
    onMenu?: () => void;
    top?: boolean;
  }
  const { title, onBack, backLabel, actions, onMenu, top = false }: Props = $props();
  const s = getSession();
  const bare = $derived(s.topBarHidden);
</script>

<div class="bar" class:top class:bare>
  {#if !bare}
    <button class="back" onclick={onBack} aria-label={backLabel ?? t("bar.backToReading")}>‹</button>
  {/if}
  <h2>{title}</h2>
  <span class="spacer"></span>
  {#if actions}{@render actions()}{/if}
  {#if bare}
    <button class="back shut" onclick={onBack} aria-label={backLabel ?? t("bar.backToReading")}>✕</button>
  {:else if onMenu}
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
    flex: none;
    align-items: center;
    gap: 6px;
    padding: 10px 14px;
    padding-top: calc(10px + var(--screenBarTop, 0px));
    min-height: 52px;
    background: var(--paneNavBg, #efeae1);
    border-bottom: 1px solid var(--rule, #d8cba8);
    flex-wrap: wrap;
  }
  .bar.bare {
    display: flex;
    min-height: 0;
    padding: 4px 8px 0 16px;
    padding-top: calc(4px + var(--screenBarTop, 0px));
    background: var(--paper, #fcf9f4);
    border-bottom: none;
  }
  .bar.bare h2 {
    font-size: calc(14px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }
  .bar.bare .shut {
    font-size: calc(16px * var(--uiScale, 1));
    padding: 10px 12px;
    color: var(--faded, #8a8276);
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
