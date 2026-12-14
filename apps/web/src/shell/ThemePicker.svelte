<script lang="ts">
  import { FLAG_ADDED, FLAG_DIVINE, FLAG_TITLE } from "../reader/paint";
  // The theme choice, as a card per theme that is a small picture of the app
  // in that theme (maintainer, 2026-12-09: a dropdown of two dozen names says
  // nothing about what any of them looks like). One card to a row, each with:
  //   the nav strip, the theme's name on it and the passage in its muted tone
  //   the page: a psalm's superscription, then verses as the reader paints
  //     them: numbers in the accent, the divine name and the translators'
  //     added words in their own tones, one word under the search band
  //   the study panel's paper: a word and its Strong's number, the six plan
  //     colours and the reading map's three tiles
  // So each colour appears where it is used and at about the weight it has.
  // Dots of each accent at one size were tried first, and gave a rare accent
  // the weight of the body ink; plain text was tried second, and left the
  // divine name and everything off the page uncoloured.
  //
  // "System" is painted as what it resolves to on this device.
  //
  // Folded under the current theme's name: two dozen coloured cards open in
  // the middle of Settings were the loudest thing in it. The cards have no
  // border of their own, since a border in the theme's rule colour was one
  // more thing to compare against the app's.
  //
  // A radio group: the choice is still one of a set, and Settings' own
  // `setTheme` stays the only writer.
  import { getSession } from "../state/session.svelte";

  let {
    themes,
    label,
    value,
    name,
    onpick,
  }: { themes: readonly string[]; label: (token: string) => string; value: string; name: string; onpick: (token: string) => void } = $props();

  const s = getSession();
  const of = (token: string): any => s.paletteOf(token === "system" ? (s.systemDark ? "nord" : "nord-light") : token);
  // Ordered so each paper is next to the ones most like it (maintainer,
  // 2026-12-09), System first: the light themes from the lightest to the
  // darkest of them, then the dark ones the same way, and between those ends
  // a short walk through every paper in OKLab, where equal distances look
  // about equally different. Three simpler orders were tried.
  // By hue within lights and darks, the lightness jumped about; by lightness
  // alone, the hue did (yellow, then blue-grey, then tan); and always taking
  // the nearest paper next left the last few stranded across the wheel.
  function oklab(hex: string): [number, number, number] {
    const n = Number.parseInt(String(hex ?? "#000000").slice(1), 16);
    const lin = (v: number): number => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
    const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => lin(v / 255));
    const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
    const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
    const c = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
    return [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * c, 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * c, 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * c];
  }
  type Pt = { x: string; c: [number, number, number] };
  /** A short walk through `pts` from its lightest to its darkest. Not proved
   *  the shortest: the exact table over subsets was used while a run was 16
   *  papers at most, and 21 is beyond it. This starts from lightest-first and
   *  from nearest-next, improves each by reversing a stretch or moving a
   *  stretch of up to three elsewhere until neither helps, and keeps the
   *  shorter. The two ends never move. */
  function walk(pts: Pt[]): Pt[] {
    const byLight = [...pts].sort((a, b) => b.c[0] - a.c[0]);
    const n = byLight.length;
    if (n < 4) return byLight;
    const d = (a: Pt, b: Pt): number => Math.hypot(a.c[0] - b.c[0], a.c[1] - b.c[1], a.c[2] - b.c[2]);
    const length = (p: Pt[]): number => p.slice(1).reduce((sum, q, i) => sum + d(p[i], q), 0);
    const improve = (start: Pt[]): Pt[] => {
      let p = start;
      let best = length(p);
      for (let again = true; again; ) {
        again = false;
        const tryIt = (q: Pt[]): void => {
          const l = length(q);
          if (l < best - 1e-9) {
            p = q;
            best = l;
            again = true;
          }
        };
        // Reverse p[i..j].
        for (let i = 1; i < n - 2; i++) for (let j = i + 1; j < n - 1; j++) tryIt([...p.slice(0, i), ...p.slice(i, j + 1).reverse(), ...p.slice(j + 1)]);
        // Move p[i..i+len-1] to sit after another place, either way round.
        for (let len = 1; len <= 3; len++) {
          for (let i = 1; i + len <= n - 1; i++) {
            const seg = p.slice(i, i + len);
            const rest = [...p.slice(0, i), ...p.slice(i + len)];
            for (let k = 1; k < rest.length; k++) {
              if (k === i) continue;
              tryIt([...rest.slice(0, k), ...seg, ...rest.slice(k)]);
              if (len > 1) tryIt([...rest.slice(0, k), ...[...seg].reverse(), ...rest.slice(k)]);
            }
          }
        }
      }
      return p;
    };
    // Nearest-next, with the darkest held back for the end.
    const pool = byLight.slice(1, n - 1);
    const near = [byLight[0]];
    while (pool.length > 0) {
      const last = near[near.length - 1];
      let at = 0;
      for (let i = 1; i < pool.length; i++) if (d(last, pool[i]) < d(last, pool[at])) at = i;
      near.push(...pool.splice(at, 1));
    }
    near.push(byLight[n - 1]);
    const a = improve(byLight);
    const b = improve(near);
    return length(a) <= length(b) ? a : b;
  }
  // Worked out once for a list of themes: the palettes do not change while
  // the app runs, and the walk is the one costly thing here.
  let walked: { key: string; order: string[] } | null = null;
  const ordered = $derived.by(() => {
    const key = themes.join(" ");
    if (walked?.key === key) return walked.order;
    const pts = themes.filter((x) => x !== "system").map((x): Pt => ({ x, c: oklab(of(x).paper) }));
    const light = walk(pts.filter((q) => !of(q.x).dark));
    const dark = walk(pts.filter((q) => of(q.x).dark));
    const order = [...themes.filter((x) => x === "system"), ...light.map((q) => q.x), ...dark.map((q) => q.x)];
    // Not while the palettes are still empty: every paper is then the same.
    if (pts.some((q) => of(q.x).paper)) walked = { key, order };
    return order;
  });

  /** The sample: the opening of a psalm from the reader's own Bible, so the
   *  preview is in their language and script. It has a superscription, the
   *  divine name and added words. Empty until the text has loaded, and the
   *  card is then its strip and bare paper. */
  const SAMPLE = ["Ps 23:1", "Ps 23:2", "Ps 23:3"];
  type Tok = { render: string; word: string; flags: number; strongs: string[] };
  const loaded = $derived(SAMPLE.map((ref) => s.q("verse", ref)).filter(Boolean) as { display: string; tokens: Tok[] }[]);
  const title = $derived((loaded[0]?.tokens ?? []).filter((x) => x.flags & FLAG_TITLE).map((x) => x.render).join(" "));
  const verses = $derived(loaded.map((v, i) => ({ n: i + 1, tokens: v.tokens.filter((x) => !(x.flags & FLAG_TITLE)) })));
  /** The passage, as the nav strip names it: the first verse's name without
   *  its verse ("Psalms 23"). */
  const passage = $derived(String(loaded[0]?.display ?? "").replace(/:\d+$/, ""));
  /** The word the panel shows: the first plain one with a Strong's number
   *  ("shepherd"), which is also the one under the search band. */
  const studied = $derived(verses[0]?.tokens.find((x) => x.strongs.length > 0 && !(x.flags & FLAG_ADDED) && !(x.flags & FLAG_DIVINE)) ?? null);
  const PLANS = ["planRose", "planAmber", "planMoss", "planTeal", "planSky", "planViolet"];
  const MAP = ["readUnread", "readPartial", "readDone"];
