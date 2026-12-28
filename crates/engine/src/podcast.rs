//! Claude Podcast: a recorded voice cleaned, evened out and brought to a listening loudness, in one click.
//!
//! A preset is a set of Essential Sound settings for speech, so what it does is ordinary clip effects that Effect
//! Controls and the Essential Sound panel show and change, and the mixer, playback and export need nothing new. The
//! preset and its strength are the settings' preset name ([`worn`]), which any change by hand clears. It works on the
//! CPU with FilmCraft's own signal processing; nothing is downloaded and no sound leaves the computer.
//!
//! Commands: `podcast.presets`, `podcast.apply`, `podcast.compare`, `podcast.remove`.

use filmcraft_audio_dsp::LoudnessMeter;
use filmcraft_project::essential::{self as es, AudioType, EssentialSound, Slot};
use filmcraft_project::{ClipId, TrackItem};
use filmcraft_render::SourceProvider;
use serde_json::{Value, json};

use crate::commands::{CommandSpec, always, bad, bool_p, f64_p, has_seq, str_p};
use crate::{EngineError, Result, Session};

/// The strength range, in per cent of the preset as designed.
pub const STRENGTH: std::ops::RangeInclusive<f64> = 25.0..=150.0;
/// The loudness a voice is brought to unless told otherwise, in LUFS: what podcasts are commonly published at.
pub const TARGET_LUFS: f64 = -16.0;
/// The highest sample the loudness gain may make, in dBFS.
const CEILING_DB: f64 = -1.0;
/// Loudness is read from this many stretches of a long clip, this long each: an hour is not processed for one number.
const STRETCHES: i64 = 6;
const STRETCH_S: i64 = 10;
/// What the settings' preset name starts with, before the preset's name and strength.
const TAG: &str = "Claude Podcast";

/// One ready-made voice treatment. Amounts are Essential Sound's, 0 to 10; 0 leaves the effect out.
#[derive(Clone, Copy, Debug)]
pub struct Preset {
    /// Stable name in commands.
    pub id: &'static str,
    /// English name; the interface translates it.
    pub name: &'static str,
    /// When to use it, in English.
    pub description: &'static str,
    noise: f64,
    rumble: f64,
    deess: f64,
    echo: f64,
    dynamics: f64,
    eq: (&'static str, f64),
    enhance: f64,
}

pub const PRESETS: [Preset; 6] = [
    Preset {
        id: "studio",
        name: "Studio Voice",
        description: "A good start for most recordings.",
        noise: 4.0,
        rumble: 4.0,
        deess: 3.0,
        echo: 2.5,
        dynamics: 5.0,
        eq: ("Balanced Voice", 6.0),
        enhance: 0.0,
    },
    Preset {
        id: "noisyRoom",
        name: "Noisy Room",
        description: "Fan, air conditioning or street behind the voice.",
        noise: 8.0,
        rumble: 6.0,
        deess: 2.0,
        echo: 2.0,
        dynamics: 4.0,
        eq: ("Balanced Voice", 5.0),
        enhance: 0.0,
    },
    Preset {
        id: "echoRoom",
        name: "Echo Room",
        description: "An empty room that makes the voice sound far away.",
        noise: 3.0,
        rumble: 4.0,
        deess: 2.0,
        echo: 7.0,
        dynamics: 3.0,
        eq: ("Clear Muddiness", 6.0),
        enhance: 0.0,
    },
    Preset {
        id: "phoneMic",
        name: "Phone Microphone",
        description: "Thin or dull sound from a phone or a laptop.",
        noise: 5.0,
        rumble: 5.0,
        deess: 3.0,
        echo: 4.0,
        dynamics: 6.0,
        eq: ("Warm Voice", 8.0),
        enhance: 4.0,
    },
    Preset {
        id: "deepHost",
        name: "Deep Host",
        description: "A close, full voice, even from word to word.",
        noise: 4.0,
        rumble: 1.0,
        deess: 5.0,
        echo: 3.0,
        dynamics: 8.0,
        eq: ("Warm Voice", 10.0),
        enhance: 0.0,
    },
    Preset {
        id: "lightTouch",
        name: "Light Touch",
        description: "Only what a good recording needs: rumble out, volume even.",
        noise: 0.0,
        rumble: 3.0,
        deess: 2.0,
        echo: 0.0,
        dynamics: 3.0,
        eq: ("Balanced Voice", 3.0),
        enhance: 0.0,
    },
];

/// The preset called `id`.
pub fn find(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|preset| preset.id == id)
}

