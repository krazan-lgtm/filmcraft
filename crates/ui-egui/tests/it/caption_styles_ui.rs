//! Headless UI tests of the Claude Caption Styles panel: a click on a style restyles the captions, the controls change it
//! further, and the panel opens in a window of its own.

use crate::support::{Drive, builder, demo_session, driver, launch, start};
use serde_json::{Value, json};

driver! {
    Driver;
    const CLICK_SETTLE: usize = 3;
}

impl Driver {
    fn open(captions: bool) -> Self {
        let mut session = demo_session();
        if captions {
            session.execute("captions.newTrack", json!({})).expect("caption track");
            session.execute("captions.add", json!({"seconds": 0.0, "duration": 4.0, "text": "one two three four five six"})).expect("caption");
        }
        let (harness, tx) = launch(session, builder());
        let mut d = start(Driver { harness, tx });
        d.exec("window.panel.CaptionStyles", json!({}));
        d.frames(4);
        d
    }

    fn style(&mut self) -> Value {
        self.exec("captions.list", json!({}))["tracks"][0]["style"].clone()
    }
}

#[test]
fn a_click_restyles_the_captions_and_the_controls_change_them() {
    let mut d = Driver::open(true);
    assert!(!d.ids("program.").is_empty(), "the Program monitor stays in view");
    d.click("captionStyles.templates.wordColor");
    let style = d.style();
    assert_eq!((&style["highlight"], &style["uppercase"]), (&json!("color"), &json!(true)), "{style}");
    let undo = d.exec("history.list", json!({}))["undo"].clone();
    assert_eq!(undo.as_array().unwrap().iter().filter(|name| **name == json!("Apply Caption Template")).count(), 1, "one click is one undo step: {undo}");
    d.click("captionStyles.pop");
    assert_eq!(d.style()["pop"], json!(true));
    d.exec("edit.undo", json!({}));
    d.exec("edit.undo", json!({}));
    assert_eq!(d.style()["highlight"], json!("none"));
}

#[test]
fn the_panel_opens_in_a_window_of_its_own_and_still_works() {
    use filmcraft_ui_egui::dock::{LayoutExt as _, PanelKind};
    let mut d = Driver::open(true);
    d.click("captionStyles.float");
    d.frames(3);
    assert!(!d.harness.state().ui.dock.is_docked(PanelKind::CaptionStyles) && d.harness.state().ui.dock.contains(&PanelKind::CaptionStyles));
    d.click("captionStyles.templates.wordBox");
    assert_eq!(d.style()["highlight"], json!("box"));
}

#[test]
fn without_captions_the_panel_offers_to_make_them() {
    let mut d = Driver::open(false);
    assert!(d.ids("captionStyles.templates.").is_empty());
    assert!(!d.ids("captionStyles.empty").is_empty());
}
