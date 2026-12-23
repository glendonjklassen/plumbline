<script lang="ts">
  import type * as W from "../engine/wire.generated";
  import { getSession } from "../state/session.svelte";
  import ScreenBar from "../lib/ScreenBar.svelte";
  import { dispatchLink } from "../study/links";
  import { dateLocale, lang, plural, t } from "../lib/i18n.svelte";
  import { localDay } from "../engine/StudyEngine";
  import { PLAN_ICONS, planColorStyle, planIconPath } from "./planLook";

  const s = getSession();

  const plans = $derived.by(() => {
    void s.studyEpoch;
    return s.q("plans", "");
  });

  const schedules = $derived(((plans?.running ?? [])).filter((p) => p.kind !== "conceptStudy"));

  const devotionals = $derived.by(() => {
    void s.studyEpoch;
    return s.q("devotionals", lang(), localDay());
  });
  const runningDevotionals = $derived(((devotionals?.running ?? [])) ?? []);
  const currentSchedules = $derived(schedules.filter((p) => p.today || p.held));
  const finishedSchedules = $derived(schedules.filter((p) => !p.today && !p.held));
  const currentDevotionals = $derived(runningDevotionals.filter((d) => d.today));
  const finishedDevotionals = $derived(runningDevotionals.filter((d) => !d.today));

  const TABS = ["current", "start", "finished"] as const;
  type Tab = (typeof TABS)[number];
  const TAB_LABEL: Record<Tab, string> = {
    current: "plans.tabCurrent",
    start: "plans.available",
    finished: "plans.tabFinished",
  };
  let tab = $state<Tab | null>(null);
  $effect(() => {
    if (tab === null && plans != null && devotionals != null && today != null) {
      const memorizing = todayRefs.length > 0 || reviewedToday > 0 || dueTotal > 0;
      tab = currentSchedules.length > 0 || currentDevotionals.length > 0 || memorizing ? "current" : "start";
    }
  });
  async function startBuiltin(b: W.WireBuiltin): Promise<void> {
    if (await s.startPlan({ id: b.id, class: b.class, name: t(b.nameKey) })) tab = "current";
  }
  async function startBooklet(b: W.WireBooklet): Promise<void> {
    await s.startDevotional({ id: b.id, name: b.name });
    tab = "current";
  }
  async function startAgain(p: W.WireRunning): Promise<void> {
    if (await s.restartPlan(p.id, planName(p))) tab = "current";
  }
  const offerableDevotionals = $derived.by(() => {
    const running = new Set(runningDevotionals.map((r) => r.id));
    return (((devotionals?.catalogue ?? [])) ?? []).filter((b) => !running.has(b.id));
  });

  let heldToday: W.WireMemoryToday | null = null;
  const today = $derived.by(() => {
    const q = s.memoryToday();
    if (q == null) return heldToday;
    return (heldToday = q);
  });
  const todayRefs = $derived((today?.refs ?? []) as string[]);
  const reviewedToday = $derived(Number(today?.reviewedToday ?? 0));
  const dueTotal = $derived(Number(today?.dueTotal ?? 0));

  function reviewToday(): void {
    if (todayRefs.length === 0) return;
    s.memorize = { view: "review", queue: todayRefs };
    s.screen = "memorize";
  }

  function offerable(p: W.WirePlans | null): W.WireBuiltin[] {
    const runningClasses = new Set((p?.running ?? []).map((r) => r.class).filter(Boolean));
    return (p?.builtins ?? []).filter((b) => !b.retired && !runningClasses.has(b.class));
  }

  function planName(p: W.WireRunning): string {
    if (p.name) return p.name;
    const b = ((plans?.builtins ?? [])).find((x) => x.id === p.id);
    return b ? t(b.nameKey) : p.id;
  }

  let lookOpen = $state<string | null>(null);
  const iconTokens = $derived((((plans?.icons ?? []) as string[]) ?? []).filter((tok) => tok in PLAN_ICONS));
  const colorTokens = $derived(((plans?.colors ?? []) as string[]) ?? []);
  function builtinIcon(id: string): string {
    const b = ((plans?.builtins ?? [])).find((x) => x.id === id);
    return typeof b?.icon === "string" ? b.icon : "flag";
  }

  let customOpen = $state(false);
  let chosenParts = $state(new Set<string>());
  let ranges = $state<[string, number, number][]>([]);
  let fromBook = $state(s.hasBook("Gen") ? "Gen" : "Matt");
  let fromCh = $state(1);
  let toBook = $state(s.hasBook("Gen") ? "Gen" : "Matt");
  let toCh = $state(1);
  let days = $state(30);
  let ownName = $state("");

  type Book = { id: string; name: string; chapters: number };
  const books = $derived(((s.q("toc")?.books ?? []) as Book[]).filter((b) => b.chapters > 0));
  const parts = $derived(((plans?.parts ?? []) as { id: string; name: string; books: string[] }[]) ?? []);
  const bookIndex = (id: string): number => books.findIndex((b) => b.id === id);
  const bookName = (id: string): string => books.find((b) => b.id === id)?.name ?? id;
  const chaptersOf = (id: string): number => books.find((b) => b.id === id)?.chapters ?? 0;

  function togglePart(id: string): void {
    const next = new Set(chosenParts);
    if (!next.delete(id)) next.add(id);
    chosenParts = next;
  }

  function addRange(): void {
    let [a, ac, z, zc] = [fromBook, fromCh, toBook, toCh];
    if (bookIndex(a) > bookIndex(z) || (a === z && ac > zc)) [a, ac, z, zc] = [z, zc, a, ac];
    const clamp = (b: string, c: number) => Math.min(Math.max(1, Math.floor(c || 1)), chaptersOf(b) || 1);
    ac = clamp(a, ac);
    zc = clamp(z, zc);
    const out: [string, number, number][] = [];
    if (a === z) out.push([a, ac, zc]);
    else {
      out.push([a, ac, chaptersOf(a)]);
      for (let i = bookIndex(a) + 1; i < bookIndex(z); i++) out.push([books[i].id, 1, books[i].chapters]);
      out.push([z, 1, zc]);
    }
    ranges = [...ranges, ...out];
  }
  function removeRange(i: number): void {
    ranges = ranges.filter((_, k) => k !== i);
  }
  function rangeLabel([b, f, l]: [string, number, number]): string {
    if (f === 1 && l === chaptersOf(b)) return bookName(b);
    if (f === l) return t("ref.chapter", { book: bookName(b), chapter: f });
    return `${bookName(b)} ${f}–${l}`;
  }

  const spans = $derived.by((): [string, number, number][] => {
    const out: [string, number, number][] = [];
    for (const p of parts) {
      if (!chosenParts.has(p.id)) continue;
      for (const b of p.books) {
        const n = chaptersOf(b);
        if (n > 0) out.push([b, 1, n]);
      }
    }
    return [...out, ...ranges];
  });
  const chapterTotal = $derived.by(() => {
    const seen = new Set<string>();
    for (const [b, f, l] of spans) for (let c = f; c <= l; c++) seen.add(`${b} ${c}`);
    return seen.size;
  });
  const perDay = $derived(days >= 1 && chapterTotal > 0 ? chapterTotal / days : 0);
  const nf = $derived(new Intl.NumberFormat(lang()));
  const nf1 = $derived(new Intl.NumberFormat(lang(), { maximumFractionDigits: 1 }));
  const canStart = $derived(chapterTotal > 0 && days >= 1);

  function resetBuilder(): void {
    customOpen = false;
    chosenParts = new Set();
    ranges = [];
    days = 30;
    ownName = "";
  }
  async function startCustom(): Promise<void> {
    if (!canStart) return;
    const label = [...parts.filter((p) => chosenParts.has(p.id)).map((p) => p.name), ...ranges.map(rangeLabel)].join(" · ");
    const plain = spans.map(([b, f, l]): [string, number, number] => [b, Number(f), Number(l)]);
    const ok = await s.startCustomPlan(plain, Math.floor(Number(days)), label, ownName);
    if (ok) {
      resetBuilder();
      tab = "current";
    }
  }

  function startedOn(stamp: string): string {
    const d = new Date(stamp);
    if (isNaN(d.getTime())) return stamp.slice(0, 10);
    return d.toLocaleDateString(dateLocale(), { day: "numeric", month: "short", year: "numeric" });
  }

  const goUri = (refKey: string): string => `go:${refKey.replace(/ (?=\S*$)/, ":")}`;
  function onLink(uri: string, ev: MouseEvent): void {
    void dispatchLink(s, uri, ev);
  }

  function close(): void {
    s.screen = "explore";
  }
