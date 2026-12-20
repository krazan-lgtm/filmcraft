---
name: filmcraft-media
description: Guidance for FilmCraft media import, decode, timeline, render, audio, interchange, and export work.
---

# FilmCraft media pipeline

Use this skill for media readers/writers, codecs, containers, audio/video processing, interchange, rendering, and export.

## First map the pipeline

Trace the complete path relevant to the bug or feature:

1. Input discovery and probing.
2. Container demux and stream metadata.
3. Codec selection and decode.
4. Frame/sample representation and colour/time metadata.
5. Project/sequence mapping and timeline scheduling.
6. Effects, compositing, audio graph, and render.
7. Export configuration, encode, mux, and final file validation.

Use the existing crate boundaries; do not assume a similarly named module owns the whole feature.

## Shared media libraries

Before changing media formats or codecs, inspect the relevant `storytold/craft-libs` crate. The repository rules require reusable parsers, codecs, protocols, and widgets to live in the shared libraries. FilmCraft should retain application policy, project mapping, command registration, UI, and integration.

Keep all CraftLibs Git dependencies on the single permitted revision recorded in the workspace manifest. A dependency revision change is its own reviewable change.

## Correctness requirements

- Treat every file and stream as untrusted and potentially truncated, malformed, oversized, or adversarial.
- Apply bounded parsing, allocation, recursion, buffering, and processing limits.
- Preserve exact timestamps, rational frame rates, sample rates, channel layouts, bit depth, chroma subsampling, colour primaries, transfer characteristics, and range information.
- Avoid lossy conversions unless the feature explicitly requires them and documents the conversion.
- Keep audio/video synchronization stable across seeks, partial reads, resampling, and timeline boundaries.
- Ensure encoder fallback and unsupported features are visible to the user; never silently imply that a requested hardware path was used.
- Validate round trips and compare against trusted independent tools only where the repository's clean-room and fixture rules permit it.

## Tests and evidence

Prefer synthetic, deterministic, original fixtures and property tests for invariants. For a decoder/encoder change, test malformed input and relevant boundaries in addition to a happy path. Keep fixture provenance and attribution beside the change. Do not fetch or commit large media corpora into this repository; follow the corpus policy in `AGENTS.md`.

Run the relevant crate tests, formatting, clippy, and layer checks where applicable. Report platform and hardware coverage accurately; a passing software test is not proof of hardware-path correctness.
