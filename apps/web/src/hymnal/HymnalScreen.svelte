<script lang="ts">
  import { getSession } from "../state/session.svelte";
  import { modal } from "../lib/modal";
  import { languages, t } from "../lib/i18n.svelte";
  import ScreenBar from "../lib/ScreenBar.svelte";

  const s = getSession();

  const index = $derived(s.q("hymnal")?.hymns ?? []);
  const open = $derived(s.hymn);
  const hymn = $derived(open ? s.qStale("hymn", open.id, open.semis) : null);

  let filter = $state("");

  let langFilter = $state<string | null>(null);
  let favesOnly = $state(false);

  const favourites = $derived(new Set<string>((s.q("hymnFavourites")?.ids ?? []) as string[]));

  const bookLangs = $derived.by(() => {
    const have = new Set<string>();
    for (const h of index) for (const l of Object.keys(h.titles ?? {})) have.add(l);
    const known = languages().map((l) => l.code).filter((c) => have.has(c));
    const rest = [...have].filter((c) => !known.includes(c)).sort();
    return [...known, ...rest];
  });

  function pickLang(code: string | null): void {
    langFilter = code;
    if (code) s.hymnLang = code;
  }

  function langToken(tok: string): string | null {
    for (const l of languages()) {
      if (tok === l.code.toLowerCase() || tok === l.endonym.toLowerCase() || tok === l.name.toLowerCase())
        return l.code;
    }
    return null;
  }

  const shown = $derived.by(() => {
    const q = filter.trim().toLowerCase();
    const base = index.filter(
      (h) =>
        (!favesOnly || favourites.has(h.id)) && (!langFilter || Object.keys(h.titles ?? {}).includes(langFilter)),
    );
    if (!q) return base;
    const langCodes: string[] = [];
    const textTokens: string[] = [];
    for (const tok of q.split(/\s+/)) {
      const code = langToken(tok);
      if (code) langCodes.push(code);
      else textTokens.push(tok);
    }
    const textQ = textTokens.join(" ");
    return base.filter((h) => {
      const have = Object.keys(h.titles ?? {});
      if (!langCodes.every((c) => have.includes(c))) return false;
      if (!textQ) return true;
      if (String(h.number) === textQ) return true;
      const texts = [...Object.values(h.titles ?? {}), ...Object.values(h.firstLines ?? {})];
      return texts.some((t) => String(t).toLowerCase().includes(textQ));
    });
  });

  function pick(langs: string[], want: string): string {
    if (langs.includes(want)) return want;
    return langs.includes("en") ? "en" : (langs[0] ?? "en");
  }

  const langs = $derived(hymn ? Object.keys(hymn.texts) : []);
  const lang = $derived(pick(langs, s.hymnLang));
  const text = $derived(hymn ? hymn.texts[lang] : null);

  function endonym(code: string): string {
    return languages().find((l) => l.code === code)?.endonym ?? code.toUpperCase();
  }

  function openHymn(id: string): void {
    s.hymn = { id, semis: 0 };
  }

  const isFavourite = $derived(open ? favourites.has(open.id) : false);
  function toggleFavourite(): void {
    if (!open) return;
    void s.setHymnFavourite(open.id, !isFavourite);
  }

  let scroller = $state<HTMLElement | null>(null);

  const SPEED_PX = [0, 12, 18, 26, 36, 48, 62, 80, 104, 135];

  $effect(() => {
    const el = scroller;
    const speed = s.hymnScroll;
    if (!el || !s.hymnSinging || speed <= 0) return;
    let raf = 0;
    let last = performance.now();
    let carry = 0;
    const step = (now: number): void => {
      const dt = Math.min(now - last, 250) / 1000;
      last = now;
      carry += SPEED_PX[speed] * dt;
      const whole = Math.floor(carry);
      if (whole > 0) {
        carry -= whole;
        el.scrollTop += whole;
      }
      raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  });
</script>

<section class="screen" aria-label={t("hymnal.title")}>
  <ScreenBar
    top={!open}
    title={open && text ? text.title : t("hymnal.title")}
    onBack={() => (open ? (s.hymn = null) : s.goRead())}
    backLabel={open ? t("hymnal.backToList") : t("bar.backToReading")}
    onMenu={() => (s.menuOpen = true)}
  >
    {#snippet actions()}
      {#if open && hymn}
        {#if langs.length > 1}
          <div class="langs" role="group" aria-label={t("hymnal.language")}>
            {#each langs as l (l)}
              <button class="chip" class:on={l === lang} onclick={() => (s.hymnLang = l)}>
                {endonym(l)}
              </button>
            {/each}
          </div>
        {/if}
        <button
          class="chip star"
          class:on={isFavourite}
          aria-pressed={isFavourite}
          aria-label={t(isFavourite ? "hymnal.unfavourite" : "hymnal.favourite")}
          onclick={toggleFavourite}>{isFavourite ? "★" : "☆"}</button
        >
        <button class="chip" class:on={s.hymnChords} onclick={() => (s.hymnChords = !s.hymnChords)}>
          {t("hymnal.chords")}
        </button>
        {#if s.hymnChords}
          <div class="transpose" role="group" aria-label={t("hymnal.transpose")}>
            <button onclick={() => (s.hymn = { id: open.id, semis: open.semis - 1 })} aria-label={t("hymnal.transposeDown")}
              >−</button
            >
            <span class="key">{hymn.transposedKey}</span>
            <button onclick={() => (s.hymn = { id: open.id, semis: open.semis + 1 })} aria-label={t("hymnal.transposeUp")}
              >+</button
            >
          </div>
        {/if}
        <button class="sing" onclick={() => (s.hymnSinging = true)}>{t("hymnal.sing")}</button>
      {/if}
    {/snippet}
  </ScreenBar>

  {#if !open}
    <div class="find">
      <input
        type="search"
        placeholder={t("hymnal.find")}
        bind:value={filter}
        aria-label={t("hymnal.findLabel")}
      />
    </div>
    {#if index.length > 0}
      <div class="filters" role="group" aria-label={t("hymnal.filterLabel")}>
        <button class="chip" class:on={langFilter === null} onclick={() => pickLang(null)}>{t("hymnal.allLanguages")}</button>
        {#each bookLangs as code (code)}
          <button class="chip" class:on={langFilter === code} onclick={() => pickLang(code)}>{endonym(code)}</button>
        {/each}
        <button class="chip faves" class:on={favesOnly} aria-pressed={favesOnly} onclick={() => (favesOnly = !favesOnly)}>
          ★ {t("hymnal.favourites")}
        </button>
      </div>
    {/if}
    <div class="content">
      {#if index.length === 0}
        <p class="empty">{t("hymnal.loading")}</p>
      {:else if shown.length === 0 && favesOnly && favourites.size === 0}
        <p class="empty">{t("hymnal.noFavourites")}</p>
      {:else if shown.length === 0}
        <p class="empty">{t("hymnal.noMatch", { query: filter })}</p>
      {:else}
        {#each shown as h (h.id)}
          {@const l = pick(Object.keys(h.titles ?? {}), s.hymnLang)}
          <button class="row" onclick={() => openHymn(h.id)}>
            <span class="num">{h.number}</span>
            <span class="rt">
              <span class="rtitle">{h.titles[l]}</span>
              <span class="rsub">{h.firstLines?.[l] ?? ""}</span>
            </span>
            {#if favourites.has(h.id)}<span class="rstar" aria-label={t("hymnal.favourites")}>★</span>{/if}
          </button>
        {/each}
      {/if}
    </div>
  {:else if !hymn || !text}
    <div class="content"><p class="empty">{t("hymnal.loadingOne")}</p></div>
  {:else}
    <div class="content hymn">
      {#if lang !== s.hymnLang}
        <p class="fellback">
          {t("hymnal.notInYourLanguage", { language: endonym(s.hymnLang), shown: endonym(lang) })}
        </p>
      {/if}
      <p class="credit">
        {text.author}{#if text.translator}, {t("hymnal.tr", { name: text.translator })}{/if}{#if text.year}, {text.year}{/if}
        · {hymn.tune} {hymn.meter}
      </p>
      {#each text.stanzas as st, i (i)}
        <div class="stanza">
          <span class="sn">{i + 1}</span>
          <div class="slines">
            {#each st.lines as line, li (li)}
              <p class="line" class:chorded={s.hymnChords && line.parts.some((p) => p.chord)}>
                {#each line.parts as part, pi (pi)}<span class="part"
                    >{#if s.hymnChords && part.chord}<span class="chord">{part.chord}</span>{/if}<span
                      class="lyric">{part.text}</span
                    ></span
                  >{/each}
              </p>
            {/each}
          </div>
        </div>
        {#if text.chorus}
          <div class="stanza refrain">
            <span class="sn" aria-hidden="true"></span>
            <div class="slines">
              <p class="rlabel">{t("hymnal.refrain")}</p>
              {#each text.chorus.lines as line, li (li)}
                <p class="line" class:chorded={s.hymnChords && line.parts.some((p) => p.chord)}>
                  {#each line.parts as part, pi (pi)}<span class="part"
                      >{#if s.hymnChords && part.chord}<span class="chord">{part.chord}</span>{/if}<span
                        class="lyric">{part.text}</span
                      ></span
                    >{/each}
                </p>
              {/each}
            </div>
          </div>
        {/if}
      {/each}
      <p class="pd">{t("hymnal.publicDomain")}</p>
    </div>
  {/if}
</section>

{#if s.hymnSinging && hymn && text}
  <div class="sing-host" use:modal={{ close: () => (s.hymnSinging = false) }} role="dialog" aria-modal="true"
       aria-label={t("hymnal.singing", { title: text.title })}>
    <div class="sbar">
      <button class="sclose" onclick={() => (s.hymnSinging = false)} aria-label={t("hymnal.stopSinging")}>✕</button>
      <span class="stitle">{text.title}</span>
      <span class="spacer"></span>
      <div class="transpose" role="group" aria-label={t("hymnal.scrollSpeed")}>
        <button onclick={() => (s.hymnScroll = Math.max(0, s.hymnScroll - 1))} aria-label={t("hymnal.scrollSlower")}>−</button>
        <span class="key">{s.hymnScroll === 0 ? t("hymnal.hold") : `${s.hymnScroll}`}</span>
        <button onclick={() => (s.hymnScroll = Math.min(9, s.hymnScroll + 1))} aria-label={t("hymnal.scrollFaster")}>+</button>
      </div>
    </div>
    <div class="sbody" bind:this={scroller}>
      {#each text.stanzas as st, i (i)}
        <div class="sstanza">
          {#each st.lines as line, li (li)}
            <p class="sline">
              {#each line.parts as part, pi (pi)}<span class="part"
                  >{#if s.hymnChords && part.chord}<span class="schord">{part.chord}</span>{/if}<span
                    >{part.text}</span
                  ></span
                >{/each}
            </p>
          {/each}
        </div>
        {#if text.chorus}
          <div class="sstanza srefrain">
            {#each text.chorus.lines as line, li (li)}
              <p class="sline">
                {#each line.parts as part, pi (pi)}<span class="part"
                    >{#if s.hymnChords && part.chord}<span class="schord">{part.chord}</span>{/if}<span
                      >{part.text}</span
                    ></span
                  >{/each}
              </p>
            {/each}
          </div>
        {/if}
      {/each}
    </div>
  </div>
{/if}

<style>
  .screen {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--paper, #fcf9f4);
  }
  .langs {
    display: flex;
    gap: 2px;
  }
  .chip {
    font-size: calc(13px * var(--uiScale, 1));
    padding: 6px 10px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 6px;
    color: var(--faded, #8a8276);
  }
  .chip.on {
    color: var(--gold, #9e7d38);
    border-color: var(--gold, #9e7d38);
    background: color-mix(in srgb, var(--gold, #9e7d38) 12%, transparent);
  }
  .transpose {
    display: flex;
    align-items: center;
    gap: 2px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 6px;
  }
  .transpose button {
    padding: 5px 10px;
    font-size: calc(15px * var(--uiScale, 1));
    color: var(--gold, #9e7d38);
  }
  .key {
    min-width: 3ch;
    text-align: center;
    font-size: calc(13px * var(--uiScale, 1));
    color: var(--ink, #211f1a);
  }
  .sing {
    font-size: calc(13px * var(--uiScale, 1));
    padding: 6px 14px;
    border: 1px solid var(--gold, #9e7d38);
    border-radius: 6px;
    color: var(--gold, #9e7d38);
  }
  .find {
    padding: 10px 14px 0;
  }
  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 8px 14px 0;
  }
  .chip.star {
    min-width: 2.4em;
    font-size: calc(15px * var(--uiScale, 1));
    line-height: 1;
  }
  .rstar {
    align-self: center;
    color: var(--gold, #9e7d38);
    font-size: calc(14px * var(--uiScale, 1));
  }
  .find input {
    width: 100%;
    font-size: calc(15px * var(--uiScale, 1));
    padding: 8px 12px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 8px;
    background: var(--popupPaper, #f2eee6);
    color: var(--ink, #211f1a);
  }
  .content {
    flex: 1;
    overflow-y: auto;
    padding: 12px 14px;
    align-content: start;
  }
  .empty {
    color: var(--faded, #8a8276);
    font-size: calc(15px * var(--uiScale, 1));
  }
  .row {
    display: flex;
    align-items: baseline;
    gap: 12px;
    width: 100%;
    text-align: start;
    padding: 10px 12px;
    border-bottom: 1px solid var(--rule, #d8cba8);
  }
  .row:hover {
    background: color-mix(in srgb, var(--gold, #9e7d38) 8%, transparent);
  }
  .num {
    min-width: 3ch;
    text-align: end;
    color: var(--faded, #8a8276);
    font-size: calc(14px * var(--uiScale, 1));
  }
  .rt {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .rtitle {
    font-size: calc(16px * var(--uiScale, 1));
    color: var(--ink, #211f1a);
  }
  .rsub {
    font-size: calc(13px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .hymn {
    font-family: "EB Garamond", Georgia, serif;
    max-width: 46rem;
  }
  .fellback {
    font-size: calc(12.5px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
    font-style: italic;
    margin: 0 0 6px;
  }
  .credit {
    font-size: calc(13px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
    margin: 0 0 14px;
  }
  .stanza {
    display: flex;
    gap: 10px;
    margin-bottom: 16px;
  }
  .sn {
    min-width: 2ch;
    text-align: end;
    color: var(--faded, #8a8276);
    font-size: calc(14px * var(--uiScale, 1));
  }
  .slines {
    min-width: 0;
  }
  .refrain .slines {
    border-inline-start: 2px solid var(--rule, #d8cba8);
    padding-inline-start: 10px;
  }
  .rlabel {
    margin: 0 0 2px;
    font-size: calc(12px * var(--uiScale, 1));
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--faded, #8a8276);
  }
  .line {
    margin: 0;
    font-size: calc(17px * var(--uiScale, 1));
    line-height: 1.5;
    color: var(--ink, #211f1a);
  }
  .line.chorded {
    line-height: 2.5;
  }
  .part {
    position: relative;
    white-space: pre-wrap;
  }
  .chord {
    position: absolute;
    bottom: 1.05em;
    inset-inline-start: 0;
    font-family: ui-sans-serif, system-ui, sans-serif;
    font-size: calc(12.5px * var(--uiScale, 1));
    font-weight: 600;
    letter-spacing: 0.01em;
    color: var(--gold, #9e7d38);
    white-space: nowrap;
  }
  .lyric {
    white-space: pre-wrap;
  }
  .pd {
    font-size: calc(12px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
    margin-top: 24px;
  }
  .sing-host {
    position: fixed;
    inset: 0;
    bottom: var(--bottomNavH, 0px);
    z-index: 60;
    background: #fcf9f4;
    color: #211f1a;
    display: flex;
    flex-direction: column;
    font-family: "EB Garamond", Georgia, serif;
    padding: var(--safeTop) var(--safeRight) max(0px, var(--safeBottom) - var(--bottomNavH, 0px))
      var(--safeLeft);
  }
  .sbar {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 14px;
    border-bottom: 1px solid #d8cba8;
  }
  .sclose,
  .sbar .transpose button {
    color: #9e7d38;
    font-size: calc(20px * var(--uiScale, 1));
    padding: 6px 12px;
  }
  .sbar .transpose {
    border-color: #d8cba8;
  }
  .sbar .key {
    color: #211f1a;
  }
  .stitle {
    font-size: calc(17px * var(--uiScale, 1));
  }
  .sbody {
    flex: 1;
    overflow-y: auto;
    padding: 20px 22px 60vh;
    scrollbar-width: none;
  }
  .sstanza {
    margin-bottom: 1.4em;
  }
  .srefrain {
    padding-inline-start: 12px;
    border-inline-start: 2px solid #d8cba8;
  }
  .sline {
    margin: 0;
    font-size: clamp(22px, 4.2vw, 44px);
    line-height: 2.1;
  }
  .schord {
    position: absolute;
    bottom: 1.1em;
    left: 0;
    font-family: ui-sans-serif, system-ui, sans-serif;
    font-size: 0.52em;
    font-weight: 600;
    color: #9e7d38;
    white-space: nowrap;
  }
</style>
