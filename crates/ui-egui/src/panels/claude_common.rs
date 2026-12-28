//! What the Claude panels share: the buttons that float and close a panel, the notice that says what a click did, a pick
//! that waits for the mouse button (so that a drag out of a gallery applies nothing on the way), and the preparation of
//! the changed clips for smooth playback.

use std::sync::atomic::Ordering;

use craft::behavior::dock::Action;
use craft::ui::buttons::Button;
use craft::ui::contract::{Props as _, Show as _, ShowContainer as _, Sizing};
use craft::ui::display::{Progress, Shade, Text};
use craft::ui::layout_components::Row;
use craft::ui::notices::{NoticeCenter, PostedNotice};
use craft::ui::runtime::drag;
use craft::ui::style::TypeRole;
use filmcraft_project::ClipId;
use filmcraft_render::preview::Need;
use serde_json::{Value, json};

use crate::FilmcraftApp;
use crate::dock::{self, PanelKind};
use crate::drag::DragPayload;

/// What a panel's window buttons ask for.
#[derive(Clone, Copy)]
pub(super) enum WindowAction {
    Float,
    Close,
}

/// The buttons at a panel's top right: open it in its own window (while docked), and close it, which brings the panel it
/// covers back. `key` starts their automation ids.
pub(super) fn window_buttons(ui: &mut egui::Ui, docked: bool, key: &str) -> Option<WindowAction> {
    let mut action = None;
    if docked
        && Button::new(tl!("Open in Its Own Window"))
            .tooltip(tl!("Move this panel to a window you can drag to another screen"))
            .automation_key(format!("{key}.float"))
            .show(ui)
            .clicked()
    {
        action = Some(WindowAction::Float);
    }
    if Button::new(tl!("Close")).tooltip(tl!("Close this panel and go back. What you applied stays.")).automation_key(format!("{key}.close")).show(ui).clicked()
    {
        action = Some(WindowAction::Close);
    }
    action
}

/// Does what a window button asked for; `window` is where the panel first floats.
pub(super) fn run_window(app: &mut FilmcraftApp, kind: PanelKind, action: Option<WindowAction>, window: [f32; 4]) {
    let done = match action {
        Some(WindowAction::Float) => app.apply_dock(Action::float(kind, dock::rect_of(window))),
        Some(WindowAction::Close) => app.apply_dock(Action::close(kind)),
        None => return,
    };
    if let Err(e) = done {
        app.ui.status = e;
    }
}

/// Says in the window and in the status bar that a click or a drop did its work.
pub(crate) fn applied(app: &mut FilmcraftApp, ctx: &egui::Context, message: String) {
    let card = PostedNotice::new(message.clone()).automation_key("claude.applied");
    NoticeCenter::new().post(ctx, &card, &[]);
    app.ui.status = message;
}

