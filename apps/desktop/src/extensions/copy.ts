import { copy as sharedCopy } from "../sharedCopy";
import type { Capability } from "@contracts/extension/Capability";

const words = new Map(Object.entries({
  panel: "Show a panel in the middle of its own Mode",
  "agents.place": "Start Agents under its Mode",
  "agents.settings": "Start Agents with Claude Code settings, including a permission mode",
  github: "Open pull requests, read branch rules and turn on auto-merge through your GitHub sign-in (gh)",
  ci: "Start, answer and stop a Todo's run on GitHub CI through your GitHub sign-in (gh)",
  asks: "Receive what you type in the Ask bar when you name its Mode",
  "todos.own": "Own the Todos you hand it, and ask you on their threads",
}));

export const wordsOf = (capability: Capability) => words.get(capability) ?? capability;

export const copy = {
  title: "Allow this Extension?",
  allow: "Allow",
  added: "Now asks to:",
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
  refused: (message: string) => `Not allowed: ${message}`,
} as const;
