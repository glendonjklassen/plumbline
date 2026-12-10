// Keeps a bottom sheet above the on-screen keyboard.
//
// A phone's keyboard does not resize the layout viewport, which is what
// `position: fixed` is measured against: it shrinks the VISUAL viewport and
// draws over the rest. A sheet pinned to the bottom then sits under the keys —
// and for a picker whose first control is a text box, that is the box and the
// list it narrows (maintainer, 2026-12-09: typing a tag on a phone hid the tag
// picker most of the time).
//
// Published on the node, for its own CSS to use:
//   --kbInset  how much of the layout viewport's bottom is covered, in px
//   --vvH      the height actually visible, in px
// Both are absent where there is no `visualViewport`, so the CSS falls back
// to what it did before.

import type { Action } from "svelte/action";

export const keyboardInset: Action<HTMLElement> = (node) => {
  const vv = window.visualViewport;
  if (!vv) return;
  const update = (): void => {
    // The layout viewport's height, not `innerHeight`: some browsers report
    // the visual height there once the keyboard is up. `offsetTop` is how far
    // the browser has panned the visual viewport to bring the box into view.
    const layout = document.documentElement.clientHeight;
    const inset = Math.max(0, Math.round(layout - vv.offsetTop - vv.height));
    node.style.setProperty("--kbInset", `${inset}px`);
    node.style.setProperty("--vvH", `${Math.round(vv.height)}px`);
  };
  update();
  vv.addEventListener("resize", update);
  vv.addEventListener("scroll", update);
  return {
    destroy() {
      vv.removeEventListener("resize", update);
      vv.removeEventListener("scroll", update);
    },
  };
};
