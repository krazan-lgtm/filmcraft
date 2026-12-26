# Claude Effects

**Window ▸ Claude Effects** shows ten ready-made effect looks: Punch Zoom, Slow Zoom, Handheld Shake, Glitch, Retro Tape,
Old Film, Cinema Color, Dream Glow, Flash and Light Leak. One click puts a look on the selected video clips, or on the
topmost video clip under the playhead when none is selected. **Strength** goes from 10 to 200 %; **Remove Effect** takes the look off.
**Open in Its Own Window** floats the panel in a window that can go to another screen.

A clip wears one look at a time: another look replaces it, in one undo step, and keeps the strength. A look is made of built-in
effects, which stay editable in Effect Controls; changing the look or its strength builds them again, without those edits. The
clip's other effects, Motion and Opacity are left alone. Clips on locked tracks are not changed. Punch Zoom and Flash sit
at the start of the clip; the others run over all of it.

| Command | Parameters |
|---|---|
| `effects.looks` | none; lists the looks |
| `effects.applyLook` | `look` (`punchZoom`, `slowZoom`, `handheld`, `glitch`, `retroTape`, `oldFilm`, `cinema`, `dreamGlow`, `flash`, `lightLeak`), `strength` (per cent), `clips` |
| `effects.removeLook` | `clips` |

Code: `crates/engine/src/looks.rs` (the looks and commands), `crates/ui-egui/src/panels/claude_effects.rs` (the panel).
The values are our own.
