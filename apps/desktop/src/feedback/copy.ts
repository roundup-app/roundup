import { copy as sharedCopy } from "../sharedCopy";

export const copy = {
  title: "Send feedback",
  line: "What happened?",
  attach: "Attach screenshot",
  noShot: (cause: string) => `No screenshot: ${cause}`,
  noCapture:
    "Capture unavailable. Allow Screen Recording for roundup in macOS Privacy settings.",
  oldGh: "This gh is older than 2.103, so the screenshot is not sent.",
  noGh: "gh is not installed, so Send opens GitHub in your browser.",
  signedOut:
    "gh is signed out, so Send opens GitHub in your browser. Run gh auth login to send from here.",
  browserNoShot: "The screenshot is not sent.",
  checking: "Checking gh…",
  /** @prose */
  needsText: "Write what happened first.",
  noCommit: "no commit",
  unknown: "unknown",
  send: "Send",
  sending: sharedCopy.sending,
  close: sharedCopy.close,
  /** @prose */
  filed: (number: number) => `Feedback sent as Issue #${number}`,
  /** @prose */
  openIssue: "Select to open it.",
  /** @prose */
  unconfirmed: "Feedback may not have been sent.",
  /** @prose */
  notSent: "Your feedback was not sent.",
} as const;
