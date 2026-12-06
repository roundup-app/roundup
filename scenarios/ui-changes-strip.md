# UI: the Changes view shows code, notes and nothing else per file (U8702a–U8702c)

Module: `apps/desktop/src/changes/`, the fake App. Work order: [#8702](https://github.com/roundup-app/roundup/issues/8702). Owner: "I hate this in change view I think we should remove it", "added files should be fully green". No Daemon method, Message or contract change (#8703 removes the Daemon side).

**U8702a a file has no row above its diff.** Given the open view and an item of one or of several files, then no `.diff-path`, `.diff-header` or New/Deleted word draws above a diff. Asserted in `u8702_no_file_has_a_path_row_of_its_own`.

**U8702b a new file draws fully green.** A New file draws the added-line ground and the `+` sign; a Deleted file stays plain. Asserted in `u8702_a_new_file_draws_fully_green_and_a_deleted_file_plain`.

**U8702c the stripped parts are gone.** The view has no Readback, Flows tab, Explain, Find defects or moved-code mark, and stored file and flow notes are dropped on load. Asserted in `u7691_group_notes.test.tsx` and `u7679a_the_switch_names_the_four_lenses_in_order_and_choosing_one_changes_the_list`.
