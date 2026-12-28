//! Claude Transitions: ready-made video transitions for the cuts between clips, in one click. A template is a built-in
//! transition with its settings and a length; it stays editable in Effect Controls.
//!
//! The templates go to the cuts the user means ([`targets`]): the selected transitions, edit points or clips, else the cut
//! nearest the playhead, or every cut. A transition already there is swapped and keeps its place and length unless a
//! length is given. A length is held to what the clips around the cut can take, half on each side.
//!
//! Commands: `transitions.templates`, `transitions.applyTemplate`, `transitions.setDuration`, `transitions.copyToAll`,
//! `transitions.clear`.

use filmcraft_edit as edit;
use filmcraft_project::{ClipId, EffectInstance, ParamValue, Sequence, TrackId, Transition, TransitionAlign, TransitionId};
use filmcraft_time::{TICKS_PER_SECOND, Tick};
use serde_json::{Value, json};

use crate::commands::{CommandSpec, always, bad, f64_p, has_seq, str_p};
use crate::{EngineError, Result, Session};

/// The lengths a transition can be given, in seconds.
pub const SECONDS: std::ops::RangeInclusive<f64> = 0.1..=3.0;

/// One ready-made transition.
#[derive(Clone, Copy, Debug)]
pub struct Template {
    /// Stable name in commands.
    pub id: &'static str,
    /// English name; the interface translates it.
    pub name: &'static str,
    /// What it does, in English.
    pub description: &'static str,
    /// The built-in transition, its number settings, and its length in seconds.
    transition: &'static str,
    settings: &'static [(&'static str, f64)],
    pub seconds: f64,
}

const fn template(
    id: &'static str,
    name: &'static str,
    description: &'static str,
    transition: &'static str,
    settings: &'static [(&'static str, f64)],
    seconds: f64,
) -> Template {
    Template { id, name, description, transition, settings, seconds }
}

pub const TEMPLATES: [Template; 10] = [
    template("softFade", "Soft Fade", "One picture melts into the next. Goes with anything.", "cross_dissolve", &[], 0.8),
    template("blackFade", "Black Fade", "Down to black and up again. For a change of scene or time.", "dip_to_black", &[], 1.0),
    template("whiteFlash", "White Flash", "A quick white burst. For cuts on the beat.", "flash", &[("intensity", 100.0)], 0.35),
    template("whipPan", "Whip Pan", "The camera seems to whip sideways to the next picture.", "whip", &[("blur", 90.0)], 0.4),
    template("zoomThrough", "Zoom Through", "Dives into one picture and out of the next.", "cross_zoom", &[("strength", 75.0)], 0.5),
    template("spinRound", "Spin Round", "The picture spins with blur into the next.", "radial_blur", &[("angle", 90.0)], 0.5),
    template("glitchCut", "Glitch Cut", "Digital breakup between the pictures.", "glitch", &[("amount", 75.0)], 0.4),
    template("slidePush", "Slide Push", "The next picture pushes this one out.", "push", &[("motion_blur", 0.0)], 0.5),
    template("blurMelt", "Blur Melt", "Out of focus and back in on the next picture.", "blur_dissolve", &[("blur", 70.0)], 0.7),
    template("lightBurn", "Light Burn", "Warm light washes over the cut.", "light_leak", &[("amount", 90.0)], 0.8),
];

/// The template called `id`.
pub fn find(id: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|template| template.id == id)
}

impl Template {
    /// The template that uses the built-in transition of `effect`.
    pub fn of(effect: &EffectInstance) -> Option<&'static Template> {
        TEMPLATES.iter().find(|template| template.transition == effect.effect)
    }

    /// The transition with the template's settings. `None` if this build lacks it, which a test rules out.
    pub fn effect(&self) -> Option<EffectInstance> {
        let def = filmcraft_project::vtransition::find_transition(self.transition, filmcraft_project::EffectKind::VideoTransition)?;
        let mut e = def.instance();
        for (id, value) in self.settings {
            e.params.get_mut(*id)?.value = ParamValue::Float(*value);
        }
        Some(e)
    }
}

/// A cut where one clip follows another, and the transition on it.
#[derive(Clone, Debug)]
pub struct Cut {
    pub track: TrackId,
    pub from: ClipId,
    pub to: ClipId,
    pub at: Tick,
    /// The longest transition that leaves both clips room for one at their other ends.
    room: Tick,
    pub transition: Option<Transition>,
}

