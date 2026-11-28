import type { Capability } from "@contracts/extension/Capability";
import type { Events } from "../app/events";
import type { AppSeam, Unsubscribe } from "../app/seam";
import { answerOf } from "../app/seam";
import { copy } from "./copy";

type Door = { app: Pick<AppSeam, "rpc" | "ask">; events: Pick<Events, "subscribe">; project: { path: string } };

const cancelled = new Set<string>();

const setKey = (project: string, dir: string, name: string, waiting: Capability[]) => JSON.stringify([project, dir, name, [...waiting].sort()]);

/** U8071: one native alert per Extension with waiting capabilities, one after another; Allow approves exactly what the alert showed. A set the owner cancelled stays unasked until the App restarts. `fail` gets the `✕` line of a refused approval. */
export const watchApprovals = (connected: Door, fail: (extension: string, line: string) => void): Unsubscribe => {
  const { app, events, project } = connected;
  const handled = new Set<string>();
  let running = false;
  let wanted = false;
  let stopped = false;

  const ask = async (dir: string, name: string, waiting: Capability[], key: string) => {
    if (stopped) return;

    try {
      const { accepted } = answerOf(await app.ask({ title: copy.title, message: copy.message(dir, name, waiting), okLabel: copy.allow, cancelLabel: copy.cancel }));

      if (!accepted) {
        cancelled.add(key);

        return;
      }

      await app.rpc("extension.approve", { dir, name, uses: waiting });
    } catch (error) {
      if (error instanceof Error) fail(name, copy.refused(error.message));
    }
  };

  const pass = async () => {
    let listed;

    try {
      listed = await app.rpc("extension.capabilities", null);
    } catch {
      return;
    }

    for (const { dir, name, waiting } of listed) {
      const key = setKey(project.path, dir, name, waiting);

      if (stopped || waiting.length === 0 || handled.has(key) || cancelled.has(key)) continue;
      handled.add(key);
      await ask(dir, name, waiting, key);
    }
  };

  const refresh = async () => {
    wanted = true;

    if (running) return;
    running = true;

    while (wanted && !stopped) {
      wanted = false;
      await pass();
    }

    running = false;
  };

  void refresh();
  const stop = events.subscribe(event => { if (event.name === "action.userChanged" || event.name === "extension.problem") void refresh(); });

  return () => { stopped = true; stop(); };
};
