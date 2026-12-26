//! Ask before an export replaces a file. A file the project uses is never replaced: the question then only says so.

use craft::ui::dialog::{DialogResult, PromptChoice, StandardPrompt};
use filmcraft_engine::export_tools::{Replaced, replaced_by_export};
use serde_json::Value;

use crate::FilmcraftApp;

/// The export a question holds.
struct Held {
    command: &'static str,
    params: Value,
}

fn key() -> egui::Id {
    egui::Id::unique("filmcraft.exportReplace")
}

/// Runs the export `command`, or holds it for the question when it would write over a file.
pub(super) fn export(app: &mut FilmcraftApp, ctx: &egui::Context, command: &'static str, params: Value) {
    let (prompt, choice) = match replaced_by_export(&app.session, &params) {
        None => return run(app, command, params),
        Some(Replaced::File(path)) => (
            StandardPrompt::custom(tlf!("“{path}” already exists. Exporting replaces it.", path))
                .title(tl!("Replace File?"))
                .button(PromptChoice::Proceed, tl!("Replace")),
            true,
        ),
        Some(Replaced::Media(path)) => (
            StandardPrompt::custom(tlf!("“{path}” is used in this project. Exporting over it would destroy the original.", path))
                .title(tl!("Choose Another Name"))
                .paragraph(tl!("Change the file name or the folder, then export again.")),
            false,
        ),
    };
    let host = crate::panels::dialogs::host(ctx);
    // one question at a time: a second click asks about the export as it is now
    if let Some(old) = ctx.data(|data| data.get_temp::<egui::Id>(key())) {
        host.with(|h| {
            h.cancel_by_id(ctx, old);
            h.take_by_id::<StandardPrompt>(old);
        });
    }
    let cancel = if choice { tl!("Cancel") } else { tl!("OK") };
    let prompt = prompt
        .button(PromptChoice::Cancel, cancel)
        .automation_key("exportReplace")
        .tag(Held { command, params })
        .instance(egui::Id::unique(("filmcraft.exportReplace", ctx.cumulative_pass_nr())));
    let id = host.with(|h| h.open(prompt));
    ctx.data_mut(|data| data.insert_temp(key(), id));
}

/// Takes the answer, once there is one.
pub(crate) fn poll(app: &mut FilmcraftApp, ctx: &egui::Context) {
    let Some(id) = ctx.data(|data| data.get_temp::<egui::Id>(key())) else { return };
    let Some(result) = crate::panels::dialogs::host(ctx).with(|h| h.take_by_id::<StandardPrompt>(id)) else { return };
    ctx.data_mut(|data| data.remove::<egui::Id>(key()));
    let DialogResult::Ok(mut answer) = result else { return };
    if answer.choice == PromptChoice::Proceed
        && let Some(Held { command, params }) = answer.take_tag::<Held>()
    {
        run(app, command, params);
    }
}

fn run(app: &mut FilmcraftApp, command: &str, params: Value) {
    app.ui.status = match app.session.execute(command, params) {
        Ok(v) => {
            let path = v["path"].as_str().unwrap_or("");
            match command {
                "export.queue.add" => tl!("Added to the export queue").into(),
                "export.quick" => tlf!("Quick Export: {path}", path),
                _ => tlf!("Exporting {path}", path),
            }
        }
        Err(e) => e.to_string(),
    };
}