/// Every cut between touching clips on the unlocked video tracks, the top track first.
fn cuts(q: &Sequence) -> Vec<Cut> {
    let mut out = Vec::new();
    for t in q.video_tracks.iter().rev().filter(|t| !t.locked) {
        for pair in t.items.windows(2) {
            let [a, b] = pair else { continue };
            if a.end() != b.start {
                continue;
            }
            let transition = t.transitions.iter().find(|x| x.from == Some(a.id) && x.to == Some(b.id)).cloned();
            out.push(Cut { track: t.id, from: a.id, to: b.id, at: b.start, room: a.duration.min(b.duration), transition });
        }
    }
    out
}

/// The cuts a template goes to. With clips selected: the cuts between them, or for one clip (or clips apart) the cut of
/// theirs nearest the playhead.
pub fn targets(s: &Session) -> Vec<Cut> {
    let Some(q) = s.active_sequence() else { return Vec::new() };
    let all = cuts(q);
    let keep = |wanted: &dyn Fn(&Cut) -> bool| all.iter().filter(|cut| wanted(cut)).cloned().collect::<Vec<_>>();
    let nearest = |cuts: Vec<Cut>| cuts.into_iter().min_by_key(|cut| (cut.at - s.playhead()).abs()).into_iter().collect::<Vec<_>>();
    let on_transition = keep(&|cut| cut.transition.as_ref().is_some_and(|t| s.state.transition_selection.contains(&t.id)));
    if !on_transition.is_empty() {
        return on_transition;
    }
    let on_edit = keep(&|cut| s.state.edit_points.iter().any(|e| e.clip == if e.out { cut.from } else { cut.to }));
    if !on_edit.is_empty() {
        return on_edit;
    }
    let chosen = |clip: &ClipId| s.state.selection.contains(clip);
    let between = keep(&|cut| chosen(&cut.from) && chosen(&cut.to));
    if !between.is_empty() {
        return between;
    }
    let beside = keep(&|cut| chosen(&cut.from) || chosen(&cut.to));
    nearest(if beside.is_empty() { all } else { beside })
}

/// The cut on `track` that a drop at `at` means: the nearest one of the clip there.
pub fn cut_at(q: &Sequence, track: TrackId, at: Tick) -> Option<Cut> {
    let clip = q.track(track)?.items.iter().find(|i| i.start <= at && at < i.end())?.id;
    cuts(q).into_iter().filter(|cut| cut.track == track && (cut.from == clip || cut.to == clip)).min_by_key(|cut| (cut.at - at).abs())
}

/// The cuts of a command: the one after clip `"from"`, every one with `"all": true`, else the [`targets`].
fn asked(s: &Session, p: &Value, command: &'static str) -> Result<Vec<Cut>> {
    let q = s.active_sequence().ok_or(EngineError::NoSequence)?;
    let found = match p.get("from").and_then(Value::as_u64) {
        Some(from) => cuts(q).into_iter().filter(|cut| cut.from == ClipId(from)).collect(),
        None if p.get("all").and_then(Value::as_bool) == Some(true) => cuts(q),
        None => targets(s),
    };
    if found.is_empty() {
        return Err(bad(command, "there is no cut between two touching clips on an unlocked video track"));
    }
    Ok(found)
}

fn seconds_p(p: &Value) -> Option<f64> {
    f64_p(p, "seconds").filter(|v| v.is_finite()).map(|v| v.clamp(*SECONDS.start(), *SECONDS.end()))
}

/// Put a transition on each cut: `new` (and whether it runs in reverse), or without one the transition already there at a new length.
fn put(
    s: &mut Session,
    cuts: Vec<Cut>,
    new: Option<(&EffectInstance, bool)>,
    seconds: Option<f64>,
    default: f64,
    label: &str,
    command: &'static str,
) -> Result<Value> {
    let rate = s.sequence_rate();
    let mut planned = Vec::new();
    for cut in cuts {
        let Some(effect) = new.map(|(effect, _)| effect.clone()).or_else(|| cut.transition.as_ref().map(|t| t.effect.clone())) else { continue };
        let reverse = new.map_or_else(|| cut.transition.as_ref().is_some_and(|t| t.reverse), |(_, reverse)| reverse);
        let (start, duration, align) = match (&cut.transition, seconds) {
            (Some(old), None) => (old.start, old.duration, old.align),
            _ => {
                let wanted = seconds.unwrap_or(default);
                let duration = rate.snap(Tick((wanted * TICKS_PER_SECOND as f64) as i64).min(cut.room)).max(rate.tick_of(1)).min(cut.room);
                (rate.snap(cut.at - duration.mul_ratio(1, 2)), duration, TransitionAlign::CenterAtCut)
            }
        };
        let old = cut.transition.as_ref().map(|t| t.id);
        let transition = Transition { id: TransitionId(0), effect, start, duration, from: Some(cut.from), to: Some(cut.to), align, reverse };
        planned.push((cut.track, old, transition));
    }
    if planned.is_empty() {
        return Err(bad(command, "there is no transition on the cut"));
    }
    let ids = s.edit_sequence(label, |q, ctx, state| {
        let mut ids = Vec::new();
        for (track, old, transition) in planned {
            if let Some(old) = old {
                edit::transitions::remove(q, &[old])?;
            }
            let id = edit::add_transition(q, track, transition, ctx)?;
            // a selected transition stays selected in its new form
            for selected in state.transition_selection.iter_mut().filter(|x| Some(**x) == old) {
                *selected = id;
            }
            ids.push(id.0);
        }
        Ok(ids)
    })?;
    Ok(json!({"transitions": ids}))
}

