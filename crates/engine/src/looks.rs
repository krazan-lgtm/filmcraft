//! Claude Effects: ready-made effect looks for video clips, in one click. A look is one or more built-in effects with
//! their values and keyframes; all of them stay editable in Effect Controls.
//!
//! A clip wears one look at a time: applying another replaces it, and leaves the clip's other effects alone. The
//! instances of a look carry a hidden [`LOOK`] parameter with its id and strength, which is how it is found again. Motion
//! and Opacity are never touched, so a clip that was placed or faded by hand stays so.
//!
//! A look also goes on a part of the sequence without cutting anything: on an adjustment layer over the clips.
//!
//! Commands: `effects.looks`, `effects.applyLook`, `effects.addLook`, `effects.removeLook`.

use filmcraft_edit as edit;
use filmcraft_project::{
    ClipId, EffectInstance, Interpolation, ItemId, ItemKind, Keyframe, Param, ParamValue, Sequence, TrackId, TrackItem, TrackKind, find_effect,
};
use filmcraft_time::{TICKS_PER_SECOND, Tick, TimeRange};
use serde_json::{Value, json};

use crate::commands::{CommandSpec, always, bad, f64_p, has_seq, str_p};
use crate::presets::{EffectPreset, KeyframeMode, clip_size, instantiate, resolve_new_points};
use crate::{EngineError, Result, Session};

/// The hidden parameter on each effect of a look: `<id>:<strength>`. It is not a declared parameter: no row shows it.
const LOOK: &str = "claude_look";
/// The strength range, in per cent of the look as designed.
pub const STRENGTH: std::ops::RangeInclusive<f64> = 10.0..=200.0;

/// One ready-made look.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// Stable name in commands.
    pub id: &'static str,
    /// English name; the interface translates it.
    pub name: &'static str,
    /// What it does, in English.
    pub description: &'static str,
    /// How its keyframes sit on a clip.
    keyframes: KeyframeMode,
    /// Its effects at a strength (1 = as designed), on a clip of [`DESIGN`] length.
    build: fn(f64) -> Vec<EffectInstance>,
}

/// The clip length the looks are designed on.
const DESIGN: Tick = Tick(10 * TICKS_PER_SECOND);

fn n(value: f64) -> ParamValue {
    ParamValue::Float(value)
}

fn rgb(r: f32, g: f32, b: f32) -> ParamValue {
    ParamValue::Color([r, g, b, 1.0])
}

/// Between neutral grey and a tint, by strength.
fn toned(k: f64, r: f32, g: f32, b: f32) -> ParamValue {
    let mix = |v: f32| (0.5 + (v - 0.5) * k as f32).clamp(0.0, 1.0);
    rgb(mix(r), mix(g), mix(b))
}

/// An instance of built-in effect `id` with some values set.
fn fx(id: &str, values: &[(&str, ParamValue)]) -> EffectInstance {
    let mut e = crate::presets::effect_instance(id);
    for (key, value) in values {
        if let Some(p) = e.params.get_mut(*key) {
            p.value = value.clone();
        }
    }
    e
}

/// Keyframes on one value: (seconds, value) pairs that ease out of each step.
fn moves(mut e: EffectInstance, key: &str, keys: &[(f64, f64)]) -> EffectInstance {
    if let (Some(p), Some(first)) = (e.params.get_mut(key), keys.first()) {
        p.value = n(first.1);
        p.keyframes = keys
            .iter()
            .map(|(seconds, value)| {
                let mut k = Keyframe::new(Tick((seconds * TICKS_PER_SECOND as f64).round() as i64), n(*value));
                k.interp = Interpolation::EaseOut;
                k
            })
            .collect();
    }
    e
}

