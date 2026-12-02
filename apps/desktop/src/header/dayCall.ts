import type { ConnectedProject } from "../state/connectedProject";
import { railCommand } from "../rail/railCommands";
import { copy } from "./copy";

/** PU10: the Project tab's Call it a day or Pick up, sent for the whole Project; a failure shows on that Project's Rail. */
export const dayCall = (open: ConnectedProject | undefined, call: "callItADay" | "pickUp") => {
  if (!open) return;

  const label = copy[call];

  return call === "callItADay"
    ? railCommand(open.rail, { label, terminals: true, call: () => open.app.rpc("agent.callItADay", { scope: "project" }) })
    : railCommand(open.rail, { label, terminals: true, call: () => open.app.rpc("agent.pickUp", { id: null, scope: "project" }) });
};
