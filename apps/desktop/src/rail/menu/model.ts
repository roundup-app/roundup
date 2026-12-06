import { asksChoice, failureDetails, isUnlanded, plainFailure, unreadRemoval, worktreeFact } from "../../app/refusalCopy";
import { hasConversation, isDoor, isYolo } from "../../state/doorNode";
import { alertLevel } from "../alertLevel";
import type { createCopyFeedback } from "../../ui/CopyButton";
import type { ConnectedProject } from "../../state/connectedProject";
import { copy } from "../copy";
import { createSignal, flush } from "solid-js";
import type { RailNode } from "@contracts/agent/RailNode";
import { failureOf } from "../../app/failureOf";
import { applying } from "../../app/pending";
import type { AppSeam } from "../../app/seam";
import type { ExitState, RailState } from "../../state/rail";
import type { QueueView } from "../../state/queue";
import type { createPhoneView } from "../../state/phone";
import { goesLine, staysLine, readRemoval, readSelection, judgeRemoval } from "./removal";
import { isMode } from "../layout";
import { descendantsOf, railOrder } from "../../state/railTopology";
import { isNotFound, railCommand } from "../railCommands";
import type { Known, Removal } from "./removal";
import { contextMenu, linkEntries } from "../../ui/contextMenu";
import type { MenuEntry } from "../../ui/contextMenu";
import { offered } from "./entries";
import { createModeRestart } from "./modeRestart";
import { createAgentRestart, isRunning } from "./agentRestart";
import type { Candidate } from "./entries";

/** What the Rail's confirm is about, with the data its answer needs. A removal's consequences are read before anything is asked. */
export type Confirming =
  | { kind: "stop"; node: RailNode; exit: ExitState | null }
  /** U7191b: Restart of a Door that is mid-turn asks as Stop does. */
  | { kind: "restart"; node: RailNode; exit: ExitState | null }
  /** U367: `removal` is what removing a Workstream goes and stays, `"reading"` while it is read; an Agent has none. */
  | { kind: "remove"; node: RailNode; exit: ExitState | null; removal: Removal | "reading" | null; losses: string[]; unlanded?: string[] | undefined; removed?: (() => void) | undefined }
  | { kind: "reading-selection" }
  | { kind: "remove-selection"; nodes: [RailNode, ...RailNode[]]; summary: string; reversible: boolean; unlanded?: boolean | undefined; removed: () => void };

type Removing = Extract<Confirming, { kind: "remove" }>;

type Selecting = Extract<Confirming, { kind: "remove-selection" }>;

type RailMenuDeps = {
  app: AppSeam;
  rail: RailState;
  onFailure: (message: string, item?: string, details?: string | null, unlanded?: string | null) => void;
  acknowledge: (item: string) => void;
  storage: ConnectedProject["drafts"];
  rename: (id: string) => void;
  queue: QueueView;
  phone: ReturnType<typeof createPhoneView>;
  extra: (node: RailNode) => MenuEntry[];
  feedback: (id: string) => ReturnType<typeof createCopyFeedback> | undefined;
  known: () => Known | null;
};

/** The `rail.remove` call a confirmed removal makes: an Agent's unlanded work was asked about, so "this" keeps its branch and "all" discards the work. */
const removeParams = ({ node: { id, kind }, unlanded }: Removing, scope: "this" | "all") => {
  if (!unlanded?.length) return scope === "all" ? { id, scope } : { id };

  // A Workstream's "all" already discards every Worktree; its "this" keeps the Door's branch.
  if (kind === "workstream") return scope === "all" ? { id, scope } : { id, worktree: "keep" as const };

  return { id, worktree: scope === "all" ? "discard" as const : "keep" as const };
};

const needsConfirmation = (node: RailNode, exit: ExitState | null) =>
  isDoor(node) && isRunning(node, exit) &&
  (node.status?.kind === "working" || node.status?.kind === "needs-you" || node.status?.kind === "blocked");

/** H7200f: an Agent that is idle or needs you may be handed off; a Door never is. */
const canHandOff = (node: RailNode, exit: ExitState | null) =>
  node.kind === "agent" && exit === null && (node.status?.kind === "idle" || node.status?.kind === "needs-you");

