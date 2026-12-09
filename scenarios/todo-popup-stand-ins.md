# Todo: a closed-popup stand-in is replaced by the real trigger with the same name (R9366a)

Acceptance for #9366; module: `apps/desktop`. Journey stage: Enter. R9119b's one-frame deferral of the Todo Header and Meta popups shows a stand-in of the same box first; this pins that the swap changes no accessible name. This adds no contract, App seam command or Token.

## Checks on main

1. The deferral: `apps/desktop/src/ui/AfterFirstFrame.tsx`, `AfterFirstFrame`; its users `apps/desktop/src/todos/TodoHeader.tsx` and `apps/desktop/src/todos/TodoMeta.tsx`.
2. The deferral's scenario: `scenarios/perf-first-open.md`, R9119b.

**R9366a each stand-in's accessible name equals its real trigger's.** Given an open Todo whose Header and Meta have mounted their stand-ins, when the first frame passes and the real more-actions Menu, priority Menu and both BlockerMenu triggers mount, then each real trigger exposes the same accessible name its stand-in held, and no stand-in remains. Test: `r9366a_each_stand_in_is_replaced_by_a_trigger_of_the_same_name` in `apps/desktop/src/todos/`.

Policy: layout and looks of the stand-in are the design critic's, never a test (AGENTS.md rule 10). Validation: `loop/rules.sh vocab` and `loop/rules.sh scenario-ids` exit 0.
