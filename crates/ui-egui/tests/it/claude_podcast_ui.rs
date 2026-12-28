//! Headless UI tests of the Claude Podcast panel: a click treats the selected voice, another swaps the treatment, Compare
//! plays the clip without it, Remove takes it off. The Claude panels share a submenu of Window.

use crate::support::{Drive, builder, demo_session, driver, launch, start};
use filmcraft_ui_egui::dock::{LayoutExt as _, PanelKind};
use serde_json::json;

driver! {
    Driver;
    const CLICK_SETTLE: usize = 3;
}

impl Driver {
    fn open() -> Self {
        let mut session = demo_session();
        let clip = session.active_sequence().unwrap().audio_tracks[0].items[0].id;
        session.state.selection = vec![clip];
        let (harness, tx) = launch(session, builder());
        let mut d = start(Driver { harness, tx });
        d.exec("window.panel.ClaudePodcast", json!({}));
        d.frames(4);
        d
    }

    /// The preset, its strength and whether it is heard.
    fn worn(&self) -> Option<(&'static str, f64, bool)> {
        let q = self.harness.state().session.active_sequence().unwrap();
        filmcraft_engine::podcast::worn(&q.audio_tracks[0].items[0]).map(|worn| (worn.preset.id, worn.strength, worn.on))
    }
}

#[test]
fn a_click_treats_the_voice_and_another_swaps_the_treatment() {
    let mut d = Driver::open();
    d.click("claudePodcast.preset.studio");
    assert_eq!(d.worn(), Some(("studio", 100.0, true)));
    d.exec("podcast.apply", json!({"preset": "studio", "strength": 60}));
    d.frames(2);
    d.click("claudePodcast.preset.echoRoom");
    assert_eq!(d.worn(), Some(("echoRoom", 60.0, true)), "the strength stays for the next treatment");
    d.click("claudePodcast.compare.original");
    assert_eq!(d.worn(), Some(("echoRoom", 60.0, false)));
    d.click("claudePodcast.compare.new");
    assert_eq!(d.worn(), Some(("echoRoom", 60.0, true)));
    d.click("claudePodcast.remove");
    assert_eq!(d.worn(), None);
}

#[test]
fn the_panel_works_in_a_window_of_its_own() {
    let mut d = Driver::open();
    d.click("claudePodcast.float");
    d.frames(3);
    assert!(!d.harness.state().ui.dock.is_docked(PanelKind::ClaudePodcast) && d.harness.state().ui.dock.contains(&PanelKind::ClaudePodcast));
    d.click("claudePodcast.preset.lightTouch");
    assert_eq!(d.worn().map(|worn| worn.0), Some("lightTouch"));
}

#[test]
fn the_claude_panels_share_a_submenu_of_window() {
    let mut d = Driver::open();
    let menu = d.ok("ui.menu.list", json!({}));
    let of = |path: serde_json::Value| -> Vec<String> {
        menu.as_array().unwrap().iter().filter(|m| m["path"] == path).filter_map(|m| m["label"].as_str().map(str::to_string)).collect()
    };
    let claude = of(json!(["Window", "Claude"]));
    for name in ["Claude Caption Styles", "Claude Effects", "Claude Transitions", "Claude Podcast"] {
        assert!(claude.iter().any(|label| label == name), "{name} not in Window ▸ Claude: {claude:?}");
    }
    assert!(!of(json!(["Window"])).iter().any(|label| label.starts_with("Claude ")), "each is listed once");
}
