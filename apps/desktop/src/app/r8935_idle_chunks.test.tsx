import { cleanup, render } from "@solidjs/testing-library";
import { For, Loading } from "solid-js";
import { afterEach, expect, it } from "vitest";
import { chunkKeys, lazyOnIdle, loadChunksOnIdle } from "./idleChunks";

afterEach(cleanup);

const surface = (key: string, imports: Record<string, number>) => lazyOnIdle(key, async () => {
  imports[key] = (imports[key] ?? 0) + 1;

  return () => <p>{key} content</p>;
});

it("r8935b_pad_todo_and_changes_chunks_load_after_first_paint_on_idle", async () => {
  const imports: Record<string, number> = {};
  const keys = ["r8935b.pad", "r8935b.todo", "r8935b.changes"];
  const surfaces = keys.map(key => surface(key, imports));
  let idle: () => void = () => {};

  loadChunksOnIdle(run => { idle = run; });
  expect(imports).toEqual({});
  idle();
  await Promise.resolve();
  await Promise.resolve();
  expect(imports).toEqual({ "r8935b.pad": 1, "r8935b.todo": 1, "r8935b.changes": 1 });

  render(() => <>{<For each={surfaces}>{Each => <Each />}</For>}</>);
  loadChunksOnIdle(run => run());
  expect(imports).toEqual({ "r8935b.pad": 1, "r8935b.todo": 1, "r8935b.changes": 1 });
});

it("r8935c_the_first_open_of_a_pad_todo_or_changes_shows_no_loading_frame", async () => {
  const imports: Record<string, number> = {};
  const keys = ["r8935c.pad", "r8935c.todo", "r8935c.changes"];
  const surfaces = keys.map(key => surface(key, imports));

  loadChunksOnIdle(run => run());
  await Promise.resolve();
  await Promise.resolve();

  const view = render(() => <Loading fallback={<p role="status">Loading</p>}>{<For each={surfaces}>{Each => <Each />}</For>}</Loading>);

  expect(view.queryByRole("status")).toBeNull();

  for (const key of keys) expect(view.getByText(`${key} content`)).toBeTruthy();
});

it("r8935b_the_app_registers_the_pad_todo_and_changes_chunks", async () => {
  await import("../App");
  await import("../changes/ChangesView");
  expect(chunkKeys()).toEqual(expect.arrayContaining(["pad.host", "todo.host", "todo.list", "changes.reader"]));
});
