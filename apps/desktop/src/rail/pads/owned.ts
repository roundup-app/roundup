import type { Actor } from "@contracts/Actor";
import type { TodoRow } from "@contracts/todo/TodoRow";

/** The Todos `agent` created, in the Daemon's order (T10). */
export const todosCreatedBy = (todos: readonly TodoRow[], agent: Actor["id"]): TodoRow[] =>
  todos.filter((todo) => todo.creator.kind === "agent" && todo.creator.id === agent);
