import type { Session } from "../state/session.svelte";

export function refDisplay(s: Session, ref: string): string {
  const sp = ref.lastIndexOf(" ");
  if (sp <= 0 || !/^\d/.test(ref.slice(sp + 1))) return ref;
  return `${s.bookName(ref.slice(0, sp))} ${ref.slice(sp + 1)}`;
}