pub const LOOKS: [Look; 10] = [
    Look {
        id: "punchZoom",
        name: "Punch Zoom",
        description: "Jumps in fast at the start of the clip and settles. For emphasis and cuts.",
        keyframes: KeyframeMode::AnchorToIn,
        build: |k| vec![moves(fx("transform", &[]), "scale_height", &[(0.0, 100.0), (0.16, 100.0 + 26.0 * k), (0.4, 100.0 + 18.0 * k)])],
    },
    Look {
        id: "slowZoom",
        name: "Slow Zoom",
        description: "Moves in slowly over the whole clip.",
        keyframes: KeyframeMode::Scale,
        build: |k| {
            let mut zoom = moves(fx("transform", &[]), "scale_height", &[(0.0, 100.0), (DESIGN.seconds(), 100.0 + 15.0 * k)]);
            // an even pace from the first frame to the last
            zoom.params.values_mut().flat_map(|p| &mut p.keyframes).for_each(|key| key.interp = Interpolation::Linear);
            vec![zoom]
        },
    },
    Look {
        id: "handheld",
        name: "Handheld Shake",
        description: "The picture shakes as if the camera were held by hand.",
        keyframes: KeyframeMode::Scale,
        build: |k| {
            vec![fx(
                "camera_shake",
                &[("amount", n(26.0 * k)), ("rotation", n(1.2 * k)), ("zoom", n(5.0 + 4.0 * k)), ("frequency", n(5.0)), ("motion_blur", n(20.0 * k))],
            )]
        },
    },
    Look {
        id: "glitch",
        name: "Glitch",
        description: "Digital breakup with split colors.",
        keyframes: KeyframeMode::Scale,
        build: |k| {
            vec![
                fx("vr_digital_glitch", &[("amplitude", n(48.0 * k)), ("distortion", n(22.0)), ("rate", n(9.0)), ("color", n(60.0 * k)), ("seed", n(7.0))]),
                fx("rgb_split", &[("amount", n(14.0 * k))]),
                // past the edges of the split, where one color has no picture
                fx("transform", &[("scale_height", n(100.0 + 3.0 * k))]),
            ]
        },
    },
    Look {
        id: "retroTape",
        name: "Retro Tape",
        description: "Old home video: soft, faded colors, grain and lines.",
        keyframes: KeyframeMode::Scale,
        build: |k| {
            vec![
                fx("gaussian_blur", &[("blurriness", n(3.0 * k)), ("repeat_edge", ParamValue::Bool(true))]),
                fx("rgb_split", &[("amount", n(6.0 * k))]),
                fx("transform", &[("scale_height", n(100.0 + 1.5 * k))]),
                fx("lumetri", &[("faded_film", n(45.0 * k)), ("saturation", n(100.0 + 18.0 * k)), ("temperature", n(-10.0 * k)), ("tint", n(9.0 * k))]),
                fx("vr_digital_glitch", &[("amplitude", n(1.0)), ("distortion", n(1.0)), ("color", n(0.0)), ("scanlines", n(40.0 * k))]),
                fx("noise", &[("amount", n(9.0 * k)), ("grain_size", n(2.0))]),
            ]
        },
    },
    Look {
        id: "oldFilm",
        name: "Old Film",
        description: "Sepia black and white with grain, dark edges and a jumpy frame rate.",
        keyframes: KeyframeMode::Scale,
        build: |k| {
            vec![
                fx("posterize_time", &[("rate", n(16.0))]),
                fx("black_white", &[]),
                fx("tint", &[("black", rgb(0.07, 0.04, 0.02)), ("white", rgb(1.0, 0.92, 0.76)), ("amount", n(75.0 * k))]),
                fx("lumetri", &[("contrast", n(22.0 * k))]),
                fx("noise", &[("amount", n(13.0 * k)), ("color", ParamValue::Bool(false)), ("grain_size", n(2.0))]),
                fx("vignette", &[("amount", n(-42.0 * k)), ("midpoint", n(48.0)), ("feather", n(70.0))]),
                fx("camera_shake", &[("amount", n(4.0 * k)), ("rotation", n(0.15 * k)), ("zoom", n(1.5)), ("frequency", n(8.0))]),
            ]
        },
    },
    Look {
        id: "cinema",
        name: "Cinema Color",
        description: "Teal shadows, warm skin and gentle dark edges.",
        keyframes: KeyframeMode::Scale,
        build: |k| {
            vec![fx(
                "lumetri",
                &[
                    ("contrast", n(18.0 * k)),
                    ("highlights", n(-14.0 * k)),
                    ("shadow_tint", toned(k, 0.36, 0.53, 0.60)),
                    ("highlight_tint", toned(k, 0.63, 0.52, 0.38)),
                    ("vibrance", n(12.0 * k)),
                    ("vignette_amount", n(-k)),
                    ("vignette_feather", n(75.0)),
                ],
            )]
        },
    },
    Look {
        id: "dreamGlow",
        name: "Dream Glow",
        description: "Bright parts glow softly.",
        keyframes: KeyframeMode::Scale,
        build: |k| {
            vec![
                fx("wonder_glow", &[("threshold", n(45.0)), ("radius", n(45.0)), ("intensity", n(75.0 * k))]),
                fx("lumetri", &[("contrast", n(-14.0 * k)), ("temperature", n(9.0 * k)), ("faded_film", n(18.0 * k))]),
            ]
        },
    },
    Look {
        id: "flash",
        name: "Flash",
        description: "Starts from a white flash that fades. For cuts to the beat.",
        keyframes: KeyframeMode::AnchorToIn,
        // both ends of the tint white: a white cover the GPU draws
        build: |k| {
            let white = fx("tint", &[("black", rgb(1.0, 1.0, 1.0)), ("white", rgb(1.0, 1.0, 1.0))]);
            vec![moves(white, "amount", &[(0.0, (95.0 * k).min(100.0)), (0.2 + 0.25 * k, 0.0)])]
        },
    },
    Look {
        id: "lightLeak",
        name: "Light Leak",
        description: "Warm light drifts across the picture.",
        keyframes: KeyframeMode::Scale,
        build: |k| {
            let mut leak = fx(
                "light_leaks",
                &[
                    ("c1", rgb(1.0, 0.45, 0.12)),
                    ("c2", rgb(1.0, 0.16, 0.30)),
                    ("intensity", n(95.0 * k)),
                    ("scale", n(120.0)),
                    ("direction", n(20.0)),
                    ("speed", n(1.5)),
                    ("mode", ParamValue::Choice(1)),
                ],
            );
            // without this flag the light comes as drifting clouds from one side, not as a wash over the whole picture
            leak.params.remove(filmcraft_project::effect::REFERENCE_LIGHT_LEAKS);
            vec![leak]
        },
    },
];

