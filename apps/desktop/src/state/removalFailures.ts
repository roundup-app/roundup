import { createStore, onCleanup } from "solid-js";
import type { Events } from "../app/events";

/** RF8741a: the one line the Daemon sent when a Row's removal failed in the background, per Row; a later failure of the same Row replaces it, so it shows once. */
export const createRemovalFailures = (events: Events) => {
  const [lines, setLines] = createStore<Record<string, string>>({});

  onCleanup(events.subscribe(event => {
    if (event.name === "rail.removalFailed") setLines(draft => { for (const id of event.data.ids) draft[id] = event.data.text; });
  }));

  return {
    of: (id: string): string | null => lines[id] ?? null,
    /** RF8741c: Retry takes the line away as it takes the row off again. */
    clear: (id: string): void => { setLines(draft => { delete draft[id]; }); },
  };
};
