//! Claude Podcast panel: ready-made treatments for a recorded voice, how strong they are, and the clip without them for
//! comparison. Every action is a `podcast.*` command (`filmcraft_engine::podcast`). The panel opens in a window of its
//! own, for a second screen.
//!
//! Automation ids: `claudePodcast.preset.<id>`, `claudePodcast.strength`, `.compare.original`,
//! `.compare.new`, `.listen`, `.remove`, `.float`, `.close`.

use craft::behavior::EditEvent;
use craft::ui::buttons::Button;
use craft::ui::choice::{Radio, RadioGroup, Segmented};
use craft::ui::contract::{Bind, Entry, FieldLayout, Pad, Props as _, Show as _, ShowContainer as _, Sizing};
use craft::ui::display::{Shade, Text};
use craft::ui::form::{Field, SliderField, SliderFieldLayout};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::style::TypeRole;
use egui::Rect;
use filmcraft_engine::podcast::{PRESETS, STRENGTH, targets, worn};
use serde_json::{Value, json};

use crate::FilmcraftApp;
use crate::dock::{LayoutExt as _, PanelKind};
use crate::panels::claude_common;

/// Where the panel first floats, as `[x, y, width, height]`.
const WINDOW: [f32; 4] = [180.0, 110.0, 440.0, 460.0];

/// Show the presets and the settings of the one the target clips wear.
pub fn show(app: &mut FilmcraftApp, ui: &mut egui::Ui, rect: Rect) {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    if app.session.active_sequence().is_none() {
        crate::panels::empty_state(tl!("Open a sequence to use Claude Podcast")).show(&mut child);
        return;
    }
    let ctx = ui.ctx().clone();
    let clips = targets(&app.session, &Value::Null);
    let first = clips.first().and_then(|clip| app.session.active_sequence()?.find_item(*clip).map(|(_, it)| it));
    let name = first.map(|it| it.name.clone());
    let now = first.and_then(worn);
    let heading = match (&name, clips.len()) {
        (Some(name), 1) => match &now {
            Some(now) => format!("{} · {name}", crate::i18n::t(now.preset.name)),
            None => name.clone(),
        },
        (Some(_), count) => tlf!("{n} clips selected", n = count),
        (None, _) => tl!("Select a clip with a voice in the Timeline").to_string(),
    };
    let docked = app.ui.dock.is_docked(PanelKind::ClaudePodcast);
    let strength = now.map_or(100.0, |now| now.strength);
    // no preset is past the last one
    let current = now.and_then(|now| PRESETS.iter().position(|preset| preset.id == now.preset.id)).unwrap_or(PRESETS.len());
    let mut picked = current;
    let span = first.map(|it| (it.start, it.end()));
    let playing = app.playback.playing;
    let mut listen = false;
    let mut window = None;
    let mut footer: Option<(&'static str, Value)> = None;
    Stack::new()
        .fill()
        .pad(Pad::Control)
        .footer(|ui, _| {
            Stack::new().fill_width().show(ui, |ui, _| {
                Field::new(tl!("Strength")).layout(FieldLayout::Above).show(ui, |ui, _| {
                    ui.add_enabled_ui(now.is_some(), |ui| {
                        let out = SliderField::new(tl!("Strength"), Bind::given(strength), STRENGTH)
                            .step(5.0)
                            .unit("%")
                            .layout(SliderFieldLayout::Inline)
                            .automation_key("claudePodcast.strength")
                            .show(ui);
                        for event in &out.events {
                            if let (EditEvent::Commit { after, .. } | EditEvent::Set { after, .. }, Some(now)) = (event, now)
                                && *after != strength
                            {
                                footer = Some(("podcast.apply", json!({"preset": now.preset.id, "strength": after, "target": now.target})));
                            }
                        }
                    });
                });
                Field::new(tl!("Compare")).layout(FieldLayout::Above).show(ui, |ui, _| {
                    ui.add_enabled_ui(now.is_some(), |ui| {
                        let voices = [
                            Entry::new(false, tl!("Original Voice")).full_key("claudePodcast.compare.original"),
                            Entry::new(true, tl!("New Voice")).full_key("claudePodcast.compare.new"),
                        ];
                        let on = now.is_some_and(|now| now.on);
                        let out = Segmented::new(tl!("Compare"), Bind::given(on), &voices).show(ui);
                        for event in &out.events {
                            if let EditEvent::Commit { after, .. } | EditEvent::Set { after, .. } = event
                                && *after != on
                            {
                                footer = Some(("podcast.compare", json!({"on": after})));
                            }
                        }
                    });
                });
                let label = if playing { tl!("Stop") } else { tl!("Listen to This Clip") };
                listen = Button::new(label)
                    .tooltip(tl!("Plays the clip. Switch between the voices while it plays to hear the difference."))
                    .enabled(!clips.is_empty())
                    .automation_key("claudePodcast.listen")
                    .show(ui)
                    .clicked();
                if Button::new(tl!("Remove Claude Podcast")).enabled(now.is_some()).automation_key("claudePodcast.remove").show(ui).clicked() {
                    footer = Some(("podcast.remove", json!({})));
                }
            });
        })
        .show(&mut child, |ui, _| {
            Row::new().fill_width().show(ui, |ui, _| {
                Text::new(heading.clone()).role(TypeRole::Caption).shade(Shade::Muted).sizing(Sizing::FillWidth).show(ui);
                window = claude_common::window_buttons(ui, docked, "claudePodcast");
            });
            RadioGroup::new(tl!("Voice Treatment"), Bind::bound(&mut picked)).enabled(!clips.is_empty()).show(ui, |ui, _| {
                Stack::new().fill_width().show(ui, |ui, _| {
                    for (n, preset) in PRESETS.iter().enumerate() {
                        Radio::new(n)
                            .label(crate::i18n::t(preset.name).to_string())
                            .detail(crate::i18n::t(preset.description).to_string())
                            .automation_key(format!("claudePodcast.preset.{}", preset.id))
                            .show(ui);
                    }
                });
            });
        });
    let pick = PRESETS.get(picked).filter(|_| picked != current);
    // a new preset keeps the strength that was set for the one before it
    let command = footer.or_else(|| pick.map(|preset| ("podcast.apply", json!({"preset": preset.id, "strength": strength}))));
    if let Some((command, params)) = command {
        let done = claude_common::run(app, &ctx, command, params);
        if let (true, Some(preset)) = (done, pick) {
            claude_common::applied(app, &ctx, tlf!("{name} applied", name = crate::i18n::t(preset.name)));
        }
    }
    if listen {
        if playing {
            app.stop();
        } else if let Some((start, end)) = span {
            let at = app.session.playhead();
            if at < start || at >= end {
                app.session.set_playhead(start);
            }
            app.play(1.0);
        }
    }
    claude_common::run_window(app, PanelKind::ClaudePodcast, window, WINDOW);
}