/** H7200f: the user's own `/handoff`, typed into the Agent; the Agent then calls `agent.handoff` itself. */
const handOff = async ({ app, rail }: Pick<RailMenuDeps, "app" | "rail">, node: RailNode) => { await railCommand(rail, { item: node.id, call: () => app.rpc("agent.prompt", { id: node.id, text: "/handoff" }) }); };

/** PH8, PH9: No phone access on any node, and Disconnect phone on an Agent a phone has open. */
const phoneEntries = (phone: RailMenuDeps["phone"], node: RailNode): Candidate[] => {
  const phoneId = node.kind === "agent" ? phone.lookOf(node.id)?.phone : undefined;

  return [
    { id: "no-phone-access", label: copy.noPhoneAccess, checked: phone.hidden(node.id), run: async () => { await phone.setHidden(node.id, !phone.hidden(node.id)); } },
    { when: phoneId !== undefined, id: "disconnect-phone", label: copy.disconnectPhone, run: async () => { if (phoneId !== undefined) await phone.disconnect(phoneId); } },
  ];
};

type DayDeps = Pick<RailMenuDeps, "app" | "rail" | "onFailure" | "acknowledge">;

/** PU7: one call with the row's id or scope, typing nothing into any Agent; a failure shows as any row action's. */
const dayCall = ({ onFailure, acknowledge }: DayDeps, node: RailNode, call: () => Promise<void>) => async () => {
  const failed = await failureOf(call);

  if (failed === null) acknowledge(node.id);
  else onFailure(failed, node.id);
};

/** PU7: an exited Agent offers Pick up; a Workstream offers Call it a day while a live Agent is under it, Pick up while an exited one is. */
const dayEntries = (deps: DayDeps, node: RailNode): Candidate[] => {
  const scoped = node.kind === "workstream";
  const agents = scoped ? descendantsOf(deps.rail.nodes, node.id).filter(each => each.kind === "agent") : node.kind === "agent" ? [node] : [];
  const live = agents.some(each => isRunning(each, deps.rail.exitOf(each)));
  const exited = agents.some(each => !isRunning(each, deps.rail.exitOf(each)));

  return [
    { when: scoped && live, id: "call-it-a-day", label: copy.callItADay, run: dayCall(deps, node, async () => { await deps.app.rpc("agent.callItADay", { scope: node.id }); }) },
    { when: exited, id: "pick-up", label: copy.pickUp, run: dayCall(deps, node, async () => { await deps.app.rpc("agent.pickUp", { id: scoped ? null : node.id, scope: scoped ? node.id : null }); }) },
  ];
};

/** G5: the question a removal reopens as when a read failed or the Daemon found what the read missed: keep or discard the work when `unlanded`, else remove outright. Never a refusal. */
const askAgain = (current: Removing | Selecting, why: string, unlanded = false): Confirming => current.kind === "remove"
  ? { ...current, removal: current.removal === "reading" ? null : current.removal, losses: unlanded ? current.losses : [why], unlanded: unlanded ? [why] : [] }
  : { ...current, reversible: false, unlanded, summary: [current.summary, why].join("\n") };

/** IA8643d: the row and its children leave now, whatever the Daemon runs before it answers. */
const hiddenBy = (current: Removing) => [current.node.id, ...(current.removal && current.removal !== "reading" ? current.removal.removedIds : [])];

const lossesOf = (rail: RailMenuDeps["rail"], chosen: readonly RailNode[]) => chosen.flatMap(node => [
  ...(isDoor(node) && node.worktree ? [copy.removeWorktreeLoss(node.name)] : []),
  ...((isDoor(node) && node.terminal_id !== null && rail.exitOf(node) === null) || rail.terminals().some(t => t.running && t.owner === node.id) ? [copy.removeProcessLoss(node.name)] : []),
]);

