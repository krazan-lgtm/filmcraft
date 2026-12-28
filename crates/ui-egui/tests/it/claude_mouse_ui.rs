//! Headless UI tests with real mouse events: Space plays after a press on the Timeline, a control reached with Tab keeps
//! Space, looks and transitions drag from the Claude panels to where they are dropped, and the panel closes again.

use crate::support::{Drive, builder, demo_session, driver, launch, start};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use filmcraft_project::Sequence;
use filmcraft_ui_egui::dock::PanelKind;
use serde_json::json;

driver! {
    Driver;
    const CLICK_SETTLE: usize = 3;
}

impl Driver {
    fn open(panel: Option<&str>) -> Self {
        let mut session = demo_session();
        session.state.selection.clear();
        let (harness, tx) = launch(session, builder());
        let mut d = start(Driver { harness, tx });
        if let Some(panel) = panel {
            d.exec(&format!("window.panel.{panel}"), json!({}));
        }
        d.frames(4);
        d
    }

    fn seq(&self) -> &Sequence {
        self.harness.state().session.active_sequence().unwrap()
    }

    fn rect(&mut self, id: &str) -> Rect {
        let r = self.expect_rect(id).map(|v| v as f32);
        Rect::from_min_size(pos2(r[0], r[1]), vec2(r[2], r[3]))
    }

    fn event(&mut self, event: Event) {
        self.harness.event(event);
        self.frames(1);
    }

    fn button(&mut self, pos: Pos2, pressed: bool) {
        self.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    }

    /// Press at `from`, move to `to` in steps, release there.
    fn mouse(&mut self, from: Pos2, to: Pos2) {
        self.event(Event::PointerMoved(from));
        self.button(from, true);
        if from != to {
            for step in 1..=6 {
                self.event(Event::PointerMoved(from + (to - from) * (step as f32 / 6.0)));
            }
            self.frames(2);
        }
        self.button(to, false);
        self.frames(3);
    }

    fn key(&mut self, key: Key) {
        for pressed in [true, false] {
            self.event(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
        }
        self.frames(1);
    }

    /// Whether Space starts or stops playback now.
    fn space_plays(&mut self) -> bool {
        let before = self.harness.state().playback.playing;
        self.key(Key::Space);
        let toggled = self.harness.state().playback.playing != before;
        self.harness.state_mut().stop();
        self.frames(1);
        toggled
    }
}

#[test]
fn space_plays_after_the_mouse_worked_on_the_timeline() {
    let mut d = Driver::open(None);
    let clip = d.seq().video_tracks[0].items[1].id;
    let clip = d.rect(&format!("timeline.clip.{}", clip.0));
    let at = clip.center();
    for (what, from, to) in [
        ("a click on a clip", at, at),
        ("a moved clip", at, at + vec2(30.0, 0.0)),
        ("a trimmed clip", clip.right_center() - vec2(2.0, 0.0), clip.right_center() - vec2(25.0, 0.0)),
    ] {
        d.mouse(from, to);
        assert!(d.space_plays(), "after {what}");
    }
    for id in ["timeline.track.V1.locked", "timeline.track.V1.enabled", "timeline.track.A1.muted", "timeline.tab"] {
        let id = if id == "timeline.tab" { d.ids("timeline.tab.").remove(0) } else { id.to_string() };
        let at = d.rect(&id).center();
        d.mouse(at, at);
        assert!(d.space_plays(), "after a click on {id}");
    }
}

/// Tab shows where the keys go: there Space is the control's, as assistive technology expects.
#[test]
fn a_track_button_reached_by_the_keyboard_keeps_space() {
    let mut d = Driver::open(None);
    let at = d.rect("timeline.track.V1.locked").center();
    d.mouse(at, at);
    for _ in 0..4 {
        d.key(Key::Tab);
    }
    assert!(d.harness.ctx.memory(|m| m.focused()).is_some(), "Tab gives some control the keyboard");
    assert!(!d.space_plays());
}

#[test]
fn a_look_dropped_on_the_timeline_covers_that_part_only() {
    let mut d = Driver::open(Some("ClaudeEffects"));
    d.click("claudeEffects.scope.part");
    let tile = d.rect("claudeEffects.looks.punchZoom").center();
    let clip = d.seq().video_tracks[0].items[2].clone();
    let over = d.rect(&format!("timeline.clip.{}", clip.id.0)).center();
    let before: Vec<_> = d.seq().video_tracks.iter().map(|t| t.items.len()).collect();
    d.mouse(tile, over);
    let layers: Vec<_> =
        d.seq().video_tracks.iter().flat_map(|t| &t.items).filter_map(|it| filmcraft_engine::looks::worn(it).map(|w| (w.0.id, it.start))).collect();
    let [(look, start)] = layers.as_slice() else { panic!("one layer, not {layers:?}") };
    assert_eq!(*look, "punchZoom");
    assert!(clip.start < *start && *start < clip.end(), "it starts where it was dropped");
    let after: usize = d.seq().video_tracks.iter().map(|t| t.items.len()).sum();
    assert_eq!(after, before.iter().sum::<usize>() + 1, "no clip was cut");
}

/// The press that starts a drag applies nothing to the clip that is selected.
#[test]
fn a_look_dropped_on_a_clip_leaves_the_selected_one_alone() {
    let mut d = Driver::open(Some("ClaudeEffects"));
    let (chosen, other) = (d.seq().video_tracks[0].items[0].id, d.seq().video_tracks[0].items[2].id);
    d.exec("timeline.select", json!({"clips": [chosen.0]}));
    d.frames(3);
    let tile = d.rect("claudeEffects.looks.cinema").center();
    let over = d.rect(&format!("timeline.clip.{}", other.0)).center();
    d.mouse(tile, over);
    let worn = |d: &Driver, clip| filmcraft_engine::looks::worn(d.seq().find_item(clip).unwrap().1).map(|w| w.0.id);
    assert_eq!((worn(&d, chosen), worn(&d, other)), (None, Some("cinema")));
}

#[test]
fn a_transition_dropped_on_a_clip_goes_to_its_nearer_cut() {
    let mut d = Driver::open(Some("ClaudeTransitions"));
    let q = d.seq().clone();
    let pair = q.video_tracks[0].items.windows(2).rfind(|p| p[0].end() == p[1].start).unwrap();
    let from = d.rect(&format!("timeline.clip.{}", pair[0].id.0));
    let tile = d.rect("claudeTransitions.templates.spinRound").center();
    d.mouse(tile, pos2(from.right() - from.width() * 0.2, from.center().y));
    let on = d.seq().video_tracks[0].transitions.iter().find(|t| t.from == Some(pair[0].id) && t.to == Some(pair[1].id)).cloned();
    let wanted = filmcraft_engine::transition_templates::find("spinRound").unwrap().effect().unwrap().effect;
    assert_eq!(on.map(|t| t.effect.effect), Some(wanted));
}

#[test]
fn closing_a_claude_panel_brings_back_the_one_it_covered() {
    let mut d = Driver::open(None);
    let docked = |d: &Driver| PanelKind::ALL.into_iter().filter(|p| d.harness.state().ui.dock.contains(p)).collect::<Vec<_>>();
    let before = docked(&d);
    d.exec("window.panel.ClaudePodcast", json!({}));
    d.frames(3);
    d.click("claudePodcast.close");
    d.frames(3);
    assert_eq!(docked(&d), before);
}
