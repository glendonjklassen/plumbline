<script lang="ts" module>
  export { PWA_URL } from "./church";
</script>

<script lang="ts">
  import qrcode from "qrcode-generator";
  import { PWA_URL } from "./church";
  import { t } from "../lib/i18n.svelte";

  qrcode.stringToBytes = (s: string) => Array.from(new TextEncoder().encode(s));

  interface Props {
    size?: number;
    text?: string;
  }
  let { size = 148, text = PWA_URL }: Props = $props();

  const QUIET = 2;

  const modules = $derived.by(() => {
    const encode = (s: string) => {
      const q = qrcode(0, "M");
      q.addData(s);
      q.make();
      const n = q.getModuleCount();
      return Array.from({ length: n }, (_, y) => Array.from({ length: n }, (_, x) => q.isDark(y, x)));
    };
    try {
      return encode(text);
    } catch {
      return encode(PWA_URL);
    }
  });
  const n = $derived(modules.length);
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 {n + 2 * QUIET} {n + 2 * QUIET}"
  role="img"
  aria-label={t("qr.label")}
  shape-rendering="crispEdges"
>
  <rect width={n + 2 * QUIET} height={n + 2 * QUIET} fill="#ffffff" />
  {#each modules as row, y (y)}
    {#each row as dark, x (x)}
      {#if dark}
        <rect x={x + QUIET} y={y + QUIET} width="1" height="1" fill="#101010" />
      {/if}
    {/each}
  {/each}
</svg>