export const createRailMenu = ({ app, rail, onFailure, acknowledge, storage, rename, queue, phone, extra, feedback, known }: RailMenuDeps) => {
  const [state, setState] = createSignal<Confirming | null>(null);
  let removingSelection = false;
  const { restart } = createAgentRestart(app, rail, onFailure);
  const refused = (error: Error, id: string) => onFailure(plainFailure(error), id, failureDetails(error), isUnlanded(error) ? id : null);
  const { restartMode, restartRow, playRow, restartPending } = createModeRestart(app, rail, (node, exit) => requestRestart(node, exit));

  const close = () => setState(null);

  /** U2694g: pointer menus address their row without activating it. */
  const open = (node: RailNode, exit: ExitState | null, x: number, y: number, removed?: () => void) => contextMenu(app, entries(node, exit, removed), x, y);

  /** One stop path: the menu's item, the Rail's icon and the confirm's answer all end here. */
  const stopNow = (node: RailNode) => {
    close();
    // U5991a: the row shows stopped now; the Daemon's reply or failure lifts the pending change.
    void railCommand(rail, { item: node.id, draw: () => rail.drawExit(node.id, { kind: "signal" }), call: () => app.rpc("agent.stop", { id: node.id }), terminals: true });
  };

  /** U428, U7191b: Stop and Restart end the run, so a `working`, `needs-you` or `blocked` Agent asks first and any other Agent acts at once. */
  const askFirst = (kind: "stop" | "restart", now: (node: RailNode) => void | Promise<void>) => (node: RailNode, exit: ExitState | null) => {
    if (state() !== null) return;

    if (needsConfirmation(node, exit)) setState({ kind, node, exit });
    else void now(node);
  };

  /** U7191a: Restart resumes the same conversation in the mode it ran in, through the one `agent.resume` path. */
  const restartNow = (node: RailNode) => {
    close();

    return restart(node, isYolo(node) ? "yolo" : "normal");
  };

  /** U428: the Rail's stop icon. */
  const requestStop = askFirst("stop", stopNow);
  const requestRestart = askFirst("restart", restartNow);

  const remove = async (current: Removing, scope: "this" | "all") => {
    const id = current.node.id;

    const lift = rail.hide(hiddenBy(current));
    close();
    const result = await applying(() => app.rpc("rail.remove", removeParams(current, scope)));

    if (result.kind === "refused") {
      lift();

      if (isNotFound(result.error)) await rail.refresh();
      // The read called the Worktree clean and the Daemon did not: ask what becomes of the work, once.
      else if (!current.unlanded?.length && asksChoice(result.error)) setState(askAgain(current, worktreeFact(result.error), true));
      else refused(result.error, id);

      return;
    }

    if (result.kind === "pending") rail.keepAsked(id, { kind: "remove" });
    else current.removed?.();
    await rail.refresh().finally(lift);
    acknowledge(id);
  };

  /** U5991a: the rows leave at once; the call, its receipt and a failure's return of the rows follow in the queue. */
  const removeAtOnce = (current: Removing | Selecting, leaving?: string[]) => {
    const nodes: [RailNode, ...RailNode[]] = current.kind === "remove" ? [current.node] : current.nodes;
    const ids = nodes.map(node => node.id);
    const row = nodes[0].id;
    current.removed?.();
    const lift = rail.hide(leaving ?? ids);
    close();

    void storage.undo.removeRailSelection(ids, nodes.map(node => node.name).join(", "), "rail").then(async done => {
      if (done) {
        rail.keepRemoved(leaving ?? ids);
        await rail.refresh();
        lift();
        acknowledge(row);
      } else {
        // The row returns first: a failure line about a row the Rail does not show would clear itself.
        lift();
        const failure = storage.undo.failure();

        // The Daemon found a process or Worktree the read missed: the user chooses, never reads a refusal.
        if (failure && storage.undo.choice()) setState(askAgain(current, failure));
        else if (failure) onFailure(failure, row);
      }
    });
  };

  /** RF8741c: Retry takes the failed Agent off the Rail again, under a new operation, and only it. */
  const retryRemoval = (node: RailNode) => {
    rail.clearRemovalFailure(node.id);
    removeAtOnce({ kind: "remove", node: { ...node }, exit: null, removal: null, losses: [] });
  };

  const judge = async (current: Removing) => {
    setState(current);
    // The confirm opens now: the reads below end it with a question or a clean removal.
    flush();

    const read = current.node.kind === "workstream" || (current.node.kind === "agent" && current.node.worktree !== null) ? await readRemoval(app, rail.nodes, current.node, known()) : null;

    if (state() !== current) return;

    // A read that fails still asks: the Daemon judges the removal the user confirms.
    if (read !== null && read.kind !== "applied") return void setState(askAgain(current, unreadRemoval(read.error)));

    const { removal, unlanded } = read?.value ?? { removal: null, unlanded: [] };
    const losses = lossesOf(rail, [current.node, ...rail.nodes.filter(node => removal?.removedIds.includes(node.id))]);

    if (losses.length || removal?.unread.length || unlanded.length) {
      setState({ ...current, removal, losses, unlanded });

      return;
    }

    // Clean: the Workstream and what goes with it leave now; Agents that stay keep their rows.
    removeAtOnce({ ...current, removal }, [current.node.id, ...(removal?.removedIds ?? [])]);
  };

  /** Menu and key capture the same row before consequence judgement. */
  const requestRemove = (node: RailNode, exit: ExitState | null, removed?: () => void) => {
    if (state() !== null) return;
    void judge({ kind: "remove", node: { ...node }, exit, removal: "reading", losses: [], removed });
  };

  const removeSelection = async (current: Selecting, scope: "this" | "all") => {
    if (removingSelection) return;

    if (current.reversible) return removeAtOnce(current);
    removingSelection = true;
    const ids = current.nodes.map(node => node.id);
    const row = current.nodes[0].id;
    close();

    try {
      const result = await applying(() => app.rpc("rail.removeSelection", current.unlanded ? { ids, worktree: scope === "all" ? "discard" : "keep" } : { ids }));

      if (result.kind === "refused") {
        if (!current.unlanded && asksChoice(result.error)) setState(askAgain(current, worktreeFact(result.error), true));
        else refused(result.error, row);

        return;
      }

      if (result.kind === "pending") {
        for (const id of ids) rail.keepAsked(id, { kind: "remove" });
      } else current.removed();

      acknowledge(row);
    } finally { removingSelection = false; }
  };

  const requestRemoveSelection = async (nodes: RailNode[], removed: () => void) => {
    if (state() !== null || removingSelection) return;
    const ids = new Set(nodes.map(node => node.id));
    const [first, ...rest] = nodes.map(node => ({ ...node }));

    if (!first) return;
    const chosen: Selecting["nodes"] = [first, ...rest];
    const reading: Confirming = { kind: "reading-selection" };
    setState(reading);

    const tree = rail.nodes;
    const lists = known();
    const read = await readSelection(app, tree, chosen, ids, lists);

    // A read that fails still asks: the Daemon judges the removal the user confirms.
    if (read.kind !== "applied") return void (state() === reading && setState({ kind: "remove-selection", nodes: chosen, removed, summary: [chosen.map(node => node.name).join("\n"), unreadRemoval(read.error)].join("\n"), reversible: false }));

    const { judgments, unlanded } = read.value;
    const affected = new Set([...chosen.map(node => node.id), ...judgments.flatMap(({ removal }) => removal.removedIds)]);

    const losses = lossesOf(rail, railOrder(rail.nodes).filter(node => affected.has(node.id)));

    const summary = [chosen.map(node => node.name).join("\n"), ...judgments.flatMap(({ node, removal }) => [goesLine(removal, node.name), staysLine(removal), ...removal.unread.map(list => copy.listUnread(list))]), ...unlanded, ...losses].filter(Boolean).join("\n");
    const stillUnread = judgments.flatMap(({ removal }) => removal.unread);

    if (state() === reading) setState({ kind: "remove-selection", nodes: chosen, removed, summary, reversible: losses.length === 0 && stillUnread.length === 0 && unlanded.length === 0, unlanded: unlanded.length > 0 });
  };

  /** The answer to the open confirm: each kind of question has its own call. */
  const confirm = (scope: "this" | "all") => {
    const current = state();

    if (current === null) return;

    switch (current.kind) {
      case "stop": return stopNow(current.node);
      case "restart": return restartNow(current.node);
      case "remove": return remove(current, scope);
      case "remove-selection": return removeSelection(current, scope);
      case "reading-selection": return;
    }
  };

  /** A5214a: `agent.makeWorkstream`; the row then shows as a Workstream, or the Daemon's message shows. */
  const makeWorkstream = (node: RailNode) => {
    close();

    return railCommand(rail, { item: node.id, call: () => app.rpc("agent.makeWorkstream", { id: node.id }), terminals: true });
  };

  const alertsEntry = (node: RailNode): MenuEntry => ({
    id: "alerts", label: copy.alerts,
    children: (["all", "default", "quiet"] as const).map(level => ({
      id: `alerts:${level}`, label: copy.alertLevels[level], checked: alertLevel(rail.nodes, node) === level,
      run: async () => {
        await railCommand(rail, { item: node.id, call: async () => {
          const ping = await app.rpc("daemon.ping", null);

          await app.rpc("rail.setAlertLevel", { project: ping.project, id: node.id, level });
        } });
      },
    })),
  });

  const renameEntry = (node: RailNode): MenuEntry => ({ id: "rename", label: copy.rename, shortcut: copy.renameChord, run: () => rename(node.id) });

  /** A queued row offers the Queue's own choices; each is one call, and a failure shows as any row action's. */
  const queuedEntries = (node: RailNode, { place, of }: { place: number; of: number }): Candidate[] => {
    const call = (run: () => Promise<void>) => async () => {
      const failed = await failureOf(run);

      if (failed === null) acknowledge(node.id);
      else onFailure(failed, node.id);

      await queue.refresh();
    };

    return [
      { id: "start-now", label: copy.startNow, run: call(async () => { await app.rpc("workstream.startNow", { workstream: node.id }); }) },
      { id: "dequeue", label: copy.takeOutOfQueue, run: call(async () => { await app.rpc("workstream.dequeue", { workstream: node.id }); }) },
      { when: place > 1, id: "move-up", label: copy.moveUp, run: call(async () => { await app.rpc("workstream.queueMove", { workstream: node.id, index: place - 2 }); }) },
      { when: place < of, id: "move-down", label: copy.moveDown, run: call(async () => { await app.rpc("workstream.queueMove", { workstream: node.id, index: place }); }) },
    ];
  };

  const lifecycleEntries = (node: RailNode, exit: ExitState | null): Candidate[] => {
    const running = isRunning(node, exit);

    return [
      renameEntry(node), ...dayEntries({ app, rail, onFailure, acknowledge }, node),
      { when: hasConversation(node) || isMode(node), id: "restart", label: copy.restart, shortcut: isMode(node) ? "R" : undefined, run: () => { if (isMode(node)) restartRow(node.id); else requestRestart(node, exit); } },
      { when: isYolo(node) && !isMode(node) && running, id: "normal", label: copy.startNormal, run: () => restart(node, "normal") },
      // A5213: the Daemon takes `mode` for a live row, or an exited one holding a saved conversation.
      { when: !isYolo(node) && (running || (isDoor(node) && node.can_resume)), id: "yolo", label: copy.startYolo, run: () => restart(node, "yolo") },
      { when: canHandOff(node, exit), id: "hand-off", label: copy.handOff, run: () => handOff({ app, rail }, node) },
      { when: running, id: "stop", label: copy.stop, run: () => requestStop(node, exit) },
    ];
  };

  /** U2694b: a row's items in the table's order; a Group (a Workstream with no Agent at it) offers Rename and the extras only. */
  const entries = (node: RailNode, exit: ExitState | null, removed?: () => void): MenuEntry[] => {
    if (node.kind === "extension" || node.kind === "group") return offered([renameEntry(node), ...(node.kind === "group" ? phoneEntries(phone, node) : []), ...extra(node)]);
    const remove: MenuEntry = { id: "remove", label: copy.remove, shortcut: "⇧⌘⌫", run: () => requestRemove(node, exit, removed) };
    const queued = node.kind === "workstream" ? queue.entryOf(node.id) : null;

    if (queued || (node.kind === "workstream" && node.attempt === null)) return offered([...(queued ? queuedEntries(node, queued) : []), ...(node.kind === "workstream" ? dayEntries({ app, rail, onFailure, acknowledge }, node) : []), ...phoneEntries(phone, node), ...extra(node), alertsEntry(node), remove]);

    return offered([
      ...lifecycleEntries(node, exit),
      alertsEntry(node),
      ...phoneEntries(phone, node),
      ...extra(node),
      ...linkEntries(app, { kind: node.kind, id: node.id }, rail.nodes, (candidate) => isRunning(candidate, rail.exitOf(candidate)), (message) => onFailure(message, node.id), () => acknowledge(node.id), feedback(node.id)),
      remove,
    ]);
  };

  return {
    confirming: state,
    open,
    close,
    confirm,
    requestRemove, retryRemoval,
    requestRemoveSelection,
    restartMode,
    restartRow, playRow,
    makeWorkstream,
    restartPending,
    requestStop,
    requestRestart,
    isRunning,
  };
};

export type RailMenuModel = ReturnType<typeof createRailMenu>;