impl Preset {
    /// The preset at `strength` per cent, on top of what `old` holds that is not the preset's business (Clip Volume, Mute).
    fn settings(&self, strength: f64, old: Option<&EssentialSound>) -> EssentialSound {
        let slot = |amount: f64| Slot { on: amount > 0.0, amount: (amount * strength / 100.0).clamp(0.0, 10.0) };
        let mut s = EssentialSound::new(AudioType::Dialogue);
        s.preset = format!("{TAG} · {} · {strength:.0}%", self.name);
        s.repair.noise = slot(self.noise);
        s.repair.rumble = slot(self.rumble);
        s.repair.deess = slot(self.deess);
        s.repair.reverb = slot(self.echo);
        s.clarity.dynamics = slot(self.dynamics);
        s.clarity.eq_preset = self.eq.0.to_string();
        s.clarity.eq = slot(self.eq.1);
        s.clarity.enhance = slot(self.enhance);
        if let Some(old) = old {
            s.volume = old.volume.clone();
            s.mute = old.mute;
        }
        s
    }
}

/// What Claude Podcast does to a clip.
#[derive(Clone, Copy, Debug)]
pub struct Worn {
    pub preset: &'static Preset,
    /// Per cent.
    pub strength: f64,
    /// The loudness asked for, in LUFS.
    pub target: f64,
    /// False while [`compare`] plays the clip without it.
    pub on: bool,
}

/// The preset a clip wears. `None` once a setting of it was changed by hand.
pub fn worn(it: &TrackItem) -> Option<Worn> {
    let s = it.essential.as_ref()?;
    let mut parts = s.preset.split(" · ");
    if parts.next() != Some(TAG) {
        return None;
    }
    let name = parts.next()?;
    let preset = PRESETS.iter().find(|preset| preset.name == name)?;
    let strength = parts.next()?.strip_suffix('%')?.parse().ok()?;
    Some(Worn { preset, strength, target: s.loudness.target_lufs.unwrap_or(TARGET_LUFS), on: s.repair.enabled || s.clarity.enabled })
}

/// The clips a preset goes to: those named or selected, with the sound linked to a selected picture; with nothing
/// selected, the first voice under the playhead (not a clip marked as music, effects or ambience).
pub fn targets(s: &Session, p: &Value) -> Vec<ClipId> {
    let Some(q) = s.active_sequence() else { return Vec::new() };
    let open = |clip: &ClipId| q.audio_tracks.iter().any(|t| !t.locked && t.items.iter().any(|i| i.id == *clip));
    let named = crate::essential_sound::targets(s, p);
    if !named.is_empty() || p.get("clips").is_some() || !s.state.selection.is_empty() {
        return named.into_iter().filter(open).collect();
    }
    let at = s.playhead();
    let voice = |i: &&TrackItem| i.enabled && i.start <= at && at < i.end() && i.essential.as_ref().is_none_or(|e| e.kind == AudioType::Dialogue);
    q.audio_tracks.iter().filter(|t| !t.locked).find_map(|t| t.items.iter().find(voice)).map(|i| i.id).into_iter().collect()
}

/// Integrated loudness (LUFS) and highest sample (dBFS) of a clip as it plays, read from stretches spread over it.
fn measure(it: &TrackItem, rate: u32, sources: &dyn SourceProvider) -> Option<(f64, f64)> {
    let (from, to) = (it.start.to_units_floor(i64::from(rate)), it.end().to_units_floor(i64::from(rate)));
    let stretch = STRETCH_S * i64::from(rate);
    let mono = filmcraft_render::audio::clip_is_mono(it, sources)?;
    let mut meter = LoudnessMeter::new(f64::from(rate), if mono { 1 } else { 2 });
    let mut peak = 0.0f32;
    let short = to - from <= stretch * STRETCHES;
    let starts: Vec<i64> = if short {
        (0..(to - from).div_euclid(stretch) + 1).map(|n| from + n * stretch).collect()
    } else {
        (0..STRETCHES).map(|n| from + (to - from - stretch) * n / (STRETCHES - 1)).collect()
    };
    for start in starts {
        let len = (to - start).clamp(0, stretch);
        if len == 0 {
            continue;
        }
        let [l, r] = filmcraft_render::audio::clip_signal(it, start, usize::try_from(len).ok()?, rate, sources)?;
        peak = l.iter().chain(&r).fold(peak, |peak, v| peak.max(v.abs()));
        if mono {
            let m: Vec<f32> = l.iter().zip(&r).map(|(a, b)| 0.5 * (a + b)).collect();
            meter.process(&[&m]);
        } else {
            meter.process(&[&l, &r]);
        }
    }
    let loudness = meter.integrated();
    (loudness.is_finite() && peak > 0.0).then(|| (loudness, 20.0 * f64::from(peak).log10()))
}

fn list(_: &mut Session, _: &Value) -> Result<Value> {
    let all: Vec<Value> = PRESETS.iter().map(|p| json!({"id": p.id, "name": p.name, "description": p.description})).collect();
    Ok(json!({"presets": all}))
}

fn asked(s: &Session, p: &Value, command: &'static str) -> Result<Vec<ClipId>> {
    let clips = targets(s, p);
    if clips.is_empty() {
        return Err(bad(command, "select a clip with sound on an unlocked track, or put the playhead over one"));
    }
    Ok(clips)
}

