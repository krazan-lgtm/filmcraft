//! Headless UI tests of the Claude Transitions panel: a click puts a transition on the cut by the playhead, one button
//! puts it on every cut, Remove takes it off, and the panel works in a window of its own.

use crate::support::{Drive, builder, demo_session, driver, launch, start};
use filmcraft_engine::transition_templates::targets;
use filmcraft_ui_egui::dock::{LayoutExt as _, PanelKind};
use serde_json::json;

driver! {
    Driver;
    const CLICK_SETTLE: usize = 3;
}

impl Driver {
    fn open() -> Self {
        let mut session = demo_session();
        session.state.selection.clear();
        session.execute("transitions.clear", json!({"all": true})).expect("the demo has transitions");
        let (harness, tx) = launch(session, builder());
        let mut d = start(Driver { harness, tx });
        d.exec("window.panel.ClaudeTransitions", json!({}));
        d.exec("playhead.set", json!({"seconds": 4.6}));
        d.frames(4);
        d
    }

    fn on_cut(&self) -> Option<String> {
        targets(&self.harness.state().session)[0].transition.as_ref().map(|t| t.effect.effect.clone())
    }

    fn cuts_with_one(&self) -> usize {
        let q = self.harness.state().session.active_sequence().unwrap();
        q.video_tracks.iter().flat_map(|t| &t.transitions).filter(|t| t.from.is_some() && t.to.is_some()).count()
    }
}

#[test]
fn a_click_puts_a_transition_on_the_cut_and_a_button_on_every_cut() {
    let mut d = Driver::open();
    assert!(!d.ids("program.").is_empty(), "the Program monitor stays in view");
    d.click("claudeTransitions.templates.softFade");
    assert_eq!(d.on_cut().as_deref(), Some("cross_dissolve"));
    d.click("claudeTransitions.templates.blackFade");
    assert_eq!((d.on_cut().as_deref(), d.cuts_with_one()), (Some("dip_to_black"), 1));
    d.click("claudeTransitions.all");
    assert!(d.cuts_with_one() > 1);
    d.exec("edit.undo", json!({}));
    d.frames(3);
    d.click("claudeTransitions.remove");
    assert_eq!((d.on_cut(), d.cuts_with_one()), (None, 0));
}

#[test]
fn the_panel_works_in_a_window_of_its_own() {
    let mut d = Driver::open();
    d.click("claudeTransitions.float");
    d.frames(3);
    assert!(!d.harness.state().ui.dock.is_docked(PanelKind::ClaudeTransitions) && d.harness.state().ui.dock.contains(&PanelKind::ClaudeTransitions));
    d.click("claudeTransitions.templates.softFade");
    assert_eq!(d.on_cut().as_deref(), Some("cross_dissolve"));
}
