import { createMemo } from "solid-js";
import type { SessionCommand } from "@contracts/agent/SessionCommand";
import type { ConnectedProject } from "./connectedProject";
import { createReply } from "./read";

/** HU36: one `/` row: the command's name with what the list shows beside it. */
export type SlashRow = { value: string; label: string; description: string; hint: string; source: string };

/** hum runs a Todo's steps on the branch `hum/<todo>`, on this Mac in a Worktree and on GitHub CI in the run. */
const branchOf = (todo: number) => `hum/${todo}`;

const sourceOf = (command: SessionCommand, builtinSource: string) =>
  command.builtin ? builtinSource : command.name.includes(":") ? command.name.slice(0, command.name.indexOf(":")) : "";

/** HU36: the Agent whose session an answer on `todo` goes to: the latest Attempt among those on its branch. */
export const sessionOf = (nodes: ConnectedProject["rail"]["nodes"], todo: number): string | null => {
  const on = nodes.flatMap(node => node.kind === "agent" && (node.worktree?.branch === branchOf(todo) || (node.place?.branch === branchOf(todo))) ? [node] : []);
  const latest = on.reduce<(typeof on)[number] | undefined>((best, node) => (best === undefined || BigInt(node.attempt ?? "0") >= BigInt(best.attempt ?? "0") ? node : best), undefined);

  return latest?.id ?? null;
};

/** HU36: the Agent whose session an answer on `todo` goes to, read from the Rail as it changes. */
export const todoSession = (connected: Pick<ConnectedProject, "rail">, todo: () => number | null) =>
  createMemo(() => {
    const id = todo();

    return id === null ? null : sessionOf(connected.rail.nodes, id);
  });

/** HU36: the `/` rows of the session of Agent `agent`, read through `agent.commands`; none while it names no Agent. */
export const createSessionCommands = (connected: Pick<ConnectedProject, "app">, agent: () => string | null, builtinSource: string) => {
  const listed = createReply(() => agent() ?? false, id => connected.app.rpc("agent.commands", { id }));

  return createMemo((): readonly SlashRow[] => (listed.reply()?.commands ?? []).map(command => ({
    value: command.name, label: command.name, description: command.description, hint: command.argumentHint,
    source: sourceOf(command, builtinSource),
  })));
};
