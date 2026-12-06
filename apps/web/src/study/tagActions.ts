// The tag housekeeping flows, written once.
//
// Rename is offered from two places — a tag's menu on the Tags screen and the
// tag's own card in the study panel — because a reader looked for it in the
// study panel and found only the library screen (2026-10-11). One flow: the
// prompt, the author call and the toast live here, so the surfaces cannot
// drift apart on what a rename asks or says. Category, merge and delete are
// here for the same reason, each starting from a tag already chosen.

import type { Session } from "../state/session.svelte";
import { t } from "../lib/i18n.svelte";
import { refDisplay } from "../reader/refname";

/** Prompt for a new name and rename `from` to it. A cancelled prompt, an empty
 *  answer or the same name again does nothing — the core refuses a name another
 *  tag already answers to, and that refusal arrives as the toast. Rename keeps
 *  the tag's IDENTITY: the core carries the id across, so the tag on the other
 *  side is the same tag and not a new one wearing the name.
 *
 *  Resolves to the new name once the rename is written, else null — a caller
 *  holding the tag by library ORDINAL needs to know, because the library sorts
 *  by name and the renamed tag may now sit at a different index. */
export async function renameTag(s: Session, from: string): Promise<string | null> {
  const to = await s.askText(t("tags.renameTo", { name: from }), from);
  if (to === null || to.trim() === "" || to.trim() === from) return null;
  const err = await s.author("tagRename", from, to.trim());
  s.showToast(err ?? t("tags.renamed", { from, to: to.trim() }));
  return err ? null : to.trim();
}

/** Take `refKey` out of the tag named `tag`, asking first. Removing a verse from
 *  a tag is one tap to undo, but it is still the reader's data going away, so it
 *  asks the way every destructive action in the app asks (`askConfirm`,
 *  e2e/destructive.spec.ts). Resolves true once the removal is written. The
 *  passage is named the way a reader says it ("1 Corinthians 13:4"), never as
 *  the wire key. */
export async function removeVerseFromTag(s: Session, tag: string, refKey: string): Promise<boolean> {
  const passage = refDisplay(s, refKey);
  const ok = await s.askConfirm(t("tag.removeAsk", { passage, tag }), t("tag.removeBody"), t("tag.removeVerb"));
  if (!ok) return false;
  const err = await s.author("tagRemove", tag, "verse", refKey);
  s.showToast(err ?? t("tag.removed", { passage, tag }));
  return !err;
}

type WireTag = { name: string; created?: string; category?: string | null; members?: { added?: string }[] };

/** When a tag was last used: the newest of its members' stamps, else the day
 *  it was made. UTC stamps, which sort as text. */
const lastUsed = (tag: WireTag): string =>
  (tag.members ?? []).reduce((newest, m) => ((m.added ?? "") > newest ? (m.added ?? "") : newest), tag.created ?? "");

/** `tags`, the most recently used first; level ones by name. */
export function recentTags<T extends WireTag>(tags: T[]): T[] {
  return [...tags].sort((a, b) => lastUsed(b).localeCompare(lastUsed(a)) || a.name.toLowerCase().localeCompare(b.name.toLowerCase()));
}

/** Delete the tag named `name`, asking first, the way every destructive action
 *  asks. Resolves true once it is deleted. */
export async function deleteTag(s: Session, name: string): Promise<boolean> {
  const ok = await s.askConfirm(t("tag.deleteAsk", { tag: name }), t("tag.deleteBody"), t("tag.deleteVerb"));
  if (!ok) return false;
  const err = await s.author("tagDelete", name);
  s.showToast(err ?? t("tag.deleted", { tag: name }));
  return !err;
}

/** Merge `from` into another tag the reader picks from `names`. Merge DELETES
 *  the source, so it asks first and names both sides — "merge X into Y" is not
 *  a symmetrical sentence, and the reader has to see which one survives. */
export async function mergeTag(s: Session, from: string, names: string[]): Promise<void> {
  const into = await s.askPick(
    t("tags.mergeInto", { name: from }),
    names.filter((x) => x !== from),
  );
  if (!into) return;
  const ok = await s.askConfirm(t("tags.mergeAsk", { from, into }), t("tags.mergeBody", { from, into }), t("tags.mergeVerb"));
  if (!ok) return;
  const err = await s.author("tagMerge", from, into);
  s.showToast(err ?? t("tags.merged", { from, into }));
}

/** File `name` under a category. The picker idiom, not a bare prompt: the
 *  categories that exist are a list to tap, freetext only for a NEW one —
 *  retyping "Doctrine" for every tag filed under it is how a typo forks a
 *  second heading. With none yet, it goes straight to the prompt. */
export async function categorizeTag(s: Session, name: string, tags: WireTag[]): Promise<void> {
  const current = String(tags.find((x) => x.name === name)?.category ?? "");
  const existing = [...new Set(tags.map((x) => String(x.category ?? "").trim()).filter(Boolean))].sort((a, b) =>
    a.toLowerCase().localeCompare(b.toLowerCase()),
  );
  let cat: string | null;
  if (existing.length > 0) {
    const newLabel = t("tags.categoryNew");
    const noneLabel = t("tags.uncategorized");
    const picked = await s.askPick(t("tags.categoryFor", { name }), [...existing, newLabel, noneLabel]);
    if (picked === null) return;
    if (picked === noneLabel) cat = "";
    else if (picked === newLabel) cat = await s.askText(t("tags.categoryFor", { name }), current);
    else cat = picked;
  } else {
    cat = await s.askText(t("tags.categoryFor", { name }), current);
  }
  if (cat === null || cat.trim() === current) return;
  const err = await s.author("tagSetCategory", name, cat.trim());
  s.showToast(err ?? (cat.trim() ? t("tags.categorized", { name, category: cat.trim() }) : t("tags.categoryCleared", { name })));
}