/// The look called `id`.
pub fn find(id: &str) -> Option<&'static Look> {
    LOOKS.iter().find(|look| look.id == id)
}

impl Look {
    /// The look's effects at `strength` per cent, each value held to its parameter's range, for a clip of [`DESIGN`] length.
    pub fn effects(&self, strength: f64) -> Vec<EffectInstance> {
        let strength = strength.clamp(*STRENGTH.start(), *STRENGTH.end());
        let mut effects = (self.build)(strength / 100.0);
        for e in &mut effects {
            let def = find_effect(&e.effect);
            for (id, p) in &mut e.params {
                let Some(filmcraft_project::ParamKind::Float { min, max, .. }) = def.and_then(|d| d.param(id)).map(|d| &d.kind) else { continue };
                for value in std::iter::once(&mut p.value).chain(p.keyframes.iter_mut().map(|k| &mut k.value)) {
                    if let ParamValue::Float(v) = value {
                        *v = v.clamp(*min, *max);
                    }
                }
            }
            e.params.insert(LOOK.to_string(), Param::new(ParamValue::Text(format!("{}:{strength}", self.id))));
        }
        effects
    }
}

fn look_of(e: &EffectInstance) -> Option<(&'static Look, f64)> {
    let ParamValue::Text(tag) = &e.params.get(LOOK)?.value else { return None };
    let (id, strength) = tag.split_once(':')?;
    Some((find(id)?, strength.parse::<f64>().ok().filter(|v| v.is_finite()).unwrap_or(100.0)))
}

/// The look a clip wears, and its strength in per cent.
pub fn worn(it: &TrackItem) -> Option<(&'static Look, f64)> {
    it.effects.iter().find_map(look_of)
}

