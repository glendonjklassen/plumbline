<script lang="ts">
  import { getSession } from "../state/session.svelte";
  import ScreenBar from "../lib/ScreenBar.svelte";
  import QrCode from "./QrCode.svelte";
  import { modal } from "../lib/modal";
  import {
    churchFromQuery,
    PRESET_CAP,
    churchTitle,
    cleanChurch,
    hasChurch,
    MIRRORS,
    REF_SHAPE,
    shareBase,
    sharedAtRef,
    sharedDevotional,
    sharedLang,
    sharedThread,
    visitChurch,
  } from "./church";
  import { fill, t } from "../lib/i18n.svelte";

  const s = getSession();

  const link = $derived(s.customShareLink);

  const options = $derived(s.shareOptions());
  const draft = $derived(s.shareDraft);
  const langRows = $derived(
    (options?.languages ?? []) as { code: string; endonym: string; exonym: string; rtl?: boolean }[],
  );
  const threadRows = $derived((options?.threads ?? []) as Opt[]);
  const devotionalRows = $derived((options?.devotionals ?? []) as Opt[]);
  interface Opt {
    id: string;
    label: string;
    targetLabel: string;
    available: boolean;
    gospel?: boolean;
  }
  const gospelDefault = $derived((options?.gospelDefault ?? "") as string);

  const targetCaption = $derived.by((): { text: string; lang: string; rtl: boolean } | null => {
    if (!draft.lang || !loaded || !options?.captions) return null;
    const captions = options.captions as { scanApp: string; scanTarget: string };
    const row =
      draft.target === "thread"
        ? threadRows.find((th) => th.id === draft.thread)
        : draft.target === "devotional"
          ? devotionalRows.find((d) => d.id === draft.devotional)
          : undefined;
    const text = row?.available ? fill(captions.scanTarget, { name: row.targetLabel }) : captions.scanApp;
    return { text, lang: draft.lang, rtl: langRows.find((l) => l.code === draft.lang)?.rtl === true };
  });

  function langName(l: { code: string; endonym: string }): string {
    const mine = t(`lang.${l.code}`);
    return !mine || mine === `lang.${l.code}` ? l.endonym : mine;
  }

  const verseBad = $derived(draft.target === "verse" && draft.at.trim() !== "" && !REF_SHAPE.test(draft.at.trim()));

  const loaded = $derived(options?.lang === (draft.lang || options?.lang));

  const threadsOpen = $derived(!loaded || threadRows.some((th) => th.available));
  const devotionalsOpen = $derived(!loaded || devotionalRows.some((d) => d.available));

  const firstOpen = (rows: Opt[]): string => rows.find((r) => r.available)?.id ?? "";
  const defaultThread = (): string =>
    threadRows.some((th) => th.id === gospelDefault && th.available) ? gospelDefault : firstOpen(threadRows);

  $effect(() => {
    if (!loaded) return;
    if (draft.target === "thread" && !threadRows.some((th) => th.id === draft.thread && th.available)) {
      draft.thread = defaultThread();
    }
    if (
      draft.target === "thread" &&
      gospelDefault &&
      draft.thread !== gospelDefault &&
      threadRows.some((th) => th.id === draft.thread && th.gospel) &&
      threadRows.some((th) => th.id === gospelDefault && th.available)
    ) {
      draft.thread = gospelDefault;
    }
    if (draft.target === "devotional" && !devotionalRows.some((d) => d.id === draft.devotional && d.available)) {
      draft.devotional = firstOpen(devotionalRows);
    }
    if (draft.target === "thread" && threadRows.length && !threadsOpen) draft.target = "app";
    if (draft.target === "devotional" && devotionalRows.length && !devotionalsOpen) draft.target = "app";
  });

  const summary = $derived.by(() => {
    const q = new URL(link).search;
    const thread = sharedThread(q);
    const devotional = sharedDevotional(q);
    const opensAs =
      thread ??
      (devotional ? (devotionalRows.find((d) => d.id === devotional)?.label ?? devotional) : null) ??
      sharedAtRef(q) ??
      t("share.opensApp");
    const rows: [string, string][] = [[t("share.opens"), opensAs]];
    const linkLang = sharedLang(q);
    const chosenLang = linkLang ? langRows.find((l) => l.code === linkLang) : null;
    rows.push([t("share.languageLabel"), chosenLang ? langName(chosenLang) : t("share.languageDevice")]);
    const church = churchFromQuery(q);
    if (church) rows.push([t("settings.church"), church.name]);
    return rows;
  });
  let setup = $state(false);
  const GEAR =
    "M19.14 12.94c.04-.3.06-.61.06-.94 0-.32-.02-.64-.07-.94l2.03-1.58c.18-.14.23-.41.12-.61l-1.92-3.32c-.12-.22-.37-.29-.59-.22l-2.39.96c-.5-.38-1.03-.7-1.62-.94l-.36-2.54c-.04-.24-.24-.41-.48-.41h-3.84c-.24 0-.43.17-.47.41l-.36 2.54c-.59.24-1.13.57-1.62.94l-2.39-.96c-.22-.08-.47 0-.59.22L2.74 8.87c-.12.21-.08.47.12.61l2.03 1.58c-.05.3-.09.63-.09.94s.02.64.07.94l-2.03 1.58c-.18.14-.23.41-.12.61l1.92 3.32c.12.22.37.29.59.22l2.39-.96c.5.38 1.03.7 1.62.94l.36 2.54c.05.24.24.41.48.41h3.84c.24 0 .44-.17.47-.41l.36-2.54c.59-.24 1.13-.56 1.62-.94l2.39.96c.22.08.47 0 .59-.22l1.92-3.32c.12-.22.07-.47-.12-.61l-2.01-1.58zM12 15.6c-1.98 0-3.6-1.62-3.6-3.6s1.62-3.6 3.6-3.6 3.6 1.62 3.6 3.6-1.62 3.6-3.6 3.6z";

  async function shareLink(): Promise<void> {
    const title = hasChurch(s.church) ? t("share.fromChurch", { church: s.church.name }) : "Plumbline";
    if (navigator.share) {
      try {
        await navigator.share({ title, url: link });
        return;
      } catch (e) {
        if ((e as DOMException | undefined)?.name === "AbortError") return;
      }
    }
    try {
      await navigator.clipboard.writeText(link);
      s.showToast(t("share.copied"));
    } catch {
      s.showToast(t("settings.copyBlocked"));
    }
  }

  async function savePreset(): Promise<void> {
    const name = (await s.askText(t("share.presetName")))?.trim();
    if (!name) return;
    const isNew = !s.sharePresets.some((p) => p.name === name);
    if (isNew && s.sharePresets.length >= PRESET_CAP) {
      s.showToast(t("share.presetFull"));
      return;
    }
    await s.savePreset(name);
    s.showToast(t("share.presetSaved"));
  }

  async function removePreset(name: string): Promise<void> {
    const ok = await s.askConfirm(t("share.presetDelete"), t("share.presetDeleteBody", { name }));
    if (ok) await s.deletePreset(name);
  }

  async function copyLink(): Promise<void> {
    try {
      await navigator.clipboard.writeText(link);
      s.showToast(t("share.copied"));
    } catch {
      s.showToast(t("settings.copyBlocked"));
    }
  }

  let churchName = $state("");
  let churchUrl = $state("");
  let churchLoaded = false;
  $effect(() => {
    if (s.screen !== "share" || churchLoaded) return;
    churchLoaded = true;
    const c = s.church;
    churchName = c.name;
    churchUrl = c.url;
  });
  function saveChurch(): void {
    s.setChurch(cleanChurch({ name: churchName, service: s.config.sundayService ?? null, url: churchUrl }));
  }

  function serviceTimeValue(): string {
    const m = s.config.sundayService;
    if (typeof m !== "number") return "";
    return `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}`;
  }
  function setServiceTime(e: Event): void {
    const v = (e.currentTarget as HTMLInputElement).value;
    if (!v) {
      s.config.sundayService = undefined;
    } else {
      const [h, m] = v.split(":").map(Number);
      s.config.sundayService = h * 60 + m;
    }
    s.saveConfig();
    saveChurch();
  }