</script>

<details class="fold">
  <summary data-surface="theme-open">{label(value)}</summary>
  <div class="themes" role="radiogroup" aria-label={name} data-surface="theme-picker">
    {#each ordered as token (token)}
      {@const p = of(token)}
      <button
        class="theme"
        class:on={token === value}
        class:glow={s.glowOf(token)}
        role="radio"
        aria-checked={token === value}
        aria-label={label(token)}
        data-theme={token}
        style:--glowColor={s.glowColorOf(token, "text")}
        style:--p={p.paper}
        style:--i={p.ink}
        style:--g={p.gold}
        style:--n={p.paneNavBg}
        style:--f={p.faded}
        style:--a={p.added}
        style:--d={p.divine}
        style:--t={p.titleInk}
        style:--pp={p.popupPaper}
        style:--r={p.rule}
        style:--m={p.mono}
        onclick={() => onpick(token)}
      >
        <span class="strip"><span>{label(token)}</span><span class="where" aria-hidden="true">{passage}</span></span>
        <span class="page" aria-hidden="true">
          {#if title}<span class="title">{title}</span>{/if}
          <span class="text">
            {#each verses as v (v.n)}
              <span class="num">{v.n}</span>
              {#each v.tokens as tk, j (j)}
                <span class:added={tk.flags & FLAG_ADDED} class:divine={tk.flags & FLAG_DIVINE} class:hit={tk === studied}>{tk.render}</span>{" "}
              {/each}
            {/each}
          </span>
        </span>
        <span class="panel" aria-hidden="true">
          {#if studied}
            <span class="word">{studied.word}</span>
            <span class="code">{studied.strongs[0]}</span>
          {/if}
          <span class="marks">
            {#each PLANS as k (k)}<i style:background={p[k]}></i>{/each}
            {#each MAP as k (k)}<b style:--c={p[k]}></b>{/each}
          </span>
        </span>
      </button>
    {/each}
  </div>
</details>

<style>
  /* The fold's handle looks like the dropdown it replaced: a bordered box
     with the current theme's name and an arrow drawn here. The browser's own
     marker is turned off and not relied on, since it did not show. */
  summary {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    list-style: none;
    cursor: pointer;
    padding: 6px 12px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 7px;
    background: var(--popupPaper, #f2eee6);
    font-size: calc(15px * var(--uiScale, 1));
  }
  summary::-webkit-details-marker {
    display: none;
  }
  summary::after {
    content: "";
    flex: none;
    width: 8px;
    height: 8px;
    margin-inline-end: 3px;
    border-right: 2px solid var(--faded, #8a8276);
    border-bottom: 2px solid var(--faded, #8a8276);
    transform: translateY(-2px) rotate(45deg);
  }
  .fold[open] summary::after {
    transform: translateY(2px) rotate(-135deg);
  }
  .fold[open] summary {
    margin-bottom: 8px;
  }
  .themes {
    display: flex;
    flex-direction: column;
    gap: 10px;
    /* Room for the chosen card's outline, which sits outside the card: at
       the list's edge the dialog's scroll box cut it off. */
    padding: 4px;
  }
  .theme {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    padding: 0;
    border-radius: 9px;
    border: 1px solid transparent;
    background: var(--p);
    color: var(--i);
    text-align: start;
    cursor: pointer;
    overflow: hidden;
    /* The card is its theme whatever the app is wearing, so the outline that
       marks the choice is the APP's gold, drawn outside the card. */
    outline: 2px solid transparent;
    outline-offset: 1px;
  }
  /* A card for a theme that glows does, or is given none of the page's. */
  .theme {
    text-shadow: none;
  }
  .theme.glow {
    text-shadow: 0 0 0.6em color-mix(in srgb, var(--glowColor, currentColor) 55%, transparent);
  }
  .theme.on {
    outline-color: var(--gold, #9e7d38);
  }
  .strip {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 10px;
    padding: 6px 12px;
    background: var(--n);
    font-size: calc(13.5px * var(--uiScale, 1));
    font-weight: 600;
    line-height: 1.2;
  }
  .where {
    color: var(--f);
    font-size: 12px;
    font-weight: 400;
  }
  .page {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 8px 12px 9px;
    font-size: 13px;
    line-height: 1.45;
  }
  .title {
    color: var(--t);
    font-size: 11.5px;
    font-style: italic;
  }
  .text {
    /* Three lines of text, whatever the verses' length. */
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    overflow: hidden;
    min-height: calc(3 * 1.45 * 13px);
  }
  .num {
    color: var(--g);
    font-size: 0.8em;
    font-weight: 600;
    vertical-align: 0.25em;
  }
  .added {
    color: var(--a);
    font-style: italic;
  }
  .divine {
    color: var(--d);
  }
  /* The search band: the accent under alpha, as the reader draws it. */
  .hit {
    background: color-mix(in srgb, var(--g) 28%, transparent);
    border-radius: 2px;
  }
  .panel {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    background: var(--pp);
    border-top: 1px solid var(--r);
    font-size: 12.5px;
  }
  .word {
    font-weight: 600;
  }
  .code {
    color: var(--m);
    font-size: 11.5px;
  }
  .marks {
    display: flex;
    align-items: center;
    gap: 4px;
    margin-inline-start: auto;
  }
  .marks i {
    width: 9px;
    height: 9px;
    border-radius: 50%;
  }
  .marks i:last-of-type {
    margin-inline-end: 6px;
  }
  /* A reading-map tile: its colour as a faint fill and a firmer edge. */
  .marks b {
    width: 11px;
    height: 11px;
    border-radius: 3px;
    background: color-mix(in srgb, var(--c) 30%, transparent);
    border: 1px solid color-mix(in srgb, var(--c) 80%, transparent);
  }
</style>
