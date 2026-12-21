//! The Timeline's toolbar host slot: Nest and Fit before the framework's buttons, the
//! mapping of the framework buttons' responses to engine commands, and the display settings popover.

use craft::behavior::IconId;
use craft::theme::Variant;
use craft::timeline::ui::stack::TrackSizes;
use craft::timeline::ui::{ThumbnailMode, TimelineToolbar};
use craft::ui::buttons::{Button, IconButton, ToggleButton};
use craft::ui::choice::{Checkbox, Radio, RadioGroup};
use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _};
use craft::ui::display::Divider;
use craft::ui::layout_components::Stack;
use craft::ui::popover::Popover;
use craft::ui::primitives::IconSpec;
use craft::ui::runtime::env::Env;
use egui::{Rect, Response, Ui};
use filmcraft_project::Sequence;
use serde_json::json;

use crate::FilmcraftApp;

/// Shows the Nest toggle, the toolbar's lead member, lit while sequences edit in as nests. The response
/// goes back through the lead slot to [`after`], which runs the command.
pub(crate) fn nest(ui: &mut Ui, on: bool) -> Response {
    ToggleButton::new(tl!("Insert and overwrite sequences as nests or individual clips"), Bind::given(on))
        .icon(IconSpec::svg(IconId::new("nest")))
        .icon_only()
        .automation_key("timeline.toggle.nest")
        .show(ui)
        .edit
        .response
}

/// Fit is a one-shot view adjustment so that manual zoom and resizing still stick.
pub(crate) fn fit_button(ui: &mut Ui) -> Response {
    let label = format!("{} · {} + {}", tl!("Fit"), tl!("Zoom"), tl!("Tracks"));
    IconButton::new(IconId::new("maximize_2")).label(label.clone()).tooltip(label).automation_key("timeline.fit").show(ui).response
}

/// Share the space below the toolbar between tracks, allowing a control row for the
/// time scrollbar and spacing. The Mix row occupies part of the audio side of the split.
fn fit_tracks(seq: &Sequence, below_toolbar: f32, sizes: &TrackSizes) -> (f32, f32) {
    let video = seq.video_tracks.len();
    let audio = seq.audio_tracks.len();
    let count = (video + audio).max(1) as f32;
    let both = video > 0 && audio > 0;
    let mix = if both { sizes.unit * 1.5 } else { 0.0 };
    let captions = seq.caption_tracks.len() as f32 * sizes.caption;
    let room = (below_toolbar - sizes.unit - captions - mix).max(0.0);
    // Keep dense sequences scrollable and avoid giant rows on a single-track edit.
    let height = (room / count).floor().clamp(sizes.least, sizes.video + sizes.unit);
    let split = if both {
        // Even a pane with one track needs a reachable header when the other pane has many.
        let rows = room.max(2.0 * sizes.least);
        let upper = (rows * video as f32 / count).clamp(sizes.least, rows - sizes.least);
        (upper / (rows + mix)).clamp(0.05, 0.95)
    } else {
        0.5
    };
    (height, split)
}

/// The toolbar lead reports Nest and Fit in the order they were drawn.
pub(crate) fn after(app: &mut FilmcraftApp, ui: &Ui, toolbar: &TimelineToolbar, rect: Rect, seq: &Sequence) {
    let ctx = ui.ctx();
    if toolbar.lead.first().is_some_and(Response::clicked) {
        run(app, "sequence.nestSequences", json!({}));
    }
    if toolbar.lead.get(1).is_some_and(Response::clicked) {
        let sizes = TrackSizes::of(&Env::of(ui).tokens);
        let (height, split) = fit_tracks(seq, rect.bottom() - toolbar.settings.rect.bottom(), &sizes);
        let view = &mut app.ui.timeline;
        view.fit_requested = true;
        view.video_track_h = height;
        view.audio_track_h = height;
        view.split = split;
        view.v_scroll = 0.0;
        view.a_scroll = 0.0;
        ctx.request_repaint();
    }
    if toolbar.snap.value().is_some() {
        run(app, "sequence.snap", json!({}));
    }
    if toolbar.linked_selection.value().is_some() {
        run(app, "sequence.linkedSelection", json!({}));
    }
    // through the menu path, so a marker under the playhead opens instead of stacking
    if toolbar.add_marker.clicked()
        && let Err(e) = crate::menus::invoke(app, ctx, "markers.add", json!({"target": "program"}))
    {
        app.ui.status = e;
    }
}

