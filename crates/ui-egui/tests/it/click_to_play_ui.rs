//! A click on a monitor's picture plays and stops it, as Space does; a click with something else to do does not play.

use crate::support::{Drive, Launch, builder, demo_session, driver};
use serde_json::json;

driver!(Driver);

/// The demo with frames 1/60 s apart, so that two clicks at once make a double click and a second is 60 frames.
fn demo() -> Driver {
    Driver::open(demo_session(), builder().with_step_dt(1.0 / 60.0))
}

fn click(d: &mut Driver, id: &str, count: u32) {
    let picture = d.expect_rect(id);
    // the top left part of the picture: clear of the demo's title
    d.ok("ui.click", json!({"x": picture[0] + picture[2] * 0.2, "y": picture[1] + picture[3] * 0.2, "count": count}));
}

#[test]
fn a_click_on_the_program_picture_plays_and_a_second_stops() {
    let mut d = demo();
    d.exec("playhead.set", json!({"seconds": 1.0}));
    d.frames(3);
    click(&mut d, "program.picture", 1);
    assert!(d.app().playback.playing);
    // apart from the first click, so it is no double click
    d.frames(60);
    click(&mut d, "program.picture", 1);
    assert!(!d.app().playback.playing);
}

#[test]
fn a_double_click_on_the_program_picture_selects_and_stays_on_its_frame() {
    let mut d = demo();
    d.exec("playhead.set", json!({"seconds": 1.0}));
    d.frames(3);
    let at = d.app().session.playhead();
    click(&mut d, "program.picture", 2);
    d.frames(3);
    assert!(!d.app().playback.playing);
    assert_eq!(d.app().session.playhead(), at);
    assert!(!d.app().session.state.selection.is_empty(), "the clip is selected");
}

#[test]
fn a_click_on_the_source_picture_plays_and_a_second_stops() {
    let mut d = demo();
    let item = d.app().session.project.items.values().find(|item| item.as_media().is_some_and(|m| m.info.video.is_some())).unwrap().id;
    d.exec("source.open", json!({"item": item.0}));
    d.frames(5);
    click(&mut d, "source.picture", 1);
    assert!(d.app().source_playback.clock.playing);
    d.frames(60);
    click(&mut d, "source.picture", 1);
    assert!(!d.app().source_playback.clock.playing);
}
