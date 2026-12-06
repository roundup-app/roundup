import { createSignal, untrack } from "solid-js";
import * as v from "valibot";
import type { ChangedFile } from "@contracts/agent/ChangedFile";
import { storageOpened, storageSchema, storedValue } from "../state/storage";

/** CVF1b: each Agent's folded files, by path, with the `blob` each had when it was folded. */
const schema = storageSchema("roundup:changes-folds", v.record(v.string(), v.record(v.string(), v.nullable(v.string()))));

type Folds = v.InferOutput<typeof schema>;

const storage = storedValue("roundup:changes-folds", schema);

// A reopened store is the truth again; what this App wrote is read back from it.
const [written, setWritten] = createSignal<Folds | null>(() => {
  storageOpened();

  return null;
});

let pending = 0;

const all = (): Folds => {
  storageOpened();

  return written() ?? storage.read() ?? {};
};

const save = (next: Folds): void => {
  setWritten(next);
  pending += 1;
  void storage.write(next).then(failure => {
    pending -= 1;

    // The stored record is the truth once every write has landed; a refused write keeps what the user made.
    if (pending === 0 && failure === null) setWritten(null);
  });
};

/** CVF1b, CVF1c: one Agent's folds. A file is unfolded until the user folds it; a folded file whose `blob` moved on stays folded and says so. `listed` is the Agent's listing, which a write prunes the folds to. */
export const createFolds = (agent: string, listed: () => readonly ChangedFile[]) => {
  const mine = () => all()[agent] ?? {};

  const folded = (path: string) => Object.hasOwn(mine(), path);

  /** CVF1c: a folded file whose listing holds another `blob` than the one it was folded with. */
  const changed = (file: ChangedFile) => folded(file.path) && mine()[file.path] !== file.blob;

  /** CVF1b: a click folds the file with its `blob` now, or unfolds it, which clears the dot. A write drops the folds of files the listing no longer holds (CVF1b "Gone"). */
  const toggle = (file: ChangedFile) => {
    const current = untrack(all);
    const open = untrack(listed);
    const paths = new Set(open.map(each => each.path));
    const kept = Object.fromEntries(Object.entries(current[agent] ?? {}).filter(([path]) => open.length === 0 || paths.has(path)));

    if (Object.hasOwn(kept, file.path)) delete kept[file.path]; else kept[file.path] = file.blob;

    const others = Object.fromEntries(Object.entries(current).filter(([key]) => key !== agent));

    save(Object.keys(kept).length === 0 ? others : { ...others, [agent]: kept });
  };

  return { folded, changed, toggle };
};

export type AgentFolds = ReturnType<typeof createFolds>;
