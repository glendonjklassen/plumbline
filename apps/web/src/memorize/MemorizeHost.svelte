<script lang="ts">
  import type * as W from "../engine/wire.generated";
  import { dayDate } from "../lib/day";
  import { untrack } from "svelte";
  import { getSession } from "../state/session.svelte";
  import { localDay, nowStamp } from "../engine/StudyEngine";
  import { dispatchLink } from "../study/links";
  import ScreenBar from "../lib/ScreenBar.svelte";
  import { dateLocale, plural, t } from "../lib/i18n.svelte";

  const MAX_BLANK_LEVEL = 4;

  const s = getSession();

  const view = $derived(s.memorize);

  const open = $derived(!!view);
  const stamp = $derived.by(() => {
    void s.studyEpoch;
    return open ? nowStamp() : "";
  });

  const coverage = $derived(open ? s.q("memoryCoverage", stamp) : null);
  const dueRefs = $derived(open ? ((s.q("memoryDue", stamp)?.refs ?? []) as string[]) : []);

  async function removeCard(ref: string, label: string): Promise<void> {
    const ok = await s.askConfirm(
      t("memorize.removeAsk", { label }),
      t("memorize.removeBody"),
      t("memorize.removeCard"),
    );
    if (!ok) return;
    const err = await s.author("memoryRemove", ref);
    s.showToast(err ?? t("memorize.removed", { label }));
  }

  let addText = $state("");
  let addMissed = $state(false);
  async function addVerse(e: SubmitEvent): Promise<void> {
    e.preventDefault();
    const typed = addText.trim();
    if (!typed) return;
    const hit = await s.rpc.callIn(s.panes[s.activePane]?.lang ?? "", "search", typed);
    if (hit?.kind !== "goto" || hit.verse == null) {
      addMissed = true;
      return;
    }
    const err = await s.author("memoryAdd", `${hit.book} ${hit.chapter}:${hit.verse}`, nowStamp());
    s.showToast(err ?? t("menu.memorizing", { passage: hit.display }));
    if (!err) addText = "";
  }

  function close(): void {
    if (s.memorize && s.memorize.view !== "hub") {
      s.memorize = { view: "hub" };
      return;
    }
    s.memorize = null;
    s.screen = "explore";
  }
  const goUri = (refKey: string): string => `go:${refKey.replace(/ (?=\S*$)/, ":")}`;

  function goRef(ref: string): void {
    close();
    void dispatchLink(s, goUri(ref));
  }

  type Run = { ref: string; label: string; total: number; learned: number; due: string[]; fresh: string[]; all: string[] };
  let queue = $state<string[]>([]);
  let qi = $state(0);
  let run = $state<Run | null>(null);
  let pending = $state<string[]>([]);
  let fresh = $state<string[]>([]);
  let opening = $state(false);
  let openSeq = 0;
  type Mode = "first" | "blank" | "typed";
  const MODE_KEY = "plumbline:drillMode";
  function readMode(): Mode {
    try {
      const v = localStorage.getItem(MODE_KEY);
      return v === "blank" || v === "typed" ? v : "first";
    } catch {
      return "first";
    }
  }
  let mode = $state<Mode>(readMode());
  function pickMode(m: Mode): void {
    mode = m;
    try {
      localStorage.setItem(MODE_KEY, m);
    } catch {
    }
  }
  let level = $state(2);
  let typed = $state("");
  let score = $state<W.RecallScore | null>(null);

  $effect(() => {
    const v = view;
    if (v?.view !== "review") return;
    untrack(() => {
      queue = v.queue ? [...v.queue] : v.only ? [v.only] : [...dueRefs];
      typed = "";
      score = null;
      void openRow(0, !!v.only);
    });
  });

  async function openRow(i: number, whole = false): Promise<void> {
    const seq = ++openSeq;
    qi = i;
    run = null;
    pending = [];
    fresh = [];
    const head = queue[i];
    if (!head) {
      opening = false;
      if (s.memorize?.view === "review") s.memorize = { view: "hub" };
      return;
    }
    opening = true;
    const r = (await s.rpc.call("memoryRun", head, nowStamp()).catch(() => null)) as Run | null;
    if (seq !== openSeq) return;
    const idle = !r || (r.due.length === 0 && r.fresh.length === 0);
    if (idle && !(whole && r?.all.length)) {
      void openRow(i + 1, whole);
      return;
    }
    run = r;
    pending = idle ? [...r!.all] : [...r!.due];
    fresh = [...r!.fresh];
    opening = false;
  }

  const currentRef = $derived(view?.view === "review" ? (pending[0] ?? fresh[0]) : undefined);
  const onFresh = $derived(pending.length === 0 && fresh.length > 0);
  const drill = $derived(currentRef ? s.q("memoryDrill", currentRef, level) : null);

  const GRADES = [
    { id: "again", key: "memorize.gradeAgain" },
    { id: "hard", key: "memorize.gradeHard" },
    { id: "good", key: "memorize.gradeGood" },
    { id: "easy", key: "memorize.gradeEasy" },
  ] as const;
  const nextDays = $derived(currentRef ? (s.q("memoryNext", currentRef, stamp) as Record<string, number> | null) : null);
  function comesBack(g: (typeof GRADES)[number]["id"]): string {
    if (g === "again" && onFresh) return t("memorize.backNow");
    const n = nextDays?.[g];
    if (!n) return "";
    return n === 1 ? t("memorize.backTomorrow") : plural("memorize.backInDays.one", "memorize.backInDays.other", n);
  }

  function nextVerse(): void {
    typed = "";
    score = null;
    if (pending.length === 0 && fresh.length === 0) void openRow(qi + 1);
  }

  function grade(g: "again" | "hard" | "good" | "easy"): void {
    if (!currentRef) return;
    void s.author("memoryGrade", currentRef, g, nowStamp()).then((err) => {
      if (err) s.showToast(err);
    });
    if (pending.length > 0) pending = pending.slice(1);
    else if (g !== "again") fresh = fresh.slice(1);
    nextVerse();
  }

  function stopHere(): void {
    fresh = [];
    nextVerse();
  }
  async function check(): Promise<void> {
    if (!currentRef) return;
    score = await s.fetchQ("memoryScore", currentRef, typed);
  }

  const masteryColor: Record<string, string> = {
    new: "var(--faded, #8a8276)",
    learning: "var(--tierResearch, #b04a3a)",
    young: "var(--section, #a0894a)",
    mature: "var(--tierHuman, #6f8f6a)",
  };

  const MASTERY_STEPS: Record<string, number> = { new: 0, learning: 1, young: 2, mature: 3 };

  const MASTERY_KEY: Record<string, string> = {
    new: "memorize.masteryNew",
    learning: "memorize.masteryLearning",
    young: "memorize.masteryYoung",
    mature: "memorize.masteryMature",
  };

  type LogRow = { ref: string; label: string; days: number[]; last?: string };
  const log = $derived((coverage?.log ?? []) as LogRow[]);

  type HubRow = {
    ref: string;
    label: string;
    verses: number;
    learned: number;
    mastery: string;
    due: boolean;
    opening?: string;
  };
  const cards = $derived((coverage?.cards ?? []) as HubRow[]);
  const HUB_PAGE = 24;
  const LOG_PAGE = 20;
  const FIND_FROM = 9;
  let hubFind = $state("");
  let hubPage = $state(0);
  let logFind = $state("");
  let logPage = $state(0);
  type LogShow = "all" | "reviewed" | "forgot" | "idle";
  let logShow = $state<LogShow>("all");
  const LOG_SHOWS: { id: LogShow; key: string; has: (r: LogRow) => boolean }[] = [
    { id: "all", key: "memorize.logAll", has: () => true },
    { id: "reviewed", key: "memorize.logReviewed", has: (r) => r.days.some((d) => d !== 0) },
    { id: "forgot", key: "memorize.logForgot", has: (r) => r.days.some((d) => d === 2) },
    { id: "idle", key: "memorize.logIdle", has: (r) => r.days.every((d) => d === 0) },
  ];
  const holds = (text: string | undefined, typed: string): boolean =>
    (text ?? "").toLocaleLowerCase().includes(typed.trim().toLocaleLowerCase());
  const hubShown = $derived(cards.filter((c) => holds(c.label, hubFind) || holds(c.opening, hubFind)));
  const logShown = $derived.by(() => {
    const has = LOG_SHOWS.find((x) => x.id === logShow)!.has;
    return log.filter((r) => has(r) && holds(r.label, logFind));
  });
  function pageOf<T>(rows: T[], size: number, page: number): { rows: T[]; at: number; pages: number } {
    const pages = Math.max(1, Math.ceil(rows.length / size));
    const at = Math.min(page, pages - 1);
    return { rows: rows.slice(at * size, at * size + size), at, pages };
  }
  const hubPaged = $derived(pageOf(hubShown, HUB_PAGE, hubPage));
  const logPaged = $derived(pageOf(logShown, LOG_PAGE, logPage));
  const nf = $derived(new Intl.NumberFormat(dateLocale()));
  const fromParts = (ymd: string): Date => dayDate(ymd) ?? new Date(NaN);
  const logDays = $derived.by(() => {
    void stamp;
    const n = log[0]?.days.length ?? 0;
    const today = fromParts(localDay());
    return Array.from({ length: n }, (_, i) => {
      const d = new Date(today.getFullYear(), today.getMonth(), today.getDate() - (n - 1 - i));
      return {
        n: d.getDate(),
        month: i === 0 || d.getDate() === 1 ? d.toLocaleDateString(dateLocale(), { month: "short" }) : "",
        full: d.toLocaleDateString(dateLocale(), { weekday: "long", day: "numeric", month: "long" }),
      };
    });
  });
  const shortDay = (ymd: string): string => {
    const d = fromParts(ymd);
    const sameYear = d.getFullYear() === fromParts(localDay()).getFullYear();
    return d.toLocaleDateString(dateLocale(), { day: "numeric", month: "short", ...(sameYear ? {} : { year: "numeric" }) });
  };
  const LOG_LABEL: Record<number, string> = { 1: "memorize.logReviewed", 2: "memorize.logForgot" };
