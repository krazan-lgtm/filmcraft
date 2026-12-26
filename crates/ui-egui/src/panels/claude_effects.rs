//! Claude Effects panel: ready-made effect looks for the selected video clips, and how strong they are. A clip wears one
//! look at a time, so a click on another swaps it. Every action is an `effects.*Look` command (`filmcraft_engine::looks`).
//! The panel opens in a window of its own, for a second screen.
//!
//! Automation ids: `claudeEffects.looks.<id>`, `claudeEffects.strength`, `.remove`, `.float`.

use craft::behavior::{EditEvent, Selection, SelectionChange, keyed};
use craft::ui::buttons::Button;
use craft::ui::contract::{
    Bind, CollectionEvent, FieldLayout, LeadSource, Pad, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _, Sizing,
};
use craft::ui::display::{Shade, Text};
use craft::ui::form::{Field, SliderField, SliderFieldLayout};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::list::ThumbAspect;
use craft::ui::style::TypeRole;
use craft::ui::tile_grid::{CardText, GridZoom, Tile, TileGrid};
use egui::{Rect, pos2};
use filmcraft_engine::looks::{LOOKS, Look, STRENGTH, targets, worn};
use filmcraft_time::{TICKS_PER_SECOND, Tick};
use serde_json::{Value, json};

use crate::FilmcraftApp;
use crate::dock::{self, LayoutExt as _, PanelKind};

/// Where the panel first floats, as `[x, y, width, height]`: the looks three across.
const WINDOW: [f32; 4] = [150.0, 90.0, 460.0, 600.0];
/// The size of a look's picture, in pixels.
const PICTURE: (usize, usize) = (224, 126);

