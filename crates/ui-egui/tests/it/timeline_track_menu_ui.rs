//! The track header's context menu (#1117): right-clicking a track header offers Add Track, Add
//! Tracks…, Delete Track and Delete Tracks…, next to the Sequence menu's dialogs.

use crate::support::{Drive, Launch, driver};
use serde_json::json;

driver! {
    Driver;
    fn after_ok(&mut self) {
        self.frames(2);
    }
}

fn counts(d: &Driver) -> (usize, usize) {
    let q = d.harness.state().session.active_sequence().unwrap();
    (q.video_tracks.len(), q.audio_tracks.len())
}

/// Whether the dialog `name` is open, as `ui.inspect` lists the open dialogs.
fn dialog_open(d: &mut Driver, name: &str) -> bool {
    d.ok("ui.inspect", json!({}))["dialogs"].as_array().is_some_and(|dialogs| dialogs.iter().any(|dialog| dialog["key"] == name))
}

/// A point on track `label`'s header, clear of its buttons: just left of the first one.
fn header_point(d: &mut Driver, label: &str) -> (f64, f64) {
    let patch = d.expect_rect(&format!("timeline.track.{label}.sourcePatch"));
    (patch[0] - 4.0, patch[1] + patch[3] / 2.0)
}

#[test]
fn a_track_header_menu_adds_and_deletes_tracks() {
    let mut d = Driver::demo();
    let (v0, a0) = counts(&d);
    let (x, y) = header_point(&mut d, "V1");
    d.ok("ui.click", json!({"x": x, "y": y, "button": "right"}));
    for item in ["addTrack", "addTracks", "deleteTrack", "deleteTracks"] {
        assert!(d.has(&format!("timeline.track.V1.menu.{item}")), "{item} is offered");
    }
    // Add Track puts one video track after V1
    let (v1, v2) = {
        let q = d.harness.state().session.active_sequence().unwrap();
        (q.video_tracks[0].id, q.video_tracks[1].id)
    };
    d.ok("ui.click", json!({"id": "timeline.track.V1.menu.addTrack"}));
    d.frames(2);
    assert_eq!(counts(&d), (v0 + 1, a0));
    let q = d.harness.state().session.active_sequence().unwrap();
    assert_eq!(q.video_tracks[0].id, v1, "V1 stays first");
    assert_eq!(q.video_tracks[2].id, v2, "the old V2 is pushed to the third place, the new track sits between");
    // Delete Track on an audio header removes that track
    let a2 = d.harness.state().session.active_sequence().unwrap().audio_tracks[1].id;
    let (x, y) = header_point(&mut d, "A2");
    d.ok("ui.click", json!({"x": x, "y": y, "button": "right"}));
    d.ok("ui.click", json!({"id": "timeline.track.A2.menu.deleteTrack"}));
    d.frames(2);
    assert_eq!(counts(&d), (v0 + 1, a0 - 1));
    assert!(d.harness.state().session.active_sequence().unwrap().track(a2).is_none(), "A2 itself is gone");
    // the strip at the right of a tall header opens it too
    let lock = d.expect_rect("timeline.track.V1.locked");
    let tracks = d.expect_rect("timeline.tracks");
    d.ok("ui.click", json!({"x": tracks[0] - 5.0, "y": lock[1] + lock[3] / 2.0, "button": "right"}));
    assert!(d.has("timeline.track.V1.menu.deleteTracks"));
    d.ok("ui.key", json!({"key": "Escape"}));
    d.frames(2);
    // the dialogs open from the same menu
    let (x, y) = header_point(&mut d, "V1");
    d.ok("ui.click", json!({"x": x, "y": y, "button": "right"}));
    d.ok("ui.click", json!({"id": "timeline.track.V1.menu.addTracks"}));
    d.frames(3);
    assert!(dialog_open(&mut d, "addTracks"), "Add Tracks… opens its dialog");
}

