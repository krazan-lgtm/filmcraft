//! Headless UI tests of the Claude Effects panel: a click puts a look on the selected clip, another swaps it, Remove
//! takes it off, and the panel works in a window of its own.

use crate::support::{Drive, builder, demo_session, driver, launch, start};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use filmcraft_ui_egui::dock::{LayoutExt as _, PanelKind};
use serde_json::json;

driver! {
    Driver;
    const CLICK_SETTLE: usize = 3;
}

impl Driver {
    fn open() -> Self {
        let mut session = demo_session();
        let clip = session.active_sequence().unwrap().video_tracks[0].items[0].id;
        session.state.selection = vec![clip];
        let (harness, tx) = launch(session, builder());
        let mut d = start(Driver { harness, tx });
        d.exec("window.panel.ClaudeEffects", json!({}));
        d.frames(4);
        d
    }

    fn marked(&self, name: &str) -> bool {
        self.harness.query_all_by_label_contains(name).any(|node| node.accesskit_node().is_selected() == Some(true))
    }

    fn look(&self) -> Option<(&'static str, f64)> {
        let q = self.harness.state().session.active_sequence().unwrap();
        filmcraft_engine::looks::worn(&q.video_tracks[0].items[0]).map(|(look, strength)| (look.id, strength))
    }
}

#[test]
fn a_click_puts_a_look_on_the_clip_and_another_swaps_it() {
    let mut d = Driver::open();
    assert!(!d.ids("program.").is_empty(), "the Program monitor stays in view");
    d.click("claudeEffects.looks.punchZoom");
    assert_eq!(d.look(), Some(("punchZoom", 100.0)));
    d.exec("effects.applyLook", json!({"look": "punchZoom", "strength": 60}));
    d.frames(2);
    d.click("claudeEffects.looks.slowZoom");
    assert_eq!(d.look(), Some(("slowZoom", 60.0)), "the strength stays for the next look");
    d.click("claudeEffects.remove");
    assert_eq!(d.look(), None);
    d.exec("edit.undo", json!({}));
    assert_eq!(d.look(), Some(("slowZoom", 60.0)));
}

#[test]
fn the_panel_works_in_a_window_of_its_own() {
    let mut d = Driver::open();
    d.click("claudeEffects.float");
    d.frames(3);
    assert!(!d.harness.state().ui.dock.is_docked(PanelKind::ClaudeEffects) && d.harness.state().ui.dock.contains(&PanelKind::ClaudeEffects));
    d.click("claudeEffects.looks.punchZoom");
    assert_eq!(d.look().map(|(id, _)| id), Some("punchZoom"));
}

/// The mark is on the look the target clip wears, not on the last one clicked.
#[test]
fn the_mark_follows_the_clip() {
    let mut d = Driver::open();
    d.click("claudeEffects.looks.punchZoom");
    assert!(d.marked("Punch Zoom"));
    let other = d.harness.state().session.active_sequence().unwrap().video_tracks[0].items[1].id;
    d.exec("timeline.select", json!({"clips": [other.0]}));
    d.frames(3);
    assert!(!d.marked("Punch Zoom"));
}