/// Show the looks and the strength of the one the target clips wear.
pub fn show(app: &mut FilmcraftApp, ui: &mut egui::Ui, rect: Rect) {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    if app.session.active_sequence().is_none() {
        crate::panels::empty_state(tl!("Open a sequence to use Claude Effects")).show(&mut child);
        return;
    }
    let ctx = ui.ctx().clone();
    let clips = targets(&app.session, &Value::Null);
    let first = clips.first().and_then(|clip| app.session.active_sequence()?.find_item(*clip).map(|(_, it)| it));
    let name = first.map(|it| it.name.clone());
    let look = first.and_then(worn);
    let heading = match (&name, clips.len()) {
        (Some(name), 1) => match look {
            Some((look, _)) => format!("{} · {name}", crate::i18n::t(look.name)),
            None => name.clone(),
        },
        (Some(_), count) => tlf!("{n} clips selected", n = count),
        (None, _) => tl!("Select a video clip in the Timeline").to_string(),
    };
    let worn_id = look.map(|(look, _)| look.id);
    let textures: Vec<_> = LOOKS.iter().map(|look| picture(app, &ctx, look)).collect();
    let docked = app.ui.dock.is_docked(PanelKind::ClaudeEffects);
    let mut commands: Vec<(&'static str, Value)> = Vec::new();
    let mut footer = None;
    let mut float = false;
    let mut picked = None;
    Stack::new()
        .fill()
        .pad(Pad::Control)
        .footer(|ui, _| {
            Stack::new().fill_width().show(ui, |ui, _| {
                let now = look.map_or(100.0, |(_, strength)| strength);
                Field::new(tl!("Strength")).layout(FieldLayout::Above).show(ui, |ui, _| {
                    ui.add_enabled_ui(look.is_some(), |ui| {
                        let out = SliderField::new(tl!("Strength"), Bind::given(now), STRENGTH)
                            .step(5.0)
                            .unit("%")
                            .layout(SliderFieldLayout::Inline)
                            .automation_key("claudeEffects.strength")
                            .show(ui);
                        for event in &out.events {
                            if let (EditEvent::Commit { after, .. } | EditEvent::Set { after, .. }, Some((look, _))) = (event, look)
                                && *after != now
                            {
                                footer = Some(("effects.applyLook", json!({"look": look.id, "strength": after})));
                            }
                        }
                    });
                });
                if Button::new(tl!("Remove Effect")).enabled(look.is_some()).automation_key("claudeEffects.remove").show(ui).clicked() {
                    footer = Some(("effects.removeLook", json!({})));
                }
            });
        })
        .show(&mut child, |ui, _| {
            Row::new().fill_width().show(ui, |ui, _| {
                Text::new(heading.clone()).role(TypeRole::Caption).shade(Shade::Muted).sizing(Sizing::FillWidth).show(ui);
                if docked {
                    float = Button::new(tl!("Open in Its Own Window"))
                        .tooltip(tl!("Move this panel to a window you can drag to another screen"))
                        .automation_key("claudeEffects.float")
                        .show(ui)
                        .clicked();
                }
            });
            picked = gallery(ui, &textures, worn_id);
        });
    if let Some(id) = picked {
        // a new look keeps the strength that was set for the one before it
        commands.push(("effects.applyLook", json!({"look": id, "strength": look.map_or(100.0, |(_, strength)| strength)})));
    }
    for (command, params) in commands.into_iter().chain(footer) {
        if let Err(e) = crate::menus::invoke(app, &ctx, command, params) {
            app.ui.status = e;
        }
    }
    if float && let Err(e) = app.apply_dock(craft::behavior::dock::Action::float(PanelKind::ClaudeEffects, dock::rect_of(WINDOW))) {
        app.ui.status = e;
    }
}

/// The looks, with the one in use (`worn`) marked, and the one picked this pass: one click applies, as does Enter.
fn gallery(ui: &mut egui::Ui, textures: &[egui::TextureId], worn: Option<&'static str>) -> Option<&'static str> {
    let keys: Vec<&'static str> = LOOKS.iter().map(|look| look.id).collect();
    let source = keyed(&keys, |key: &&'static str| *key);
    let out = TileGrid::new(tl!("Claude Effects"))
        .automation_key("claudeEffects.looks")
        .aspect(16.0 / 9.0)
        .zoom(GridZoom::Fixed(1.0))
        .card()
        .card_text(CardText::Library)
        .select(SelectMode::Single)
        .selection(Bind::given(worn.map(Selection::single).unwrap_or_default()))
        .show_items(ui, &source, &mut |_, cx| {
            let (look, texture) = (&LOOKS[cx.at], textures[cx.at]);
            Tile::new(crate::i18n::t(look.name).to_string())
                .automation_key(format!("claudeEffects.looks.{}", look.id))
                .tooltip(crate::i18n::t(look.description).to_string())
                .thumb(ThumbAspect::new(16, 9), move |cx, rect| cx.picture(texture, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), 0.0))
        });
    let mut picked = None;
    for event in out.response.events {
        match event {
            CollectionEvent::Activate(id) | CollectionEvent::Picked { key: id, .. } => picked = Some(id),
            CollectionEvent::Selection { change: SelectionChange::Set(ids), by: LeadSource::Pointer, .. } if ids.len() == 1 => picked = ids.first().copied(),
            _ => {}
        }
    }
    picked
}

/// A look's picture: the sample picture with its effects on. A look that moves the picture shows as the trail of its
/// first moments, since one still of it would look like no effect at all.
fn picture(app: &mut FilmcraftApp, ctx: &egui::Context, look: &Look) -> egui::TextureId {
    let name = format!("claude-effect-{}", look.id);
    if let Some((id, _)) = app.texture_existing(&name) {
        return id;
    }
    let (w, h) = PICTURE;
    let moments: &[f64] = match look.id {
        "punchZoom" => &[0.0, 0.03, 0.06, 0.09, 0.16],
        "slowZoom" => &[0.0, 2.5, 5.0, 7.5, 10.0],
        "handheld" => &[0.0, 0.1, 0.2, 0.3, 0.4],
        "flash" => &[0.2],
        _ => &[1.0],
    };
    // the sample is small: the effects run at a strength that reads at this size
    let mut effects = look.effects(if moments.len() > 1 { 160.0 } else { 100.0 });
    let mut sum = vec![0.0f32; w * h * 4];
    for seconds in moments {
        // Slow Zoom runs with the clip's length, which the sample does not have
        for zoom in effects.iter_mut().filter(|e| e.effect == "grow") {
            if let Some(from) = zoom.params.get_mut("from") {
                from.value = filmcraft_project::ParamValue::Float(100.0 + 2.4 * seconds);
            }
        }
        let image = filmcraft_render::lumetri_presets::styled(&effects, Tick((seconds * TICKS_PER_SECOND as f64) as i64), w, h);
        for (total, value) in sum.iter_mut().zip(&image.px) {
            *total += value / moments.len() as f32;
        }
    }
    let rgba = crate::frames::Rgba { w, h, px: filmcraft_render::Image { w, h, px: sum }.over_black_rgba8() };
    let key = crate::frames::FrameKey {
        target: crate::frames::Target::Item(filmcraft_project::ItemId(u64::MAX)),
        frame: 0,
        size: w as u32,
        revision: 0,
        draft: false,
    };
    app.texture_for(ctx, &name, key, &rgba)
}
