---
name: filmcraft-rust-systems
description: Use for Rust implementation and review involving ownership, lifetimes, errors, traits, concurrency, unsafe boundaries, or workspace dependencies.
---

# Rust systems engineering in FilmCraft

## Repository first
Read workspace `Cargo.toml`, root `AGENTS.md`, crate README, crate-level lint configuration, and nearby idiomatic implementations before choosing a pattern.

## Type and ownership design
- Make invalid states difficult to represent; prefer explicit enums and validated types over loosely related booleans or sentinel values.
- Borrow when ownership is not required; clone only with a reason and understood cost.
- Keep lifetimes understandable; do not add lifetime parameters or shared ownership pre-emptively.
- Prefer small traits with clear contracts; avoid abstraction layers used only once.
- Keep public APIs minimal and document invariants and failure modes.

## Errors and panics
- Use `Result` and the crate's established error type for expected failures.
- Add context without discarding useful source errors.
- Do not use `unwrap`, `expect`, or panic in production paths unless the repository explicitly documents a justified invariant and permits it.
- Do not convert errors into success-shaped defaults or silently drop failures.
- Follow workspace lint policy; fix the underlying issue rather than suppressing lints.

## Concurrency
- Identify who owns each task and resource, how cancellation propagates, and who joins or shuts down work.
- Avoid blocking work on async executors and avoid holding locks across await points unless the established design explicitly requires it.
- Consider lock ordering, poisoned state, backpressure, bounded queues, shutdown, and partial completion.
- Test observable races and cancellation behaviour rather than timing assumptions.

## Unsafe and FFI
- FilmCraft's workspace forbids unsafe by default. Do not introduce unsafe.
- The documented platform crate is the only permitted boundary; read its safety standards and existing FFI modules before touching it.
- Every unsafe block needs a precise safety argument covering pointer validity, aliasing, lifetime, alignment, thread-safety, and ownership transfer as applicable.
- Review safe public APIs for soundness: safe callers must not be able to trigger undefined behaviour.
- Never widen an unsafe allowance or move FFI into other crates as a convenience.

## Performance
- Measure before optimizing. Record workload, build profile, platform, baseline, and repeated measurements.
- Inspect allocation, copies, cache behaviour, data layout, lock contention, and algorithmic complexity.
- Preserve correctness and deterministic output; add a regression benchmark only when it measures a meaningful workload.
- Avoid unsafe, custom allocators, or complex caching without evidence and explicit design review.

## Validation
Run the exact formatting, clippy, tests, and layer checks required by `AGENTS.md`. Report compiler/toolchain version and platform when relevant.
