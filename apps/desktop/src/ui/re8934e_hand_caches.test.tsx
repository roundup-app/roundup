import { cleanup, render, waitFor } from "@solidjs/testing-library";
import { createRoot, createSignal, flush } from "solid-js";
import { afterEach, describe, expect, it } from "vitest";
import { agent } from "../testing/nodes";
import { mountRail } from "../rail/railFixture";
import { createForkTicks, type ForkRow } from "../fork/forkTicks";
import { markRenamed, RenameMark } from "./RenameShell";

afterEach(cleanup);

const row = (id: string, children: ForkRow[] = []): ForkRow => ({ id, name: id, kind: "project", path: id, children });

describe("RenameShell", () => {
  it("re8934e_a_removed_key_leaves_no_cache_entry", async () => {
    const first = render(() => <RenameMark object="gone" />);
    markRenamed("gone");
    await waitFor(() => expect(document.querySelector("[data-renamed]")).not.toBeNull());
    await new Promise(resolve => setTimeout(resolve, 10));
    first.unmount();

    render(() => <RenameMark object="gone" />);
    await new Promise(resolve => setTimeout(resolve, 10));
    expect(document.querySelector("[data-renamed]")).toBeNull();
  });
});

describe("forkTicks", () => {
  it("re8934e_a_removed_key_leaves_no_cache_entry (fork)", () => {
    const [rows, setRows] = createSignal([row("a"), row("b")]);
    const ticks = createRoot(() => createForkTicks(rows));

    setRows([row("a")]);
    flush();
    expect(ticks.picks().map(pick => pick.key)).toEqual(["a"]);
    setRows([row("a"), row("b")]);
    flush();
    expect(ticks.state("b")).toBe(false);
  });
});

describe("rail unconfirmed", () => {
  it("re8934e_a_removed_key_leaves_no_cache_entry (rail)", async () => {
    const mounted = await mountRail([agent("a", "idle", "ready", { name: "Old" })]);
    const rail = mounted.connected.rail;

    rail.keepAsked("a", { kind: "rename", asked: "New", base: "Old" });
    flush();
    expect(rail.pendingOf("a")).not.toBeNull();
    mounted.app.handlers["rail.tree"] = () => [];
    mounted.app.emit({ name: "rail.changed", actor: { kind: "user", id: "user", parent: null } });
    await rail.settled();
    expect(rail.pendingOf("a")).toBeNull();
  });
});

describe("rail renaming", () => {
  it("re8934e_a_removed_key_leaves_no_cache_entry (rename)", async () => {
    const mounted = await mountRail([agent("a", "idle", "ready", { name: "Old" })]);
    const rail = mounted.connected.rail;
    mounted.app.handlers["rail.rename"] = ({ name }) => agent("a", "idle", "ready", { name });

    await rail.rename("a", "First");
    await rail.rename("a", "Second");
    flush();
    expect(rail.pendingOf("a")).toBeNull();
  });
});
