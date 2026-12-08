import type { ConnectedProject } from "../state/connectedProject";
import { isProvisional } from "../state/rail";
import { doorStatus, doorTerminalId } from "../state/doorNode";

/** U7158: what a stray key reads off the centre. `data-starting` while the selection is a drawn Row the Daemon does not hold yet; `data-live` while a Terminal runs for the selection; `data-waiting` while that Agent needs the user and the owner has not marked it done. */
export const centreState = (connected: ConnectedProject, node: Parameters<typeof doorStatus>[0]) => {
  const live = !!node && doorTerminalId(node) !== null && connected.rail.exitOf(node) === null && connected.daemonExit() === null;

  return {
    "data-starting": node && isProvisional(node) ? "" : undefined,
    "data-live": live ? "" : undefined,
    "data-waiting": live && doorStatus(node)?.kind === "needs-you" && !(node && connected.rail.dismissed(node)) ? "" : undefined,
  };
};