/// The clips a look goes to: those named, else the selected video clips, else the topmost video clip under the playhead.
pub fn targets(s: &Session, p: &Value) -> Vec<ClipId> {
    let Some(q) = s.active_sequence() else { return Vec::new() };
    let video = |clip: &ClipId| q.video_tracks.iter().any(|t| !t.locked && t.items.iter().any(|i| i.id == *clip));
    if let Some(named) = p.get("clips").and_then(Value::as_array) {
        return named.iter().filter_map(|v| v.as_u64().map(ClipId)).filter(video).collect();
    }
    let selected: Vec<ClipId> = s.state.selection.iter().copied().filter(video).collect();
    if !selected.is_empty() {
        return selected;
    }
    let at = s.playhead();
    let under = q.video_tracks.iter().rev().filter(|t| !t.locked).find_map(|t| t.items.iter().find(|i| i.enabled && i.start <= at && at < i.end()));
    under.map(|i| i.id).into_iter().collect()
}

fn list(_: &mut Session, _: &Value) -> Result<Value> {
    let looks: Vec<Value> = LOOKS.iter().map(|look| json!({"id": look.id, "name": look.name, "description": look.description})).collect();
    Ok(json!({"looks": looks}))
}

/// Take the look off the clips, and put `look` on when there is one.
fn dress(s: &mut Session, p: &Value, command: &'static str, look: Option<(&'static Look, f64)>) -> Result<Value> {
    let clips = targets(s, p);
    if clips.is_empty() {
        return Err(bad(command, "select a video clip on an unlocked track, or put the playhead over one"));
    }
    let seq = s.active_sequence().ok_or(EngineError::NoSequence)?;
    let frame = (seq.settings.width, seq.settings.height);
    let sizes: Vec<_> = clips.iter().filter_map(|c| seq.find_item(*c).map(|(_, it)| (*c, clip_size(s, it)))).collect();
    if look.is_none() && !clips.iter().any(|c| seq.find_item(*c).is_some_and(|(_, it)| worn(it).is_some())) {
        return Err(bad(command, "the clip has no Claude effect"));
    }
    let label = if look.is_some() { "Apply Claude Effect" } else { "Remove Claude Effect" };
    s.edit_sequence(label, |q, _, _| {
        for t in q.all_tracks_mut().filter(|t| t.kind == TrackKind::Video) {
            for it in t.items.iter_mut() {
                let Some((_, size)) = sizes.iter().find(|(clip, _)| *clip == it.id) else { continue };
                it.effects.retain(|e| look_of(e).is_none());
                let Some((look, strength)) = look else { continue };
                let preset = EffectPreset {
                    name: look.name.into(),
                    description: String::new(),
                    keyframes: look.keyframes,
                    source_duration: DESIGN,
                    source_size: (1920, 1080),
                    effects: look.effects(strength),
                    builtin: true,
                };
                let mut effects = instantiate(&preset, it, *size);
                resolve_new_points(&mut effects, frame, *size);
                it.effects.extend(effects);
            }
        }
        Ok(())
    })?;
    // the selected effect was addressed by its place on the clip
    if s.state.selected_effect.as_ref().is_some_and(|e| clips.contains(&e.clip)) {
        s.state.selected_effect = None;
    }
    Ok(json!({"clips": clips.iter().map(|c| c.0).collect::<Vec<_>>(), "look": look.map(|(look, _)| look.id)}))
}

fn apply(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "effects.applyLook";
    let id = str_p(p, "look").unwrap_or_default();
    let look = find(id).ok_or_else(|| bad(CMD, format!("unknown look `{id}`")))?;
    let strength = f64_p(p, "strength").filter(|v| v.is_finite()).unwrap_or(100.0);
    dress(s, p, CMD, Some((look, strength)))
}

fn remove(s: &mut Session, p: &Value) -> Result<Value> {
    dress(s, p, "effects.removeLook", None)
}

/// How long the part of the picture is that [`add`] covers, in seconds.
pub const PART_SECONDS: std::ops::RangeInclusive<f64> = 0.2..=60.0;
/// The length of a part unless told otherwise, in seconds.
pub const PART_DEFAULT: f64 = 3.0;
/// The project item the parts are cut from.
const LAYER: &str = "Claude Effects";

