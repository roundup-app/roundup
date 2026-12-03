import { onCleanup } from "solid-js";

/** U8545a: when a failed automatic check is asked again, each after the one before. */
export const RETRY_AFTER_MS = [5_000, 30_000] as const;

/**
 * U8545a: a failed automatic check is asked again by the view, twice and only while it lives. `fresh` starts the count over for an ask the listing or a turn made; `failed` schedules the next try, if any is left.
 */
export const createRetries = (ask: () => void) => {
  let tried = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const stop = () => { clearTimeout(timer); timer = undefined; };

  onCleanup(stop);

  return {
    fresh: () => { stop(); tried = 0; },
    failed: () => {
      stop();
      const after = RETRY_AFTER_MS[tried];

      if (after === undefined) return;
      tried += 1;
      timer = setTimeout(ask, after);
    },
  };
};
