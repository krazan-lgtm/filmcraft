# Claude Effects

**Window ▸ Claude ▸ Claude Effects** shows ten ready-made effect looks: Punch Zoom, Slow Zoom, Handheld Shake, Glitch, Retro Tape,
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

## A part, without cutting

**Apply To ▸ A Part, Without Cutting** puts the effect on a stretch of the picture instead of a whole clip: a click lays it
at the playhead, a drag puts it where it is dropped on the Timeline. It is an adjustment layer over the clips, which stay
whole; it moves, trims and is deleted like any clip. With **Whole Clip**, dragging an effect onto a clip puts it on that clip.
`effects.addLook` takes `look`, `strength`, `seconds` (where it starts), `length` (0.2 to 60 seconds) and `name`.

**Prepare for Smooth Playback** shows while the effect may drop frames. It renders that part ahead with its progress, and
then plays it (`sequence.renderClips`: `clips`, and `together` for only the frames that show all of them).

## Smooth playback

Two settings in Settings ▸ Playback keep heavy effects playing, both on by default in the desktop app:

- **Lower the resolution while playback drops frames** halves the Program monitor's playing resolution, down to an eighth,
  when a third of the last dozen frames dropped. A run starts one step above where the last one ended. A paused picture and
  the export keep their full quality. High Quality Playback and the Accuracy CPU preview switch it off.
- **Prepare heavy effects automatically when you stop editing** renders the red stretches of the render bar after two quiet
  seconds, the nearest to the playhead first. An edit, playback or another job stops it; finished stretches stay. **Cancel** in
  the panel holds it until the next edit. It writes at most 6 GB in a session, and Sequence ▸ Delete Render Files removes them.

Punch Zoom, Slow Zoom, Cinema Color and Flash run on the graphics card and need no preparation.
