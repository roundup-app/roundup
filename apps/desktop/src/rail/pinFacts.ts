import type { Pin } from "@contracts/agent/Pin";
import type { PinCheck } from "@contracts/agent/PinCheck";

/** A8654b: what the panel reads of a fact the parent wrote: the first “…” or "…" span, the text after `Passed over:` or `Lost:`, and the rest. */
export type FactParts = { said: string; passedOver: string; picked: string };

const QUOTE = /“([^”]*)”|"([^"]*)"/u;

const PASSED = /(?:Passed over|Lost):\s*([\s\S]*)$/u;

const SAID_WORDS = 6;

const quoted = (fact: string): string => {
  const found = QUOTE.exec(fact);

  return found?.[1] ?? found?.[2] ?? "";
};

export const parseFact = (fact: string): FactParts => {
  const said = quoted(fact);
  const withoutPassed = fact.replace(PASSED, "");
  const passedOver = PASSED.exec(fact)?.[1]?.trim() ?? "";
  const picked = said === "" && passedOver === "" && withoutPassed === fact ? fact : withoutPassed.replace(QUOTE, "").replace(/\s+/gu, " ").trim();

  return { said, passedOver, picked };
};

export const cutSaid = (said: string): string => {
  const words = said.trim().split(/\s+/u).filter(Boolean);

  return words.length > SAID_WORDS ? `${words.slice(0, SAID_WORDS).join(" ")}…` : words.join(" ");
};

export type PinReading = { rows: PinRow[]; kept: number; unchecked: number };

export type PinRow = { fact: number; parts: FactParts; mark: "!" | "?"; note: string; fixed: boolean };

/** A8654b, A8654c, A8829a: the facts that did not hold, in pin order, the count of those that held and of those with no check yet. */
export const pinReading = (pin: Pin, checks: readonly PinCheck[] | undefined): PinReading => {
  const rows: PinRow[] = [];
  let kept = 0;
  const checked = new Set<number>();

  for (const check of [...checks ?? []].sort((a, b) => a.fact - b.fact)) {
    const fact = pin.facts[check.fact - 1];

    if (fact === undefined) continue;

    checked.add(check.fact);

    const parts = parseFact(fact);

    if (check.kind === "held" && !check.fixed) kept++;
    else rows.push({ fact: check.fact, parts, mark: check.kind === "clashed" ? "?" : "!", note: check.note ?? "", fixed: check.fixed === true });
  }

  return { rows, kept, unchecked: pin.facts.length - checked.size };
};

/** A8829a: the facts the pin's mark counts, the rows A8654b's table shows. */
export const pinNeeds = (pin: Pin, checks: readonly PinCheck[] | undefined): number => pinReading(pin, checks).rows.length;
