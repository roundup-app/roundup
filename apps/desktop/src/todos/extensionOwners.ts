import { createMemo } from "solid-js";
import type { Actor } from "@contracts/Actor";
import type { ConnectedProject } from "../state/connectedProject";
import type { Owner } from "../shelf/scope";
import { createReply } from "../state/read";
import { dirOf } from "../state/panels";

export type ExtensionOwner = Owner & { place: "mac" | "ci" };

const RUNS_ON = "runsOn";

const CI_VALUE = "GitHub CI";

/** HU6: each Extension on the Rail that holds `todos.own` and is turned on in this Project, as an owner the pickers offer. */
export const createExtensionOwners = (connected: Pick<ConnectedProject, "app" | "rail">) => {
  const listed = createReply(() => connected.rail.nodes.filter(node => node.kind === "extension").map(node => node.id).join("\n"), async () => {
    const capabilities = await connected.app.rpc("extension.capabilities", null);
    const owning = capabilities.filter(each => each.granted.includes("todos.own"));
    const settings = await Promise.all(owning.map(each => connected.app.rpc("extension.settings", { dir: each.dir })));

    return owning.flatMap((each, at) => {
      const read = settings[at];

      return read?.on ? [{ dir: each.dir, place: read.settings.find(setting => setting.name === RUNS_ON)?.value === CI_VALUE ? "ci" as const : "mac" as const }] : [];
    });
  });

  return createMemo((): ExtensionOwner[] => (listed.reply() ?? []).flatMap(each => {
    const node = connected.rail.nodes.find(candidate => candidate.kind === "extension" && dirOf(candidate.id) === each.dir);
    const actor: Actor = { kind: "ext", id: `ext:${each.dir}`, parent: null };

    return node ? [{ id: actor.id, name: node.name, actor, place: each.place }] : [];
  }));
};
