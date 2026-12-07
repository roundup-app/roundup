import { plainFailure } from "../app/refusalCopy";
import { createEffect, createSignal, onCleanup, untrack } from "solid-js";
import type { Check } from "@contracts/feedback/Check";
import type { Filed } from "@contracts/feedback/Filed";
import type { App, AppSeam, FeedbackReport } from "../app/seam";
import { CHORDS } from "../keys/chords";
import { registerKeys } from "../keys/registry";
import { useConnectedProject } from "../state/connectedProject";
import type { ToastQueue } from "../toasts/queue";
import { applying } from "../app/pending";
import { unknownOutcomeLine } from "../app/failureOf";
import { copy } from "./copy";
import { browserUrl, versionsText } from "./facts";
import { requested, takeRequest, type Seed } from "../feedbackRequest";

/** What the shot left: the window as drawn, or why there is none. */
type Opened = { capture: FeedbackReport | null; cause: string | null };

/** The window as drawn now, or why there is none. */
const takeShot = async (app: Pick<App, "feedbackCapture">): Promise<Opened> => {
  let capture: FeedbackReport | null = null;
  let cause: string | null = null;

  try {
    if (app.feedbackCapture) capture = await app.feedbackCapture();
    else cause = copy.noCapture;
  } catch (error) {
    if (!(error instanceof Error)) throw error;

    cause = plainFailure(error);
  }

  return {
    capture,
    cause:
      cause ?? capture?.shot_error ?? (capture?.shot ? null : copy.noCapture),
  };
};

/** Opens `url`; the line saying why it did not open, or null. */
const openUrl = async (app: Pick<App, "openTarget">, url: string): Promise<string | null> => {
  try {
    await app.openTarget({ kind: "url", url });

    return null;
  } catch (error) {
    if (!(error instanceof Error)) throw error;

    return plainFailure(error);
  }
};

/** The text a seed opens the dialog with, or null when there is nothing to open. */
const seeded = async (app: Pick<AppSeam, "rpc">, seed: Seed | undefined) => {
  if (seed?.kind === "error") return { text: seed.text, agent: null, issue: undefined, attach: true };

  if (seed?.kind !== "draft") return { text: "", agent: null, issue: undefined, attach: true };

  const draft = await app.rpc("feedback.draftGet", { agent: seed.agent });

  return draft && { text: draft.text, agent: seed.agent, issue: draft.issue, attach: false };
};

