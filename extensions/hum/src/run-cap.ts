/** What a Todo's log holds for the run cap: a step run hum started, and an answer from the user. */
export type CapEntry = "run" | "answered";

/** The step runs since the user's last answer. */
export const runsSinceAnswer = (log: readonly CapEntry[]): number => log.length - (log.lastIndexOf("answered") + 1);

/** Whether the run just counted reaches the run cap, so hum asks the user instead of going on. */
export const runCapReached = (log: readonly CapEntry[], cap: number): boolean => runsSinceAnswer(log) >= cap;

/** What hum asks the user at the cap, with its choices; an answer resets the count. */
export const runCapAsk = (cap: number) => ({
	question: `Keep going? ${cap} runs since your last answer`,
	choices: ["Continue", "Stop"] as const,
});