fn apply(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "podcast.apply";
    let id = str_p(p, "preset").unwrap_or_default();
    let preset = find(id).ok_or_else(|| bad(CMD, format!("unknown preset `{id}`")))?;
    let clamped = |key: &str, default: f64, low: f64, high: f64| f64_p(p, key).filter(|v| v.is_finite()).unwrap_or(default).clamp(low, high);
    let strength = clamped("strength", 100.0, *STRENGTH.start(), *STRENGTH.end()).round();
    let target = clamped("target", TARGET_LUFS, -30.0, -9.0);
    let clips = asked(s, p, CMD)?;
    // heard first, as they will be with the preset, then written in one undo step
    let seq = s.active_sequence().ok_or(EngineError::NoSequence)?;
    let rate = seq.settings.sample_rate.max(1);
    let provider = s.media.provider(s.project.clone(), s.services.clone());
    let mut planned: Vec<(ClipId, EssentialSound)> = Vec::new();
    let mut report = Vec::new();
    for it in seq.audio_tracks.iter().flat_map(|t| t.items.iter()).filter(|i| clips.contains(&i.id)) {
        let mut settings = preset.settings(strength, it.essential.as_ref());
        let mut heard = it.clone();
        heard.essential = Some(settings.clone());
        es::apply(&mut heard, it.essential.as_ref(), it.source_in);
        settings.loudness.target_lufs = Some(target);
        let measured = measure(&heard, rate, &provider);
        if let Some((loudness, peak)) = measured {
            settings.loudness.measured_lufs = Some(loudness);
            settings.loudness.gain_db = (target - loudness).min(CEILING_DB - peak);
        }
        report.push(json!({"clip": it.id.0, "measuredLufs": measured.map(|m| m.0), "gainDb": settings.loudness.gain_db,
            "lufs": measured.map(|m| m.0 + settings.loudness.gain_db), "silent": measured.is_none()}));
        planned.push((it.id, settings));
    }
    crate::essential_sound::update(s, CMD, "Apply Claude Podcast", None, &clips, |it, e| {
        if let Some((_, settings)) = planned.iter().find(|(clip, _)| *clip == it.id) {
            *e = Some(settings.clone());
        }
        Ok(())
    })?;
    Ok(json!({"preset": preset.id, "strength": strength, "targetLufs": target, "clips": report}))
}

/// The clips among the asked ones that wear a preset.
fn wearing(s: &Session, p: &Value, command: &'static str) -> Result<Vec<ClipId>> {
    let q = s.active_sequence().ok_or(EngineError::NoSequence)?;
    let clips: Vec<ClipId> = asked(s, p, command)?.into_iter().filter(|clip| q.find_item(*clip).is_some_and(|(_, it)| worn(it).is_some())).collect();
    if clips.is_empty() {
        return Err(bad(command, "the clip has no Claude Podcast preset"));
    }
    Ok(clips)
}

fn compare(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "podcast.compare";
    let on = bool_p(p, "on").ok_or_else(|| bad(CMD, "need `on`"))?;
    let clips = wearing(s, p, CMD)?;
    let label = if on { "Turn On Claude Podcast" } else { "Turn Off Claude Podcast" };
    let n = crate::essential_sound::update(s, CMD, label, None, &clips, |_, e| {
        if let Some(e) = e {
            // the loudness gain stays: the ear takes the louder of two for the better one
            e.repair.enabled = on;
            e.clarity.enabled = on;
        }
        Ok(())
    })?;
    Ok(json!({"clips": n, "on": on}))
}

fn remove(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "podcast.remove";
    let clips = wearing(s, p, CMD)?;
    let n = crate::essential_sound::update(s, CMD, "Remove Claude Podcast", None, &clips, |_, e| {
        *e = None;
        Ok(())
    })?;
    Ok(json!({"clips": n}))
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
        spec("podcast.presets", "List Claude Podcast Presets", "{}", always, list, false),
        spec(
            "podcast.apply",
            "Apply Claude Podcast",
            r#"{"preset":"studio|noisyRoom|echoRoom|phoneMic|deepHost|lightTouch","strength":25..150 (per cent, default 100)?,"target":lufs (default -16)?,"clips":[id]? (default the selected clips, else the voice under the playhead)}"#,
            has_seq,
            apply,
            true,
        ),
        spec(
            "podcast.compare",
            "Compare Claude Podcast",
            r#"{"on":bool (false plays the clip without the preset; its loudness gain stays),"clips":[id]?}"#,
            has_seq,
            compare,
            true,
        ),
        spec("podcast.remove", "Remove Claude Podcast", r#"{"clips":[id]?}"#, has_seq, remove, true),
    ]
}

#[cfg(test)]
#[path = "podcast_tests.rs"]
mod tests;
