# UI: an Extension's panel and the owner's approval of its capabilities (U8069, U8071)

Module: `apps/desktop/src/extensions/` (new), the App seam's existing `app.ask` (U3512a, `scenarios/ui-modal-surfaces.md`), the surface's copy module (D15), the generated types of `extension.capabilities` and `extension.approve` (EP5, `scenarios/extension-panels.md`). Ids: U8069, U8071. Work orders: [#8069](https://github.com/roundup-app/roundup/issues/8069), [#8071](https://github.com/roundup-app/roundup/issues/8071). Part of the Extension panels chain (spec [#8049](https://github.com/roundup-app/roundup/issues/8049)). No Token change and no Daemon method or contract change.

Decided by the owner (2026-11-27):

- `panel`, `agents.place`, `agents.settings` and `asks` need the owner's approval per Extension, made with an attested click; an approval pins folder, name and capabilities (no module hash); a new capability asks again (EP5).
- The approval prompt is a native system alert under U3512a: it lists the Extension's folder, name and each asked capability in plain words. No web-drawn dialog, so no design draft is needed (the Door, 2026-11-28).

**Precedence.** A design check that reads a decision here as a defect changes how it is drawn, never the decision. When both cannot hold, `ask` (`flag:needs-user`).

**Words.** The alert's look and button order are the user's Mac observation (U3512a's native observer); Chromium proves the request content and the calls. First wording, the build run may improve it, kept in the surface's copy module (D15): `panel` "Show a panel in the middle of its own Mode"; `agents.place` "Start Agents under its Mode"; `agents.settings` "Start Agents with Claude Code settings, including a permission mode"; `asks` "Receive what you type in the Ask bar when you name its Mode".

**U8071 the App asks before an Extension is granted what waits for the owner.** Given the App's list from `extension.capabilities` (EP5: each Extension's `dir`, `name`, `asked`, `granted` and `waiting`), when the App connects, and again whenever the list shows an Extension a new `waiting` set, then for each Extension whose `waiting` is not empty it opens one native alert through `app.ask`, the next only after the last is answered. A set the owner cancelled is not asked again until the App restarts; a different set for that Extension asks again.

- **Content.** The alert's message holds the Extension's folder, its name and one line per waiting capability in the words of the copy module, and nothing else of the Extension's own text beyond folder and name. An Extension with nothing waiting opens no alert. Cancel is the alert's default button, so a held Enter never approves.
- **Allow.** Makes exactly one `extension.approve {dir, name, uses}` on the App's attested connection (EP5), carrying the folder, name and capability set the alert showed.
- **Cancel and Escape.** Call nothing and leave the Extension ungranted.
- **Failure.** When `extension.approve` fails, the App shows one line `✕ <message>` as U9 says, grants nothing and asks the next Extension as usual.
- **Not here.** No web-drawn dialog, no revoke or re-approve control, and no module hash in the alert or the approval.

Tests, in `apps/desktop/src/extensions/` with the fake App seam and fake Daemon, each named `u8071_…`: `u8071_one_waiting_extension_opens_one_ask_naming_its_folder_name_and_capabilities`, `u8071_allow_makes_one_approval_call_with_the_folder_name_and_capabilities_shown`, `u8071_cancel_and_escape_make_no_approval_call`, `u8071_two_waiting_extensions_open_two_asks_one_after_the_other`, `u8071_an_extension_with_nothing_waiting_opens_no_ask`, `u8071_a_failed_approval_shows_its_message_and_grants_nothing`, `u8071_a_cancelled_set_is_not_asked_again_until_restart_but_a_new_set_is`. Policy: Cancel as the default button, the alert's look and its button order are observed by the user on the Mac, and Chromium proves the request and the calls.

**U8069 selecting an Extension's Mode draws its panel at the centre, with the waits list.** Given an Extension granted `panel` whose Mode node is on the Rail (EP12), the current panel read (EP8) and `panel.changed`, and `wait-row` (EPC8068a), when the owner selects the node, then the centre draws the panel the read returns and redraws on each `panel.changed` for that folder. The panel is the centre of its own Mode and raises no alert, Toast, badge or count. Draft B (owner, 2026-11-28): the waits list beside the open wait's detail; #8070 draws the detail and the eight other kinds, this Issue the first set's seven kinds and the list.

- **Node.** A Rail row under MODES: a Lucide icon, the Extension's name in `text`, selection, focus and keys as any Mode row; when the node reports down it shows the Blocked mark (⊖, U401).
- **List.** A row is a kind icon and a title: no time, count or badge. The chosen row has the `selected` wash while the panel has focus and a grey wash while it has not; no focus ring. Which wait is chosen is App state: the one the panel names, else the first.
- **Keys.** ↑ and ↓ move the chosen wait, call no RPC method and spend no render; they act only while the panel has focus. They register through the key registry and region focus (`apps/desktop/src/keys/`), not a document listener.
- **Down.** When the node reports down, the last panel stays drawn, dimmed in `--disabled`; every control is `aria-disabled`, a click or key sends no `panel.click`, and the head shows the node's health note.
- **Before the first `show`.** The centre says so in the surface's copy module (D15). Every other word comes from the Extension; the App holds no hum string, and no text field, token, cost or cap number is drawn.
- **Looks.** Not tested by Vitest (rule 10): the design critic judges D-review (list side), D-empty, D-down and D-cap against the frames at 1512×950 and 1280×800, dark and light; icons and text share one x per column (list icons and panel title at 372, list titles at 396, rows 36 px, gaps `space-2` and `space-5`). Moves D1, D2, D5, D6, D10, D12, D15, D17, D19.

Tests, in `apps/desktop/src/extensions/` and `apps/desktop/src/rail/` with the fake App seam, each named `u8069_…`: `u8069_selecting_the_node_draws_the_panel_and_panel_changed_redraws_it`, `u8069_arrow_keys_move_the_chosen_wait_and_call_nothing`, `u8069_arrow_keys_do_nothing_while_the_panel_is_unfocused`, `u8069_a_down_node_keeps_the_last_panel_with_every_control_disabled_and_sends_no_click`, `u8069_before_the_first_show_the_centre_says_so`. Policy: the frames, wash and alignment are the critic's.
