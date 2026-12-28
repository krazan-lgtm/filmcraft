//! Prepares the heavy parts of the sequence for smooth playback while nobody is editing: the red stretches of the render
//! bar, the nearest to the playhead first, as Sequence ▸ Render Effects In to Out would (`previews::prepare`). An edit,
//! playback or any other job stops it; what it finished stays, and it goes on once things are quiet again.
//!
//! Only the desktop app turns it on ([`FilmcraftApp::set_smooth_playback`]), with Settings ▸ Playback ▸ Prepare heavy
//! effects automatically.

use std::sync::atomic::Ordering;
use std::time::Duration;

use super::FilmcraftApp;
use crate::state::Mode;

/// How long nothing may happen before preparation starts, in seconds.
const QUIET_S: f64 = 2.0;
/// The most one session writes on its own, in bytes. A render the user asks for has no such limit.
const LIMIT: u64 = 6 << 30;
/// The longest stretch one run prepares, in seconds of the sequence.
const RUN_S: f64 = 60.0;
/// What a frame that was cancelled half way is counted as.
const FRAME_BYTES: u64 = 700_000;

/// The state of the automatic preparation.
#[derive(Default)]
pub(crate) struct AutoPrepare {
    /// The project revision the state is for.
    revision: u64,
    /// Since when nothing has happened, on the UI clock.
    quiet_since: f64,
    job: Option<filmcraft_engine::Job>,
    written: u64,
    /// Nothing is left to do, or the user stopped it, until the next edit.
    held: bool,
}

impl AutoPrepare {
    /// How far the running preparation is.
    pub(crate) fn progress(&self) -> Option<f32> {
        self.job.as_ref().map(|job| job.progress.fraction())
    }

    /// Stops until the next edit.
    pub(crate) fn hold(&mut self) {
        self.held = true;
        self.cancel();
    }

    fn cancel(&self) {
        if let Some(job) = &self.job {
            job.progress.cancel.store(true, Ordering::Relaxed);
        }
    }
}

impl FilmcraftApp {
    /// Turns on what keeps playback smooth on its own: the automatic preparation and the lower resolution when frames
    /// drop. Each has its setting.
    pub fn set_smooth_playback(&mut self, on: bool) {
        self.smooth_playback = on;
    }

    /// Runs once per logic pass.
    pub(super) fn step_auto_prepare(&mut self, ctx: &egui::Context, now: f64) {
        let revision = self.session.render_revision();
        let edited = std::mem::replace(&mut self.auto_prepare.revision, revision) != revision;
        if edited {
            self.auto_prepare.held = false;
        }
        if let Some(job) = self.auto_prepare.job.take_if(|job| job.progress.finished.load(Ordering::Acquire)) {
            let result = job.result.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
            let done = job.progress.done.load(Ordering::Relaxed);
            self.auto_prepare.written += match &result {
                Some(Ok(report)) => report.bytes,
                _ => done.saturating_mul(FRAME_BYTES),
            };
            // a failure (a full disk) would only repeat itself
            self.auto_prepare.held |= !job.progress.cancel.load(Ordering::Relaxed) && matches!(result, Some(Err(_)));
        }
        let wanted = self.smooth_playback && self.session.prefs.playback.auto_prepare && self.ui.mode == Mode::Edit;
        let other_job = self.session.jobs.iter().any(|job| !job.progress.finished.load(Ordering::Relaxed));
        let playing = self.playback.playing || self.source_playback.clock.playing;
        if edited || playing || other_job || !wanted {
            self.auto_prepare.cancel();
            self.auto_prepare.quiet_since = now;
        }
        if self.auto_prepare.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
            return;
        }
        if playing || other_job || !wanted || self.auto_prepare.held || self.auto_prepare.written >= LIMIT {
            return;
        }
        if ctx.input(|input| input.pointer.any_down()) {
            self.auto_prepare.quiet_since = now;
        }
        let wait = QUIET_S - (now - self.auto_prepare.quiet_since);
        if wait > 0.0 {
            ctx.request_repaint_after(Duration::from_secs_f64(wait));
            return;
        }
        match filmcraft_engine::previews::prepare(&self.session, RUN_S) {
            Ok(Some(job)) => {
                self.auto_prepare.job = Some(job);
                ctx.request_repaint_after(Duration::from_millis(250));
            }
            Ok(None) => self.auto_prepare.held = true,
            Err(e) => {
                log::warn!("automatic preparation: {e}");
                self.auto_prepare.held = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The demo with a heavy look on a part, everything on, on a clock of the test's own.
    fn app(ctx: &egui::Context) -> FilmcraftApp {
        let mut session = filmcraft_engine::Session::default();
        session.execute("file.openDemoProject", json!({})).unwrap();
        session.execute("effects.addLook", json!({"look": "dreamGlow", "seconds": 1.0, "length": 1.0})).unwrap();
        let mut app = FilmcraftApp::new(session, ctx);
        app.ui.mode = Mode::Edit;
        app.set_smooth_playback(true);
        app
    }

    fn wait_for_the_job_to_end(app: &mut FilmcraftApp, ctx: &egui::Context, now: f64) {
        let start = std::time::Instant::now();
        while app.auto_prepare.job.is_some() {
            assert!(start.elapsed().as_secs() < 120, "the job stops when asked to");
            std::thread::sleep(Duration::from_millis(20));
            app.step_auto_prepare(ctx, now);
        }
    }

    #[test]
    fn heavy_parts_are_prepared_in_quiet_moments_and_an_edit_or_playback_stops_it() {
        let ctx = egui::Context::default();
        let mut app = app(&ctx);
        app.step_auto_prepare(&ctx, 10.0);
        app.step_auto_prepare(&ctx, 10.0 + QUIET_S / 2.0);
        assert!(app.auto_prepare.progress().is_none(), "not while the user may still be editing");
        app.step_auto_prepare(&ctx, 11.0 + QUIET_S);
        assert!(app.auto_prepare.progress().is_some());
        assert!(app.session.jobs.is_empty(), "the list of jobs is the user's");
        app.session.execute("effects.addLook", json!({"look": "cinema", "seconds": 4.0})).unwrap();
        app.step_auto_prepare(&ctx, 20.0);
        wait_for_the_job_to_end(&mut app, &ctx, 20.0);
        app.playback.playing = true;
        app.step_auto_prepare(&ctx, 40.0);
        assert!(app.auto_prepare.progress().is_none(), "not while playing");
        app.playback.playing = false;
        app.step_auto_prepare(&ctx, 40.5);
        assert!(app.auto_prepare.progress().is_none(), "the quiet starts when playback ends");
        app.step_auto_prepare(&ctx, 41.0 + QUIET_S);
        assert!(app.auto_prepare.progress().is_some());
        // Cancel in the panel holds until the next edit
        app.auto_prepare.hold();
        wait_for_the_job_to_end(&mut app, &ctx, 50.0);
        app.step_auto_prepare(&ctx, 90.0);
        assert!(app.auto_prepare.progress().is_none());
    }

    #[test]
    fn the_setting_turns_it_off() {
        let ctx = egui::Context::default();
        let mut app = app(&ctx);
        app.session.prefs.playback.auto_prepare = false;
        app.step_auto_prepare(&ctx, 10.0);
        app.step_auto_prepare(&ctx, 100.0);
        assert!(app.auto_prepare.progress().is_none());
    }
}
