import { labels, copy as sharedCopy, type CopyValue } from "../sharedCopy";

export const storageCopy = {
  saveRetry: "Retry saving",
  /** @prose */
  failure: (problems: readonly { key: string; cause: string }[]) => {
    const work = [...new Set(problems.map(problem => labels.get(problem.key.split(":")[1] ?? "") ?? "saved work"))];
    const causes = [...new Set(problems.map(problem => problem.cause))];

    return `Could not save ${work.join(", ")}: ${causes.join("; ")}. Retry saving.`;
  },
} as const;

export const copy = {
  retrying: sharedCopy.retrying,
  rpcFailure: sharedCopy.rpcFailure,
  captureOff: (cause: string) => `Quick capture could not start. ${cause}`,
  resources: sharedCopy.resources,
  switchProject: sharedCopy.switchProject,
  closeView: sharedCopy.closeView,
  deliverables: sharedCopy.deliverables,
  dismissFailure: sharedCopy.dismissFailure,
  openDraft: sharedCopy.openDraft,
  alertAgentGone: "Agent is gone",
  openEvidence: sharedCopy.openEvidence,
  recoverNotes: sharedCopy.recoverNotes,
  todoDeleteRetry: sharedCopy.todoDeleteRetry,
  quitAndRunJustAppAgainToRebuild: "Quit and run `just app` again to rebuild it.",
  theDaemonIsOlderThanTheApp: (value1: CopyValue) => `This App is newer than the connected version. ${value1}`,
  theDaemonIsNewerThanTheApp: (value1: CopyValue) => `This App is older than the connected version. ${value1}`,
  theAppAndTheDaemonDiffer: (value1: CopyValue) => `The versions differ. ${value1}`,
  theAppAndTheDaemonDiffer2: (value1: CopyValue, value2: CopyValue) => `${value1}: The versions differ. ${value2}`,
  captureATodo: sharedCopy.captureATodo,
  retry: sharedCopy.retry,
  start: sharedCopy.start,
  switcherPlaceholder: sharedCopy.switcherPlaceholder,
  noMatch: sharedCopy.noMatch,
  pasteFailedTheClipboardHoldsAnImageWhich: "Paste failed: The clipboard contains an image instead of text. Save the image, then drop its file on the pane.",
  failed: sharedCopy.failed,
  paste: "Paste",
  drop: sharedCopy.drop,
  clipboardDataUnavailable: "Clipboard data is unavailable.",
  clipboardRetry: "Try again, or copy the content in its source app again.",
  dropRetry: "Drop a PNG, JPEG, GIF or WebP image under 20 MiB.",
  clipboardCopyRetry: "Try again, or select text and use the context menu.",
  copy: sharedCopy.copy,
  daemonExit: (exit: string) => `Disconnected: ${exit}`,
  coreFailure_core_missing: "Terminals are not available on this Mac.",
  coreFailure_unsupported_generation: "Terminals need an update before they can start.",
  coreFailure_core_closed: "The Terminal connection was lost.",
  coreFailure_core_silent: "Terminals did not answer.",
  coreFailure_core_error: "The Terminal could not start.",
  coreFailure_core_protocol: "Terminals answered in a way the App cannot read.",
  coreFailure_core_io: "Terminals could not be reached.",
  coreFailure_named: (label: string, agent: string, address: string) =>
    address === "none" ? `${label} Agent ${agent} was affected.` : `${label} Agent ${agent} was on Terminal ${address}.`,
  coreFailure_cause: (cause: string, agent: string, address: string) => {
    const sentence = cause.replace(/[.\s]+$/, "");

    return address === "none" ? `${sentence}. Agent ${agent} was affected.` : `${sentence}. Agent ${agent} was on Terminal ${address}.`;
  },
  clipboardLog: (verb: string) => `${verb} failed`,
} as const;

const inWords = (count: number, noun: string): string => `${count} ${noun}${count === 1 ? "" : "s"}`;

/** G16: what a coded Daemon refusal says, and the action that resolves it. */
export const refusalWords = {
  generic: "That did not work. Retry it.",
  /** @prose */
  unlanded: (dirty: number, ahead: number) => {
    const parts = [dirty > 0 ? inWords(dirty, "unsaved change") : null, ahead > 0 ? `${inWords(ahead, "commit")} not landed` : null].filter(part => part !== null);

    return `This Agent has ${parts.length === 0 ? "unlanded changes or commits" : parts.join(" and ")}. Land it to keep the work, or Discard it.`;
  },
  needsChoice: "Removing this stops a running process or deletes a worktree.",
  dirty: "This Agent's worktree has unsaved changes. Land them or Discard them first.",
  missing: "This Agent's worktree folder is gone. Remove the Agent to clear it.",
  branchMissing: "This Agent's branch is gone, so its work cannot be landed. Remove it by hand.",
  mismatched: "This Agent's worktree is on a different branch than it started on. Check it out again or remove it by hand.",
  detached: "This Agent's worktree is not on a branch. Put it on a branch or remove it by hand.",
  unregistered: "Git no longer lists this Agent's worktree. Remove its folder by hand.",
  failed: "Preparing this Agent's worktree failed. Retry it.",
  noWorktree: "This Agent has no worktree to land. Nothing was changed.",
  unreachable: "The remote did not answer. Retry when it does.",
} as const;
