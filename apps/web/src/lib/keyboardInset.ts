// Keeps a bottom sheet inside what is visible while the on-screen keyboard
// is up.
//
// A phone's keyboard does not resize the layout viewport, which is what
// `position: fixed` is measured against: it shrinks the VISUAL viewport and
// draws over the rest. A sheet pinned to the bottom then sits under the keys —
// and for a picker whose first control is a text box, that is the box and the
// list it narrows (maintainer, 2026-12-09: typing a tag on a phone hid the tag
// picker most of the time).
//
// Published on the node, for its own CSS to place it by:
//   --vvTop   where the visible area starts, in px from the layout's top
//   --vvH     its height, in px
//   data-kb   present while a keyboard covers the bottom of the layout
//
// The sheet is placed by --vvTop and --vvH alone, which the browser reports
// directly. The first version lifted the sheet by a bottom inset worked out
// as layout height minus those two; on a Pixel 9 Pro Fold that came out too
// large and pushed the sheet's top off the screen (maintainer, 2026-12-09).
// The layout's height is now used only to decide `data-kb`, which costs the
// bottom bar's allowance when it is wrong and nothing more.

import type { Action } from "svelte/action";

/** Less than this covered is a URL bar moving, not a keyboard. */
const KEYBOARD_MIN = 120;
/** A change smaller than this, in px, does not move the sheet. */
const JITTER = 4;
/** How long the visible area must hold still before the sheet follows it. */
const SETTLE_MS = 90;

export const keyboardInset: Action<HTMLElement> = (node) => {
  const vv = window.visualViewport;
  if (!vv) return;
  let top = -1;
  let height = -1;
  const place = (): void => {
    const t = Math.round(vv.offsetTop);
    const h = Math.round(vv.height);
    // A few pixels is the URL bar or a rounding wobble, not a reason to move.
    if (Math.abs(t - top) < JITTER && Math.abs(h - height) < JITTER) return;
    top = t;
    height = h;
    node.style.setProperty("--vvTop", `${t}px`);
    node.style.setProperty("--vvH", `${h}px`);
    const covered = window.innerHeight - t - h;
    const typing = document.activeElement instanceof HTMLInputElement || document.activeElement instanceof HTMLTextAreaElement;
    node.toggleAttribute("data-kb", covered > KEYBOARD_MIN || (typing && h < window.screen.height * 0.6));
  };
  // A keyboard coming up reports a run of sizes and scroll positions, and the
  // browser pans to the focused box while it does. Following each one made
  // the sheet jump about on a Pixel 9 Pro Fold (maintainer, 2026-12-10), so
  // the sheet waits for the run to end and then moves once.
  let timer = 0;
  const update = (): void => {
    window.clearTimeout(timer);
    timer = window.setTimeout(place, SETTLE_MS);
  };
  place();
  vv.addEventListener("resize", update);
  vv.addEventListener("scroll", update);
  node.addEventListener("focusin", update);
  node.addEventListener("focusout", update);
  return {
    destroy() {
      window.clearTimeout(timer);
      vv.removeEventListener("resize", update);
      vv.removeEventListener("scroll", update);
      node.removeEventListener("focusin", update);
      node.removeEventListener("focusout", update);
    },
  };
};
