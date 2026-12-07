import { createStore, onCleanup } from "solid-js";
import type { Events } from "../app/events";

/** RF8741a: the one line the Daemon sent when a Row's removal failed in the background, per Row; a later failure of the same Row replaces it, so it shows once. */
export const createRemovalFailures = (events: Events) => {
  const [lines, setLines] = createStore<Record<string, string>>({});
  const [causes, setCauses] = createStore<Record<string, string>>({});

  onCleanup(events.subscribe(event => {
    if (event.name !== "rail.removalFailed") return;

    setLines(draft => { for (const id of event.data.ids) draft[id] = event.data.text; });
    setCauses(draft => {
      for (const id of event.data.ids) delete draft[id];

      for (const cause of event.data.causes) draft[cause.id] = `${cause.step}: ${cause.message}`;
    });
  }));

  return {
    of: (id: string): string | null => lines[id] ?? null,
    /** RM9142a: the failed step and its error, opened from the line's details. */
    causeOf: (id: string): string | null => causes[id] ?? null,
    /** RF8741c: Retry takes the line away as it takes the row off again. */
    clear: (id: string): void => {
      setLines(draft => { delete draft[id]; });
      setCauses(draft => { delete draft[id]; });
    },
  };
};