/// The part of the sequence a look dropped at `at` for `seconds` covers, on the frame grid.
pub fn part(q: &Sequence, at: Tick, seconds: f64) -> TimeRange {
    let rate = q.settings.frame_rate;
    let start = rate.snap_nearest(at.max(Tick::ZERO));
    let length = rate.snap_nearest(Tick((seconds.clamp(*PART_SECONDS.start(), *PART_SECONDS.end()) * TICKS_PER_SECOND as f64) as i64));
    TimeRange::new(start, length.max(rate.tick_of(1)))
}

/// The video track a part lies on: the lowest one over everything the part shows, or `None` when that takes a new track.
pub fn part_track(q: &Sequence, range: TimeRange) -> Option<TrackId> {
    let free = |t: &filmcraft_project::Track| edit::track_range_empty(t, range);
    let over = q.video_tracks.iter().rposition(|t| !free(t)).map_or(0, |top| top + 1);
    q.video_tracks.iter().skip(over).find(|t| !t.locked).map(|t| t.id)
}

/// Puts a look on a part of the sequence without cutting the clips: an adjustment layer over them, which moves and trims
/// like a clip.
fn add(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "effects.addLook";
    let id = str_p(p, "look").unwrap_or_default();
    let look = find(id).ok_or_else(|| bad(CMD, format!("unknown look `{id}`")))?;
    let length = f64_p(p, "length").filter(|v| v.is_finite()).unwrap_or(PART_DEFAULT);
    let strength = f64_p(p, "strength").filter(|v| v.is_finite()).unwrap_or(100.0);
    let at = crate::commands::sequence_time_p(s, p, "", CMD)?.unwrap_or(s.playhead());
    let q = s.active_sequence().ok_or(EngineError::NoSequence)?;
    let range = part(q, at, length);
    if range.start >= q.duration() {
        return Err(bad(CMD, "there is no picture there: put the playhead, or drop the effect, over a clip"));
    }
    let size = (q.settings.width, q.settings.height);
    let track = part_track(q, range).map_or(json!("new"), |t| json!(t.0));
    let layer = s
        .project
        .items
        .values()
        .find(|i| i.name == LAYER && matches!(i.kind, ItemKind::AdjustmentLayer { width, height, .. } if (width, height) == size))
        .map(|i| i.id);
    let name = str_p(p, "name").unwrap_or(look.name).to_string();
    let clip = s.edit_group("Add Claude Effect", |s| {
        let layer = match layer {
            Some(layer) => layer,
            None => {
                let made = s.execute("file.newAdjustmentLayer", json!({"seconds": PART_SECONDS.end()}))?;
                let layer = made["item"].as_u64().map(ItemId).ok_or_else(|| bad(CMD, "the layer was not made"))?;
                s.edit("Add Claude Effect", |project, _| {
                    if let Some(item) = project.items.get_mut(&layer) {
                        item.name = LAYER.into();
                    }
                    Ok(())
                })?;
                layer
            }
        };
        let placed = s.execute(
            "timeline.place",
            json!({"item": layer.0, "time": range.start.0, "sourceIn": 0, "duration": range.duration.0, "track": track, "audio": false}),
        )?;
        let clip = placed["clips"][0].as_u64().map(ClipId).ok_or_else(|| bad(CMD, "the layer was not placed"))?;
        s.edit_sequence("Add Claude Effect", |q, _, _| {
            if let Some((_, it)) = q.find_item_mut(clip) {
                it.name = name;
            }
            Ok(())
        })?;
        dress(s, &json!({"clips": [clip.0]}), CMD, Some((look, strength)))?;
        Ok(clip)
    })?;
    s.state.selection = vec![clip];
    Ok(json!({"clip": clip.0, "look": look.id, "start": range.start.seconds(), "length": range.duration.seconds()}))
}

