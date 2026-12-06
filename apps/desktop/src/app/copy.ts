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
  coreFailure_registry_unsaved: "Agents cannot start until the core restarts.",
  coreFailure_named: (label: string, agent: string, address: string) =>
    address === "none" ? `${label} Agent ${agent} was affected.` : `${label} Agent ${agent} was on Terminal ${address}.`,
  coreFailure_cause: (cause: string, agent: string, address: string) => {
    const sentence = cause.replace(/[.\s]+$/, "");

    return address === "none" ? `${sentence}. Agent ${agent} was affected.` : `${sentence}. Agent ${agent} was on Terminal ${address}.`;
  },
  clipboardLog: (verb: string) => `${verb} failed`,
} as const;

const inWords = (count: number, noun: string): string => `${count} ${noun}${count === 1 ? "" : "s"}`;

/** G5: what a Worktree holds or lacks, stated without a fix, so a question's buttons carry the choice. */
export const worktreeFacts = {
  /** @prose */
  unlanded: (dirty: number, ahead: number) => {
    const parts = [dirty > 0 ? inWords(dirty, "unsaved change") : null, ahead > 0 ? `${inWords(ahead, "commit")} not landed` : null].filter(part => part !== null);

    return `This Agent has ${parts.length === 0 ? "unlanded changes or commits" : parts.join(" and ")}.`;
  },
  dirty: "This Agent's worktree has unsaved changes.",
  missing: "This Agent's worktree folder is gone.",
  branchMissing: "This Agent's branch is gone.",
  mismatched: "This Agent's worktree is on a different branch than it started on.",
  detached: "This Agent's worktree is not on a branch.",
  unregistered: "Git no longer lists this Agent's worktree.",
  unread: "roundup could not read this Agent's worktree.",
  /** What Remove does after a read that failed: the Daemon judges it, and asks once more if work would go. */
  removeStill: "Remove deletes the Agent. If its worktree holds work, you choose to keep or discard it first.",
} as const;

/** G16: what a coded Daemon refusal says, and the action that resolves it. */
export const refusalWords = {
  generic: "That did not work. Retry it.",
  unlanded: (dirty: number, ahead: number) => `${worktreeFacts.unlanded(dirty, ahead)} Land it to keep the work, or Discard it.`,
  needsChoice: "Removing this stops a running process or deletes a worktree.",
  dirty: `${worktreeFacts.dirty} Land them or Discard them first.`,
  missing: `${worktreeFacts.missing} Remove the Agent to clear it.`,
  branchMissing: `${worktreeFacts.branchMissing} Its work cannot be landed. Remove it by hand.`,
  mismatched: `${worktreeFacts.mismatched} Check it out again or remove it by hand.`,
  detached: `${worktreeFacts.detached} Put it on a branch or remove it by hand.`,
  unregistered: `${worktreeFacts.unregistered} Remove its folder by hand.`,
  failed: "Preparing this Agent's worktree failed. Retry it.",
  noWorktree: "This Agent has no worktree to land. Nothing was changed.",
  unreachable: "The remote did not answer. Retry when it does.",
} as const;
