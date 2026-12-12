import { describe, expect, expectTypeOf, it } from "vitest";
import type { Pad } from "@contracts/pad/Pad";
import type { Todo } from "@contracts/todo/Todo";
import type { TodoRow } from "@contracts/todo/TodoRow";
import type { PadRow } from "@contracts/pad/PadRow";
import type { PadList } from "../pads/padList";
import { USER } from "../pads/owner";
import { padHandlers, todoHandlers } from "../testing/stores";
import type { TodosState } from "./state";

const todoOf = (body: string): Todo => ({ id: 1, title: "t", body, done: false, revision: 1, blockers: [], blocked: false, created_at: 0, updated_at: 0, creator: USER, home: null, owner: null, refs: [], priority: null, pr: null });

const padOf = (text: string): Pad => ({ incarnation: "i", name: "p", text, updated_at: 0, revision: 1, home: null, visibility: "shown", creator: USER });

describe("re8934b a list carries titles and flags, never text", () => {
  it("re8934b_every_list_caller_reads_no_text", async () => {
    expectTypeOf<keyof TodoRow>().not.toEqualTypeOf<never>();
    expectTypeOf<"body">().not.toExtend<keyof TodoRow>();
    expectTypeOf<"text">().not.toExtend<keyof PadRow>();
    expectTypeOf<ReturnType<TodosState["all"]>[number]>().toEqualTypeOf<TodoRow>();
    expectTypeOf<ReturnType<PadList["pads"]>[number]>().toEqualTypeOf<PadRow>();

    const sizes: [number, number][] = [];

    for (const length of [1_000, 1_000_000]) {
      const body = "x".repeat(length);
      const todoList = todoHandlers({ todos: [todoOf(body)] }, () => {})["todo.list"];
      const padList = padHandlers({ pads: [padOf(body)], history: [] }, () => {})["pad.list"];

      if (!todoList || !padList) throw new Error("list handlers missing");

      const todos = await todoList(null);
      const pads = await padList(null);

      // SAFETY: both lists answer an array of row objects.
      for (const row of [...(todos as object[]), ...(pads as object[])]) {
        expect(Object.keys(row)).not.toContain("body");
        expect(Object.keys(row)).not.toContain("text");
      }

      sizes.push([JSON.stringify(todos).length, JSON.stringify(pads).length]);
    }

    const [small, large] = sizes;

    if (!small || !large) throw new Error("sizes missing");

    for (const kind of [0, 1] as const) expect(Math.abs(large[kind] - small[kind]) / small[kind]).toBeLessThan(0.01);
  });
});