fn list(_: &mut Session, _: &Value) -> Result<Value> {
    let all: Vec<Value> = TEMPLATES.iter().map(|t| json!({"id": t.id, "name": t.name, "description": t.description, "seconds": t.seconds})).collect();
    Ok(json!({"templates": all}))
}

fn apply(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "transitions.applyTemplate";
    let id = str_p(p, "template").unwrap_or_default();
    let template = find(id).ok_or_else(|| bad(CMD, format!("unknown template `{id}`")))?;
    let cuts = asked(s, p, CMD)?;
    let effect = template.effect().ok_or_else(|| bad(CMD, "this build does not have that transition"))?;
    put(s, cuts, Some((&effect, false)), seconds_p(p), template.seconds, "Apply Claude Transition", CMD)
}

/// The target cut's transition, settings and length included, on every cut.
fn copy_to_all(s: &mut Session, _: &Value) -> Result<Value> {
    const CMD: &str = "transitions.copyToAll";
    let model = targets(s).into_iter().find_map(|cut| cut.transition).ok_or_else(|| bad(CMD, "there is no transition on the cut"))?;
    let seconds = model.duration.0 as f64 / TICKS_PER_SECOND as f64;
    let cuts = asked(s, &json!({"all": true}), CMD)?;
    put(s, cuts, Some((&model.effect, model.reverse)), Some(seconds), seconds, "Use Transition on Every Cut", CMD)
}

fn set_duration(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "transitions.setDuration";
    let seconds = seconds_p(p).ok_or_else(|| bad(CMD, "need `seconds`"))?;
    let cuts = asked(s, p, CMD)?;
    put(s, cuts, None, Some(seconds), seconds, "Set Transition Duration", CMD)
}

