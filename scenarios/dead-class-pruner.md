# Dead-class pruner keeps assembled class names

Module: `apps/desktop/src/testing/deadClasses.ts` and the App's CSS. Ids: Z9444a.

**Z9444a the production build ships a rule whose class a source assembles from parts, and owns no dead class.** Given the production build's dead-class pruner (R9119a) and an App source that spells a class as a template literal with an interpolation before a literal suffix, such as `` `${stem}-content` ``, when the stylesheet is pruned, then:

- **Suffix kept (test).** A rule for an owned class whose name ends in the literal text that follows an interpolation in some source (`.rail-fold-content` against `` `${stem}-content` ``) survives pruning, as one whose name starts with the literal text before an interpolation already does. Asserted by `z9444a_a_class_built_from_an_interpolated_prefix_survives` in `apps/desktop/src/testing/r9119a_dead_classes.test.ts`, which fails on `main`.
- **Still prunes (test).** A rule for an owned class that no source spells whole, nor matches by a template prefix or suffix, is still dropped. Asserted by `z9444a_an_unspelled_class_is_still_dropped` in the same file.
- **No owned dead class (test).** After the change, the pruner drops no rule for an owned prefix (`rail`, `shelf`, `todo`, `row`, `folded`, `storage`, `note`, `triage`, `pad`, `ink`, `app`, `bubble`, `drawer`) from the source stylesheets: the 13 owned classes it drops on `main` are deleted from their CSS. Asserted by `z9444a_no_owned_class_is_dead` in the same file, which scans the source stylesheets.
- **Cost (policy).** The added scan keeps the file's tests under 2 s on CI.

Checks already on main:

1. `apps/desktop/src/testing/deadClasses.ts`, `live`: judges a class live by a whole spelling or a template prefix.
2. `apps/desktop/src/testing/r9119a_dead_classes.test.ts`: the pruner's existing tests.

This is build tooling and CSS deletion of unreachable rules; it changes no product path governed by a Principles gate.
