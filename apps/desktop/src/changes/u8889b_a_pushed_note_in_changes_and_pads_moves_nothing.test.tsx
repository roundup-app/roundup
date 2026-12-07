import { cleanup, fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { copy } from "./copy";
import { RemoteChip } from "./RemoteChip";
import { calls, drawn, file, multi, open, setUpView, absent } from "./viewHarness";

setUpView();

afterEach(cleanup);

const flowNotes = () => document.querySelectorAll(".mounted-line[role=status], .changes-remote [role=status]:not(.state-mark)");

it("u8889b_a_pushed_note_in_changes_and_pads_moves_nothing: the file changed on disk is one toast whose Reload reloads", async () => {
  let blob = "one";
  const { app, connected } = await open(() => ({ files: [{ ...file("a.ts"), blob }] }), path => multi(path, blob));

  await drawn();
  blob = "two";
  await connected.owned.refresh("a");
  const toast = (await screen.findByText(copy.updatedFile("a"))).closest(".app-toasts");

  expect(toast).not.toBeNull();
  expect(document.querySelector(".diff-reader")?.textContent).not.toContain(copy.updatedFile("a"));
  expect(calls(app, "agent.compareFile")).toBe(1);
  fireEvent.click(screen.getByRole("button", { name: copy.reload }));
  await waitFor(() => expect(calls(app, "agent.compareFile")).toBe(2));
  absent(() => screen.queryByText(copy.updatedFile("a")));
});

it("u8889b_a_pushed_note_in_changes_and_pads_moves_nothing: the remote chip states are marks", () => {
  for (const chip of [{ kind: "moved" }, { kind: "fetching" }, { kind: "failed", cause: "no route" }, { kind: "fetched", commits: 2 }] as const) {
    const view = render(() => <RemoteChip chip={chip} fetch={() => {}} retry={() => {}} />);
    const mark = view.container.querySelector(".state-mark");

    expect(mark?.getAttribute("aria-label")).toBeTruthy();
    expect(mark?.textContent).toBe("");
    expect(view.container.querySelector(".changes-remote-words")).toBeNull();
    expect(flowNotes()).toHaveLength(0);
    view.unmount();
  }
});
