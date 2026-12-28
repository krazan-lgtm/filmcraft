# Claude Podcast

**Window ▸ Claude ▸ Claude Podcast** cleans a recorded voice, evens out its volume and brings it to a listening loudness.
There are six treatments: Studio Voice, Noisy Room, Echo Room, Phone Microphone, Deep Host and Light Touch. One click treats
the selected clips, or with nothing selected the first voice under the playhead. **Strength** goes from 25 to 150 %.
**Compare** switches between the original and the new voice, also while **Listen to This Clip** plays it, and **Remove Claude Podcast**
takes it off. **Close** takes the panel away and leaves what it did. **Open in Its Own Window** floats the panel in a window that can go to another screen.

It is FilmCraft's own signal processing, not a trained speech model: it lowers steady noise, hum and echo, but it cannot
rebuild words that the noise covers or take out a second person speaking. Nothing is downloaded and no sound leaves the
computer.

A treatment is a set of [Essential Sound](../crates/project/src/essential.rs) settings for speech, so its effects show in
Effect Controls and its settings in Essential Sound. It replaces the clip's Essential Sound settings except Clip Volume and
Mute. A setting changed by hand there makes it the user's own: the panel no longer marks a treatment, and Remove leaves
it alone. The loudness is -16 LUFS unless `target` says otherwise, held back so that the gain does not clip; on a clip longer
than a minute it is measured on six stretches of ten seconds. Clips on locked tracks are not changed.

| Command | Parameters |
|---|---|
| `podcast.presets` | none; lists the treatments |
| `podcast.apply` | `preset` (`studio`, `noisyRoom`, `echoRoom`, `phoneMic`, `deepHost`, `lightTouch`), `strength` (per cent), `target` (LUFS), `clips` |
| `podcast.compare` | `on`, `clips` |
| `podcast.remove` | `clips` |

Code: `crates/engine/src/podcast.rs` (the treatments and commands), `crates/ui-egui/src/panels/claude_podcast.rs` (the panel).
The values are our own.
