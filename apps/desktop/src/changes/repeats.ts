import PQueue from "p-queue";
import { createEffect, createMemo, createSignal, onCleanup, untrack } from "solid-js";
import type { ScanSpots } from "@contracts/agent/ScanSpots";
import type { Spot } from "@contracts/agent/Spot";
import type { Events } from "../app/events";
import { failureOf } from "../app/failureOf";
import type { AppSeam } from "../app/seam";
import { createLate } from "./late";
import type { Grouped, ModuleGroup } from "./modules";
import { reachKey, watchTurns, type Reach } from "./owned";
import { createRetries } from "./retries";

const NONE: readonly Spot[] = [];

/** U7685d: the browser has painted a frame: the next frame's callback runs before the paint, so the task after it runs after. */
const afterPaint = () => new Promise<void>(resolve => requestAnimationFrame(() => setTimeout(resolve)));

/** A place in a file's new side: the lines `start` to `end` of `path`. */
export type Span = { path: string; start: number; end: number };

const itemHolds = (item: ModuleGroup, span: Span) => item.files.some(file => file.path === span.path);

/** U7685c, U7704c: for each item of `grouped` by its name, the places (repeats, spots) whose lines it holds; an item with none is left out. */
export const placeCounts = (grouped: Grouped, spans: readonly Span[]): ReadonlyMap<string, number> =>
  new Map(grouped.modules.flatMap(item => { const count = spans.filter(span => itemHolds(item, span)).length;

    return count > 0 ? [[item.name, count] as const] : []; }));

/**
 * U7685d, U7685e, U7685f: the repeat scan of the working tree: the Tree target or the open Changes group. `agent.repeatScan` is asked once `on` and `ready` hold and a frame has painted, again when `again` is called and when a turn that wrote ends, and one at a time: a call made while one runs waits for it.
 * The answer before stays until the next lands. Leaving `on` drops the answer and what is running. A failed scan says nothing and is asked again twice (U8545a).
 */
export const createRepeatScan = (input: { app: AppSeam; events: Events; id: string; on: () => Reach | null; ready: () => boolean }) => {
  const [answer, setAnswer] = createSignal<ScanSpots>();
  const [running, setRunning] = createSignal(false);
  const late = createLate(running);
  let generation = 0;
  let wrote = false;
  let begun = false;
  const queue = new PQueue({ concurrency: 1 });
  const retries = createRetries(() => { if (begun) run(); });

  type Reply = { spots?: ScanSpots };

  const scan = async () => {
    const mine = generation;
    const reply: Reply = {};

    setRunning(true);
    await afterPaint();

    const at = untrack(input.on);

    if (!at) return void setRunning(false);

    const failure = await failureOf(async () => { reply.spots = await input.app.rpc("agent.repeatScan", { id: input.id, ...at }); });

    if (mine === generation) {
      setAnswer(failure === null ? reply.spots : undefined);

      if (failure === null) retries.fresh(); else retries.failed();
    }

    setRunning(queue.size > 0);
  };

  /** One scan runs at a time and one waits behind it, however many ask meanwhile. */
  const run = () => { if (queue.size === 0) void queue.add(scan); };

  createEffect(() => ({ on: reachKey(input.on()), ready: input.ready() }), ({ on, ready }) => {
    if (!on) {
      generation += 1;
      begun = false;
      queue.clear();
      setAnswer(undefined);
      retries.fresh();
      setRunning(false);
    } else if (ready && !begun) {
      begun = true;
      retries.fresh();
      run();
    }
  });

  onCleanup(watchTurns(input.events, input.id, {
    wrote: () => { wrote = true; },
    ended: () => {
      if (wrote && begun) {
        retries.fresh();
        run();
      }

      wrote = false;
    },
  }));

  return {
    spots: (): readonly Spot[] => answer()?.spots ?? NONE,
    scanning: () => running() && late(),
    partial: () => answer()?.complete === false,
    /** The comparison changed under the marks: ask once more. */
    again: () => { if (begun) { retries.fresh(); run(); } },
  };
};

export type RepeatScan = ReturnType<typeof createRepeatScan>;
