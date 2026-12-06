import { cleanup, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, describe, expect, it } from "vitest";
import { RpcError } from "../app/seam";
import { agent } from "../testing/nodes";
import { mountRail } from "./railFixture";
import { railCommand } from "./railCommands";
import { copy } from "./copy";

afterEach(cleanup);

const start = (app: Awaited<ReturnType<typeof mountRail>>["app"]) => ({ label: copy.newAgent, call: () => app.rpc("agent.spawn", { cwd: "/p", prompt: null, parent: null, model: null, effort: null }) });

describe("CR8733a", () => {
  it("cr8733a_a_successful_start_clears_the_registry_failure_line", async () => {
    const { app, rail } = await mountRail([]);
    let saves = false;
    app.handlers["agent.spawn"] = () => {
      if (!saves) throw new RpcError(-32603, "registry_unsaved: cannot save");

      return agent("n", "idle", "x");
    };

    await railCommand(rail, start(app));
    await waitFor(() => expect(screen.getByRole("button", { name: copy.restartCore })).toBeTruthy());
    saves = true;
    await railCommand(rail, start(app));
    await waitFor(() => expect(screen.queryByRole("button", { name: copy.restartCore })).toBeNull());
    expect(rail.commandFailure.message()).toBeNull();
  });

  it("cr8733a_another_failure_stays_after_a_start", async () => {
    const { app, rail } = await mountRail([agent("a", "idle", "x")]);
    app.handlers["agent.spawn"] = () => agent("n", "idle", "x");
    rail.commandFailure.show("Rename: nope", "a", "rail");

    await railCommand(rail, start(app));
    expect(rail.commandFailure.message()).toBe("Rename: nope");
  });
});
