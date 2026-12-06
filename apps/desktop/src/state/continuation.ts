import { createMemo, createSignal, refresh } from "solid-js";
import type { Accessor } from "solid-js";
import type { RailNode } from "@contracts/agent/RailNode";
import type { ContinuationAction } from "@contracts/message/ContinuationAction";
import type { ResumeWorkParams } from "@contracts/message/ResumeWorkParams";
import type { AppSeam } from "../app/seam";
import { isDoor } from "./doorNode";

/** What one read of the Daemon saw: the state of each Door it read at, the work still open then, and why the read failed, if it did. */
type Seen = { keys: ReadonlyMap<string, string>; open: ReadonlyMap<string, readonly ContinuationAction[]>; failure: Error | null };

/** A resume that failed, good only while its Door stays in the state it failed at. */
type Failed = { cause: Error; door: string | undefined };

/** What resuming Agents came to. */
export type Tally = { resumed: number; failed: number };

const none: Tally = { resumed: 0, failed: 0 };

export const sum = (tallies: readonly Tally[]): Tally => tallies.reduce((total, each) => ({ resumed: total.resumed + each.resumed, failed: total.failed + each.failed }), none);

const unread: Seen = { keys: new Map(), open: new Map(), failure: null };

/**
 * U7211a: the Doors that can hold work to resume, each with the state a read of it is good for. Only a stopped Door
 * (idle or done) with a Terminal qualifies: one that works is on its way, one that asks or failed has the user's
 * attention already (P3), and one with no Terminal has nobody to hand the work to.
 */
const readable = (nodes: readonly RailNode[]): ReadonlyMap<string, string> => new Map(nodes.flatMap(node =>
  isDoor(node) && node.attempt !== null && node.terminal_id !== null && (node.status?.kind === "idle" || node.status?.kind === "done") ? [[node.id, `${node.attempt}/${node.status_revision}`] as const] : []));

const sameKeys = (a: ReadonlyMap<string, string>, b: ReadonlyMap<string, string>) => a.size === b.size && [...a].every(([id, key]) => b.get(id) === key);

/**
 * U7211a to U7211d: which Agents have unfinished work, read from `message.reconcileWork` once per Door state, and the
 * user's choice to resume it. Nothing resumes without a call to `resume` or `resumeAll`.
 */
export const createContinuation = (app: AppSeam, project: string, nodes: Accessor<readonly RailNode[]>, live: Accessor<boolean>) => {
  const doors = createMemo(() => live() ? readable(nodes()) : new Map<string, string>(), { equals: sameKeys });

  // A write lands at once and never reads again; the next change of the Doors reads from what was written.
  const [seen, setSeen] = createSignal(async (known: Seen): Promise<Seen> => {
    const wanted = doors();

    try {
      const entries = await Promise.all([...wanted].map(async ([id, key]) => {
        if (known.keys.get(id) === key) return [id, known.open.get(id) ?? []] as const;

        const plan = await app.rpc("message.reconcileWork", { project, id });

        return [id, plan.actions.filter(action => action.decision === null)] as const;
      }));

      return { keys: wanted, open: new Map(entries), failure: null };
    } catch (thrown) {
      if (!(thrown instanceof Error)) throw thrown;

      return { ...known, failure: thrown };
    }
  }, { loadingValue: unread });

  const open = (id: string): readonly ContinuationAction[] => seen().failure === null ? seen().open.get(id) ?? [] : [];

  const agents = (): string[] => seen().failure === null ? [...seen().open].flatMap(([id, actions]) => actions.length > 0 ? [id] : []) : [];

  const [dismissed, setDismissed] = createSignal<ReadonlySet<string>>(new Set());
  const [busy, setBusy] = createSignal<ReadonlySet<string>>(new Set());
  const [failed, setFailed] = createSignal<ReadonlyMap<string, Failed>>(new Map());
  const requests = new Map<string, { identity: string; request: string }>();

  /** One request id carries one payload, and survives a failure so the Daemon answers a retry from what it accepted. */
  const requestFor = (id: string, actions: readonly ContinuationAction[]): ResumeWorkParams => {
    const identity = actions.map(action => action.id).join("\n");
    const earlier = requests.get(id);
    const request = earlier?.identity === identity ? earlier.request : crypto.randomUUID();
    const [only] = actions;

    requests.set(id, { identity, request });

    return only !== undefined && actions.length === 1 ? { project, id, request, action: only.id } : { project, id, request };
  };

  const handled = (id: string) => setSeen(previous => ({ ...previous, open: new Map(previous.open).set(id, []) }));

  const resume = async (id: string): Promise<Tally> => {
    const actions = open(id);

    if (actions.length === 0 || busy().has(id) || !live()) return none;

    setFailed(previous => new Map([...previous].filter(([each]) => each !== id)));
    setBusy(previous => new Set(previous).add(id));

    try {
      const answer = await app.rpc("message.resumeWork", requestFor(id, actions));

      requests.delete(id);
      handled(id);

      return answer.decision === null ? none : { resumed: 1, failed: 0 };
    } catch (thrown) {
      if (!(thrown instanceof Error)) throw thrown;

      setFailed(previous => new Map(previous).set(id, { cause: thrown, door: doors().get(id) }));

      return { resumed: 0, failed: 1 };
    } finally {
      setBusy(previous => new Set([...previous].filter(each => each !== id)));
    }
  };

  const resumeAll = async (): Promise<Tally> => sum(await Promise.all(agents().map(resume)));

  return {
    /** How many Agents have unfinished work, dismissed or not. */
    count: () => agents().length,
    /** Whether the Agent's bar shows: it has work the user has not dismissed. */
    shown: (id: string) => open(id).some(action => !dismissed().has(action.id)),
    busy: (id: string) => busy().has(id),
    /** Why the last resume of this Agent failed, until it works again or its Door changes. */
    failure: (id: string): Error | null => {
      const last = failed().get(id);

      return last !== undefined && last.door === doors().get(id) ? last.cause : null;
    },
    /** Why the read of unfinished work failed. */
    readFailure: (): Error | null => seen().failure,
    reread: () => { refresh(seen); },
    resume,
    resumeAll,
    dismiss: (id: string) => setDismissed(previous => new Set([...previous, ...open(id).map(action => action.id)])),
  };
};

export type Continuation = ReturnType<typeof createContinuation>;
