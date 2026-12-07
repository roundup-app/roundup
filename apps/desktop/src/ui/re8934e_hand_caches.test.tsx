import { cleanup, render, waitFor } from "@solidjs/testing-library";
import { createRoot, createSignal, flush } from "solid-js";
import { afterEach, describe, expect, it } from "vitest";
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