/// Runs an engine command; a failure goes to the status line.
fn run(app: &mut FilmcraftApp, command: &str, params: serde_json::Value) {
    if let Err(e) = app.session.execute(command, params) {
        app.ui.status = e.to_string();
    }
}

/// The key suffix of a thumbnail mode's radio.
fn mode_key(mode: ThumbnailMode) -> &'static str {
    match mode {
        ThumbnailMode::Head => "head",
        ThumbnailMode::Continuous => "continuous",
        _ => "headAndTail",
    }
}

/// The Timeline display settings popover opened from `opener`: it stays open while options toggle
/// and closes on a click outside or on a track-height action.
pub(crate) fn settings(app: &mut FilmcraftApp, ui: &mut Ui, opener: &Response) {
    let sizes = TrackSizes::of(&Env::of(ui).tokens);
    // `opened_by` hangs the popover from the button but never opens it: the button's click toggles the open flag the
    // popover is bound to, and an outside press, Escape or a track-height action write it false.
    let open_id = egui::Id::unique("timeline.settings.open");
    let mut open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    if opener.clicked() {
        open = !open;
    }
    let _ = Popover::new(tl!("Timeline Display Settings"), Bind::bound(&mut open)).opened_by(opener).show(ui, |ui, body| {
        Stack::new().show(ui, |ui, _| {
            Checkbox::new(Bind::bound(&mut app.ui.timeline.show_thumbnails))
                .label(tl!("Show Video Thumbnails"))
                .automation_key("timeline.settings.showThumbnails")
                .show(ui);
            let thumbnails_on = app.ui.timeline.show_thumbnails;
            Stack::new().indent(1).show(ui, |ui, _| {
                RadioGroup::new(tl!("Video Thumbnails"), Bind::bound(&mut app.ui.timeline.thumbnail_mode)).enabled(thumbnails_on).show(ui, |ui, _| {
                    for (mode, label) in
                        [(ThumbnailMode::Head, tl!("Head")), (ThumbnailMode::HeadAndTail, tl!("Head and Tail")), (ThumbnailMode::Continuous, tl!("Continuous"))]
                    {
                        Radio::new(mode).label(label).automation_key(format!("timeline.settings.thumbnails.{}", mode_key(mode))).show(ui);
                    }
                });
            });
            Checkbox::new(Bind::bound(&mut app.ui.timeline.show_waveforms))
                .label(tl!("Show Audio Waveform"))
                .automation_key("timeline.settings.showWaveforms")
                .show(ui);
            Checkbox::new(Bind::bound(&mut app.ui.timeline.show_video_names))
                .label(tl!("Show Video Names"))
                .automation_key("timeline.settings.showVideoNames")
                .show(ui);
            Checkbox::new(Bind::bound(&mut app.ui.timeline.show_audio_names))
                .label(tl!("Show Audio Names"))
                .automation_key("timeline.settings.showAudioNames")
                .show(ui);
            Divider::horizontal().show(ui);
            let mut through = app.session.state.show_through_edits;
            let shown = Checkbox::new(Bind::bound(&mut through)).label(tl!("Show Through Edits")).automation_key("timeline.settings.showThroughEdits").show(ui);
            if shown.value().is_some() {
                run(app, "sequence.showThroughEdits", json!({"on": through}));
            }
            let mut duplicates = app.session.state.show_duplicate_frame_markers;
            let shown = Checkbox::new(Bind::bound(&mut duplicates))
                .label(tl!("Show Duplicate Frame Markers"))
                .automation_key("timeline.settings.showDuplicateFrameMarkers")
                .show(ui);
            if shown.value().is_some() {
                run(app, "sequence.showDuplicateFrameMarkers", json!({"on": duplicates}));
            }
            Divider::horizontal().show(ui);
            // The track-height actions read as plain menu rows, as production's.
            let expand = Button::new(tl!("Expand All Tracks")).variant(Variant::GHOST).automation_key("timeline.settings.expandAll").show(ui);
            if expand.clicks > 0 {
                app.ui.timeline.video_track_h = sizes.video;
                app.ui.timeline.audio_track_h = sizes.video;
                body.request_close();
            }
            let minimize = Button::new(tl!("Minimize All Tracks")).variant(Variant::GHOST).automation_key("timeline.settings.minimizeAll").show(ui);
            if minimize.clicks > 0 {
                app.ui.timeline.video_track_h = sizes.least;
                app.ui.timeline.audio_track_h = sizes.least;
                body.request_close();
            }
        });
    });
    ui.data_mut(|d| d.insert_temp(open_id, open));
}
