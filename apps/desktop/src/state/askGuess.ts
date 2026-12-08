import type { AppSeam } from "../app/seam";

/** A8048: one `ask.guess` call; `null` when the call failed or wrote nothing. */
export const askGuess = async (app: AppSeam): Promise<string | null> => {
  try {
    return (await app.rpc("ask.guess", null)).text;
  } catch {
    return null;
  }
};
