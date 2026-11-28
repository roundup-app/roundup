# UI: the App asks the owner to approve an Extension's capabilities (U8071)

Module: `apps/desktop/src/extensions/` (new), the App seam's existing `app.ask` (U3512a, `scenarios/ui-modal-surfaces.md`), the surface's copy module (D15), the generated types of `extension.capabilities` and `extension.approve` (EP5, `scenarios/extension-panels.md`). Ids: U8071. Work order: [#8071](https://github.com/roundup-app/roundup/issues/8071). Part of the Extension panels chain (spec [#8049](https://github.com/roundup-app/roundup/issues/8049)). No Token change and no Daemon method or contract change.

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
