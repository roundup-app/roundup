import { makeEventListener } from "@solid-primitives/event-listener";

/** Marks the root with the last input's source, so CSS can keep a key-driven surface instant (M1). */
export function inputSource(doc: Document): void {
  const mark = (source: "pointer" | "key") => () => {
    if (doc.documentElement.dataset.input !== source) doc.documentElement.dataset.input = source;
  };

  makeEventListener(doc, "pointerdown", mark("pointer"), true);
  makeEventListener(doc, "keydown", mark("key"), true);
}