</script>

<section class="screen" aria-label={t("plans.title")}>
  <ScreenBar title={t("plans.title")} onBack={close} onMenu={() => (s.menuOpen = true)} />
  <div class="content">
    <div class="inner">
      <div class="tabs" role="group" aria-label={t("plans.title")} data-surface="plans-tabs">
        {#each TABS as id (id)}
          <button class="chip" class:on={tab === id} aria-pressed={tab === id} data-tab={id} onclick={() => (tab = id)}>
            {t(TAB_LABEL[id])}
          </button>
        {/each}
      </div>
      {#if tab === "current"}
      {#if currentDevotionals.length === 0 && currentSchedules.length === 0}
        <p class="hint first">{t("plans.empty")}</p>
      {/if}
      {#if currentDevotionals.length > 0}
        <h3 class="sub">{t("devotional.heading")}</h3>
      {/if}
      {#each currentDevotionals as d (d.id)}
        <div class="plan-card" class:paused={d.paused}>
          <div class="plan-head">
            <span class="plan-name">{d.name}</span>
            <span class="plan-prog">{t("devotional.progress", { done: d.daysDone, total: d.daysTotal })}</span>
          </div>
          <p class="plan-started">
            {t("plans.startedOn", { date: startedOn(d.started) })}{#if d.paused}
              · {t("plans.pausedBadge")}{/if}
          </p>
          {#if !d.paused && d.today}
            <button class="plan-today" onclick={() => s.openDevotional(d.id, d.today?.day ?? 1)}>
              {t("devotional.dayOf", { day: d.today.day, total: d.daysTotal })} · {d.today.title}
            </button>
          {:else if !d.paused}
            <p class="plan-done">{t("devotional.finished")}</p>
          {/if}
          <div class="plan-actions">
            {#if d.today}
              {#if d.paused}
                <button onclick={() => s.setDevotionalPaused(d.id, false, d.name)}>{t("plans.resume")}</button>
              {:else}
                <button onclick={() => s.setDevotionalPaused(d.id, true, d.name)}>{t("plans.pause")}</button>
              {/if}
            {/if}
            <button class="danger" onclick={() => s.stopDevotional(d.id, d.name)}>{t("plans.stop")}</button>
          </div>
        </div>
      {/each}
      {#if currentSchedules.length > 0}
        <h3 class="sub">{t("plans.running")}</h3>
      {/if}
      {#each currentSchedules as p (p.id)}
        <div class="plan-card" class:paused={p.paused} data-plan={p.id}>
          <div class="plan-head">
            <span class="plan-name">
              <svg class="plan-icon" viewBox="0 0 24 24" aria-hidden="true" style={planColorStyle(p.color)}><path d={planIconPath(p.icon)} /></svg>
              {planName(p)}
            </span>
            {#if !p.held}
              <span class="plan-prog">{t("plans.dayProgress", { done: p.scheduleProgress?.[0] ?? 0, total: p.scheduleProgress?.[1] ?? 0 })}</span>
            {/if}
          </div>
          <p class="plan-started">
            {t("plans.startedOn", { date: startedOn(p.started) })}{#if p.paused}
              · {t("plans.pausedBadge")}{/if}{#if p.timesFinished > 0}
              · {plural("plans.timesFinished.one", "plans.timesFinished.other", p.timesFinished, { n: nf.format(p.timesFinished) })}{/if}
          </p>
          {#if p.held}
            <p class="plan-done" data-plan-held>{t("own.planNeedsBooks")}</p>
          {:else if !p.paused && p.today}
            <button class="plan-today" onclick={(e) => p.today?.chapters[0] && onLink(goUri(`${p.today.chapters[0].book} ${p.today.chapters[0].chapter}:1`), e)}>
              {t("plans.today", { chapters: p.today.chapters.map((c) => c.display).join(", ") })}
            </button>
          {:else if !p.paused}
            <p class="plan-done">{t("plans.finished")}</p>
          {/if}
          <div class="plan-actions">
            {#if p.today}
              {#if p.paused}
                <button onclick={() => s.setPlanPaused(p.id, false, planName(p))}>{t("plans.resume")}</button>
              {:else}
                <button onclick={() => s.setPlanPaused(p.id, true, planName(p))}>{t("plans.pause")}</button>
              {/if}
            {/if}
            <button onclick={() => s.renamePlan(p.id, planName(p), p.named === true)}>{t("plans.rename")}</button>
            <button
              aria-expanded={lookOpen === p.id}
              aria-controls="plan-look-{p.id}"
              onclick={() => (lookOpen = lookOpen === p.id ? null : p.id)}
            >
              {t("plans.appearance")}
            </button>
            <button class="danger" onclick={() => s.stopPlan(p.id, planName(p))}>{t("plans.stop")}</button>
          </div>
          {#if lookOpen === p.id}
            <div class="look" id="plan-look-{p.id}" data-surface="plan-look">
              <h4 class="bsub">{t("plans.icon")}</h4>
              <div class="picks" role="group" aria-label={t("plans.icon")}>
                {#each iconTokens as tok (tok)}
                  <button
                    class="pick"
                    class:on={p.icon === tok}
                    aria-pressed={p.icon === tok}
                    aria-label={t(`plans.icon.${tok}`)}
                    title={t(`plans.icon.${tok}`)}
                    style={planColorStyle(p.color)}
                    onclick={() => s.setPlanAppearance(p.id, tok, p.color ?? null)}
                  >
                    <svg viewBox="0 0 24 24" aria-hidden="true"><path d={PLAN_ICONS[tok]} /></svg>
                  </button>
                {/each}
              </div>
              <h4 class="bsub">{t("plans.color")}</h4>
              <div class="picks" role="group" aria-label={t("plans.color")}>
                <button
                  class="pick swatch"
                  class:on={!p.color}
                  aria-pressed={!p.color}
                  aria-label={t("plans.colorDefault")}
                  title={t("plans.colorDefault")}
                  onclick={() => s.setPlanAppearance(p.id, p.icon, null)}
                ></button>
                {#each colorTokens as tok (tok)}
                  <button
                    class="pick swatch"
                    class:on={p.color === tok}
                    aria-pressed={p.color === tok}
                    aria-label={t(`plans.color.${tok}`)}
                    title={t(`plans.color.${tok}`)}
                    style={planColorStyle(tok)}
                    onclick={() => s.setPlanAppearance(p.id, p.icon, tok)}
                  ></button>
                {/each}
              </div>
            </div>
          {/if}
        </div>
      {/each}

      <h3 class="sub">{t("memorize.title")}</h3>
      <div class="plan-card" data-surface="memory-today">
        <div class="plan-head">
          <span class="plan-name">{t("memorize.title")}</span>
          <span class="plan-prog">
            {s.memorizePerDay > 0
              ? t("memorize.todayProgress", { done: reviewedToday, cap: s.memorizePerDay })
              : t("memorize.todayReviewed", { done: reviewedToday })}
          </span>
        </div>
        {#if todayRefs.length > 0}
          <button class="plan-today" onclick={reviewToday}>
            {plural("memorize.todayDue.one", "memorize.todayDue.other", todayRefs.length)}
          </button>
        {:else if dueTotal > 0 || reviewedToday > 0}
          <p class="plan-done">{t("memorize.todayDone")}</p>
        {:else}
          <p class="plan-done">{t("memorize.nothingDue")}</p>
        {/if}
      </div>
      {:else if tab === "start"}
      <div class="first"></div>
      {#each offerable(plans) as b (b.id)}
        <button class="plan-builtin" onclick={() => startBuiltin(b)}>
          <span class="plan-name">
            <svg class="plan-icon" viewBox="0 0 24 24" aria-hidden="true"><path d={planIconPath(builtinIcon(b.id))} /></svg>
            {t(b.nameKey)}
          </span>
          <span class="plan-add">{t("plans.start")}</span>
        </button>
      {/each}
      {#if offerable(plans).length === 0}
        <p class="hint">{t("plans.classFull")}</p>
      {/if}
      {#if !customOpen}
        <button class="plan-builtin" onclick={() => (customOpen = true)} data-surface="custom-plan-open">
          <span class="plan-name">{t("plans.custom")}</span>
          <span class="plan-add">{t("plans.start")}</span>
        </button>
      {:else}
        <div class="plan-card builder" data-surface="custom-plan">
          <div class="plan-head"><span class="plan-name">{t("plans.custom")}</span></div>
          <p class="hint">{t("plans.customHint")}</p>

          <label class="rlabel name">{t("plans.name")}
            <input type="text" maxlength="60" bind:value={ownName} aria-label={t("plans.name")} />
          </label>

          <h4 class="bsub">{t("plans.customParts")}</h4>
          <div class="chips" role="group" aria-label={t("plans.customParts")}>
            {#each parts as p (p.id)}
              <button class="chip" class:on={chosenParts.has(p.id)} aria-pressed={chosenParts.has(p.id)} onclick={() => togglePart(p.id)}>
                {p.name}
              </button>
            {/each}
          </div>

          <h4 class="bsub">{t("plans.customRange")}</h4>
          <div class="range" role="group" aria-label={t("plans.customRange")}>
            <label class="rlabel">{t("plans.customFrom")}
              <select bind:value={fromBook} onchange={() => (fromCh = Math.min(fromCh, chaptersOf(fromBook) || 1))} aria-label={t("plans.customFrom")}>
                {#each books as b (b.id)}<option value={b.id}>{b.name}</option>{/each}
              </select>
              <input type="number" min="1" max={chaptersOf(fromBook) || 1} bind:value={fromCh} aria-label={t("plans.customFrom")} />
            </label>
            <label class="rlabel">{t("plans.customTo")}
              <select bind:value={toBook} onchange={() => (toCh = Math.min(toCh, chaptersOf(toBook) || 1))} aria-label={t("plans.customTo")}>
                {#each books as b (b.id)}<option value={b.id}>{b.name}</option>{/each}
              </select>
              <input type="number" min="1" max={chaptersOf(toBook) || 1} bind:value={toCh} aria-label={t("plans.customTo")} />
            </label>
            <button class="badd" onclick={addRange}>{t("plans.customAdd")}</button>
          </div>

          <h4 class="bsub">{t("plans.customChosen")}</h4>
          {#if spans.length === 0}
            <p class="hint">{t("plans.customNone")}</p>
          {:else}
            <ul class="chosen">
              {#each parts.filter((p) => chosenParts.has(p.id)) as p (p.id)}
                <li><span>{p.name}</span><button class="bx" aria-label={t("plans.customRemove", { name: p.name })} onclick={() => togglePart(p.id)}>✕</button></li>
              {/each}
              {#each ranges as r, i (i)}
                <li><span>{rangeLabel(r)}</span><button class="bx" aria-label={t("plans.customRemove", { name: rangeLabel(r) })} onclick={() => removeRange(i)}>✕</button></li>
              {/each}
            </ul>
          {/if}

          <label class="rlabel days">{t("plans.customDays")}
            <input type="number" min="1" max="3650" bind:value={days} aria-label={t("plans.customDays")} />
          </label>
          {#if chapterTotal > 0}
            <p class="summary">{t("plans.customSummary", { chapters: nf.format(chapterTotal), perDay: nf1.format(perDay) })}</p>
          {/if}
          <div class="plan-actions">
            <button onclick={resetBuilder}>{t("plans.customCancel")}</button>
            <button class="primary" disabled={!canStart} onclick={startCustom}>{t("plans.customStart")}</button>
          </div>
        </div>
      {/if}

      <h3 class="sub">{t("devotional.heading")}</h3>
      {#if offerableDevotionals.length === 0 && runningDevotionals.length === 0}
        <p class="hint">{t("devotional.noneYet")}</p>
      {/if}
      {#each offerableDevotionals as b (b.id)}
        <button class="plan-builtin" onclick={() => startBooklet(b)}>
          <span class="plan-name">
            {b.name}
            {#if !b.translated}<span class="plan-note">{t("devotional.untranslated")}</span>{/if}
          </span>
          <span class="plan-add">{t("devotional.start")}</span>
        </button>
      {/each}
      {:else if tab === "finished"}
      {#if finishedSchedules.length === 0 && finishedDevotionals.length === 0}
        <p class="hint first">{t("plans.noneFinished")}</p>
      {:else}
        <div class="first"></div>
      {/if}
      {#each finishedSchedules as p (p.id)}
        <div class="plan-card" data-plan={p.id}>
          <div class="plan-head">
            <span class="plan-name">
              <svg class="plan-icon" viewBox="0 0 24 24" aria-hidden="true" style={planColorStyle(p.color)}><path d={planIconPath(p.icon)} /></svg>
              {planName(p)}
            </span>
            <span class="plan-prog">{t("plans.dayProgress", { done: p.scheduleProgress?.[0] ?? 0, total: p.scheduleProgress?.[1] ?? 0 })}</span>
          </div>
          <p class="plan-done">
            {plural("plans.timesFinished.one", "plans.timesFinished.other", p.timesFinished + 1, { n: nf.format(p.timesFinished + 1) })}
          </p>
          <div class="plan-actions">
            <button class="primary" onclick={() => startAgain(p)}>{t("plans.again")}</button>
            <button onclick={() => s.renamePlan(p.id, planName(p), p.named === true)}>{t("plans.rename")}</button>
            <button class="danger" onclick={() => s.removePlan(p.id, planName(p))}>{t("plans.remove")}</button>
          </div>
        </div>
      {/each}
      {#each finishedDevotionals as d (d.id)}
        <div class="plan-card" class:paused={d.paused}>
          <div class="plan-head">
            <span class="plan-name">{d.name}</span>
            <span class="plan-prog">{t("devotional.progress", { done: d.daysDone, total: d.daysTotal })}</span>
          </div>
          <p class="plan-started">
            {t("plans.startedOn", { date: startedOn(d.started) })}{#if d.paused}
              · {t("plans.pausedBadge")}{/if}
          </p>
          {#if !d.paused && d.today}
            <button class="plan-today" onclick={() => s.openDevotional(d.id, d.today?.day ?? 1)}>
              {t("devotional.dayOf", { day: d.today.day, total: d.daysTotal })} · {d.today.title}
            </button>
          {:else if !d.paused}
            <p class="plan-done">{t("devotional.finished")}</p>
          {/if}
          <div class="plan-actions">
            {#if d.today}
              {#if d.paused}
                <button onclick={() => s.setDevotionalPaused(d.id, false, d.name)}>{t("plans.resume")}</button>
              {:else}
                <button onclick={() => s.setDevotionalPaused(d.id, true, d.name)}>{t("plans.pause")}</button>
              {/if}
            {/if}
            <button class="danger" onclick={() => s.stopDevotional(d.id, d.name)}>{t("plans.stop")}</button>
          </div>
        </div>
      {/each}
      {/if}
    </div>
  </div>
</section>

<style>
  .screen {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--paper, #fcf9f4);
    font-size: calc(16px * var(--uiScale, 1));
  }
  .content {
    flex: 1;
    overflow-y: auto;
    padding: 8px 20px 48px;
  }
  .inner {
    max-width: 560px;
    margin: 0 auto;
  }
  .sub {
    margin: 30px 0 10px;
    font-size: calc(13.5px * var(--uiScale, 1));
    color: var(--section-header, #a0894a);
    font-variant: small-caps;
    letter-spacing: 0.04em;
  }
  .sub:first-child {
    margin-top: 10px;
  }
  .tabs {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
    margin: 6px 0 0;
  }
  .tabs .chip {
    padding: 9px 4px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    cursor: pointer;
  }
  .first {
    margin-top: 18px;
  }
  .tabs + .sub {
    margin-top: 18px;
  }
  .plan-actions {
    flex-wrap: wrap;
  }
  .rlabel.name input {
    width: 100%;
    box-sizing: border-box;
  }
  .hint {
    color: var(--faded, #8a8276);
    font-size: calc(13.5px * var(--uiScale, 1));
    line-height: 1.5;
    margin: 0 0 12px;
  }
  .plan-card {
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 10px;
    padding: 16px 18px;
    margin-bottom: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    background: var(--popupPaper, #f2eee6);
  }
  .plan-card.paused {
    background: transparent;
    border-style: dashed;
  }
  .plan-started {
    color: var(--faded, #8a8276);
    font-size: calc(12.5px * var(--uiScale, 1));
    margin: -6px 0 0;
  }
  .plan-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 12px;
  }
  .plan-name {
    font-weight: 600;
    font-size: calc(15.5px * var(--uiScale, 1));
  }
  .plan-icon {
    width: calc(18px * var(--uiScale, 1));
    height: calc(18px * var(--uiScale, 1));
    fill: currentColor;
    color: var(--gold, #9e7d38);
    vertical-align: -3px;
    margin-inline-end: 6px;
  }
  .plan-prog {
    color: var(--faded, #8a8276);
    font-size: calc(13px * var(--uiScale, 1));
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .plan-today {
    text-align: start;
    color: var(--gold, #9e7d38);
    background: none;
    border: none;
    padding: 0;
    cursor: pointer;
    font-size: calc(14px * var(--uiScale, 1));
  }
  .plan-done {
    color: var(--faded, #8a8276);
    font-size: calc(13.5px * var(--uiScale, 1));
    margin: 0;
  }
  .plan-actions {
    display: flex;
    gap: 10px;
  }
  .plan-actions button,
  .plan-builtin {
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 6px;
    padding: 7px 14px;
    background: var(--paper, #fcf9f4);
    color: var(--ink, #211f1a);
    cursor: pointer;
    font-size: calc(13.5px * var(--uiScale, 1));
  }
  .plan-actions button.danger {
    color: var(--tier-research, #b04a3a);
    border-color: color-mix(in srgb, var(--tier-research, #b04a3a) 60%, var(--rule, #d8cba8));
  }
  .plan-builtin {
    display: flex;
    justify-content: space-between;
    align-items: center;
    width: 100%;
    gap: 12px;
    margin-bottom: 8px;
    padding: 12px 16px;
    border-radius: 10px;
    text-align: start;
  }
  .plan-builtin:hover {
    border-color: var(--gold, #9e7d38);
  }
  .plan-note {
    display: block;
    color: var(--faded, #8a8276);
    font-size: calc(12.5px * var(--uiScale, 1));
  }
  .plan-builtin .plan-add {
    color: var(--gold, #9e7d38);
    font-size: calc(13px * var(--uiScale, 1));
    white-space: nowrap;
  }
  .look {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-top: 4px;
    border-top: 1px solid var(--rule, #d8cba8);
  }
  .picks {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .pick {
    width: calc(40px * var(--uiScale, 1));
    height: calc(40px * var(--uiScale, 1));
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 8px;
    background: var(--paper, #fcf9f4);
    color: var(--gold, #9e7d38);
    cursor: pointer;
    padding: 0;
  }
  .pick svg {
    width: calc(22px * var(--uiScale, 1));
    height: calc(22px * var(--uiScale, 1));
    fill: currentColor;
  }
  .pick.on {
    border-color: currentColor;
    box-shadow: inset 0 0 0 1px currentColor;
  }
  .swatch {
    border-radius: 999px;
  }
  .swatch::before {
    content: "";
    width: calc(22px * var(--uiScale, 1));
    height: calc(22px * var(--uiScale, 1));
    border-radius: 999px;
    background: currentColor;
  }

  .builder .hint {
    margin: 0;
  }
  .bsub {
    margin: 6px 0 0;
    font-size: calc(12.5px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
    font-weight: 600;
    letter-spacing: 0.03em;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chip {
    font-size: calc(13px * var(--uiScale, 1));
    padding: 6px 10px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 6px;
    background: var(--paper, #fcf9f4);
    color: var(--faded, #8a8276);
  }
  .chip.on {
    color: var(--gold, #9e7d38);
    border-color: var(--gold, #9e7d38);
    background: color-mix(in srgb, var(--gold, #9e7d38) 12%, transparent);
  }
  .range {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 8px 12px;
  }
  .rlabel {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: calc(12.5px * var(--uiScale, 1));
    color: var(--faded, #8a8276);
  }
  .rlabel select,
  .rlabel input {
    font-size: calc(14px * var(--uiScale, 1));
    padding: 6px 8px;
    border: 1px solid var(--rule, #d8cba8);
    border-radius: 6px;
    background: var(--paper, #fcf9f4);
    color: var(--ink, #211f1a);
  }
  .rlabel input {
    width: 5.5em;
  }
  .rlabel select {
    max-width: 11em;
  }
  .badd,
  .plan-actions button.primary {
    border: 1px solid var(--gold, #9e7d38);
    border-radius: 6px;
    padding: 7px 14px;
    background: var(--paper, #fcf9f4);
    color: var(--gold, #9e7d38);
    font-size: calc(13.5px * var(--uiScale, 1));
  }
  .plan-actions button.primary:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .chosen {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .chosen li {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    padding: 4px 0 4px 8px;
    border-inline-start: 2px solid var(--rule, #d8cba8);
    font-size: calc(14px * var(--uiScale, 1));
  }
  .bx {
    color: var(--faded, #8a8276);
    padding: 4px 10px;
    font-size: calc(13px * var(--uiScale, 1));
  }
  .summary {
    margin: 0;
    font-size: calc(13.5px * var(--uiScale, 1));
    color: var(--ink, #211f1a);
  }
</style>
