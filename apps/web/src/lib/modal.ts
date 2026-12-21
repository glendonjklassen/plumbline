import type { Action } from "svelte/action";

export interface ModalOptions {
  close?: () => void;
}

const FOCUSABLE = [
  "a[href]",
  "button:not([disabled])",
  "input:not([disabled])",
  "select:not([disabled])",
  "textarea:not([disabled])",
  "summary",
  "[tabindex]:not([tabindex='-1'])",
].join(",");

function focusables(root: HTMLElement): HTMLElement[] {
  return Array.from(root.querySelectorAll<HTMLElement>(FOCUSABLE)).filter(
    (el) => el.getClientRects().length > 0,
  );
}

interface Entry {
  node: HTMLElement;
  readonly close: (() => void) | undefined;
}
const OPEN: Entry[] = [];

function onDocumentEscape(e: KeyboardEvent): void {
  if (e.key !== "Escape" || OPEN.length === 0) return;
  e.preventDefault();
  e.stopPropagation();
  OPEN[OPEN.length - 1].close?.();
}
if (typeof document !== "undefined") {
  document.addEventListener("keydown", onDocumentEscape, true);
}

export const modal: Action<HTMLElement, ModalOptions | undefined> = (node, options) => {
  let opts: ModalOptions = options ?? {};

  const opener = document.activeElement;
  const returnTo = opener instanceof HTMLElement && opener !== document.body ? opener : null;

  if (!node.hasAttribute("tabindex")) node.setAttribute("tabindex", "-1");

  const marked = (): HTMLElement | null => node.querySelector<HTMLElement>("[data-modal-focus]");

  const target = marked();
  if (target) target.focus();
  else node.focus({ preventScroll: true });

  let watcher: MutationObserver | null = null;
  if (!target) {
    watcher = new MutationObserver(() => {
      if (document.activeElement !== node) return stopWatching();
      const late = marked();
      if (!late) return;
      late.focus();
      stopWatching();
    });
    watcher.observe(node, { childList: true, subtree: true });
  }
  function stopWatching(): void {
    watcher?.disconnect();
    watcher = null;
  }

  function onKeydown(e: KeyboardEvent): void {
    if (e.key !== "Tab") return;

    const items = focusables(node);
    if (items.length === 0) {
      e.preventDefault();
      node.focus({ preventScroll: true });
      return;
    }
    const first = items[0];
    const last = items[items.length - 1];
    const active = document.activeElement;
    const inside = active instanceof Node && node.contains(active);
    if (e.shiftKey) {
      if (!inside || active === first || active === node) {
        e.preventDefault();
        last.focus();
      }
    } else if (!inside || active === last) {
      e.preventDefault();
      first.focus();
    }
  }

  node.addEventListener("keydown", onKeydown);
  const entry: Entry = { node, get close() { return opts.close; } };
  OPEN.push(entry);

  return {
    update(next) {
      opts = next ?? {};
    },
    destroy() {
      stopWatching();
      node.removeEventListener("keydown", onKeydown);
      const at = OPEN.indexOf(entry);
      if (at >= 0) OPEN.splice(at, 1);
      const active = document.activeElement;
      const stranded =
        active === null || active === document.body || (active instanceof Node && node.contains(active));
      if (stranded && returnTo?.isConnected) returnTo.focus();
    },
  };
};
