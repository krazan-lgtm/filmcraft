---
name: filmcraft-verification
description: Use before reporting completion, saying a bug is fixed, claiming tests pass, committing, or opening a pull request.
---

# Verification gate

## Evidence before status
A code change, a successful API write, or an agent's statement is not proof that the software works. Verify the actual claim with a fresh command and inspect its exit status and output.

## Verification sequence
1. Read the task requirements and the final diff.
2. Identify the command that proves each claim: compile, focused test, crate suite, lint, layer check, asset check, wasm check, or runtime reproduction.
3. Run the exact required checks from root `AGENTS.md` for the affected crates.
4. Read the complete relevant output; record exit code and failures.
5. Inspect the final diff for accidental files, generated output, secrets, unrelated edits, and missing docs/tests.
6. Re-check that each requirement is met; mark unverified items as unverified.
7. Only then report the result.

## Claim discipline
- A focused test passing does not mean the whole crate suite passes.
- Clippy passing does not prove the application builds or behaves correctly.
- A successful build does not prove runtime behaviour.
- A Linux result does not prove macOS or Windows behaviour.
- A static inspection does not prove a command was executed.
- If a command is unavailable, times out, or fails, say so directly.
- Never invent logs, screenshots, test counts, benchmark results, or CI outcomes.

## Before commit or PR
Confirm branch, base commit, changed files, and that the change is isolated. Follow `AGENTS.md` for PR and commit requirements. Never publish, release, merge, force-push, use secrets, or spend money without the operator's approval.
