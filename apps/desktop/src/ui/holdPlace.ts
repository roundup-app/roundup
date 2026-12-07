import { onCleanup } from "solid-js";

/** The nearest ancestor whose overflow-y scrolls, whether or not it overflows yet. */
export const scrollingParent = (element: Element): HTMLElement | null => {
  for (let node = element.parentElement; node; node = node.parentElement) if (/auto|scroll/.test(getComputedStyle(node).overflowY)) return node;

  return null;
};

const firstVisible = (scroller: Element): { row: Element; offset: number } | null => {
  const top = scroller.getBoundingClientRect().top;
  let row: Element = scroller;

  for (;;) {
    const next = [...row.children].find(child => child.getBoundingClientRect().height > 0 && child.getBoundingClientRect().bottom > top);

    if (!next) break;
    row = next;
  }

  return row === scroller ? null : { row, offset: row.getBoundingClientRect().top - top };
};

/** U8890a: after rows change above the first visible row, `scrollTop` takes the drift, so that row keeps its offset. WebKit does not anchor natively. At `scrollTop` 0 nothing moves, so a new first row shows. `host` is watched; `scroller` names the element that scrolls it, `host` itself unless it is resolved later. Returns the stop function. */
export const holdPlace = (host: Element, scroller: () => Element | null = () => host): (() => void) => {
  let anchor: ReturnType<typeof firstVisible> = null;
  const record = () => { const element = scroller(); anchor = element && firstVisible(element); };

  const settle = () => {
    const element = scroller();

    if (element && anchor?.row.isConnected && element.scrollTop > 0) {
      const drift = anchor.row.getBoundingClientRect().top - element.getBoundingClientRect().top - anchor.offset;

      if (drift) element.scrollTop += drift;
    }

    record();
  };

  record();
  const watch = new MutationObserver(settle);
  watch.observe(host, { childList: true, subtree: true, characterData: true });
  // listener-owner: the returned stop function removes it.
  host.addEventListener("scroll", record, { capture: true, passive: true });

  return () => { watch.disconnect(); host.removeEventListener("scroll", record, { capture: true }); };
};

/** `holdPlace` as a `ref`: it stops with the owner of the element. `scroller` names the scrolling element from the host, resolved at each change. */
export const holdingPlace = (scroller?: (host: HTMLElement) => Element | null) => (host: HTMLElement): void => {
  onCleanup(holdPlace(host, scroller && (() => scroller(host))));
};