pub(crate) fn commands() -> Vec<CommandSpec> {
    let spec = |id, label, params, enabled, run, journal| CommandSpec {
        id,
        label,
        menu: &[],
        shortcut: None,
        params,
        enabled,
        run,
        journal,
        named: crate::commands::NamedKeys::NONE,
    };
    vec![
        spec("effects.looks", "List Claude Effects", "{}", always, list, false),
        spec(
            "effects.applyLook",
            "Apply Claude Effect",
            r#"{"look":"punchZoom|slowZoom|handheld|glitch|retroTape|oldFilm|cinema|dreamGlow|flash|lightLeak","strength":10..200 (per cent, default 100)?,"clips":[id]? (default the selected video clips, else the one under the playhead)}"#,
            has_seq,
            apply,
            true,
        ),
        spec(
            "effects.addLook",
            "Add Claude Effect",
            r#"{"look":id as in effects.applyLook,"seconds":where it starts (default the playhead)?,"length":0.2..60 (seconds, default 3)?,"strength":10..200?,"name":str?} (on a layer over the clips, which are not cut)"#,
            has_seq,
            add,
            true,
        ),
        spec("effects.removeLook", "Remove Claude Effect", r#"{"clips":[id]?}"#, has_seq, remove, true),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> (Session, ClipId) {
        let mut s = Session::default();
        s.execute("file.openDemoProject", json!({})).unwrap();
        let clip = s.active_sequence().unwrap().video_tracks[0].items[0].id;
        s.state.selection = vec![clip];
        (s, clip)
    }

    fn item(s: &Session, clip: ClipId) -> TrackItem {
        s.active_sequence().unwrap().find_item(clip).unwrap().1.clone()
    }

    /// A look swaps with the one before it, leaves the clip's own effects alone and comes off whole.
    #[test]
    fn a_clip_wears_one_look_and_keeps_its_own_effects() {
        let (mut s, clip) = demo();
        s.execute("effects.apply", json!({"effect": "sharpen"})).unwrap();
        let own = item(&s, clip).effects;
        for look in &LOOKS {
            s.execute("effects.applyLook", json!({"look": look.id, "strength": 150})).unwrap();
            let it = item(&s, clip);
            assert_eq!(worn(&it).map(|(l, k)| (l.id, k)), Some((look.id, 150.0)));
            assert_eq!(it.effects[..own.len()], own[..], "{}", look.id);
            assert_eq!(it.effects.len(), own.len() + look.effects(100.0).len(), "{}", look.id);
        }
        s.execute("effects.removeLook", json!({})).unwrap();
        assert_eq!(item(&s, clip).effects, own);
        assert!(s.execute("effects.removeLook", json!({})).is_err());
        assert!(s.execute("effects.applyLook", json!({"look": "nope"})).is_err());
    }

    /// Every value a look sets exists on its effect, and strength changes it: a renamed parameter would do nothing, silently.
    #[test]
    fn looks_change_their_effects_and_follow_strength() {
        for look in &LOOKS {
            let (weak, strong) = (look.effects(50.0), look.effects(150.0));
            for (a, b) in weak.iter().zip(&strong) {
                assert!(a.def().is_some(), "{}: no effect {}", look.id, a.effect);
                let ours: Vec<&String> = a.params.keys().filter(|k| *k != LOOK).collect();
                assert!(ours.iter().all(|k| b.params.contains_key(*k)));
            }
            let plain = |fx: &[EffectInstance]| {
                fx.iter()
                    .map(|e| {
                        let mut e = e.clone();
                        e.params.remove(LOOK);
                        e
                    })
                    .collect::<Vec<_>>()
            };
            assert_ne!(plain(&weak), plain(&strong), "{}", look.id);
        }
    }

    /// A part leaves the clips whole, lies over all of them, and comes off with one undo.
    #[test]
    fn a_part_lies_over_the_clips_without_cutting_them() {
        let (mut s, _) = demo();
        let before = s.active_sequence().unwrap().clone();
        let r = s.execute("effects.addLook", json!({"look": "cinema", "seconds": 1.0, "length": 2.0, "strength": 80})).unwrap();
        let clip = ClipId(r["clip"].as_u64().unwrap());
        let q = s.active_sequence().unwrap().clone();
        let (_, it) = q.find_item(clip).unwrap();
        assert_eq!(worn(it).map(|(look, k)| (look.id, k)), Some(("cinema", 80.0)));
        let at = q.video_tracks.iter().position(|t| t.items.iter().any(|i| i.id == clip)).unwrap();
        let range = TimeRange::new(it.start, it.duration);
        assert!(q.video_tracks[at + 1..].iter().all(|t| edit::track_range_empty(t, range)), "nothing covers it");
        for (old, new) in before.video_tracks.iter().zip(&q.video_tracks) {
            assert!(old.items.iter().all(|i| new.items.contains(i)), "no clip was cut");
        }
        // a second one over it goes higher, from the same project item
        let items = s.project.items.len();
        s.execute("effects.addLook", json!({"look": "flash", "seconds": 1.5})).unwrap();
        assert_eq!(s.project.items.len(), items);
        s.execute("edit.undo", json!({})).unwrap();
        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(s.active_sequence().unwrap().video_tracks, before.video_tracks);
        assert!(s.execute("effects.addLook", json!({"look": "flash", "seconds": 1e6})).is_err());
    }

    /// A look on a part changes the picture inside the part and nothing outside it.
    #[test]
    fn a_part_shows_its_look_only_where_it_lies() {
        let (mut s, _) = demo();
        let (start, length) = (1.0, 2.0);
        let picture = |s: &Session, seconds: f64| {
            let provider = s.media.provider(s.project.clone(), s.services.clone());
            let seq = s.state.active_sequence.unwrap();
            let opts = filmcraft_render::RenderOptions { scale: 0.1, ..Default::default() };
            filmcraft_render::render_sequence(&s.project, seq, Tick((seconds * TICKS_PER_SECOND as f64) as i64), opts, &provider).px
        };
        let plain = [picture(&s, 0.5), picture(&s, 1.2), picture(&s, 3.5)];
        for look in &LOOKS {
            s.execute("effects.addLook", json!({"look": look.id, "seconds": start, "length": length, "strength": 150})).unwrap();
            assert!(plain[0] == picture(&s, 0.5) && plain[2] == picture(&s, 3.5), "{}: outside", look.id);
            assert!(plain[1] != picture(&s, 1.2), "{}: inside", look.id);
            s.execute("edit.undo", json!({})).unwrap();
        }
    }

    /// These looks play on the graphics card, on a clip and on a part. An effect it does not run sends the whole frame of a
    /// part to the processor, many times slower.
    #[test]
    fn the_light_looks_stay_on_the_graphics_card() {
        use filmcraft_render::plan::{DeviceCaps, FramePlan, plan_frame};
        let (mut s, _) = demo();
        for look in ["punchZoom", "slowZoom", "cinema", "flash"] {
            s.execute("effects.addLook", json!({"look": look, "seconds": 1.0, "length": 2.0})).unwrap();
            let provider = s.media.provider(s.project.clone(), s.services.clone());
            let opts = filmcraft_render::RenderOptions { scale: 0.1, ..Default::default() };
            let plan = plan_frame(&s.project, s.state.active_sequence.unwrap(), Tick(TICKS_PER_SECOND * 3 / 2), opts, DeviceCaps::ALL, &provider);
            assert!(!matches!(plan, FramePlan::Image(_)), "{look}");
            s.execute("edit.undo", json!({})).unwrap();
        }
    }

    /// With nothing selected the look goes to the picture on show.
    #[test]
    fn without_a_selection_the_clip_under_the_playhead_is_used() {
        let (mut s, clip) = demo();
        s.state.selection.clear();
        s.execute("playhead.set", json!({"seconds": 1.0})).unwrap();
        s.execute("effects.applyLook", json!({"look": "flash"})).unwrap();
        let it = item(&s, clip);
        let flash = &it.effects.iter().find(|e| look_of(e).is_some()).unwrap().params["amount"].keyframes;
        assert_eq!(flash[0].time, it.source_in, "the flash starts with the clip");
    }
}
