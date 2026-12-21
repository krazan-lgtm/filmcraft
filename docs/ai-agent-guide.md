# AI agent engineering guide

This guide supplements the repository's `AGENTS.md`; it never overrides it. Read `AGENTS.md`, `docs/agents.md`, `docs/architecture.md`, and the relevant crate README before changing code.

Use the [task map](ai-map.md) to connect a symptom to the UI, command, implementation and tests. Look up the package in the [dependency graph](ai-graph.json) to check direct dependencies and consumers. Verify the current implementation before editing.

## Safe starting sequence

1. Confirm the current branch and working tree. Never work directly on `main` for a feature or fix.
2. Read the relevant crate's README, public API, nearby implementation, tests, and recent history.
3. Search existing issues, pull requests, roadmap entries, and gaps before proposing duplicate work.
4. State the user-visible behaviour being changed, the affected layer(s), and the smallest plausible scope.
5. Make one coherent change. Do not combine unrelated refactors, dependency updates, formatting sweeps, or CI changes.
6. Add or update focused behavioural tests and documentation alongside the implementation.
7. Run the narrowest relevant checks from `AGENTS.md`; expand checks when shared code or dependencies are affected.
8. Report exact commands and outcomes. Clearly identify checks not run, failures, environmental blockers, and remaining risks.

## Architecture guardrails

- Preserve the L0–L6 dependency direction documented in `docs/architecture.md`.
- Keep UI concerns in the UI layer. Engine state changes must flow through registered commands.
- Preserve headless and automation parity: a feature available in a panel should be available through the appropriate command/automation surface.
- Keep time calculations in `filmcraft-time` and use `filmcraft_time::Tick`; do not introduce floating-point timeline arithmetic.
- Before adding media parsers, codecs, containers, interchange formats, or reusable widgets, check `storytold/craft-libs` as required by `AGENTS.md`.
- Do not add dependencies until their licence is permitted by the repository's licence standard.
- Keep platform-specific FFI and `unsafe` within the exact boundaries documented by `AGENTS.md`.

## Quality and safety

- Treat imported projects, media, metadata, network responses, and user paths as hostile input.
- Production code must return useful errors rather than panic, crash, silently truncate, or claim unsupported work succeeded.
- Preserve undo/redo, save/reopen, autosave, crash recovery, and project compatibility where relevant.
- UI work must remain keyboard-accessible and expose meaningful accessibility semantics; read the accessibility standard before changing UI.
- Never weaken, skip, or delete tests to obtain a green run.
- Do not put credentials, private user data, generated binaries, local media, or machine-specific paths into commits.
- Follow the clean-room and attribution requirements before creating assets, fixtures, or compatibility behaviour.

## Definition of done

A change is ready for review only when:
- the intended behaviour and non-goals are explicit;
- implementation follows the architecture and repository rules;
- focused regression coverage exists where appropriate;
- relevant docs are updated;
- the required checks were actually run and their results are recorded;
- unsupported cases and remaining limitations are disclosed;
- the diff contains only files needed for the task.

## Agent handoff format

For substantial work, finish with:
1. **Implemented:** concise list of behaviour changes.
2. **Files:** important paths and why they changed.
3. **Validation:** exact commands and pass/fail/not-run status.
4. **Limitations:** known gaps, platform coverage, and unverified assumptions.
5. **Next step:** one concrete follow-up, if needed.
