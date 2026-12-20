---
name: filmcraft-engineering
description: Repository-aware engineering workflow for implementing and reviewing FilmCraft Rust editor changes safely.
---

# FilmCraft engineering

Use this skill whenever implementing, debugging, or reviewing FilmCraft code.

## Mandatory reading

- Root `AGENTS.md` (highest-priority repository rules).
- `docs/ai-agent-guide.md`.
- `docs/architecture.md` and the README for every affected crate.
- The relevant standards in `storytold/craft-contrib` when `AGENTS.md` requires them.

## Workflow

1. Confirm branch, status, and target commit. Do not put feature work directly on `main`.
2. Search existing issues, PRs, recent commits, `ROADMAP.md`, and `docs/gaps.md`.
3. Trace the behaviour from UI/CLI/MCP entry point to registered engine command and lower-level crate.
4. Identify layer boundaries and existing abstractions before editing.
5. Prefer the smallest behaviour-preserving change; avoid broad rewrites.
6. Add focused behavioural tests and update the relevant documentation.
7. Run repository-mandated checks for the changed crates and report the exact results.

## FilmCraft-specific rules

- UI must dispatch registered commands; do not mutate engine state directly from a panel.
- Keep features usable headlessly and through automation wherever the architecture expects it.
- Keep timeline arithmetic exact with `filmcraft_time::Tick`.
- Use theme tokens and the translation system for UI styling and text.
- Do not add handwritten JavaScript/TypeScript, webviews, Tauri, or Electron.
- Do not add a codec, parser, container, or reusable widget locally before checking `storytold/craft-libs`.
- Do not introduce new dependencies without checking the allowed-licence list.
- Production code must handle errors without panic; keep `unsafe` within the documented platform FFI boundary.
- Preserve undo/redo, save/reopen, crash recovery, accessibility, and existing project formats.

## Review checklist

- Is the behaviour correct at the public entry point and in headless/automation mode?
- Are errors, cancellation, malformed input, resource limits, and unsupported formats handled?
- Are undo/redo and persistence semantics preserved?
- Are tests behavioural rather than tests of wiring or constants?
- Are accessibility and translations covered for UI changes?
- Does the diff avoid unrelated changes and generated/local files?
- Does the handoff distinguish executed checks from assumptions?
