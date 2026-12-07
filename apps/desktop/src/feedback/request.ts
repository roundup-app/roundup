import { createSignal } from "solid-js";

/** What opens Send feedback with text already in it: an Agent's draft (AF2) or an error line the user reports (AF5). */
export type Seed = { kind: "draft"; agent: string } | { kind: "error"; text: string };

const [requested, setRequested] = createSignal<{ seed: Seed } | null>(null);


export { requested };

/** Asks the dialog to open with `seed`; the dialog takes the request and clears it. */
export const requestFeedback = (seed: Seed): void => {
  setRequested({ seed });
};

/** Takes the pending request, so one request opens the dialog once. */
export const takeRequest = (): Seed | null => {
  const request = requested();

  if (request) setRequested(null);

  return request?.seed ?? null;
};