</script>

<section class="screen" aria-label={t("nav.share")}>
  <ScreenBar top title={t("nav.share")} onBack={() => s.goRead()} onMenu={() => (s.menuOpen = true)} />
  <div class="content">
    <div class="card qr-card" data-surface="share app">
      <button
        class="gear"
        class:on={setup}
        aria-label={t("share.options")}
        title={t("share.options")}
        aria-expanded={setup}
        onclick={() => (setup = !setup)}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d={GEAR} /></svg>
      </button>
      <h3>{t("share.title")}</h3>
      <p class="sub">{hasChurch(s.church) ? t("share.subChurch") : t("share.sub")}</p>
      <QrCode size={220} text={link} />
      {#if targetCaption}
        <p class="target" lang={targetCaption.lang} dir={targetCaption.rtl ? "rtl" : "ltr"} data-target-caption>
          {targetCaption.text}
        </p>
      {/if}
      <p class="sub">{new URL(link).host}</p>
      {#if hasChurch(s.church)}
        <p class="with">{t("share.with", { church: s.church.name })}</p>
        <button
          class="visit church"
          title={churchTitle(s.church, t("shell.churchFallback"), s.churchMeets(s.church))}
          onclick={() => visitChurch(s.church, s.showToast, t("shell.churchFallback"))}
        >
          {t("shell.church")}
        </button>
      {/if}
      <div class="preview">
        <p class="preview-title">{t("share.preview")}</p>
        {#each summary as [label, value] (label)}
          <p class="preview-row"><span class="k">{label}</span><span class="v">{value}</span></p>
        {/each}
      </div>
      <button class="primary" onclick={shareLink}>{t("share.action")}</button>
    </div>
    {#if setup}
      <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
      <div class="setup-backdrop" onclick={() => (setup = false)}></div>
      <div
        class="setup"
        role="dialog"
        aria-modal="true"
        aria-label={t("share.options")}
        tabindex="-1"
        use:modal={{ close: () => (setup = false) }}
      >
    <div class="card" data-surface="share custom">
      <h3>{t("share.custom")}</h3>
      <p class="desc">{t("share.customDesc")}</p>

      {#if s.sharePresets.length > 0}
        <div class="presets" aria-label={t("share.presets")}>
          {#each s.sharePresets as p (p.name)}
            <span class="chip">
              <button class="chip-use" onclick={() => s.applyPreset(p)}>{p.name}</button>
              <button
                class="chip-del"
                aria-label={t("share.presetDelete")}
                title={t("share.presetDelete")}
                onclick={() => removePreset(p.name)}>×</button
              >
            </span>
          {/each}
        </div>
      {/if}

      <div class="fields">
        <label class="row">
          <span>{t("share.opens")}</span>
          <select bind:value={draft.target}>
            <option value="app">{t("share.opensApp")}</option>
            <option value="thread" disabled={!threadsOpen}>
              {t("share.opensThread")}{threadsOpen ? "" : ` — ${t("share.comingSoon")}`}
            </option>
            <option value="devotional" disabled={!devotionalsOpen}>
              {t("share.opensDevotional")}{devotionalsOpen ? "" : ` — ${t("share.comingSoon")}`}
            </option>
            <option value="verse">{t("share.opensVerse")}</option>
          </select>
        </label>

        {#if draft.target === "thread"}
          <label class="row">
            <span>{t("share.threadLabel")}</span>
            <select bind:value={draft.thread}>
              {#each threadRows as th (th.id)}
                <option value={th.id} disabled={!th.available}>
                  {th.label}{th.available ? "" : ` — ${t("share.comingSoon")}`}
                </option>
              {/each}
            </select>
          </label>
        {:else if draft.target === "devotional"}
          <label class="row">
            <span>{t("share.devotionalLabel")}</span>
            <select bind:value={draft.devotional}>
              {#each devotionalRows as d (d.id)}
                <option value={d.id} disabled={!d.available}>
                  {d.label}{d.available ? "" : ` — ${t("share.comingSoon")}`}
                </option>
              {/each}
            </select>
          </label>
        {:else if draft.target === "verse"}
          <label class="row">
            <span>{t("share.verseLabel")}</span>
            <input class="field" placeholder={t("share.versePlaceholder")} bind:value={draft.at} />
          </label>
          {#if verseBad}
            <p class="soon">{t("share.verseInvalid")}</p>
          {/if}
        {/if}

        <label class="row">
          <span>{t("share.languageLabel")}</span>
          <select bind:value={draft.lang}>
            <option value="">{t("share.languageDevice")}</option>
            {#each langRows as l (l.code)}
              <option value={l.code}>{langName(l)}</option>
            {/each}
          </select>
        </label>

          {#if hasChurch(s.church)}
            <label class="check">
              <input type="checkbox" bind:checked={draft.church} />
              <span>{t("share.includeChurch")}</span>
            </label>
          {/if}

        <label class="row">
          <span>{t("share.address")}</span>
          <select
            value={shareBase(s.config.shareOrigin)}
            onchange={(e) => {
              s.config.shareOrigin = (e.currentTarget as HTMLSelectElement).value;
              s.saveConfig();
            }}
          >
            {#each MIRRORS as m (m)}
              <option value={m}>{new URL(m).host}</option>
            {/each}
          </select>
        </label>
      </div>

      <div class="acts">
        <button class="visit" onclick={savePreset}>{t("share.savePreset")}</button>
        <button class="visit" onclick={copyLink}>{t("share.copyLink")}</button>
      </div>
    </div>
    <div class="card">
      <h3>{t("settings.church")}</h3>
      <p class="desc">{t("settings.churchDesc")}</p>
      <input class="field" placeholder={t("settings.churchName")} bind:value={churchName} onchange={saveChurch} />
      <label class="svc">
        <span>{t("settings.churchService")}</span>
        <input type="time" value={serviceTimeValue()} onchange={setServiceTime} />
      </label>
      <input class="field" placeholder={t("settings.churchUrl")} bind:value={churchUrl} onchange={saveChurch} />
    </div>
        <div class="setup-foot">
          <button class="visit" data-modal-focus onclick={() => (setup = false)}>{t("common.close")}</button>
        </div>
      </div>
    {/if}
    <div class="card" data-surface="share present">
      <h3>{t("nav.present")}</h3>
      <p class="desc">{t("preach.present.desc")}</p>
      <div class="acts start">
        <button
          class="visit"
          data-present="gospel"
          onclick={() => {
            s.presentThreadName = s.gospelThread();
            s.showPresent = true;
          }}
        >
          {t("share.presentGospel")}
        </button>
        <button class="visit" data-present="pick" onclick={() => (s.showPresent = true)}>{t("share.presentOther")}</button>
      </div>
    </div>
    <div class="card" data-surface="share sermons">
      <h3>{t("explore.sermons")}</h3>
      <p class="desc">{t("explore.sermons.desc")}</p>
      <button class="visit" onclick={() => s.openSermons("share")}>{t("sermon.open")}</button>
    </div>
  </div>
</section>

<style>
  .svc {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 8px 0;
    color: var(--ink, #211f1a);
    font-size: calc(14px * var(--uiScale, 1));
  }
  .svc input {
    font: inherit;
    color: var(--ink, #211f1a);
    background: var(--popupPaper, #f2eee6);
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 6px;
    padding: 6px 8px;
  }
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
    display: grid;
    gap: 12px;
    grid-template-columns: repeat(auto-fit, minmax(280px, 380px));
    align-content: start;
    justify-content: center;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 18px 20px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 10px;
    background: var(--popupPaper, #f2eee6);
  }
  .qr-card {
    position: relative;
    align-items: center;
    background: #ffffff;
    color: #101010;
  }
  .target {
    margin: 4px 0 0;
    max-width: 22em;
    text-align: center;
    font-size: calc(19px * var(--uiScale, 1));
    font-weight: 600;
    line-height: 1.35;
  }
  h3 {
    margin: 0;
    font-size: calc(17px * var(--uiScale, 1));
    font-weight: 600;
  }
  .card:not(.qr-card) h3 {
    color: var(--ink, #211f1a);
  }
  .sub {
    margin: 0;
    color: #5a564e;
    font-size: calc(13px * var(--uiScale, 1));
  }
  .with {
    margin: 0;
    font-size: calc(13px * var(--uiScale, 1));
    font-weight: 600;
    color: #9e7d38;
  }
  .desc {
    margin: 0;
    font-size: calc(13.5px * var(--uiScale, 1));
    line-height: 1.4;
    color: var(--faded, #8a8276);
  }
  .primary {
    margin-top: 6px;
    padding: 6px 16px;
    border: 1px solid #9e7d38;
    border-radius: 6px;
    background: #9e7d38;
    color: #ffffff;
  }
  .visit {
    align-self: flex-start;
    margin-top: 4px;
    padding: 5px 14px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 6px;
    color: var(--gold, #9e7d38);
  }
  .visit:hover {
    border-color: var(--gold, #9e7d38);
  }
  .fields {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    align-items: center;
    gap: 10px;
  }
  .row {
    display: contents;
    color: var(--ink, #211f1a);
    font-size: calc(14px * var(--uiScale, 1));
  }
  .row > span {
    color: var(--ink, #211f1a);
    font-size: calc(14px * var(--uiScale, 1));
  }
  .row select,
  .row input {
    min-width: 0;
    width: 100%;
    font: inherit;
    color: var(--ink, #211f1a);
    background: var(--popupPaper, #f2eee6);
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 6px;
    padding: 6px 8px;
  }
  .fields .soon,
  .check {
    grid-column: 1 / -1;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--ink, #211f1a);
    font-size: calc(14px * var(--uiScale, 1));
  }
  .soon {
    margin: 0;
    font-size: calc(12.5px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .presets {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-bottom: 2px;
  }
  .chip {
    display: inline-flex;
    align-items: stretch;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 999px;
    overflow: hidden;
    background: var(--paper, #fcf9f4);
  }
  .chip-use {
    padding: 4px 10px;
    color: var(--gold, #9e7d38);
    font-size: calc(13px * var(--uiScale, 1));
    max-width: 220px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chip-use:hover {
    background: var(--popupPaper, #f2eee6);
  }
  .chip-del {
    padding: 4px 8px;
    border-inline-start: 1px solid var(--rule, #d8cba8);
    color: var(--faded, #8a8276);
    font-size: calc(13px * var(--uiScale, 1));
    line-height: 1;
  }
  .chip-del:hover {
    color: var(--ink, #211f1a);
    background: var(--popupPaper, #f2eee6);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 2px;
  }
  .acts .visit {
    margin-top: 0;
  }
  .setup-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(20, 16, 8, 0.35);
    z-index: 44;
  }
  .setup {
    position: fixed;
    z-index: 45;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    width: min(440px, 94vw);
    max-height: 88vh;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 12px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 12px;
    background: var(--paper, #fcf9f4);
    box-shadow: 0 12px 48px rgba(0, 0, 0, 0.25);
  }
  .setup-foot {
    display: flex;
    justify-content: flex-end;
  }
  .setup-foot .visit {
    margin-top: 0;
  }
  .acts.start {
    justify-content: flex-start;
  }
  .gear {
    position: absolute;
    top: 6px;
    inset-inline-end: 6px;
    width: 40px;
    height: 40px;
    min-height: auto;
    display: grid;
    place-items: center;
    border: none;
    border-radius: 8px;
    background: none;
    color: #5a564e;
  }
  .gear svg {
    width: 22px;
    height: 22px;
    fill: currentColor;
  }
  .gear:hover,
  .gear.on {
    color: #9e7d38;
    background: #f4efe4;
  }
  .visit.church {
    align-self: center;
    color: #9e7d38;
    border-color: #d8cba8;
  }

  .preview {
    align-self: stretch;
    margin-top: 4px;
    padding: 10px 12px;
    border: 1px solid #e4ddcb;
    border-radius: 8px;
    background: #faf7f1;
  }
  .preview-title {
    margin: 0 0 6px;
    font-size: calc(12px * var(--uiScale, 1));
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: #7a746a;
  }
  .preview-row {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    margin: 0;
    padding: 2px 0;
    font-size: calc(13.5px * var(--uiScale, 1));
  }
  .preview-row .k {
    color: #7a746a;
  }
  .preview-row .v {
    color: #101010;
    text-align: end;
  }
  .field {
    padding: 7px 10px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 6px;
    background: var(--paper, #fcf9f4);
    color: var(--ink, #211f1a);
    font-size: calc(14.5px * var(--uiScale, 1));
  }
</style>
