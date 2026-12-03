import { fireEvent, screen, waitFor, within } from "@solidjs/testing-library";
import type { ConnectedProject } from "../state/connectedProject";
import type { FileComparison } from "@contracts/agent/FileComparison";
import { captureActions } from "../keys/registry";
import { copy } from "./copy";
import { refuseUngroupedRead } from "../testing/fakeApp";
import { mountControl } from "./harness";

export const COMPARISON: FileComparison = { base: "base-commit", oldPath: "src/a.ts", newPath: "src/a.ts", status: "modified", old: { kind: "text", revision: "old-revision", text: "before\nsecond old\n" }, new: { kind: "text", revision: "new-revision", text: "after\nsecond new\n" } };

/** The notes batch of the open panel: the Toast region's own list is not it. */
export const noteList = () => screen.queryByRole("list", { name: copy.notes });

/** The leader chord `C`: opens the Changes view for the selected Agent. */
export const openChanges = async () => {
  const action = await waitFor(() => {
    const found = captureActions(document.body).find(each => each.value === "action:leader:C");

    if (!found) throw new Error("leader.changes is not available");

    return found;
  });

  action.run();
  await screen.findByRole("region", { name: copy.changes });
  await new Promise(resolve => setTimeout(resolve));
};

/** U8010: the view lands on the first item, so a test that reads the Overview chooses it by the key `h`, as a user does. */
export const openOverview = async () => {
  const view = await screen.findByRole("region", { name: copy.changes });

  if (!view.contains(document.activeElement)) view.focus();
  fireEvent.keyDown(view, { key: "h" });
  await screen.findByRole("region", { name: copy.overview });
};

/** The Changes lists a user sees: another Project's view stays mounted, out of the accessibility tree. */
const visibleTrees = () => [...document.querySelectorAll<HTMLElement>(".changes-tree")].filter(tree => tree.closest('[aria-hidden="true"], [inert]') === null);

/** U7678a: the list chooses a row the way Space does on the focused one: a module or file row opens its scroll, a noise row opens nothing, and no module folds. */
export const take = (row: HTMLElement) => {
  row.focus();
  fireEvent.keyDown(row, { key: " " });
};

/** U7679c: the view opens on the Overview and reads no file, so a test that reads the first module chooses its row, as a user does. */
export const openFirstModule = async () => take(await waitFor(() => {
  const row = visibleTrees().at(-1)?.querySelector<HTMLElement>('[data-row="module"]');

  if (!row) throw new Error("No module row");

  return row;
}));

/** The list's file row for `path` in the newest Changes view: its module unfolds first, by Right, which chooses nothing. */
export const treeRow = async (path: string): Promise<HTMLElement> => waitFor(() => {
  const list = visibleTrees().at(-1);

  for (const folded of list?.querySelectorAll<HTMLElement>('[data-row="module"][aria-expanded="false"]') ?? []) fireEvent.keyDown(folded, { key: "ArrowRight" });
  const row = [...list?.querySelectorAll<HTMLElement>('[data-row="file"]') ?? []].find(each => each.dataset.path === path);

  if (!row) throw new Error(`No list row for ${path}`);

  return row;
});

let shown = "";

/** The diff the user sees: another Project's view stays mounted, out of the accessibility tree; of a module's files, the one last opened. */
const shownDiff = () => {
  const regions = screen.getAllByRole("region", { name: copy.diff });
  const region = regions.find(each => each.closest<HTMLElement>(".module-file")?.dataset.path === shown) ?? regions[0];

  return region?.querySelector<HTMLElement>(".diff-content") ?? null;
};

export const waitDiff = () => waitFor(() => { if (!shownDiff()) throw new Error("No diff yet"); });

/** Reads one file's diff in the open Changes view: the view opens on the Overview (U7679c), so a file is chosen by its row in its module. */
export const openFile = async (path = "src/a.ts") => {
  const row = await treeRow(path);

  shown = path;
  take(row);
  // The path names the item's first row (one file) or the file's own header (two or more); the file's diff is drawn once its section holds content.
  await waitFor(() => { if (!shownDiff() || screen.getAllByText(path, { selector: ".diff-path" }).length === 0) throw new Error(`${path} is not drawn`); });
  // The module that was open stays until this one's first screen has painted (U7674e): the view is one scroll only after it leaves.
  await waitFor(() => { if (document.querySelector('.module-slot[data-pending="true"]')) throw new Error(`${path}'s module is still painting`); });
  // Another Project's view stays mounted until its tab settles: the diff is the one the user sees once this one is reachable.
  await waitDiff();
  // Restored drafts read after a tick (rc.21 reads lag writes): a note form opened at once would miss them.
  await new Promise(resolve => setTimeout(resolve, 50));
};

export const openDiff = async (project = "/p", drafts?: ConnectedProject["drafts"], changed?: Parameters<typeof mountControl>[0]) => {
  const mounted = await mountControl(changed, project, drafts);
  mounted.app.handlers["agent.compareFile"] = params => {
    refuseUngroupedRead(mounted.app, params);

    return { ...COMPARISON, oldPath: params.path, newPath: params.path };
  };

  await openChanges();
  await openFile();

  return mounted;
};

/** U7676b: N on the focused diff starts a note; keys follow focus, and a hidden Project's view can still hold it. */
export const startNote = () => {
  const diff = shownDiff()!;

  diff.focus();
  fireEvent.keyDown(diff, { key: "n" });
};

/** The pane's read lands after its element (U7678d reads a module's first file at mount): N waits for it, as a user's key does. */
export const beginNote = () => waitFor(() => { if (!screen.queryByRole("form", { name: "Line note" })) startNote(); screen.getByRole("form", { name: "Line note" }); });

/** A saved note's form closes after its write: the next N waits for that, as a user's next key does. */
export const nextNote = async () => {
  await waitFor(() => { if (screen.queryByRole("form", { name: "Line note" })) throw new Error("The saved note's form is still open"); });
  await beginNote();
};

/** U7676d: the bar's count opens the batch list. */
export const openBatch = async () => {
  const count = await within(await screen.findByRole("region", { name: copy.notesRegion })).findByRole("button", { name: /^\d+ notes?$/ });

  if (!noteList()) {
    fireEvent.click(count);
    await screen.findByRole("list", { name: copy.notes });
  }
};

/** U7677d: Esc leaves the open note: its footer says "Esc Cancel" and it has no Close button. */
export const leaveNote = () => fireEvent.keyDown(within(screen.getByRole("form", { name: copy.lineNote })).getByLabelText(copy.note), { key: "Escape" });

export const saveNote = async (text: string) => {
  // The pane's read lands after its element: N waits for it, as a user's key does.
  await waitFor(() => { if (!screen.queryByRole("form", { name: "Line note" })) startNote(); screen.getByRole("form", { name: "Line note" }); });
  const form = within(screen.getByRole("form", { name: "Line note" }));
  fireEvent.input(form.getByLabelText("Note"), { target: { value: text } });
  fireEvent.click(form.getByRole("button", { name: "Save" }));
  await openBatch();
  await waitFor(() => { if (screen.queryByRole("textbox", { name: "Note" })) throw new Error("Note persistence is pending"); });
};
