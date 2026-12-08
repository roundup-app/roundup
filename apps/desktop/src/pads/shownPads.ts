import type { Accessor } from "solid-js";
import type { PadRow } from "@contracts/pad/PadRow";
import type { PadList } from "./padList";
import type { ConnectedProject } from "../state/connectedProject";
import type { OwnerGroup } from "../shelf/scope";
import { railOrder } from "../state/railTopology";

/** U2744a: the per-Project reader is the membership boundary, independent of Rail selection. */
export const shownPads = (_connected: ConnectedProject, list: PadList): Accessor<readonly PadRow[]> => list.pads;

/** Pads are grouped only by their recorded Home. */
export const padGroups = (connected: ConnectedProject, pads: readonly PadRow[]): OwnerGroup<PadRow>[] => {
  const groups: OwnerGroup<PadRow>[] = railOrder(connected.rail.nodes).filter(node => node.kind === "workstream").map(node => ({
    id: node.id, name: node.name, actor: null, items: [], children: [],
  }));

  const root: OwnerGroup<PadRow> = { id: "unassigned", name: connected.project.name, actor: null, items: [] };
  groups.push(root);

  for (const pad of pads) (groups.find(group => group.id === pad.home) ?? root).items.push(pad);

  return groups;
};