</script>

{#if view}
  <section class="screen" aria-label={t("nav.memorize")}>
    <ScreenBar
      title={view.view === "hub"
        ? t("nav.memorize")
        : view.view === "review"
          ? t("memorize.review")
          : t("memorize.stats")}
      onBack={close}
      backLabel={t("bar.back")}
      onMenu={() => (s.menuOpen = true)}
    >
      {#snippet actions()}
        {#if view.view !== "hub"}
          <button class="navbtn" onclick={() => (s.memorize = { view: "hub" })}>{t("memorize.hub")}</button>
        {/if}
      {/snippet}
    </ScreenBar>

    {#if view.view === "hub"}
      <div class="content">
        <div class="actions">
          <button
            class="primary"
            disabled={dueRefs.length === 0}
            onclick={() => {
              if (dueRefs.length > 0) s.memorize = { view: "review", queue: [...dueRefs] };
            }}
          >
            {t("memorize.reviewDue", { n: dueRefs.length })}
          </button>
          <button onclick={() => (s.memorize = { view: "stats" })}>{t("memorize.stats")}</button>
        </div>
        <form class="add" data-surface="memorize-add" onsubmit={addVerse}>
          <label for="memorize-add">{t("memorize.add")}</label>
          <div class="add-row">
            <input
              id="memorize-add"
              class="find"
              type="text"
              enterkeyhint="done"
              autocomplete="off"
              placeholder={t("memorize.addExample")}
              bind:value={addText}
              oninput={() => (addMissed = false)}
            />
            <button class="primary" type="submit" disabled={!addText.trim()}>{t("memorize.addButton")}</button>
          </div>
          {#if addMissed}<p class="empty" role="status">{t("memorize.addNone")}</p>{/if}
        </form>
        {#if cards.length === 0}
          <p class="empty">{t("memorize.empty")}</p>
        {:else}
          {#if cards.length >= FIND_FROM}
            <input
              class="find"
              type="search"
              data-surface="memorize-find"
              placeholder={t("memorize.find")}
              aria-label={t("memorize.find")}
              bind:value={hubFind}
              oninput={() => (hubPage = 0)}
            />
          {/if}
          {#if hubShown.length === 0}
            <p class="empty">{t("memorize.noMatch")}</p>
          {/if}
          <ul class="cards" data-surface="memorize-hub">
            {#each hubPaged.rows as v (v.ref)}
              <li class="card" data-ref={v.ref} data-mastery={v.mastery} data-due={v.due}>
                <div class="card-head">
                  <button class="ref" onclick={() => goRef(v.ref)}>{v.label ?? v.ref}</button>
                  {#if v.due}<span class="due">{t("memorize.due")}</span>{/if}
                  <span class="spacer"></span>
                  <button
                    class="remove"
                    title={t("memorize.removeCard")}
                    aria-label={`${t("memorize.removeCard")}: ${v.label ?? v.ref}`}
                    onclick={() => void removeCard(v.ref, v.label ?? v.ref)}>✕</button
                  >
                </div>
                {#if v.opening}<p class="opening">{v.opening}</p>{/if}
                <div class="card-foot">
                  <span class="meter" aria-hidden="true" style:--step={masteryColor[v.mastery]}>
                    {#each [1, 2, 3] as step (step)}<i class:on={(MASTERY_STEPS[v.mastery] ?? 0) >= step}></i>{/each}
                  </span>
                  <span class="mastery">{MASTERY_KEY[v.mastery] ? t(MASTERY_KEY[v.mastery]) : v.mastery}</span>
                  {#if v.verses > 1}
                    <span class="progress">{t("memorize.progress", { learned: v.learned ?? 0, n: v.verses })}</span>
                  {/if}
                  <span class="spacer"></span>
                  <button class="drill" onclick={() => (s.memorize = { view: "review", only: v.ref })}>{t("memorize.drill")}</button>
                </div>
              </li>
            {/each}
          </ul>
          {#if hubPaged.pages > 1}
            <div class="pager" data-surface="memorize-pager">
              <button disabled={hubPaged.at === 0} onclick={() => (hubPage = hubPaged.at - 1)}>{t("prayer.pagePrev")}</button>
              <span class="note">{t("prayer.pageOf", { n: nf.format(hubPaged.at + 1), total: nf.format(hubPaged.pages) })}</span>
              <button disabled={hubPaged.at >= hubPaged.pages - 1} onclick={() => (hubPage = hubPaged.at + 1)}>{t("prayer.pageNext")}</button>
            </div>
          {/if}
        {/if}
      </div>
    {:else if view.view === "review"}
      <div class="content">
        {#if !opening && currentRef && drill}
          <p class="drillref" data-surface="memorize-verse" data-ref={currentRef}>
            {drill.label ?? currentRef}
            {#if run && run.total > 1}<span class="psg" data-surface="memorize-passage">{run.label}</span>{/if}
            <span class="pos">{qi + 1} / {queue.length}</span>
            {#if onFresh && run && run.total > 1}<span class="fresh">{t("memorize.newVerse")}</span>{/if}
          </p>
          {#if drill.leadIn}
            <p class="leadin" data-surface="memorize-leadin" aria-label={t("memorize.leadIn")}>{drill.leadIn.text}</p>
          {/if}
          <div class="modes">
            <button class:checked={mode === "first"} onclick={() => pickMode("first")}>{t("memorize.modeFirst")}</button>
            <button class:checked={mode === "blank"} onclick={() => pickMode("blank")}>{t("memorize.modeBlank")}</button>
            <button class:checked={mode === "typed"} onclick={() => pickMode("typed")}>{t("memorize.modeTyped")}</button>
          </div>
          {#if mode === "first"}
            <p class="drilltext">{drill.firstLetters}</p>
          {:else if mode === "blank"}
            <p class="drilltext">{drill.blanked}</p>
            <input type="range" min="0" max={MAX_BLANK_LEVEL} bind:value={level} aria-label={t("memorize.blankLevel")} />
          {:else}
            <textarea rows="3" bind:value={typed} placeholder={t("memorize.typePlaceholder")}></textarea>
            <button class="checkbtn" onclick={() => void check()}>{t("memorize.check")}</button>
            {#if score}
              <p class="drilltext">
                {#each score.words as w, i (i)}<span
                    class:miss={!w.ok}
                    class:hit={w.ok}>{w.word}
                  </span>{/each}
              </p>
              <p class="accuracy">{t("memorize.recalled", { percent: Math.round((score.accuracy ?? 0) * 100) })}</p>
            {/if}
          {/if}
          <details class="reveal"><summary>{t("memorize.showVerse")}</summary><p class="drilltext">{drill.text}</p></details>
          <p class="ask" id="grade-ask">{t("memorize.gradeAsk")}</p>
          <div class="grades" role="group" aria-labelledby="grade-ask">
            {#each GRADES as g (g.id)}
              <button data-grade={g.id} onclick={() => grade(g.id)}>
                <span class="how">{t(g.key)}</span>
                <span class="when">{comesBack(g.id)}</span>
              </button>
            {/each}
          </div>
          {#if onFresh && run && run.total > 1}
            <button class="stop" onclick={stopHere}>{t("memorize.stopHere")}</button>
          {/if}
        {/if}
      </div>
    {:else}
      <div class="content">
        {#if log.length === 0}
          <p class="empty">{t("memorize.empty")}</p>
        {:else}
          <div class="chips" role="group" aria-label={t("memorize.stats")} data-surface="memorize-log-show">
            {#each LOG_SHOWS as show (show.id)}
              <button
                class="chip"
                class:on={logShow === show.id}
                aria-pressed={logShow === show.id}
                data-show={show.id}
                onclick={() => {
                  logShow = show.id;
                  logPage = 0;
                }}>{t(show.key)}</button
              >
            {/each}
          </div>
          {#if log.length >= FIND_FROM}
            <input
              class="find"
              type="search"
              data-surface="memorize-log-find"
              placeholder={t("memorize.find")}
              aria-label={t("memorize.find")}
              bind:value={logFind}
              oninput={() => (logPage = 0)}
            />
          {/if}
          <p class="log-key">
            <span class="dot" data-day="1"></span>{t("memorize.logReviewed")}
            <span class="dot" data-day="2"></span>{t("memorize.logForgot")}
          </p>
          {#if logShown.length === 0}
            <p class="empty">{t("memorize.noMatch")}</p>
          {/if}
          <table class="log" data-surface="memorize-log" hidden={logShown.length === 0}>
            <thead>
              <tr>
                <td></td>
                {#each logDays as d, i (i)}
                  <th scope="col" class:today={i === logDays.length - 1} title={d.full} aria-label={d.full}>
                    {#if d.month}<span class="log-month" class:end={i >= logDays.length - 2}>{d.month}</span>{/if}{d.n}
                  </th>
                {/each}
              </tr>
            </thead>
            <tbody>
              {#each logPaged.rows as row (row.ref)}
                <tr data-ref={row.ref}>
                  <th scope="row">
                    <button class="ref" onclick={() => goRef(row.ref)}>{row.label}</button>
                  </th>
                  {#if row.days.every((d) => d === 0)}
                    <td class="log-last" colspan={row.days.length}>
                      {row.last ? t("memorize.logLast", { date: shortDay(row.last) }) : t("memorize.logNever")}
                    </td>
                  {:else}
                    {#each row.days as d, i (i)}
                      <td class:today={i === row.days.length - 1}>
                        {#if LOG_LABEL[d]}<span class="dot" data-day={d} role="img" aria-label={t(LOG_LABEL[d])}></span>{/if}
                      </td>
                    {/each}
                  {/if}
                </tr>
              {/each}
            </tbody>
          </table>
          {#if logPaged.pages > 1}
            <div class="pager" data-surface="memorize-log-pager">
              <button disabled={logPaged.at === 0} onclick={() => (logPage = logPaged.at - 1)}>{t("prayer.pagePrev")}</button>
              <span class="note">{t("prayer.pageOf", { n: nf.format(logPaged.at + 1), total: nf.format(logPaged.pages) })}</span>
              <button disabled={logPaged.at >= logPaged.pages - 1} onclick={() => (logPage = logPaged.at + 1)}>{t("prayer.pageNext")}</button>
            </div>
          {/if}
        {/if}
      </div>
    {/if}
  </section>
{/if}

<style>
  .screen {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--paper, #fcf9f4);
    overflow: hidden;
  }
  .navbtn {
    color: var(--gold, #9e7d38);
    font-size: calc(13.5px * var(--uiScale, 1));
  }
  .spacer {
    flex: 1;
  }
  .content {
    padding: 12px 16px 18px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .actions {
    display: flex;
    gap: 8px;
    margin-bottom: 8px;
  }
  .actions button {
    padding: 6px 12px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 7px;
  }
  .actions .primary {
    background: var(--gold, #9e7d38);
    color: #fff;
    border-color: var(--gold, #9e7d38);
  }
  .actions .primary:disabled {
    opacity: 0.45;
  }
  .add {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-bottom: 14px;
  }
  .add label {
    font-size: calc(14px * var(--uiScale, 1));
    font-weight: 600;
    color: var(--ink, #211f1a);
  }
  .add-row {
    display: flex;
    gap: 8px;
  }
  .add-row .find {
    flex: 1 1 auto;
    min-width: 0;
    font-size: calc(16px * var(--uiScale, 1));
    padding: 10px 12px;
  }
  .add-row .primary {
    flex: 0 0 auto;
    padding: 10px 18px;
    border: 1px solid var(--gold, #9e7d38);
    border-radius: 7px;
    background: var(--gold, #9e7d38);
    color: #fff;
    font-size: calc(15px * var(--uiScale, 1));
  }
  .add-row .primary:disabled {
    opacity: 0.45;
  }
  .empty {
    color: var(--faded, #8a8276);
    font-size: calc(14px * var(--uiScale, 1));
  }
  .cards {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 260px), 1fr));
    gap: 10px;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
    padding: 10px 12px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 10px;
    background: color-mix(in srgb, var(--rule, #d8cba8) 12%, var(--paper, #fcf9f4));
  }
  .card[data-due="true"] {
    border-inline-start: 3px solid var(--tierResearch, #b04a3a);
  }
  .card-head,
  .card-foot {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .ref {
    color: var(--gold, #9e7d38);
  }
  .card .ref {
    font-weight: 600;
    font-size: calc(15.5px * var(--uiScale, 1));
    text-align: start;
  }
  .opening {
    margin: 0;
    font-size: calc(15px * var(--uiScale, 1));
    line-height: 1.4;
    color: var(--ink, #211f1a);
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .meter {
    display: inline-flex;
    gap: 3px;
  }
  .meter i {
    width: calc(14px * var(--uiScale, 1));
    height: calc(5px * var(--uiScale, 1));
    border-radius: 3px;
    background: color-mix(in srgb, var(--rule, #d8cba8) 80%, transparent);
  }
  .meter i.on {
    background: var(--step, var(--tierHuman, #6f8f6a));
  }
  .find {
    width: 100%;
    padding: 7px 10px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 7px;
    background: var(--paper, #fcf9f4);
    color: var(--ink, #211f1a);
    font-size: calc(14px * var(--uiScale, 1));
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chip {
    padding: 4px 11px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 999px;
    font-size: calc(13px * var(--uiScale, 1));
  }
  .chip.on {
    border-color: var(--gold, #9e7d38);
    color: var(--gold, #9e7d38);
  }
  .pager {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 12px;
    margin-top: 8px;
  }
  .pager button {
    padding: 6px 12px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 7px;
  }
  .pager button:disabled {
    opacity: 0.45;
  }
  .pager .note {
    color: var(--faded, #8a8276);
    font-size: calc(13px * var(--uiScale, 1));
    font-variant-numeric: tabular-nums;
  }
  .ref:hover {
    text-decoration: underline;
  }
  .mastery {
    font-size: calc(12px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .due {
    font-size: calc(11px * var(--uiScale, 1));
    color: var(--tierResearch, #b04a3a);
    border: 1px solid currentColor;
    border-radius: 4px;
    padding: 0 4px;
  }
  .drill {
    padding: 4px 12px;
    border: 1px solid var(--gold, #9e7d38);
    border-radius: 7px;
    font-size: calc(13px * var(--uiScale, 1));
    color: var(--gold, #9e7d38);
  }
  .remove {
    color: var(--faded, #8a8276);
    font-size: calc(12px * var(--uiScale, 1));
  }
  .progress {
    font-size: calc(12px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
    font-variant-numeric: tabular-nums;
  }
  .drillref {
    font-weight: 600;
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 8px;
  }
  .fresh {
    font-weight: 400;
    font-size: calc(11px * var(--uiScale, 1));
    color: var(--gold, #9e7d38);
    border: 1px solid currentColor;
    border-radius: 4px;
    padding: 0 4px;
  }
  .leadin {
    color: var(--faded, #8a8276);
    font-size: calc(15px * var(--uiScale, 1));
    line-height: 1.45;
  }
  .stop {
    align-self: flex-start;
    padding: 6px 12px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 7px;
    color: var(--faded, #8a8276);
    font-size: calc(13px * var(--uiScale, 1));
  }
  .pos,
  .psg {
    color: var(--faded, #8a8276);
    font-weight: 400;
    font-size: calc(12.5px * var(--uiScale, 1));
  }
  .modes {
    display: flex;
    gap: 6px;
  }
  .modes button {
    padding: 3px 10px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 6px;
    font-size: calc(13px * var(--uiScale, 1));
  }
  .modes button.checked {
    border-color: var(--gold, #9e7d38);
    color: var(--gold, #9e7d38);
  }
  .drilltext {
    font-size: calc(17px * var(--uiScale, 1));
    line-height: 1.5;
  }
  .drilltext .miss {
    color: var(--tierResearch, #b04a3a);
    text-decoration: underline;
  }
  .drilltext .hit {
    color: var(--tierHuman, #6f8f6a);
  }
  textarea {
    width: 100%;
    background: var(--paper, #fcf9f4);
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 6px;
    padding: 6px 8px;
    resize: vertical;
  }
  .checkbtn {
    align-self: flex-start;
    padding: 4px 12px;
    border: 1px solid var(--gold, #9e7d38);
    color: var(--gold, #9e7d38);
    border-radius: 6px;
  }
  .accuracy {
    color: var(--faded, #8a8276);
    font-size: calc(13px * var(--uiScale, 1));
  }
  .reveal summary {
    cursor: pointer;
    color: var(--faded, #8a8276);
    font-size: calc(13px * var(--uiScale, 1));
  }
  .ask {
    margin-top: 8px;
    color: var(--faded, #8a8276);
    font-size: calc(13px * var(--uiScale, 1));
  }
  .grades {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 8px;
  }
  @media (max-width: 560px) {
    .grades {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
  .grades button {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    padding: 7px 4px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 7px;
  }
  .grades .how {
    font-weight: 600;
  }
  .grades .when {
    min-height: 1.2em;
    color: var(--faded, #8a8276);
    font-size: calc(12px * var(--uiScale, 1));
  }
  .grades button:hover {
    border-color: var(--gold, #9e7d38);
  }
  .log {
    table-layout: fixed;
    border-collapse: collapse;
    width: 100%;
    font-size: calc(14px * var(--uiScale, 1));
  }
  .log thead th {
    font-size: calc(10.5px * var(--uiScale, 1));
    font-weight: 400;
    color: var(--faded, #8a8276);
    width: calc(16px * var(--uiScale, 1));
    padding: 0 0 4px;
    text-align: center;
    vertical-align: bottom;
  }
  .log-month {
    display: flex;
    white-space: nowrap;
  }
  .log-month.end {
    justify-content: flex-end;
  }
  .log tbody th {
    text-align: start;
    font-weight: 400;
    padding: 5px 10px 5px 0;
  }
  .log tbody tr {
    border-top: 1px solid color-mix(in srgb, var(--rule, #d8cba8) 55%, transparent);
  }
  .log td {
    padding: 0;
    text-align: center;
    vertical-align: middle;
  }
  .log .today {
    background: color-mix(in srgb, var(--gold, #9e7d38) 10%, transparent);
  }
  .log td.log-last {
    text-align: start;
    font-size: calc(12.5px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .log-key {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0 0 8px;
    font-size: calc(12.5px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .log-key .dot:not(:first-child) {
    margin-inline-start: 10px;
  }
  .dot {
    display: inline-block;
    width: calc(8px * var(--uiScale, 1));
    height: calc(8px * var(--uiScale, 1));
    border-radius: 50%;
    background: var(--tierHuman, #6f8f6a);
  }
  .dot[data-day="2"] {
    background: var(--tierResearch, #b04a3a);
  }
</style>