fn clear(s: &mut Session, p: &Value) -> Result<Value> {
    const CMD: &str = "transitions.clear";
    let ids: Vec<u64> = asked(s, p, CMD)?.into_iter().filter_map(|cut| cut.transition.map(|t| t.id.0)).collect();
    if ids.is_empty() {
        return Err(bad(CMD, "there is no transition on the cut"));
    }
    s.execute("sequence.removeTransition", json!({"transitions": ids}))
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
        spec("transitions.templates", "List Claude Transitions", "{}", always, list, false),
        spec(
            "transitions.applyTemplate",
            "Apply Claude Transition",
            r#"{"template":"softFade|blackFade|whiteFlash|whipPan|zoomThrough|spinRound|glitchCut|slidePush|blurMelt|lightBurn","seconds":0.1..3?,"from":clip (the cut after it)?,"all":bool (every cut; default the selected cuts, else the one nearest the playhead)?}"#,
            has_seq,
            apply,
            true,
        ),
        spec("transitions.copyToAll", "Use Transition on Every Cut", "{}", has_seq, copy_to_all, true),
        spec("transitions.setDuration", "Set Transition Duration", r#"{"seconds":0.1..3,"all":bool?}"#, has_seq, set_duration, true),
        spec("transitions.clear", "Remove Transitions from Cuts", r#"{"all":bool?}"#, has_seq, clear, true),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> Session {
        let mut s = Session::default();
        s.execute("file.openDemoProject", json!({})).unwrap();
        s.state.selection.clear();
        s.state.transition_selection.clear();
        s
    }

    fn all(s: &Session) -> Vec<Cut> {
        cuts(s.active_sequence().unwrap())
    }

    /// Every template exists, goes on in one step at the cut nearest the playhead, and the next one takes its place.
    #[test]
    fn a_cut_has_one_transition_and_a_swap_keeps_its_length() {
        let mut s = demo();
        let clean = all(&s).into_iter().find(|cut| cut.transition.is_none()).expect("a cut without a transition");
        s.set_playhead(clean.at + Tick(TICKS_PER_SECOND / 3));
        let count = all(&s).iter().filter(|cut| cut.transition.is_some()).count();
        let on_cut = |s: &Session| all(s).into_iter().find(|cut| cut.at == clean.at && cut.track == clean.track).and_then(|cut| cut.transition);
        s.execute("transitions.applyTemplate", json!({"template": "softFade", "seconds": 0.6})).unwrap();
        let length = on_cut(&s).unwrap().duration;
        for template in &TEMPLATES {
            s.execute("transitions.applyTemplate", json!({"template": template.id})).unwrap();
            let t = on_cut(&s).unwrap();
            assert_eq!((t.effect.effect.as_str(), t.duration), (template.transition, length), "{}", template.id);
            assert_eq!(all(&s).iter().filter(|cut| cut.transition.is_some()).count(), count + 1);
        }
        s.execute("transitions.setDuration", json!({"seconds": 0.2})).unwrap();
        assert!(on_cut(&s).unwrap().duration < length);
        s.execute("transitions.clear", json!({})).unwrap();
        assert!(on_cut(&s).is_none());
        assert!(s.execute("transitions.clear", json!({})).is_err());
        s.execute("edit.undo", json!({})).unwrap();
        assert!(on_cut(&s).is_some());
    }

    /// On every cut at the longest length, transitions stay inside their clips and off each other, locked tracks untouched.
    #[test]
    fn every_cut_at_the_longest_length_still_fits() {
        let mut s = demo();
        s.execute("transitions.applyTemplate", json!({"template": "whipPan", "seconds": 1e9, "all": true})).unwrap();
        assert!(all(&s).iter().all(|cut| cut.transition.is_some()));
        for t in &s.active_sequence().unwrap().video_tracks {
            for pair in t.transitions.windows(2) {
                assert!(pair[0].from.is_none() || pair[1].to.is_none() || pair[0].end() <= pair[1].start + s.sequence_rate().tick_of(1), "{pair:?}");
            }
        }
        let q = s.state.active_sequence.unwrap();
        for t in &mut std::sync::Arc::make_mut(&mut s.project).sequence_mut(q).unwrap().video_tracks {
            t.locked = true;
        }
        assert!(s.execute("transitions.applyTemplate", json!({"template": "whipPan", "all": true})).is_err());
    }

    /// A named cut gets the transition whatever is selected, and a drop means the nearer end of the clip it falls on.
    #[test]
    fn a_dropped_transition_goes_to_the_cut_under_it() {
        let mut s = demo();
        let cut = all(&s).pop().unwrap();
        let q = s.active_sequence().unwrap();
        let (from, to) = (q.find_item(cut.from).unwrap().1, q.find_item(cut.to).unwrap().1);
        let near = [from.end() - from.duration.mul_ratio(1, 4), to.start + to.duration.mul_ratio(1, 4)];
        assert!(near.iter().all(|at| cut_at(q, cut.track, *at).is_some_and(|c| c.at == cut.at)));
        s.set_playhead(Tick::ZERO);
        s.execute("transitions.applyTemplate", json!({"template": "spinRound", "from": cut.from.0})).unwrap();
        let now = all(&s).into_iter().find(|c| c.at == cut.at && c.track == cut.track).unwrap();
        assert_eq!(now.transition.unwrap().effect.effect, find("spinRound").unwrap().transition);
    }

    /// Preparing a transition renders the frames where both its clips show, not the two clips whole.
    #[test]
    fn preparing_a_transition_renders_only_its_frames() {
        let mut s = demo();
        let cut = all(&s).pop().unwrap();
        s.execute("transitions.applyTemplate", json!({"template": "softFade", "from": cut.from.0, "seconds": 0.2})).unwrap();
        let clips = json!([cut.from.0, cut.to.0]);
        let r = s.execute("sequence.renderClips", json!({"clips": clips, "together": true, "wait": true})).unwrap();
        let length = all(&s).into_iter().find(|c| c.from == cut.from).unwrap().transition.unwrap().duration;
        let frames = r["frames"].as_i64().unwrap();
        assert!(frames > 0 && frames <= s.sequence_rate().frame_at(length) + 1, "{frames} frames");
        let segments = s.previews.segments(&s.project, s.state.active_sequence.unwrap());
        let both = segments.iter().filter(|g| g.clips.contains(&cut.from) && g.clips.contains(&cut.to)).collect::<Vec<_>>();
        assert!(!both.is_empty() && both.iter().all(|g| s.previews.is_rendered(g)));
        assert!(s.execute("sequence.renderClips", json!({})).is_err());
    }

    /// Two selected clips mean the cut between them, wherever the playhead is.
    #[test]
    fn selected_clips_choose_the_cut() {
        let mut s = demo();
        let cut = all(&s).pop().unwrap();
        s.set_playhead(Tick::ZERO);
        s.state.selection = vec![cut.from, cut.to];
        assert_eq!(targets(&s).iter().map(|c| c.at).collect::<Vec<_>>(), [cut.at]);
    }
}
