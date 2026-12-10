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

export const keyboardInset: Action<HTMLElement> = (node) => {
  const vv = window.visualViewport;
  if (!vv) return;
  const update = (): void => {
    node.style.setProperty("--vvTop", `${Math.round(vv.offsetTop)}px`);
    node.style.setProperty("--vvH", `${Math.round(vv.height)}px`);
    const covered = window.innerHeight - vv.offsetTop - vv.height;
    const typing = document.activeElement instanceof HTMLInputElement || document.activeElement instanceof HTMLTextAreaElement;
    node.toggleAttribute("data-kb", covered > KEYBOARD_MIN || (typing && vv.height < window.screen.height * 0.6));
  };
  update();
  vv.addEventListener("resize", update);
  vv.addEventListener("scroll", update);
  node.addEventListener("focusin", update);
  node.addEventListener("focusout", update);
  return {
    destroy() {
      vv.removeEventListener("resize", update);
      vv.removeEventListener("scroll", update);
      node.removeEventListener("focusin", update);
      node.removeEventListener("focusout", update);
    },
  };
};
