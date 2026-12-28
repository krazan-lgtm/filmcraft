# Claude Transitions

**Window ▸ Claude ▸ Claude Transitions** shows ten ready-made transitions: Soft Fade, Black Fade, White Flash, Whip Pan, Zoom Through,
Spin Round, Glitch Cut, Slide Push, Blur Melt and Light Burn. One click puts one on a cut, the point where one clip touches the next.
**Open in Its Own Window** floats the panel in a window that can go to another screen.

The cut is the one selected (by its transition, its edit point or the clips on both sides); else, for a selected clip,
its cut nearest the playhead; else the cut nearest the playhead. The panel names it. A transition already on the cut is
swapped and keeps its length. **Duration** goes from 0.1 to 3 seconds and is held to what the clips around the cut can take.
**Use on Every Cut** copies the cut's transition to every cut between touching clips on the unlocked video tracks, replacing those there, in one
undo step. **Remove Transition** takes it off. Audio is not changed.

A clip with no spare media past the cut holds its last or first frame during the transition, as with any transition.

| Command | Parameters |
|---|---|
| `transitions.templates` | none; lists the templates |
| `transitions.applyTemplate` | `template` (`softFade`, `blackFade`, `whiteFlash`, `whipPan`, `zoomThrough`, `spinRound`, `glitchCut`, `slidePush`, `blurMelt`, `lightBurn`), `seconds`, `all` |
| `transitions.setDuration` | `seconds`, `all` |
| `transitions.copyToAll` | none |
| `transitions.clear` | `all` |

Code: `crates/engine/src/transition_templates.rs`, `crates/ui-egui/src/panels/claude_transitions.rs`. The settings are our own.

A transition can also be dragged from the panel onto a clip in the Timeline: it goes to the nearer cut of that clip
(`transitions.applyTemplate` with `from`, the clip before the cut). **Prepare for Smooth Playback** renders the frames of the
transition ahead, with its progress.
