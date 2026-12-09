import { cleanup } from "@solidjs/testing-library";
import { afterEach, describe, expect, it } from "vitest";
import { openLists, todoRow } from "../testing/rowPatchRig";

afterEach(cleanup);

describe("re8934a a push reads one row, never the list (Todos)", () => {
  it("re8934a_a_todo_push_reads_one_row", async () => {
    const rig = await openLists([], [todoRow(1), todoRow(2), todoRow(3)]);
    const lists = rig.count("todo.list");
    const ids = () => rig.todos.all().map(todo => [todo.id, todo.title]);

    const renamed = todoRow(2, { title: "renamed", body: "text" });

    rig.todoStore.todos = rig.todoStore.todos.map(todo => todo.id === 2 ? renamed : todo);
    rig.push({ name: "todo.updated", data: renamed });
    rig.push({ name: "todo.updated", data: renamed });
    await expect.poll(ids).toEqual([[1, "todo 1"], [2, "renamed"], [3, "todo 3"]]);

    expect(rig.count("todo.get")).toBe(1);
    expect(Object.keys(rig.todos.all()[1] ?? {})).not.toContain("body");

    const made = todoRow(4);

    rig.todoStore.todos = [...rig.todoStore.todos, made];
    rig.push({ name: "todo.created", data: made });
    await expect.poll(() => rig.todos.all().map(todo => todo.id)).toEqual([1, 2, 3, 4]);

    rig.todoStore.todos = rig.todoStore.todos.filter(todo => todo.id !== 1);
    rig.push({ name: "todo.deleted", data: { id: 1 } });
    await expect.poll(() => rig.todos.all().map(todo => todo.id)).toEqual([2, 3, 4]);

    expect(rig.count("todo.get")).toBe(2);
    expect(rig.count("todo.list")).toBe(lists);
  });
});
