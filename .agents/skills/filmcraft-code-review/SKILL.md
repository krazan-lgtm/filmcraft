---
name: filmcraft-code-review
description: Use after meaningful changes and before requesting review to inspect a diff for correctness, regressions, security, and architecture violations.
---

# Defect-focused code review

Review the change as a sceptical maintainer, not as its author. Prioritize defects over style.

## Review procedure
1. Establish the base and head commits; inspect the complete diff and changed-file list.
2. Read relevant callers, callees, tests, crate docs, and repository standards.
3. Trace changed behaviour through every public entry point that should support it.
4. Check error paths, cancellation, resource cleanup, partial failure, malformed input, and state transitions.
5. Check persistence, project compatibility, undo/redo, and headless/automation parity where relevant.
6. Check concurrency, lifetime, locking, and platform-specific branches where relevant.
7. Check dependency and licence changes, unsafe boundaries, input validation, and secret/privacy handling.
8. Verify tests actually cover the risk and that no test was weakened or removed.
9. Run relevant checks when the environment permits; otherwise state that review is static only.

## FilmCraft review checklist
- Layer direction remains valid; UI state changes go through registered commands.
- Timeline calculations use exact project time types.
- Shared codecs/parsers/widgets belong in the appropriate CraftLibs crate.
- Unsupported or partial behaviour is reported honestly.
- UI changes preserve keyboard access, accessibility semantics, theme tokens, and translation requirements.
- Assets and fixtures have allowed provenance and required attribution.
- No unapproved workflow, dependency, public API, or project-format changes are bundled.

## Findings format
For each finding include severity (critical/high/medium/low), file and line, concrete failure scenario, user impact, and a practical correction. Do not report speculative style preferences as bugs. If no defects are found, state review scope and what was not verified.
