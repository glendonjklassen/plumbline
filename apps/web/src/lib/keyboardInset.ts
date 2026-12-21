import type { Action } from "svelte/action";

const KEYBOARD_MIN = 120;
const JITTER = 4;
const SETTLE_MS = 90;

export const keyboardInset: Action<HTMLElement> = (node) => {
  const vv = window.visualViewport;
  if (!vv) return;
  let top = -1;
  let height = -1;
  const place = (): void => {
    const t = Math.round(vv.offsetTop);
    const h = Math.round(vv.height);
    if (Math.abs(t - top) < JITTER && Math.abs(h - height) < JITTER) return;
    top = t;
    height = h;
    node.style.setProperty("--vvTop", `${t}px`);
    node.style.setProperty("--vvH", `${h}px`);
    const covered = window.innerHeight - t - h;
    const typing = document.activeElement instanceof HTMLInputElement || document.activeElement instanceof HTMLTextAreaElement;
    node.toggleAttribute("data-kb", covered > KEYBOARD_MIN || (typing && h < window.screen.height * 0.6));
  };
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
