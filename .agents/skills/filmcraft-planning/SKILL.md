---
name: filmcraft-planning
description: Use before multi-file features, architectural changes, or ambiguous bug fixes to define scope, interfaces, risks, and a verifiable implementation sequence.
---

# FilmCraft task planning

## Purpose
Reduce rework by turning a request into a small, reviewable change. This skill supplements (never overrides) `AGENTS.md`.

## Before planning
1. Read the root `AGENTS.md` and the relevant project docs.
2. Inspect the current implementation, callers, tests, crate README, and recent history.
3. Search existing issues, pull requests, `ROADMAP.md`, and `docs/gaps.md` for duplicate work.
4. Confirm the target branch and working-tree state. Keep work isolated from `main`.

## Produce a short plan
- **Outcome:** observable user behaviour, not an implementation slogan.
- **Non-goals:** what must remain unchanged.
- **Evidence:** source locations and existing behaviour supporting the diagnosis.
- **Boundaries:** crates/layers involved and the command/API crossing each boundary.
- **Files:** likely files to create or modify, each with one responsibility.
- **Risks:** persistence, undo/redo, timeline precision, concurrency, platform differences, malformed media, accessibility, and headless parity as relevant.
- **Tests:** the observable regression each test will detect.
- **Checks:** exact repository commands required for the affected crates.
- **Stop conditions:** missing specification, unclear ownership, unavailable test environment, licence conflict, or an architecture change requiring maintainer discussion.

## Decomposition rules
- Split independent behaviour changes into separate tasks/PRs.
- Prefer the smallest vertical slice that can be tested and reviewed.
- Do not invent interfaces before tracing existing patterns.
- Avoid speculative abstractions, broad refactors, opportunistic dependency updates, and unrelated cleanup.
- Include docs and tests in the task that changes the behaviour.
- If the request conflicts with repository policy, stop and explain the conflict rather than silently bypassing it.

## Before implementation
Summarize the plan and identify assumptions that need confirmation. For a small, local fix, use a lightweight checklist instead of creating a large plan document.
