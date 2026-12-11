import { copy as sharedCopy, wordsOf } from "../sharedCopy";
import type { Capability } from "@contracts/extension/Capability";

export const copy = {
  title: "Allow this Extension?",
  allow: sharedCopy.allow,
  cancel: "Not now",
  message: (dir: string, name: string, waiting: Capability[]) => [`${name} (${dir}) asks to:`, ...waiting.map(each => `• ${wordsOf(each)}`)].join("\n"),
  beforeShow: "This Extension has not shown a panel yet.",
  panel: (name: string) => `${name} panel`,
  waits: "Waits",
  sending: sharedCopy.sending,
  footFocused: "↑ ↓ move · ↵ action",
  footUnfocused: "Click the panel to use keys",
  moreLines: (lines: number, characters: number) => `${lines} more lines · ${characters} characters`,
  showEarlier: (count: number) => `Show ${count} earlier`,
  beat: (option: string) => `beat ${option}`,
  chart: "Workflow chart",
  chartFailed: "This Todo's chart did not draw.",
  refused: (message: string) => `Not allowed: ${message}`,
} as const;