#[test]
fn the_empty_part_of_the_header_column_offers_the_dialogs() {
    let mut d = Driver::demo();
    // short tracks leave room above the top video track: the header column has no track there
    d.ok("ui.set", json!({"timeline": {"videoTrackHeight": 30.0}}));
    d.frames(4);
    let n = d.harness.state().session.active_sequence().unwrap().video_tracks.len();
    let top = d.expect_rect(&format!("timeline.track.V{n}.sourcePatch"));
    let (x, y) = (top[0] + 30.0, top[1] - 25.0);
    d.ok("ui.click", json!({"x": x, "y": y, "button": "right"}));
    assert!(d.has("timeline.tracks.menu.addTracks"), "Add Tracks… is offered");
    assert!(d.has("timeline.tracks.menu.deleteTracks"));
    assert!(!d.has(&format!("timeline.track.V{n}.menu.addTrack")), "not a track's menu");
    d.ok("ui.click", json!({"id": "timeline.tracks.menu.addTracks"}));
    d.frames(3);
    assert!(dialog_open(&mut d, "addTracks"), "the dialog opens");
}

/// A header's Rename Track… names the track beside its number, in one undo step, and saves with the project. A blank
/// name goes back to the number, and OK on an unchanged name records nothing.
#[test]
fn rename_track_names_the_track_beside_its_number() {
    let mut d = Driver::demo();
    let track = d.harness.state().session.active_sequence().unwrap().audio_tracks[0].id;
    let name = |d: &Driver| d.harness.state().session.active_sequence().unwrap().track(track).unwrap().name.clone();
    let before = name(&d);
    let undo = d.harness.state().session.history.undo.len();
    let rename = |d: &mut Driver, to: Option<&str>| {
        let (x, y) = header_point(d, "A1");
        d.ok("ui.click", json!({"x": x, "y": y, "button": "right"}));
        d.ok("ui.click", json!({"id": "timeline.track.A1.menu.renameTrack"}));
        if let Some(to) = to {
            d.ok("ui.dialog.set", json!({"dialog": "top", "field": "name", "value": to}));
        }
        d.click("renameTrack.ok");
        assert!(!dialog_open(d, "renameTrack"));
    };
    rename(&mut d, Some("  Dialogue "));
    assert_eq!(name(&d), "Dialogue");
    assert!(d.has("timeline.track.A1.target"), "the number stays the track's id");
    assert_eq!(d.harness.state().session.history.undo.len(), undo + 1);
    let saved = serde_json::to_string(&*d.harness.state().session.project).unwrap();
    assert!(saved.contains("Dialogue"));
    rename(&mut d, None);
    assert_eq!(d.harness.state().session.history.undo.len(), undo + 1, "an unchanged name records no step");
    d.exec("edit.undo", json!({}));
    assert_eq!(name(&d), before);
    rename(&mut d, Some("  "));
    assert_eq!(name(&d), "");
}

fn row_of(d: &Driver, id: u64) -> egui::Rect {
    d.harness.state().tl.rows.iter().find(|row| row.track.0 == id).expect("a shown row").rect
}

/// Dragging a track's edge resizes that track alone, video or audio, and the sequence keeps it; Minimize All Tracks
/// still brings every track to one height.
#[test]
fn resizing_a_track_leaves_the_others_alone() {
    let mut d = Driver::demo();
    let height = |d: &mut Driver, track: &str| d.expect_rect(&format!("timeline.track.{track}.target"))[3];
    for (track, edge, others) in [("V1", -1.0, ["V2", "A1"]), ("A1", 1.0, ["A2", "V2"])] {
        let id = d.harness.state().session.active_sequence().unwrap();
        let id = if track == "V1" { id.video_tracks[0].id.0 } else { id.audio_tracks[0].id.0 };
        let before = others.map(|other| height(&mut d, other));
        let row = row_of(&d, id);
        // a video row grows upward from the line over it, an audio row downward from the line under it
        let y = if edge < 0.0 { row.top() - 2.0 } else { row.bottom() - 2.0 };
        crate::support::pointer_drag_by(&mut d, egui::pos2(row.left() + 60.0, y), 0.0, 24.0 * edge, 6, 3);
        let after = row_of(&d, id);
        assert!(after.height() > row.height() + 10.0, "{track}: {row:?} to {after:?}");
        let (line, was) = if edge < 0.0 { (after.top(), row.top()) } else { (after.bottom(), row.bottom()) };
        assert!((line - was) * edge > 10.0, "the dragged line follows the pointer");
        assert_eq!(others.map(|other| height(&mut d, other)), before, "only {track} changes");
        let kept = &d.harness.state().session.state.timeline_views;
        assert!(kept.values().any(|view| view.track_heights.contains_key(&id)), "saved with the sequence's view");
    }
    d.ok("ui.menu.invoke", json!({"id": "timeline.minimizeAllTracks"}));
    d.frames(3);
    assert!(d.harness.state().ui.timeline.track_heights.is_empty());
}
