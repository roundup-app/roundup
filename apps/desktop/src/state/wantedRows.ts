import { captureFocus } from "../keys/focus";
import type { RailNode } from "@contracts/agent/RailNode";

/** U7916: the rows the user added whose ids `rail.tree` has not shown yet. A row is selected once the tree holds it, unless the user picked another row after the add began (`picks` counts picks). */
export const createWantedRows = (tree: () => readonly RailNode[], allPicks: () => number, select: (id: string | null, focus: ReturnType<typeof captureFocus>) => void, selected: () => string | null) => {
  /** Picks the drawn Rows made themselves; they are never the user's. */
  let own = 0;
  const picks = () => allPicks() - own;
  let wanted: { id: string; since: number; focus: ReturnType<typeof captureFocus> }[] = [];

  const settle = (shown: readonly RailNode[] = tree()) => {
    const ready = wanted.filter(row => shown.some(node => node.id === row.id));

    if (ready.length === 0) return;
    wanted = wanted.filter(row => !ready.includes(row));

    for (const row of ready) if (picks() === row.since) select(row.id, row.focus);
  };

  /** Called when the user starts an add; the function it returns takes the new row's id from the reply. */
  const adding = () => {
    const since = picks();
    const focus = captureFocus(true);

    return (id: string) => {
      wanted.push({ id, since, focus });
      settle();
    };
  };

  /** Where each drawn Row's selection went when its change ended. */
  const ends = new Map<string | null, string | null>();

  /** U6000f: a click that starts an Agent selects its drawn Row, so the center view shows its start at once. When its change ends, the selection moves to the Daemon's Row in that step, or returns to the Row selected before; a Row the user picked meanwhile stays selected. A launch's terminal preparation survives the drawn Row's selection (`Pane`). */
  const drawn = (selecting: boolean, kind: RailNode["kind"], parent: string | null, id: string, draw: (id: string) => () => void) => {
    if (!selecting) return draw(id);
    const known = new Set(tree().map(node => node.id));
    const focus = captureFocus(true);
    const before = selected();
    const lift = draw(id);

    own++;
    select(id, focus);

    return () => {
      lift();

      if (selected() !== id) return;
      const landed = tree().find(node => !known.has(node.id) && node.kind === kind && node.parent === parent);
      const next = landed?.id ?? (ends.has(before) ? ends.get(before) ?? null : before);

      ends.set(id, next);
      own++;
      select(next, focus);
    };
  };

  return { settle, adding, drawn };
};
