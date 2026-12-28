//! Claude Effects panel: ready-made effect looks for the selected video clips, and how strong they are. A clip wears one
//! look at a time, so a click on another swaps it. A look also goes on a part of the picture without cutting the clips, at
//! the playhead or where it is dragged on the Timeline. Every action is an `effects.*Look` command (`filmcraft_engine::looks`).
//! The panel opens in a window of its own, for a second screen.
//!
//! Automation ids: `claudeEffects.looks.<id>`, `claudeEffects.strength`, `.scope.clip`, `.scope.part`, `.length`, `.remove`,
//! `.prepare`, `.progress`, `.cancel`, `.float`, `.close`.

use craft::behavior::{EditEvent, Selection, SelectionChange, keyed};
use craft::ui::buttons::Button;
use craft::ui::choice::Segmented;
use craft::ui::contract::{
    Bind, CollectionEvent, Entry, FieldLayout, LeadSource, ListDrag, Pad, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _, Sizing,
};
use craft::ui::display::{Shade, Text};
use craft::ui::form::{Field, FieldDecimals, SliderField, SliderFieldLayout};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::list::ThumbAspect;
use craft::ui::style::TypeRole;
use craft::ui::tile_grid::{CardText, GridZoom, Tile, TileGrid};
use egui::{Rect, pos2};
use filmcraft_engine::looks::{LOOKS, Look, PART_DEFAULT, STRENGTH, targets, worn};
use filmcraft_project::ItemKind;
use filmcraft_time::{TICKS_PER_SECOND, Tick};
use serde_json::{Value, json};

use crate::FilmcraftApp;
use crate::dock::{LayoutExt as _, PanelKind};
use crate::panels::claude_common;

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
    let docked = app.ui.dock.is_docked(PanelKind::ClaudeEffects);
    let part = app.ui.look_part;
    let strength = look.map_or(100.0, |(_, strength)| strength);
    // the part under the playhead that is selected already: a click swaps its look rather than laying another over it
    let on_part = first.is_some_and(|it| {
        let at = app.session.playhead();
        look.is_some()
            && clips.len() == 1
            && it.start <= at
            && at < it.end()
            && app.session.project.item(it.item).is_some_and(|item| matches!(item.kind, ItemKind::AdjustmentLayer { .. }))
    });
    let smooth = claude_common::Smooth::of(app, if look.is_some() { &clips } else { &[] }, false);
    let textures: Vec<_> = LOOKS.iter().map(|look| picture(app, &ctx, look)).collect();
    let mut prepare = None;
    let mut scope = None;
    let mut footer: Option<(&'static str, Value)> = None;
    let mut window = None;
    let mut picked = None;
    Stack::new()
        .fill()
        .pad(Pad::Control)
        .footer(|ui, _| {
            Stack::new().fill_width().show(ui, |ui, _| {
                Field::new(tl!("Apply To")).layout(FieldLayout::Above).show(ui, |ui, _| {
                    let scopes = [
                        Entry::new(false, tl!("Whole Clip")).full_key("claudeEffects.scope.clip"),
                        Entry::new(true, tl!("A Part, Without Cutting")).full_key("claudeEffects.scope.part"),
                    ];
                    let out = Segmented::new(tl!("Apply To"), Bind::given(part.is_some()), &scopes).show(ui);
                    for event in &out.events {
                        if let EditEvent::Commit { after, .. } | EditEvent::Set { after, .. } = event {
                            scope = Some(after.then_some(PART_DEFAULT));
                        }
                    }
                });
                if let Some(length) = part {
                    Field::new(tl!("Length of the Part")).layout(FieldLayout::Above).show(ui, |ui, _| {
                        let out = SliderField::new(tl!("Length of the Part"), Bind::given(length), 0.2..=15.0)
                            .step(0.1)
                            .unit("s")
                            .field_decimals(FieldDecimals::Step)
                            .layout(SliderFieldLayout::Inline)
                            .automation_key("claudeEffects.length")
                            .show(ui);
                        for event in &out.events {
                            if let EditEvent::Commit { after, .. } | EditEvent::Set { after, .. } = event {
                                scope = Some(Some(*after));
                            }
                        }
                    });
                }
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
                prepare = smooth.show(ui, "claudeEffects");
            });
        })
        .show(&mut child, |ui, _| {
            Row::new().fill_width().show(ui, |ui, _| {
                Text::new(heading.clone()).role(TypeRole::Caption).shade(Shade::Muted).sizing(Sizing::FillWidth).show(ui);
                window = claude_common::window_buttons(ui, docked, "claudeEffects");
            });
            Text::new(match part {
                None => tl!("Click an effect, or drag it onto a clip"),
                Some(_) => tl!("Click to put it at the playhead, or drag it to where you want it"),
            })
            .role(TypeRole::Caption)
            .shade(Shade::Muted)
            .show(ui);
            picked = gallery(ui, &textures, worn_id, strength, part);
        });
    if let Some(id) = claude_common::on_release(ui, "effects", picked)
        && let Some(chosen) = filmcraft_engine::looks::find(id)
    {
        let title = crate::i18n::t(chosen.name).to_string();
        // a new look keeps the strength that was set for the one before it
        let done = match part.filter(|_| !on_part) {
            Some(length) => claude_common::run(app, &ctx, "effects.addLook", json!({"look": id, "strength": strength, "length": length, "name": title})),
            None => claude_common::run(app, &ctx, "effects.applyLook", json!({"look": id, "strength": strength})),
        };
        if done {
            claude_common::applied(app, &ctx, tlf!("{name} applied", name = title));
        }
    }
    if let Some((command, params)) = footer {
        claude_common::run(app, &ctx, command, params);
    }
    if let Some(scope) = scope {
        app.ui.look_part = scope;
    }
    claude_common::run_smooth(app, &ctx, prepare, &clips, false);
    claude_common::run_window(app, PanelKind::ClaudeEffects, window, WINDOW);
}

/// The looks, with the one in use (`worn`) marked, and the one picked this pass: one click applies, as does Enter.
/// A drag carries the look, its strength and the length of the part.
fn gallery(ui: &mut egui::Ui, textures: &[egui::TextureId], worn: Option<&'static str>, strength: f64, part: Option<f64>) -> Option<&'static str> {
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
        .drag_payload(move |drag: &ListDrag<&'static str>| Some(crate::drag::DragPayload::Look { look: drag.grabbed, strength, part }))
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
    let effects = look.effects(if moments.len() > 1 { 160.0 } else { 100.0 });
    let mut sum = vec![0.0f32; w * h * 4];
    for seconds in moments {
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
