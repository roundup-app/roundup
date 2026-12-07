import { forgetScrollback, retainScrollback } from "./scrollback";
import { copy as appCopy } from "./copy";
import type { Emulator } from "./emulator";
import type { Stream } from "./stream";

type Releasable = {
  retain: { clear: () => void };
  incarnation: string | undefined;
  emulator: Emulator;
  stream: Stream | null;
  complete: boolean;
  host: HTMLElement | null;
};

/** U8892a: a hidden Terminal's emulator is disposed after this long unshown. */
export const HIDDEN_RELEASE_MS = 30_000;

/** Keeps a Terminal's screen for its next show, and lets go of its output subscription. */
export const createRelease = ({ project, shownTo, exited, disposed, holders, reconcile }: { project: { path: string }; shownTo: Map<string, number>; exited: (id: string) => boolean; disposed: () => boolean; holders: Map<string, Releasable & { releaseTimer: ReturnType<typeof setTimeout> | null; stopClipboard: (() => void) | null }>; reconcile: () => void }) => {
  const retain = (id: string, holder: Releasable, after: number): void => {
    if (!holder.incarnation || !holder.emulator.serialize) return;

    if (exited(id)) {
      forgetScrollback(project.path, holder.incarnation);

      return;
    }

    const { incarnation } = holder;

    holder.emulator.write(new Uint8Array(), () => {
      if (disposed()) return;
      const output = holder.emulator.serialize?.();

      if (output) retainScrollback(project.path, incarnation, { ...output, after },
        cause => console.warn(appCopy.terminalOutputNotKept(cause)));
    });
  };

  const release = async (id: string, holder: Releasable): Promise<void> => {
    const stream = holder.stream;

    if (!stream) return;

    if (stream.phase.kind === "placed" && stream.after !== null) {
      shownTo.set(id, stream.after);

      if (holder.complete) retain(id, holder, stream.after);
    }

    holder.retain.clear();

    const phase = stream.phase;

    stream.phase = { kind: "released" };
    stream.queue = [];
    holder.stream = null;

    try {
      await (phase.kind === "placed" ? phase.subscription.release() : undefined);
    } catch (thrown) {
      if (!(thrown instanceof Error)) throw thrown;

      if (!disposed()) console.warn(appCopy.terminalOutputNotWatched(thrown.message));
    }
  };


  /** U8892: drops a Terminal's emulator and holder; a later `show` restores it from its scrollback and the Daemon's Output. */
  const discard = (id: string, forget: boolean): void => {
    const holder = holders.get(id);

    if (!holder) return;

    if (holder.releaseTimer) clearTimeout(holder.releaseTimer);

    holders.delete(id);
    void release(id, holder).then(reconcile);
    holder.stopClipboard?.();
    holder.retain.clear();
    holder.emulator.dispose();

    if (forget) {
      shownTo.delete(id);

      if (holder.incarnation) forgetScrollback(project.path, holder.incarnation);
    }
  };

  const scheduleRelease = (id: string, holder: Releasable & { releaseTimer: ReturnType<typeof setTimeout> | null }): void => {
    if (holder.releaseTimer) clearTimeout(holder.releaseTimer);

    holder.releaseTimer = setTimeout(() => { if (holders.get(id) === holder && !holder.host) discard(id, false); }, HIDDEN_RELEASE_MS);
  };

  return { retain, release, discard, scheduleRelease };
};
