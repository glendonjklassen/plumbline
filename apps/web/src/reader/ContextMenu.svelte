<script lang="ts">
  import { getSession } from "../state/session.svelte";
  import { nowStamp } from "../engine/StudyEngine";
  import { dispatchLink } from "../study/links";
  import { refDisplay } from "./refname";
  import { hasChurch, shareUrl } from "../shell/church";
  import { lang, originalOf, t } from "../lib/i18n.svelte";
  import { ttsSpeak, ttsSupported } from "./tts.svelte";

  const s = getSession();

  const menu = $derived(s.contextMenu);

  const shown = $derived(menu ? refDisplay(s, menu.refKey) : "");

  function close(): void {
    s.contextMenu = null;
  }

  const copyStyle = $derived(s.config.copyStyle ?? "verseRef");

  let greek = $state<{ refKey: string; text: string } | null>(null);
  $effect(() => {
    const refKey = menu?.refKey;
    const style = copyStyle;
    if (!refKey || !s.rowsOn || !s.originalReadyFor(refKey.split(" ")[0])) return;
    void s.rpc.copy(refKey, null, style, true).then((text) => {
      if (text) greek = { refKey, text };
    });
  });
  const greekText = $derived(menu && s.rowsOn && greek?.refKey === menu.refKey ? greek.text : null);
  const COPY_ORIGINAL: Record<string, string> = { grc: "menu.copyGreek", hbo: "menu.copyHebrew" };
  const copyOriginalLabel = $derived(COPY_ORIGINAL[(menu && originalOf(menu.refKey.split(" ")[0])) || "grc"]);

  async function copy(kind: string, known: string | null = null): Promise<void> {
    const ref = menu!.refKey;
    close();
    const text = known ?? (await s.rpc.copy(ref, null, kind));
    if (text) {
      await navigator.clipboard.writeText(text);
      s.showToast(t("menu.copied"));
    }
  }

  function copyPassage(): void {
    const ref = menu!.refKey;
    close();
    s.copyPassageFrom = ref;
  }

  async function shareLink(): Promise<void> {
    const ref = menu!.refKey;
    const said = shown;
    close();
    const url = shareUrl(s.shareBase, s.church, { at: ref });
    const title = hasChurch(s.church)
      ? t("menu.shareTitleChurch", { passage: said, church: s.church.name })
      : t("menu.shareTitle", { passage: said });
    if (navigator.share) {
      try {
        await navigator.share({ title, url });
        return;
      } catch (e) {
        if ((e as DOMException | undefined)?.name === "AbortError") return;
      }
    }
    try {
      await navigator.clipboard.writeText(url);
      s.showToast(t("menu.linkCopied", { passage: said }));
    } catch {
      s.showToast(t("menu.shareBlocked"));
    }
  }

  function note(): void {
    const ref = menu!.refKey;
    close();
    void dispatchLink(s, `addnote:${ref}`);
  }

  function tagPick(): void {
    const ref = menu!.refKey;
    close();
    s.tagPickFor = ref;
  }

  function addThread(): void {
    const ref = menu!.refKey;
    close();
    void dispatchLink(s, `addthread:${ref}`);
  }

  function memorize(): void {
    const ref = menu!.refKey;
    const said = shown;
    close();
    void s.author("memoryAdd", ref, nowStamp()).then((err) => s.showToast(err ?? t("menu.memorizing", { passage: said })));
  }

  function memorizePassage(): void {
    const ref = menu!.refKey;
    close();
    s.memorizePassageFrom = ref;
  }

  async function readAloud(wholeChapter: boolean): Promise<void> {
    const ref = menu!.refKey;
    const said = wholeChapter ? shown.slice(0, shown.lastIndexOf(":")) : shown;
    close();
    const colon = ref.lastIndexOf(":");
    const space = ref.lastIndexOf(" ", colon);
    const book = ref.slice(0, space);
    const chapter = Number(ref.slice(space + 1, colon));
    const from = wholeChapter ? 1 : Number(ref.slice(colon + 1));
    const paneLang = s.panes[s.activePane]?.lang ?? "";
    const count = Number(await s.rpc.callIn(paneLang, "chapterVerseCount", book, chapter));
    const bodies: string[] = [];
    for (let v = from; v <= count; v++) {
      const verse = await s.rpc.callIn(paneLang, "verse", `${book} ${chapter}:${v}`);
      if (verse?.body) bodies.push(verse.body);
    }
    ttsSpeak(said, bodies, paneLang || lang());
  }

  let el: HTMLDivElement | undefined = $state();
  const pos = $derived.by(() => {
    if (!menu) return { x: 0, y: 0 };
    const w = el?.offsetWidth ?? 230;
    const h = el?.offsetHeight ?? 320;
    return {
      x: Math.min(menu.x, innerWidth - w - 8),
      y: Math.min(menu.y, innerHeight - h - 8),
    };
  });
</script>

{#if menu}
  <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
  <div class="backdrop" onclick={close} oncontextmenu={(e) => (e.preventDefault(), close())}></div>
  <div class="menu" bind:this={el} style:left="{pos.x}px" style:top="{pos.y}px">
    <div class="ref">{shown}</div>
    <button onclick={() => copy(copyStyle)}>{t("menu.copy")}</button>
    {#if greekText}
      <button data-copy="greek" onclick={() => copy(copyStyle, greekText)}>{t(copyOriginalLabel)}</button>
    {/if}
    <button onclick={copyPassage}>{t("menu.copyPassage")}</button>
    <button onclick={() => copy("chapter")}>{t("menu.copyChapter")}</button>
    <button onclick={shareLink}>{t("menu.shareLink")}</button>
    <hr />
    <button onclick={note}>{t("menu.note")}</button>
    <hr />
    <button onclick={tagPick}>{t("menu.tag")}</button>
    <button onclick={addThread}>{t("menu.addThread")}</button>
    <hr />
    <button onclick={memorize}>{t("menu.memorizeVerse")}</button>
    <button onclick={memorizePassage}>{t("menu.memorizePassage")}</button>
    {#if ttsSupported()}
      <hr />
      <button onclick={() => void readAloud(false)}>{t("menu.readFromHere")}</button>
      <button onclick={() => void readAloud(true)}>{t("menu.readChapter")}</button>
    {/if}
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 44;
  }
  .menu {
    position: fixed;
    z-index: 45;
    min-width: 210px;
    background: var(--popupPaper, #f2eee6);
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 9px;
    box-shadow: 0 10px 36px rgba(0, 0, 0, 0.22);
    padding: 6px;
    display: flex;
    flex-direction: column;
    max-height: calc(100dvh - 16px);
    overflow-y: auto;
  }
  .ref {
    font-size: calc(12px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
    padding: 4px 8px 6px;
    font-weight: 600;
  }
  .menu > button {
    text-align: start;
    padding: 5px 9px;
    border-radius: 5px;
    font-size: calc(14.5px * var(--uiScale, 1));
  }
  .menu > button:hover {
    background: color-mix(in srgb, var(--gold, #9e7d38) 12%, transparent);
  }
  hr {
    border: none;
    border-top: 1px solid color-mix(in srgb, var(--rule, #d8cba8) 70%, transparent);
    margin: 4px 6px;
  }
</style>
