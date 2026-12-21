import { nowStamp } from "../engine/StudyEngine";
import type { Session } from "../state/session.svelte";
import { t } from "../lib/i18n.svelte";
import { removeVerseFromTag, renameTag } from "./tagActions";

function panelLang(s: Session): string | undefined {
  const p = s.panel;
  if (!p) return undefined;
  return "lang" in p ? p.lang : undefined;
}

export async function dispatchLink(s: Session, uri: string, ev?: MouseEvent): Promise<void> {
  const link = await s.rpc.static("routeLink", uri);
  if (!link) return;
  const otherPane = !!(ev && (ev.shiftKey || ev.ctrlKey || ev.metaKey)) && !s.narrow;

  switch (link.verb) {
    case "go": {
      let idx = s.activePane;
      if (otherPane) {
        if (s.panes.length < 2) s.addPane(idx);
        idx = (idx + 1) % s.panes.length;
      }
      s.navigate(idx, link.book, link.chapter, link.verse ?? null);
      break;
    }
    case "external":
      window.open(link.url, "_blank", "noopener,noreferrer");
      break;
    case "occurrences":
      s.panel = { kind: "concordance", code: link.code, lang: panelLang(s) };
      break;
    case "codeStudy":
      s.panel = { kind: "codeStudy", code: link.code, word: link.word ?? null, lang: panelLang(s) };
      break;
    case "wordUsage":
    case "codeUsage": {
      const cur = s.panel?.kind === "wordUsage" ? s.panel : undefined;
      s.panel = {
        kind: "wordUsage",
        word: link.word,
        code: link.verb === "codeUsage" ? link.code : undefined,
        family: link.verb === "codeUsage" && link.family === true,
        books: link.books === true,
        allCodes: link.allCodes === true,
        refKey: cur?.refKey,
        tokenIndex: cur?.tokenIndex,
        scope: link.scope,
        page: link.page,
        lang: panelLang(s),
      };
      break;
    }
    case "threadEditMode":
      s.panel = { kind: "thread", index: link.index, edit: link.edit };
      break;
    case "thread":
      s.panel = { kind: "thread", index: link.index };
      break;
    case "tag":
      s.panel = { kind: "tag", index: link.index };
      break;
    case "weave":
      s.panel = { kind: "compare", index: link.index };
      await openWeavePassages(s, link.index);
      break;
    case "guide":
      s.panel = { kind: "guide" };
      break;
    case "about":
      s.panel = { kind: "about" };
      break;

    case "addTag":
      s.tagPickFor = link.refKey;
      break;
    case "addThread":
      s.threadPickFor = link.refKey;
      break;
    case "untag": {
      const tag = (await s.fetchQ("tags"))?.tags?.[link.tag];
      if (!tag) break;
      await removeVerseFromTag(s, tag.name, link.refKey);
      break;
    }
    case "makeWeave":
      s.tagWeaveFor = link.tag;
      break;
    case "approve":
      report(s, s.author("weaveApprove", link.index));
      break;
    case "reject":
      if (
        !(await s.askConfirm(
          t("suggested.rejectAsk"),
          t("suggested.rejectBody"),
          t("suggested.rejectVerb"),
        ))
      ) {
        break;
      }
      report(s, s.author("weaveReject", link.index));
      break;
    case "deleteThread": {
      const thread = (await s.fetchQ("threads"))?.threads?.[link.index];
      if (!thread) break;
      if (
        !(await s.askConfirm(
          t("thread.deleteAsk", { thread: thread.name }),
          t("thread.deleteBody"),
          t("thread.deleteVerb"),
        ))
      ) {
        break;
      }
      const err = await s.author("threadRemove", thread.name);
      s.showToast(err ?? t("thread.deleted", { thread: thread.name }));
      if (!err && s.panel?.kind === "thread") s.panel = { kind: "threads" };
      break;
    }
    case "deleteTag": {
      const tag = (await s.fetchQ("tags"))?.tags?.[link.index];
      if (!tag) break;
      if (
        !(await s.askConfirm(
          t("tag.deleteAsk", { tag: tag.name }),
          t("tag.deleteBody"),
          t("tag.deleteVerb"),
        ))
      ) {
        break;
      }
      const err = await s.author("tagDelete", tag.name);
      s.showToast(err ?? t("tag.deleted", { tag: tag.name }));
      if (!err && s.panel?.kind === "tag") s.panel = { kind: "tags" };
      break;
    }
    case "renameTag": {
      const tag = (await s.fetchQ("tags"))?.tags?.[link.index];
      if (!tag) break;
      const renamed = await renameTag(s, tag.name);
      if (renamed && s.panel?.kind === "tag") {
        const after = ((await s.fetchQ("tags"))?.tags ?? []) as { name: string }[];
        const index = after.findIndex((x) => x.name === renamed);
        s.panel = index >= 0 ? { kind: "tag", index } : { kind: "tags" };
      }
      break;
    }
    case "deleteWeave": {
      const weave = (await s.fetchQ("weaves"))?.weaves?.[link.index];
      if (!weave) break;
      if (
        !(await s.askConfirm(
          t("weave.deleteAsk", { weave: weave.name }),
          t("weave.deleteBody"),
          t("weave.deleteVerb"),
        ))
      ) {
        break;
      }
      const err = await s.author("weaveDelete", link.index);
      s.showToast(err ?? t("weave.deleted", { weave: weave.name }));
      if (!err && s.panel?.kind === "compare") s.panel = { kind: "weaves" };
      break;
    }
    case "editThreadNotes": {
      const thread = (await s.fetchQ("threads"))?.threads?.[link.index];
      if (!thread) break;
      const notes = await s.askText(`Notes — ${thread.name}`, thread.notes ?? "", true);
      if (notes !== null) report(s, s.author("threadSetNotes", thread.name, notes));
      break;
    }
    case "editThreadOpening":
    case "editThreadClosing": {
      const thread = (await s.fetchQ("threads"))?.threads?.[link.index];
      if (!thread) break;
      const isOpening = link.verb === "editThreadOpening";
      const label = t(isOpening ? "panel.openingHeader" : "panel.closingHeader");
      const current = (isOpening ? thread.opening : thread.closing) ?? "";
      const text = await s.askText(`${label} — ${thread.name}`, current, true);
      if (text !== null) report(s, s.author(isOpening ? "threadSetOpening" : "threadSetClosing", thread.name, text));
      break;
    }
    case "editEntryNote": {
      const thread = (await s.fetchQ("threads"))?.threads?.[link.thread];
      if (!thread) break;
      const entry = thread.entries?.[link.entry];
      const note = await s.askText(`Entry note — ${thread.name}`, entry?.note ?? "", true);
      if (note !== null) report(s, s.author("threadEntrySetNote", thread.name, link.entry, note));
      break;
    }
    case "moveEntry": {
      const thread = (await s.fetchQ("threads"))?.threads?.[link.thread];
      if (!thread) break;
      report(s, s.author("threadEntryMove", thread.name, link.entry, Math.max(0, link.entry + link.delta)));
      break;
    }
    case "removeEntry": {
      const thread = (await s.fetchQ("threads"))?.threads?.[link.thread];
      if (!thread) break;
      const entry = thread.entries?.[link.entry];
      const passage = entry?.display ?? entry?.verse ?? "";
      if (
        !(await s.askConfirm(
          t("threads.removeEntryAsk", { passage }),
          t("threads.removeEntryBody", { thread: thread.name }),
          t("threads.removeEntryVerb"),
        ))
      ) {
        break;
      }
      report(s, s.author("threadEntryRemove", thread.name, link.entry));
      break;
    }
    case "editWeaveNotes": {
      const weave = (await s.fetchQ("weaves"))?.weaves?.[link.index];
      if (!weave) break;
      const notes = await s.askText(`Notes — ${weave.name}`, weave.notes ?? "", true);
      if (notes !== null) report(s, s.author("weaveSetNotes", weave.name, notes));
      break;
    }
    case "addNote": {
      const text = await s.askText(t("notes.on", { passage: link.refKey }), "", true);
      if (text === null || text.trim() === "") break;
      report(s, s.author("userNoteAdd", link.refKey, text, nowStamp()));
      break;
    }
    case "editNote": {
      const existing = await s.fetchQ("userNote", link.id);
      if (!existing) break;
      const passage = existing.display ?? existing.verse;
      const answer = await s.askTextOrDelete(t("notes.on", { passage }), existing.text ?? "", t("common.delete"));
      if (answer === null) break;
      if (answer === "delete") {
        await deleteNote(s, link.id, passage);
        break;
      }
      const text = answer.text;
      if (text.trim() === "" && (existing?.text ?? "").trim() !== "") {
        if (
          !(await s.askConfirm(
            t("notes.deleteAsk", { passage }),
            t("notes.deleteBody"),
            t("notes.deleteVerb"),
          ))
        ) {
          break;
        }
      }
      report(s, s.author("userNoteEdit", link.id, text, nowStamp()));
      break;
    }
    default:
      console.warn("unhandled panel verb", link);
  }
}

