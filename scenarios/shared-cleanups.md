# Shared cleanups

Module: `crates/messages`, `crates/rup`, `crates/contracts`. Ids: Z8390a, Z8390b.

**Z8390a the push ledger's write takes the store, not the context.** Given `Ledger::save` and `Ledger::persist` in `crates/messages/src/pushes.rs`, when the ledger writes its slots, then:

- **Narrow parameter (policy).** `save` and `persist` take `&Mutex<Store>` and no `Inner`; each `persist` caller passes `&inner.store`. Observe the diff and `grep -n "inner: &Inner" crates/messages/src/pushes.rs`, which prints no `save` or `persist` signature.
- **Behaviour unchanged (policy).** No test changes; every test of `crates/messages` that passes on `main` passes (`cargo nextest run -p messages`), and Check 1 still holds.

Checks already on main:

1. `crates/messages/src/pushes.rs`, `save` and `persist`: the write-through and refused-write logging that the ledger tests exercise.

**Z8390b one edit distance serves both suggestions.** Given the closest-name suggestion of `rup` (`crates/rup/src/cli/help.rs`) and of method description (`crates/contracts/src/describe.rs`), when a name matches no command or method, then:

- **One implementation (policy).** `strsim::levenshtein` replaces both `distance` functions and they are deleted; `strsim = "0.11"` is in `[workspace.dependencies]` and in the `rup` and `contracts` manifests. Observe `grep -rn "fn distance" crates/rup crates/contracts`, which prints nothing.
- **Same suggestions.** The closest name and its tie-break stay as they were: `na12_unknown_name_suggests_the_closest` in `crates/rup/tests/actions.rs` and `i2_a_mistyped_command_suggests_the_closest_and_exits_2` in `crates/rup/tests/cli.rs` pass unchanged.
- **`defaults` stays (policy).** `defaults` in `crates/contracts/src/export.rs` strips serde markers from a specta `DataType` for TypeScript export; its callers `export::types` and `methods::typed` are both export, so it does not move.

Checks already on main:

2. `crates/rup/tests/actions.rs`, `na12_unknown_name_suggests_the_closest`, and `crates/rup/tests/cli.rs`, `i2_a_mistyped_command_suggests_the_closest_and_exits_2`.

Both are Rust refactors with no product path; no Principles gate changes.