/// The tile a press picked, once the button is up and the press did not become a drag.
pub(super) fn on_release(ui: &egui::Ui, key: &'static str, picked: Option<&'static str>) -> Option<&'static str> {
    let id = egui::Id::unique(("claude-pick", key));
    let ctx = ui.ctx();
    if let Some(picked) = picked {
        ctx.data_mut(|d| d.insert_temp(id, picked));
    }
    let held = ctx.data(|d| d.get_temp::<&'static str>(id))?;
    let dragging = drag::active::<DragPayload>(ctx).is_some();
    if !dragging && ctx.input(|i| i.pointer.any_down()) {
        ctx.request_repaint();
        return None;
    }
    ctx.data_mut(|d| d.remove::<&'static str>(id));
    (!dragging).then_some(held)
}

/// How ready the changed clips are to play without dropping frames.
pub(super) enum Smooth {
    /// Nothing to prepare: no clip, or the computer should keep up as it is.
    Light,
    /// Heavy enough to drop frames.
    Heavy,
    /// Being prepared, this far.
    Working(f32),
    /// Prepared.
    Ready,
}

/// What the preparation row asks for.
pub(super) enum SmoothAction {
    Start,
    Cancel,
}

impl Smooth {
    /// The state of the segments that show `clips`: any of them, or with `together` all of them (a transition).
    pub(super) fn of(app: &FilmcraftApp, clips: &[ClipId], together: bool) -> Smooth {
        let working = app.session.jobs.iter().rev().find(|j| j.kind == filmcraft_engine::JobKind::Preview && !j.progress.finished.load(Ordering::Relaxed));
        if let Some(job) = working {
            return Smooth::Working(job.progress.fraction());
        }
        if let Some(done) = app.auto_prepare.progress() {
            return Smooth::Working(done);
        }
        let Some(seq) = app.session.state.active_sequence.filter(|_| !clips.is_empty()) else { return Smooth::Light };
        let segments = app.session.previews.segments(&app.session.project, seq);
        let shown = |s: &&filmcraft_render::preview::Segment| {
            if together { clips.iter().all(|c| s.clips.contains(c)) } else { clips.iter().any(|c| s.clips.contains(c)) }
        };
        let mut needing = segments.iter().filter(shown).filter(|s| s.need != Need::None).peekable();
        if needing.peek().is_none() {
            return Smooth::Light;
        }
        if needing.all(|s| app.session.previews.is_rendered(s)) { Smooth::Ready } else { Smooth::Heavy }
    }

    /// The row: a button, the progress with Cancel, or that it is done.
    pub(super) fn show(&self, ui: &mut egui::Ui, key: &str) -> Option<SmoothAction> {
        let mut action = None;
        let line = |ui: &mut egui::Ui, text: String| {
            Text::new(text).role(TypeRole::Caption).shade(Shade::Muted).sizing(Sizing::FillWidth).show(ui);
        };
        match self {
            Smooth::Light => {}
            Smooth::Ready => line(ui, tl!("Prepared: this part plays smoothly").to_string()),
            Smooth::Working(done) => {
                line(ui, tlf!("Preparing for smooth playback: {percent}%", percent = format!("{:.0}", done * 100.0)));
                Progress::new(*done).automation_key(format!("{key}.progress")).show(ui);
                if Button::new(tl!("Cancel")).automation_key(format!("{key}.cancel")).show(ui).clicked() {
                    action = Some(SmoothAction::Cancel);
                }
            }
            Smooth::Heavy => {
                Row::new().fill_width().show(ui, |ui, _| {
                    let pressed = Button::new(tl!("Prepare for Smooth Playback"))
                        .tooltip(tl!("Renders this part ahead, so that it plays without dropped frames"))
                        .automation_key(format!("{key}.prepare"))
                        .show(ui)
                        .clicked();
                    if pressed {
                        action = Some(SmoothAction::Start);
                    }
                });
            }
        }
        action
    }
}

/// Does what the preparation row asked for.
pub(super) fn run_smooth(app: &mut FilmcraftApp, ctx: &egui::Context, action: Option<SmoothAction>, clips: &[ClipId], together: bool) {
    match action {
        Some(SmoothAction::Start) => {
            let start = app.session.active_sequence().and_then(|q| clips.iter().filter_map(|c| q.find_item(*c)).map(|(_, it)| it.start).max());
            let clips: Vec<u64> = clips.iter().map(|c| c.0).collect();
            if run(app, ctx, "sequence.renderClips", json!({"clips": clips, "together": together}))
                && let (Some(start), Some(job)) = (start, app.session.jobs.last())
            {
                // playing after the render starts at this part, not at the start of the sequence
                app.watched_render = Some((job.id, start));
            }
        }
        Some(SmoothAction::Cancel) => {
            app.auto_prepare.hold();
            for job in app.session.jobs.iter().filter(|j| j.kind == filmcraft_engine::JobKind::Preview) {
                job.progress.cancel.store(true, Ordering::Relaxed);
            }
        }
        None => {}
    }
}

/// Runs a command; whether it worked. A refusal goes to the status bar.
pub(super) fn run(app: &mut FilmcraftApp, ctx: &egui::Context, command: &str, params: Value) -> bool {
    match crate::menus::invoke(app, ctx, command, params) {
        Ok(_) => true,
        Err(e) => {
            app.ui.status = e;
            false
        }
    }
}
