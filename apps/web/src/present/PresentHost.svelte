<script lang="ts">
  import type * as W from "../engine/wire.generated";
  import { getSession } from "../state/session.svelte";
  import QrCode from "../shell/QrCode.svelte";
  import { hasChurch, shareUrl } from "../shell/church";
  import { plural, t } from "../lib/i18n.svelte";

  const s = getSession();

  interface Entry {
    ref: string;
    display: string;
    body: string;
    note: string;
  }

  type Step = { kind: "verse"; entry: Entry } | { kind: "bookend"; text: string } | { kind: "heading"; text: string };

  const OUTLINE_KEY = "plumbline:presentOutline";
  let showOutline = $state(
    (() => {
      try {
        return localStorage.getItem(OUTLINE_KEY) !== "off";
      } catch {
        return true;
      }
    })(),
  );
  function toggleOutline(): void {
    showOutline = !showOutline;
    try {
      localStorage.setItem(OUTLINE_KEY, showOutline ? "on" : "off");
    } catch {
    }
  }

  const threads = $derived.by(() => {
    void s.studyEpoch;
    return s.showPresent ? ((s.q("threads")?.threads ?? [])) : [];
  });

  let thread = $state<W.WireThread | null>(null);
  let focus = $state<number | null>(null);

  $effect(() => {
    if (!s.showPresent || !s.presentThreadName || threads.length === 0) return;
    const named = threads.find((x) => x.name === s.presentThreadName);
    if (named) {
      thread = named;
      focus = null;
    }
    s.presentThreadName = null;
  });

  function spanBody(v: W.WireVerse | null, e: W.WireThreadEntry): string {
    const [a, b] = e.span;
    if (!v?.tokens?.length || (a === 0 && b >= v.tokens.length - 1)) return v?.body ?? "";
    return v.tokens
      .slice(a, b + 1)
      .map((t) => t.render)
      .join(" ");
  }

  function rangeBody(e: W.WireThreadEntry, v: W.WireVerse | null): string {
    let out = spanBody(v, e);
    if (typeof e.end !== "number" || !out) return out;
    const colon = e.verse.lastIndexOf(":");
    const start = Number(e.verse.slice(colon + 1));
    for (let n = start + 1; n <= e.end; n++) {
      const next = s.q("verse", `${e.verse.slice(0, colon + 1)}${n}`);
      if (next?.body) out += ` ${next.body}`;
    }
    return out;
  }

  const entries = $derived.by((): Entry[] => {
    if (!thread) return [];
    return (thread.entries ?? []).map((e) => {
      const v = s.q("verse", e.verse);
      const display = v?.display ?? e.display ?? e.verse;
      return {
        ref: e.verse,
        display: typeof e.end === "number" ? `${display}–${e.end}` : display,
        body: rangeBody(e, v) || (e.text ?? []).join(" "),
        note: (e.note ?? "").trim(),
      };
    });
  });

  const outlineWords = $derived(
    ((thread?.outline ?? [])).filter((b) => b.kind !== "passage" && String(b.text ?? "").trim()),
  );
  const steps = $derived.by((): Step[] => {
    const opening = (thread?.opening ?? "").trim();
    const closing = (thread?.closing ?? "").trim();
    const middle: Step[] =
      showOutline && outlineWords.length > 0
        ? ((thread?.outline ?? []).flatMap((b): Step[] => {
            const at = b.entry ?? -1;
            if (b.kind === "passage") return entries[at] ? [{ kind: "verse", entry: entries[at] }] : [];
            const text = String(b.text ?? "").trim();
            if (!text) return [];
            return [b.kind === "heading" ? { kind: "heading", text } : { kind: "bookend", text }];
          }))
        : entries.map((entry) => ({ kind: "verse" as const, entry }));
    return [
      ...(opening ? [{ kind: "bookend" as const, text: opening }] : []),
      ...middle,
      ...(closing ? [{ kind: "bookend" as const, text: closing }] : []),
    ];
  });

  $effect(() => {
    s.presentingThread = thread !== null;
  });

  $effect(() => {
    if (!s.showPresent && thread !== null) {
      thread = null;
      focus = null;
      s.presentFromShare = false;
    }
  });

  function close(): void {
    s.showPresent = false;
    thread = null;
    focus = null;
    s.presentFromShare = false;
  }
  function back(): void {
    if (focus !== null) focus = null;
    else if (thread) {
      thread = null;
      s.presentFromShare = false;
    } else close();
  }

  const nbBooklet = $derived.by(() => {
    if (!s.presentFromShare) return null;
    void s.studyEpoch;
    return (s.devotionals()?.catalogue ?? []).find((b) => b.newBeliever) ?? null;
  });
  async function startNbDevotional(): Promise<void> {
    const id = nbBooklet?.id as string | undefined;
    close();
    if (id) await s.openSharedDevotional(id);
  }

  function shareText(): string {
    const lines = [thread?.name ?? "", ""];
    for (const st of steps) {
      if (st.kind === "bookend" || st.kind === "heading") lines.push(st.text, "");
      else {
        lines.push(st.entry.display, st.entry.body);
        if (st.entry.note) lines.push(`— ${st.entry.note}`);
        lines.push("");
      }
    }
    lines.push(`Shared from Plumbline — ${s.presentShareLink}`);
    if (hasChurch(s.church)) {
      lines.push("");
      lines.push(s.church.service !== null ? `${s.church.name} — ${s.churchMeets(s.church)}` : s.church.name);
    }
    return lines.join("\n");
  }
  async function shareAppLink(): Promise<void> {
    const url = s.presentShareLink;
    if (navigator.share) {
      try {
        await navigator.share({ title: "Plumbline", url });
        return;
      } catch (e) {
        if ((e as DOMException | undefined)?.name === "AbortError") return;
      }
    }
    try {
      await navigator.clipboard.writeText(url);
      s.showToast(t("share.copied"));
    } catch {
      s.showToast(t("settings.copyBlocked"));
    }
  }

  let showQr = $state(false);
  const firstRef = $derived(entries[0]?.ref ?? null);
  const passageLink = $derived(
    shareUrl(s.shareBase, s.church, { at: firstRef }),
  );

  async function copyPassages(): Promise<void> {
    await navigator.clipboard.writeText(`${shareText()}\n\n${passageLink}`);
    s.showToast(t("present.copied"));
  }

  function onKeydown(e: KeyboardEvent): void {
    if (!s.showPresent) return;
    if (e.key === "Escape") back();
    else if (focus !== null && (e.key === "ArrowRight" || e.key === " " || e.key === "PageDown"))
      focus = Math.min(focus + 1, steps.length);
    else if (focus !== null && (e.key === "ArrowLeft" || e.key === "PageUp"))
      focus = Math.max(focus - 1, 0);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#if s.showPresent}
  <div class="present" class:picking={!thread}>
    {#if !thread}
      <div class="bar">
        <button class="close" onclick={close} aria-label={t("common.close")}>✕</button>
        <span class="title">{t("present.title")}</span>
      </div>
      {#if threads.length === 0}
        <p class="empty">{t("present.empty")}</p>
      {:else}
        <div class="picker">
          {#each threads as th (th.name)}
            <button
              class="pick"
              onclick={() => {
                thread = th;
                focus = null;
              }}
            >
              <span class="name">{th.name}</span>
              <span class="n">{plural("present.passages.one", "present.passages.other", th.entries?.length ?? 0)}</span>
            </button>
          {/each}
        </div>
      {/if}
    {:else if focus === null}
      <div class="bar">
        <button class="close" onclick={() => (thread = null)} aria-label={t("bar.back")}>‹</button>
        <span class="title">{thread.name}</span>
        <span class="spacer"></span>
        {#if outlineWords.length > 0}
          <button class="sharebtn" aria-pressed={showOutline} onclick={toggleOutline}>
            {showOutline ? t("present.hideOutline") : t("present.showOutline")}
          </button>
        {/if}
        <button class="sharebtn" onclick={() => (showQr = !showQr)}>
          {showQr ? t("present.hideQr") : t("present.share")}
        </button>
      </div>
      {#if showQr}
        <div class="qr sharesheet">
          <QrCode size={148} text={passageLink} />
          <span class="qrnote">{t("present.scanToOpen", { passage: entries[0]?.display ?? thread.name })}</span>
          <button class="linkbtn" onclick={copyPassages}>{t("present.copyPassages")}</button>
        </div>
      {/if}
      <div class="overview">
        {#each steps as st, i (i)}
          <button class="entry" class:bookend={st.kind === "bookend"} class:heading={st.kind === "heading"} onclick={() => (focus = i)}>
            {#if st.kind === "bookend" || st.kind === "heading"}
              <span class="body">{st.text}</span>
            {:else}
              <span class="ref">{st.entry.display}</span>
              <span class="body">{st.entry.body}</span>
              {#if st.entry.note}<span class="note">{st.entry.note}</span>{/if}
            {/if}
          </button>
        {/each}
      </div>
    {:else if focus < steps.length}
      {@const step = steps[focus]}
      <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
      <div class="focus" onclick={() => (focus = Math.min(focus! + 1, steps.length))}>
        {#if step.kind === "bookend"}
          <p class="fbody">{step.text}</p>
        {:else if step.kind === "heading"}
          <p class="fbody fheading">{step.text}</p>
        {:else}
          <p class="fref">{step.entry.display}</p>
          <p class="fbody">{step.entry.body}</p>
          {#if step.entry.note}<p class="fnote">{step.entry.note}</p>{/if}
        {/if}
      </div>
      <div class="stepbar">
        <button onclick={(e) => (e.stopPropagation(), (focus = Math.max(focus! - 1, 0)))}>‹</button>
        <button class="ovbtn" onclick={(e) => (e.stopPropagation(), (focus = null))}>{t("present.overview")}</button>
        <span>{focus + 1} / {steps.length}</span>
        <button onclick={(e) => (e.stopPropagation(), (focus = Math.min(focus! + 1, steps.length)))}>›</button>
      </div>
    {:else}
      <div class="endcard">
        <p class="mark" aria-hidden="true">✦</p>
        <p class="fref">{thread.name}</p>
        <p class="endnote">{t("present.endNote")}</p>
        {#if s.presentFromShare}
          <div class="nextstep">
            {#if nbBooklet}
              <button class="nbstart" onclick={startNbDevotional}>{t("present.startDevotional")}</button>
            {/if}
            <button class="nbdismiss" onclick={close}>{t("present.dismiss")}</button>
          </div>
        {/if}
        <div class="qr">
          <QrCode size={148} text={passageLink} />
          <span class="qrnote">{t("present.scanFor", { passage: entries[0]?.display ?? thread.name })}</span>
          <button class="linkbtn" onclick={copyPassages}>{t("present.copyPassages")}</button>
          <button class="linkbtn" onclick={shareAppLink}>{t("present.copyAppLink")}</button>
        </div>
        <button class="ovbtn" onclick={() => (focus = null)}>{t("present.backToOverview")}</button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .present {
    position: fixed;
    top: 0;
    left: 0;
    right: 0;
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
  .bar {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 14px;
    border-bottom: 1px solid #d8cba8;
  }
  .close {
    font-size: calc(18px * var(--uiScale, 1));
    color: #211f1a;
  }
  .title {
    font-size: calc(19px * var(--uiScale, 1));
    font-weight: 600;
  }
  .spacer {
    flex: 1;
  }
  .sharebtn {
    border: 1.5px solid #7d632c;
    border-radius: 8px;
    padding: 4px 14px;
    font-size: calc(15px * var(--uiScale, 1));
    color: #6b5417;
  }
  .empty {
    margin: auto;
    max-width: 26em;
    text-align: center;
    color: #6c665d;
    font-size: calc(17px * var(--uiScale, 1));
    padding: 24px;
  }
  .picker {
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    padding: 12px;
    gap: 10px;
  }
  .pick {
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    border: 1.5px solid #d8cba8;
    border-radius: 12px;
    padding: 16px;
    background: #fffdf8;
    box-shadow: 0 1px 4px rgba(60, 45, 10, 0.05);
  }
  .pick:hover {
    border-color: #7d632c;
  }
  .present.picking {
    background: var(--paper, #fcf9f4);
    color: var(--ink, #211f1a);
  }
  .present.picking .bar {
    border-bottom-color: var(--rule, #d8cba8);
  }
  .present.picking .close {
    color: var(--ink, #211f1a);
  }
  .present.picking .empty {
    color: var(--faded, #6c665d);
  }
  .present.picking .pick {
    border-color: var(--rule, #d8cba8);
    background: var(--popupPaper, #fffdf8);
    box-shadow: none;
  }
  .present.picking .pick:hover {
    border-color: var(--gold, #7d632c);
  }
  .present.picking .pick .n {
    color: var(--faded, #6c665d);
  }
  .pick .name {
    font-size: calc(22px * var(--uiScale, 1));
    font-weight: 600;
  }
  .pick .n {
    color: #6c665d;
    font-size: calc(14px * var(--uiScale, 1));
  }
  .overview {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 14px 18px 40px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .entry {
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    text-align: start;
  }
  .entry .ref {
    font-weight: 700;
    font-size: calc(15px * var(--uiScale, 1));
    color: #6b5417;
    letter-spacing: 0.06em;
    font-variant: small-caps;
    text-transform: lowercase;
  }
  .entry .body {
    font-size: calc(21px * var(--uiScale, 1));
    line-height: 1.45;
  }
  .entry .note {
    font-size: calc(16px * var(--uiScale, 1));
    line-height: 1.4;
    color: #6c665d;
    font-style: italic;
  }
  .entry.bookend .body {
    font-size: calc(18px * var(--uiScale, 1));
    color: #453f36;
  }
  .entry.heading .body {
    font-size: calc(19px * var(--uiScale, 1));
    font-weight: 700;
    color: #211f1a;
  }
  .focus .fheading {
    font-weight: 700;
    color: #211f1a;
  }
  .focus .fbody:only-child {
    font-size: clamp(22px, 4vw, 44px);
    line-height: 1.45;
    color: #453f36;
  }
  .fnote {
    flex-shrink: 0;
    font-size: clamp(15px, 2.4vw, 24px);
    line-height: 1.4;
    color: #4a443a;
    font-style: italic;
  }
  .focus {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    padding: 6vh 7vw;
    gap: 3vh;
    cursor: pointer;
  }
  .focus .fref {
    margin-top: auto;
    flex-shrink: 0;
  }
  .focus .fbody {
    margin-bottom: auto;
    flex-shrink: 0;
  }
  .fref {
    font-size: clamp(18px, 3.2vw, 30px);
    font-weight: 700;
  }
  .fbody {
    font-size: clamp(26px, 5vw, 54px);
    line-height: 1.35;
  }
  .stepbar {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 22px;
    padding: 12px;
    border-top: 1px solid #d8cba8;
    font-size: calc(15px * var(--uiScale, 1));
    color: #6c665d;
  }
  .stepbar button {
    font-size: calc(22px * var(--uiScale, 1));
    color: #101010;
    padding: 0 12px;
  }
  .ovbtn {
    font-size: calc(14px * var(--uiScale, 1));
    color: #6c665d;
    text-decoration: underline;
  }
  .endcard {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 18px;
    padding: 24px;
    text-align: center;
  }
  .endcard .mark {
    color: #7d632c;
    font-size: calc(26px * var(--uiScale, 1));
  }
  .endnote {
    color: #6c665d;
    font-style: italic;
  }
  .nextstep {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
  }
  .nbstart {
    background: #6b5417;
    color: #fcf9f4;
    border-radius: 8px;
    padding: 8px 18px;
    font-size: calc(16px * var(--uiScale, 1));
    font-weight: 600;
  }
  .nbdismiss {
    color: #6c665d;
    font-size: calc(14px * var(--uiScale, 1));
    text-decoration: underline;
  }
  .qr {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
  }
  .sharesheet {
    flex: none;
    padding: 12px 0 4px;
    border-bottom: 1px solid #e0d6bd;
  }
  .linkbtn {
    margin-top: 8px;
    font-size: calc(13px * var(--uiScale, 1));
    font-weight: 600;
    color: #6b5417;
    border: 1px solid #7d632c;
    border-radius: 6px;
    padding: 4px 12px;
  }
  .qrnote {
    color: #6c665d;
    font-size: calc(14px * var(--uiScale, 1));
  }
</style>
