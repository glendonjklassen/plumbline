import type { Session } from "../state/session.svelte";
import { t } from "../lib/i18n.svelte";
import { refDisplay } from "../reader/refname";

export async function renameTag(s: Session, from: string): Promise<string | null> {
  const to = await s.askText(t("tags.renameTo", { name: from }), from);
  if (to === null || to.trim() === "" || to.trim() === from) return null;
  const err = await s.author("tagRename", from, to.trim());
  s.showToast(err ?? t("tags.renamed", { from, to: to.trim() }));
  return err ? null : to.trim();
}

export async function removeVerseFromTag(s: Session, tag: string, refKey: string): Promise<boolean> {
  const passage = refDisplay(s, refKey);
  const ok = await s.askConfirm(t("tag.removeAsk", { passage, tag }), t("tag.removeBody"), t("tag.removeVerb"));
  if (!ok) return false;
  const err = await s.author("tagRemove", tag, "verse", refKey);
  s.showToast(err ?? t("tag.removed", { passage, tag }));
  return !err;
}

type WireTag = { name: string; created?: string; category?: string | null; members?: { added?: string }[] };

const lastUsed = (tag: WireTag): string =>
  (tag.members ?? []).reduce((newest, m) => ((m.added ?? "") > newest ? (m.added ?? "") : newest), tag.created ?? "");

export function recentTags<T extends WireTag>(tags: T[]): T[] {
  return [...tags].sort((a, b) => lastUsed(b).localeCompare(lastUsed(a)) || a.name.toLowerCase().localeCompare(b.name.toLowerCase()));
}

export async function deleteTag(s: Session, name: string): Promise<boolean> {
  const ok = await s.askConfirm(t("tag.deleteAsk", { tag: name }), t("tag.deleteBody"), t("tag.deleteVerb"));
  if (!ok) return false;
  const err = await s.author("tagDelete", name);
  s.showToast(err ?? t("tag.deleted", { tag: name }));
  return !err;
}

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