export async function deleteNote(s: Session, id: string, display: string): Promise<void> {
  if (
    !(await s.askConfirm(
      t("notes.deleteAsk", { passage: display }),
      t("notes.deleteBody"),
      t("notes.deleteVerb"),
    ))
  ) {
    return;
  }
  report(s, s.author("userNoteDelete", id));
}

function report(s: Session, p: Promise<string | null>): void {
  void p.then((err) => {
    if (err) s.showToast(err);
  });
}

export async function dragEntry(s: Session, from: string, to: string): Promise<void> {
  const [ft, fe] = from.split(":").map(Number);
  const [tt, te] = to.split(":").map(Number);
  if (![ft, fe, tt, te].every(Number.isInteger) || ft !== tt || fe === te) return;
  const thread = (await s.fetchQ("threads"))?.threads?.[ft];
  if (!thread) return;
  report(s, s.author("threadEntryMove", thread.name, fe, Math.max(0, te)));
}

function parseRefKey(ref: string | undefined): { book: string; chapter: number; verse: number } | null {
  if (!ref) return null;
  const sp = ref.lastIndexOf(" ");
  const colon = ref.indexOf(":", sp);
  if (sp <= 0 || colon < 0) return null;
  const chapter = Number(ref.slice(sp + 1, colon));
  const verse = Number(ref.slice(colon + 1));
  return chapter && verse ? { book: ref.slice(0, sp), chapter, verse } : null;
}

async function openWeavePassages(s: Session, index: number): Promise<void> {
  const links = (await s.fetchQ("weaves"))?.weaves?.[index]?.links ?? [];
  const link = links.find((l: any) => l.resolved) ?? links[0];
  const a = parseRefKey(link?.a);
  const b = parseRefKey(link?.b);
  if (!a || !b) return;
  const first = s.activePane;
  s.navigate(first, a.book, a.chapter, a.verse);
  if (!s.narrow && (b.book !== a.book || b.chapter !== a.chapter)) {
    if (s.panes.length < 2) s.addPane(first);
    s.navigate((first + 1) % s.panes.length, b.book, b.chapter, b.verse);
  }
}
