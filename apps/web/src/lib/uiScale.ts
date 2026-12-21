import type { Action } from "svelte/action";

const CSS_DEFAULT_PX = 16;

export const uiScale: Action<HTMLElement, number> = (node, textScale) => {
  let reader = textScale ?? 1;

  function publish(): void {
    const rootPx = node.getBoundingClientRect().width || CSS_DEFAULT_PX;
    const scale = (reader * rootPx) / CSS_DEFAULT_PX;
    document.documentElement.style.setProperty("--uiScale", String(Math.round(scale * 1000) / 1000));
  }

  publish();
  const ro = new ResizeObserver(publish);
  ro.observe(node);

  return {
    update(next) {
      reader = next ?? 1;
      publish();
    },
    destroy() {
      ro.disconnect();
      document.documentElement.style.removeProperty("--uiScale");
    },
  };
};
