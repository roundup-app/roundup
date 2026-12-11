import { createSignal, onCleanup, untrack } from "solid-js";
import type { Accessor, Setter } from "solid-js";
import type { OwnedGroup } from "@contracts/agent/OwnedGroup";
import type { OwnedGroupKey } from "@contracts/agent/OwnedGroupKey";
import type { AppSeam } from "../app/seam";
import type { Events } from "../app/events";
import { failureOf } from "../app/failureOf";

/** U7955a: what a read of the Daemon names: a Worktree's `to` (Tree or Branch), or the open Changes group, which is how an Agent with no Worktree is read. Spread into the call's params. */
export type Reach = { to: "tree" | "branch" } | { group: OwnedGroupKey };

/** The identity of a reach: another one is another comparison. */
export const reachKey = (reach: Reach | null): string | null => !reach ? null : "group" in reach ? `${reach.group.repo}\0${reach.group.branch}` : reach.to;

export type OwnedRead = { failure: null; groups: OwnedGroup[] } | { failure: string };

/** The tools whose finished call writes a file, for every adapter (U7186a, U7186c): a finished call of one changes the Agent's Worktree. */
export const WRITING = new Set(["Write", "Edit", "MultiEdit", "NotebookEdit"]);

/** OSW2: the tools that name no path, whose finished call can still change files. */
const PATHLESS = new Set(["Bash", "REPL"]);

/** U8041c: a Bash command that moves the checkout under the Agent. */
const GIT_MOVES = /\bgit\b[^;&|\n]*\b(commit|checkout|switch|reset|stash)\b/;

export const movesCheckout = (call: { tool: string; arguments: string }): boolean => call.tool === "Bash" && GIT_MOVES.test(call.arguments);

const TURN_ENDS = ["done", "idle", "error"];

/** U7683b, U7685f: tells `on` when a file-writing call of Agent `id` finishes and when its turn ends; returns what stops the watch. */
export const watchTurns = (events: Events, id: string, on: { wrote: () => void; ended: () => void }) => events.subscribe(event => {
  if (event.name === "agent.toolCall" && event.data.id === id && WRITING.has(event.data.call.tool) && event.data.call.state !== "running") on.wrote();
  else if (event.name === "agent.status" && event.data.id === id && TURN_ENDS.includes(event.data.status.kind)) on.ended();
});

/** U7186c: what each Agent owns, read on first sight, again on a file-writing tool call and when a turn ends, and on no timer. */
export const createOwnedChanges = (app: AppSeam, events: Events, daemonExit: Accessor<unknown>) => {
  type Cell = [Accessor<OwnedRead | undefined>, Setter<OwnedRead | undefined>];

  const reads = new Map<string, Cell>();
  const generation = new Map<string, number>();

  const cell = (id: string) => {
    const found = reads.get(id);

    if (found) return found;
    const [get, set] = createSignal<OwnedRead | undefined>(undefined);
    const made: Cell = [get, set];

    reads.set(id, made);

    return made;
  };

  const refresh = async (id: string): Promise<OwnedRead | undefined> => {
    if (daemonExit()) return undefined;
    const request = (generation.get(id) ?? 0) + 1;

    generation.set(id, request);
    let groups: OwnedGroup[] = [];
    const failure = await failureOf(async () => { groups = (await app.rpc("agent.ownedChanges", { id })).groups; });

    if (generation.get(id) !== request) return undefined;
    const next: OwnedRead = failure === null ? { failure, groups } : { failure };

    cell(id)[1](next);

    return next;
  };

  const wanted = new Map<string, number>();

  const stop = events.subscribe(event => {
    if (event.name === "agent.toolCall" && event.data.call.state !== "running" && movesCheckout(event.data.call)) { if (wanted.has(event.data.id) || reads.has(event.data.id)) void refresh(event.data.id); }
    else if (event.name === "agent.toolCall" && (WRITING.has(event.data.call.tool) || PATHLESS.has(event.data.call.tool)) && event.data.call.state !== "running") { if (wanted.has(event.data.id)) void refresh(event.data.id); }
    else if (event.name === "agent.status" && ["done", "idle", "error"].includes(event.data.status.kind) && wanted.has(event.data.id)) void refresh(event.data.id);
  });

  onCleanup(stop);

  return {
    /** Undefined until the first read ends: loading is never a zero. */
    read: (id: string): OwnedRead | undefined => cell(id)[0](),
    refresh,
    /** A row calls this while it shows: the Agent's first read starts and its events refresh it. */
    watch: (id: string) => {
      wanted.set(id, (wanted.get(id) ?? 0) + 1);

      if (wanted.get(id) === 1) untrack(() => { if (cell(id)[0]() === undefined) void refresh(id); });
      onCleanup(() => { const left = (wanted.get(id) ?? 1) - 1;

 if (left <= 0) wanted.delete(id); else wanted.set(id, left); });
    },
  };
};

/** CWL1b: the files in every group of the Agent's answer, which holds no landed file; a file in two groups counts twice. */
export const ownedCount = (read: OwnedRead | undefined): number => read?.failure === null ? read.groups.reduce((sum, group) => sum + group.files.length, 0) : 0;
