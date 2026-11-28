import { createSignal } from "solid-js";

const [marked, setMarked] = createSignal<string | null>(null);

let clear: ReturnType<typeof setTimeout> | undefined;

/** The object whose acknowledged rename the user made (U8132b): its row, tab or title carries the highlight for as long as it runs. */
export const renamedObject = marked;

export const markRenamed = (object: string, duration: number) => {
  clearTimeout(clear);
  setMarked(object);
  clear = setTimeout(() => setMarked(null), duration);
};

export const clearRenameMark = () => {
  clearTimeout(clear);
  setMarked(null);
};

export const renamedAttr = (object: string) => (marked() === object ? "" : undefined);
