# A cross-Project Todo call leaves a `wrote` Touch by the calling Agent (X9527a)

Module: `crates/rupd`. Ids: X9527a. Work order: [#9527](https://github.com/saadshahd/roundup/issues/9527). Refines X9480a (`scenarios/cross-project-todo.md`), whose test asserts no row and no Worktree and does not name the Touch. Blocked by #9480, which implements the relay; the test lands with or after it.

## Checks on main

1. `scenarios/cross-project-todo.md`, X9480a: a cross-Project `todo.update` or `todo.assign` carries a `wrote` Touch by the source Agent's Actor.
2. `scenarios/todos.md`, T7 and T17: the methods change a Todo's title and body, and its owner.

## Behavioral acceptance

**X9527a A cross-Project Todo call is a `wrote` Touch by the calling Agent.** Given Projects A and B open, A's Agent `builder` and a Todo in B, when the Agent calls `project.todoUpdate` or `project.todoAssign` on B's Todo through A, then B records a `wrote` Touch on `project:{path}` (B's path) by `builder`'s Actor, and no other Touch. Test: `x9527a_a_cross_project_todo_call_records_a_wrote_touch` in `crates/rupd` (table over `project.todoUpdate` and `project.todoAssign`; read B's Touches after the relay X9480a specifies).
