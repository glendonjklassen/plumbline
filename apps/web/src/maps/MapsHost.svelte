<script lang="ts">
  import ChordMap from "./ChordMap.svelte";
  import Constellation from "./Constellation.svelte";
  import { getSession } from "../state/session.svelte";

  const s = getSession();
</script>

{#if s.mapPopup?.kind === "chord"}
  <ChordMap />
{:else if s.mapPopup?.kind === "constellation"}
  <Constellation />
{/if}
