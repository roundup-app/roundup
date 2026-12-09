import type { RailNode } from "@contracts/agent/RailNode";
import { applying } from "../app/pending";
import type { AppSeam } from "../app/seam";

type Seats = {
  app: AppSeam;
  tree: () => readonly RailNode[];
  draw: (change: (tree: readonly RailNode[]) => readonly RailNode[]) => () => void;
  refresh: () => Promise<void>;
  keepAsked: (id: string, change: { kind: "rename"; asked: string; base: string }) => void;
};

/** U5172a: renames of Rows, each drawn until its reply. A Row holds at most one drawn rename, gone with its lift. */
export const createRenaming = ({ app, tree, draw, refresh, keepAsked }: Seats) => {
  const drawn = new Map<string, () => void>();

  const rename = async (id: string, name: string) => {
    const base = tree().find(node => node.id === id)?.name ?? "";
    // The newest name asked is the one drawn: it supersedes an older pending change still waiting on its reply.
    drawn.get(id)?.();
    const lift = draw(nodes => nodes.map(node => node.id === id ? { ...node, name } : node));
    drawn.set(id, lift);

    try {
      const result = await applying(() => app.rpc("rail.rename", { id, name }));

      // The read holds the Daemon's name before the pending change lifts, so the row never shows the old one between them.
      if (result.kind === "applied") await refresh();

      if (result.kind === "pending") keepAsked(id, { kind: "rename", asked: name, base });

      if (result.kind === "refused") throw result.error;
    } finally {
      lift();

      if (drawn.get(id) === lift) drawn.delete(id);
    }
  };

  return { rename, drawn: () => drawn.size };
};
