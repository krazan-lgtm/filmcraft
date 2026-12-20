# AI engineering skill provenance

These repository-specific skills are original guidance written for FilmCraft. They are not vendored copies of third-party skill files or code.

## Repository-native sources

The primary authority remains the FilmCraft repository itself:
- `AGENTS.md` — architecture, Rust policy, testing, licensing, security, accessibility, and contribution constraints.
- `docs/architecture.md` — layer boundaries and crate responsibilities.
- `docs/testing.md` — test strategy and supported test workflows.
- `docs/agents.md` — agent and automation interfaces.
- `docs/gaps.md` and `ROADMAP.md` — known gaps and project priorities.
- `storytold/craft-contrib/standards/clean-room.md` and `standards/licences.md` — knowledge, provenance, and licence requirements.

## Public process reference reviewed

- Repository: https://github.com/obra/superpowers
- Reviewed commit: `522986dabe61efd8bee711a6ffe30df679cf6195`
- Licence observed at that commit: MIT.
- Public skill documentation reviewed: test-driven development, systematic debugging, verification before completion, implementation planning, and code review.
- Use: general process concepts such as test-first feedback, evidence-led debugging, small implementation plans, and verification before status claims were independently adapted to FilmCraft's architecture and existing rules.
- No source code, examples, prose, diagrams, assets, or skill files were copied into this repository.

## Adaptation boundaries

- The upstream material is a process reference, not authority over FilmCraft.
- Where a generic process conflicts with FilmCraft's `AGENTS.md`, crate standards, test conventions, or clean-room policy, FilmCraft's rules win.
- The Rust and media-specific requirements in these skills come from FilmCraft's own documented architecture and constraints.
- Review this provenance record whenever skills are materially revised or new external sources are introduced.
