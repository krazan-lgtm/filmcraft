---
name: filmcraft-tdd
description: Use when changing observable behaviour, fixing a regression, or adding a feature in FilmCraft; design tests around behaviour and verify the regression.
---

# Behaviour-first testing for FilmCraft

## Principle
Tests should demonstrate externally observable behaviour and guard a plausible regression. Follow `AGENTS.md` and `docs/testing.md`; those rules determine where tests belong and which checks are required.

## Cycle
1. State the expected behaviour and the defect or missing capability.
2. Find the narrowest existing test layer that can observe it.
3. Write a focused test before implementation when practical.
4. Run it and inspect the failure. Confirm it fails for the intended behavioural reason, not because the test is broken.
5. Make the smallest implementation change.
6. Run the focused test, then the relevant crate suite and required checks.
7. Refactor only while keeping the relevant tests green.
8. Update user-facing documentation when behaviour or limitations change.

## FilmCraft test design
- Prefer assertions about relationships and behaviour over arbitrary chosen constants.
- Avoid tests that only verify wiring, declarations, constants, or library behaviour.
- Use property tests for invariants and round trips; integration tests for crate boundaries and media formats; scripted UI tests for interaction, focus, command dispatch, undo/redo, and persistence.
- For timeline code, test frame/tick boundaries and use `filmcraft_time::Tick`.
- For media parsing, cover truncation, malformed input, limits, and relevant format boundaries.
- For bug fixes, add a regression test unless the corrected code is only a few lines and can be verified by inspection, as allowed by `AGENTS.md`.
- Do not force a test-first ritual where the repository's prescribed approach or generated/configuration work makes it unsuitable; record why and still provide appropriate validation.
- Never delete, weaken, ignore, or skip a test to get a green result.

## Required reporting
Record the exact commands, exit status, number of failures, and platform. Distinguish a focused test pass from a full crate-suite pass. Never claim a test was run if it was not.
