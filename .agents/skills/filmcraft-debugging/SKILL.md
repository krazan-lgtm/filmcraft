---
name: filmcraft-debugging
description: Use for crashes, failing tests, incorrect output, performance regressions, build failures, and other unexpected behaviour before attempting a fix.
---

# Evidence-led debugging

## Rule
Do not change code based on an untested guess. Establish a reproducible symptom and trace the cause first.

## Investigation
1. Capture the exact error, stack trace, failing test, input, command, platform, and relevant environment.
2. Reproduce with the smallest safe input. If reproduction is intermittent, collect more evidence instead of guessing.
3. Inspect `git status`, the diff, recent commits, dependency/config changes, and the affected crate's history.
4. Trace the data and control flow from the public entry point to the failing operation and back to the source of the invalid state.
5. Compare with a working path in the same repository and identify concrete differences.
6. Write one falsifiable hypothesis: cause, evidence, and predicted result.
7. Test the hypothesis with the smallest diagnostic or regression test possible.
8. Change one cause at a time; rerun the reproduction and relevant tests.

## FilmCraft-specific checks
- Follow command dispatch from UI/CLI/MCP into the registered engine command.
- Check whether the failure also occurs headlessly.
- For media failures, inspect probe metadata, stream parameters, timestamps, decode output, timeline mapping, and render/export stages separately.
- For timing defects, inspect rational rates and `filmcraft_time::Tick`; do not patch symptoms with floating-point offsets.
- For concurrency failures, identify ownership, task lifetime, cancellation, locks, and thread boundaries.
- For platform failures, separate OS-specific behaviour from shared engine logic.

## Stop conditions
- If evidence cannot isolate the failing layer, report what is known and what evidence is missing.
- After repeated unsuccessful hypotheses, stop stacking patches and reassess the design with the operator/maintainer.
- Do not silence a lint, weaken a test, add arbitrary retries, or broaden error handling merely to hide the symptom.

## Handoff
Report reproduction steps, root cause with evidence, the minimal fix, regression coverage, commands run, and unresolved uncertainty.
