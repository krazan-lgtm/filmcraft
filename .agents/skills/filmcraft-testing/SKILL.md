---
name: filmcraft-testing
description: Select, run, and report FilmCraft tests without weakening coverage or overstating validation.
---

# FilmCraft testing

Use this skill when adding tests, diagnosing failures, or validating a FilmCraft change.

## Choose tests by behaviour

- Unit tests: local algorithms and invariants.
- Property tests: round trips, conservation laws, ordering, bounds, and time arithmetic.
- Integration tests: interactions across crate boundaries and file formats.
- Scripted UI tests: keyboard, pointer, focus, accessibility, command dispatch, undo/redo, and persistence.
- End-to-end tests: import/edit/save/reopen/export workflows where the change warrants them.

A test should guard a plausible regression that existing tests do not already catch. Prefer relations and observable behaviour over asserting arbitrary constants or implementation details.

## Required discipline

- Read `AGENTS.md` and `docs/testing.md` before changing test strategy.
- Never delete, weaken, ignore, or skip a test to make checks pass.
- For a bug fix, add a regression test that fails without the fix unless the corrected code is trivially inspectable.
- For crash fixes, include the triggering input in the crate's hostile-input sweep where applicable.
- Keep integration tests in the repository's prescribed layout.
- Preserve fixture provenance and attribution; do not add copyrighted or unlicensed media.

## Validation

Use the exact commands listed in the root `AGENTS.md` for each changed crate, including:
- `cargo fmt --check`
- `cargo clippy -p <crate> --all-targets -- -D warnings`
- `cargo nextest run -p <crate>` or the documented Cargo test alternative
- `cargo xtask layers` for dependency changes
- `cargo xtask assets` for asset changes
- `cargo xtask wasm` for the documented wasm targets

Do not claim success unless the command actually completed successfully. Record failures, timeouts, missing tools, platform constraints, and checks not run.