/** U7210a to U7210e: a request takes the shot, then opens the dialog; Send files one Issue and closes it, a failure keeps it open with the text. */
export const createFeedbackSession = (props: {
  notify: ToastQueue["notify"];
}) => {
  const { app, project } = useConnectedProject();
  const [opened, setOpened] = createSignal<Opened | null>(null);
  const [capturing, setCapturing] = createSignal(false);
  const [check, setCheck] = createSignal<Check | null>(null);
  const [checkFailure, setCheckFailure] = createSignal<string | null>(null);
  const [text, setText] = createSignal("");
  const [attach, setAttach] = createSignal(true);
  const [sending, setSending] = createSignal(false);
  const [failure, setFailure] = createSignal<string | null>(null);
  const [unconfirmed, setUnconfirmed] = createSignal<string | null>(null);
  /** AF2: the Agent whose draft the dialog holds, and the Issue it names. */
  const [agent, setAgent] = createSignal<string | null>(null);
  const [issue, setIssue] = createSignal<number | undefined>(undefined);

  const versions = () =>
    versionsText(opened()?.capture?.facts ?? null, check()?.herdrCore);

  /** The line saying why Send is not offered, once `gh` is known. */
  const blocked = () =>
    checkFailure() ??
    (check()?.gh === "missing"
      ? copy.noGh
      : check()?.gh === "signed-out"
        ? copy.signedOut
        : null);

  const shot = () => opened()?.capture?.shot ?? null;

  /** The checkbox holds its row while `gh` is asked, so the dialog does not grow under the caret; it shows only where Send is, and only for a `gh` that attaches. */
  const attached = () =>
    shot() !== null && blocked() === null && check()?.attach !== false;

  const noShotLine = () => {
    if (blocked() !== null && opened() !== null) return copy.browserNoShot;

    const cause = opened()?.cause;
    const known = check();

    if (shot() === null) return cause ? copy.noShot(cause) : null;

    return known !== null && !known.attach && blocked() === null
      ? copy.oldGh
      : null;
  };

  const notify = (candidate: {
    name: string;
    line: string;
    kind: "done" | "error" | "idle";
    open: () => Promise<string | null> | string | null;
  }) => {
    const key = `feedback:${crypto.randomUUID()}`;

    props.notify({ key, item: key, project: project.path, selected: false, ...candidate });
  };

  const filed = (issue: Filed) =>
    notify({ kind: "done", name: copy.filed(issue.number), line: copy.openIssue, open: () => openUrl(app, issue.url) });

  /** AF2: the draft is gone once the dialog closes or its Send went through; a failed Send keeps it. */
  const discard = () => {
    const id = agent();

    setAgent(null);

    if (id !== null) void app.rpc("feedback.draftDiscard", { agent: id }).catch((error: Error) => setFailure(plainFailure(error)));
  };

  const begin = async (seed?: Seed) => {
    if (opened() !== null || capturing()) return;

    setCapturing(true);
    setCheck(null);
    setCheckFailure(null);
    // `gh` is asked while the window is captured, so the dialog opens knowing what it can send.
    void app.rpc("feedback.check", null).then(setCheck, (error: Error) => setCheckFailure(plainFailure(error)));
    const [taken, start] = await Promise.all([takeShot(app), seeded(app, seed)]);

    setCapturing(false);

    if (!start) return;

    setText(start.text);
    setAgent(start.agent);
    setIssue(start.issue ?? undefined);
    setAttach(start.attach);
    setSending(false);
    setFailure(null);
    setUnconfirmed(null);
    setOpened(taken);
  };

  registerKeys({ kind: "app" }, [
    {
      action: CHORDS["feedback.open"],
      capture: () => ({
        available: () => opened() === null && !capturing(),
        invoke: () => void begin(),
      }),
    },
  ]);
  onCleanup(untrack(() => app.onFeedback(begin)));
  // AF2, AF5: a Rail mark or a Report… asks for the dialog with text in it.
  createEffect(requested, request => {
    if (request) void begin(takeRequest() ?? undefined);
  });

  const canSend = () =>
    opened() !== null &&
    !sending() &&
    unconfirmed() === null &&
    text().trim() !== "" &&
    (check() !== null || checkFailure() !== null);

  /** AF6: with no usable `gh` the browser files it; the Daemon runs nothing. */
  const sendInBrowser = async (current: Opened) => {
    setSending(true);

    const line = await openUrl(app, browserUrl(text(), versions(), issue()));

    setSending(false);

    if (line !== null) return setFailure(line);

    discard();

    if (opened() === current) setOpened(null);
  };

  const send = async () => {
    const current = opened();

    if (!current || !canSend()) return;

    if (blocked() !== null) return sendInBrowser(current);

    const number = issue();
    const picture = attach() && attached() ? shot() : null;
    const params: Parameters<typeof app.rpc<"feedback.send">>[1] = { text: text(), versions: versions(), ...(number !== undefined && { issue: number }), ...(picture && { shot: picture }) };

    setSending(true);
    setFailure(null);
    setUnconfirmed(null);

    const outcome = await applying(() => app.rpc("feedback.send", params));

    if (outcome.kind === "applied") {
      // A dialog cancelled meanwhile, or opened again since, is not this one's to close.
      if (opened() === current) setOpened(null);
      discard();
      filed(outcome.value);

      return;
    }

    if (!(outcome.thrown instanceof Error)) throw outcome.thrown;

    // An unknown outcome says so, as a notice, and leaves Send disabled, not busy, so no second submit files a duplicate.
    setSending(false);

    if (outcome.kind === "pending") {
      const line = unknownOutcomeLine(outcome.error);

      if (opened() !== current) return notify({ kind: "idle", name: copy.unconfirmed, line, open: () => null });

      return setUnconfirmed(line);
    }

    if (opened() !== current) return notify({ kind: "error", name: plainFailure(outcome.error), line: copy.notSent, open: () => null });
    setFailure(plainFailure(outcome.error));
  };

  return {
    isOpen: () => opened() !== null,
    close: () => {
      setOpened(null);
      discard();
    },
    text,
    setText,
    attach,
    setAttach,
    sending,
    failure,
    unconfirmed,
    setUnconfirmed,
    setFailure,
    check,
    checkFailure,
    versions,
    blocked,
    attached,
    noShotLine,
    canSend,
    send,
  };
};
