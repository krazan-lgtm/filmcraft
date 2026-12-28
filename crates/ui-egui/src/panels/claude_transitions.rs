//! Claude Transitions panel: ready-made transitions for the cuts between clips, their length, and one button for every
//! cut. Every action is a `transitions.*` command (`filmcraft_engine::transition_templates`), which also says which cut is
//! meant. The panel opens in a window of its own, for a second screen.
//!
//! Automation ids: `claudeTransitions.templates.<id>`, `claudeTransitions.duration`, `.all`, `.remove`,
//! `.prepare`, `.progress`, `.cancel`, `.float`, `.close`.

use craft::behavior::{EditEvent, Selection, SelectionChange, keyed};
use craft::ui::buttons::Button;
use craft::ui::contract::{
    Bind, CollectionEvent, FieldLayout, LeadSource, ListDrag, Pad, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _, Sizing,
};
use craft::ui::display::{Shade, Text};
use craft::ui::form::{Field, FieldDecimals, SliderField, SliderFieldLayout};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::list::ThumbAspect;
use craft::ui::style::TypeRole;
use craft::ui::tile_grid::{CardText, GridZoom, Tile, TileGrid};
use egui::{Rect, pos2};
use filmcraft_engine::transition_templates::{SECONDS, TEMPLATES, Template, targets};
use filmcraft_time::TICKS_PER_SECOND;
use serde_json::{Value, json};

use crate::FilmcraftApp;
use crate::dock::{LayoutExt as _, PanelKind};
use crate::panels::claude_common;

/// Where the panel first floats, as `[x, y, width, height]`: the templates three across.
const WINDOW: [f32; 4] = [180.0, 90.0, 460.0, 640.0];
/// The size of a template's picture, in pixels.
const PICTURE: (usize, usize) = (224, 126);

/// Show the templates, and the transition on the cut they go to.
pub fn show(app: &mut FilmcraftApp, ui: &mut egui::Ui, rect: Rect) {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    if app.session.active_sequence().is_none() {
        crate::panels::empty_state(tl!("Open a sequence to use Claude Transitions")).show(&mut child);
        return;
    }
    let ctx = ui.ctx().clone();
    let cuts = targets(&app.session);
    let on = cuts.iter().find_map(|cut| cut.transition.as_ref());
    let heading = match cuts.as_slice() {
        [] => tl!("Place two clips side by side in the Timeline").to_string(),
        [cut] => {
            let name = |clip| app.session.active_sequence().and_then(|q| q.find_item(clip)).map(|(_, it)| it.name.clone()).unwrap_or_default();
            format!("{} → {}", name(cut.from), name(cut.to))
        }
        many => tlf!("{n} cuts selected", n = many.len()),
    };
    let worn = on
        .and_then(|t| Template::of(&t.effect).map(|template| template.name).or(t.effect.def().map(|def| def.name)))
        .map(|name| crate::i18n::t(name).to_string());
    let heading = match worn {
        Some(name) => format!("{name} · {heading}"),
        None => heading,
    };
    let length = on.map(|t| t.duration.0 as f64 / TICKS_PER_SECOND as f64);
    let shown = length.or(app.ui.transition_seconds).unwrap_or(0.5);
    let shown = (shown * 100.0).round() / 100.0;
    let worn_id = on.and_then(|t| Template::of(&t.effect)).map(|template| template.id);
    let textures: Vec<_> = TEMPLATES.iter().map(|template| picture(app, &ctx, template)).collect();
    let docked = app.ui.dock.is_docked(PanelKind::ClaudeTransitions);
    let mut footer: Option<(&'static str, Value)> = None;
    let ends: Vec<_> = cuts.first().filter(|cut| cut.transition.is_some()).map(|cut| vec![cut.from, cut.to]).unwrap_or_default();
    let smooth = claude_common::Smooth::of(app, &ends, true);
    let mut prepare = None;
    let mut seconds = None;
    let mut everywhere = false;
    let mut window = None;
    let mut picked = None;
    let app_seconds = app.ui.transition_seconds;
    Stack::new()
        .fill()
        .pad(Pad::Control)
        .footer(|ui, _| {
            Stack::new().fill_width().show(ui, |ui, _| {
                Field::new(tl!("Duration")).layout(FieldLayout::Above).show(ui, |ui, _| {
                    let out = SliderField::new(tl!("Duration"), Bind::given(shown), SECONDS)
                        .step(0.05)
                        .unit("s")
                        .field_decimals(FieldDecimals::Step)
                        .layout(SliderFieldLayout::Inline)
                        .automation_key("claudeTransitions.duration")
                        .show(ui);
                    for event in &out.events {
                        if let EditEvent::Commit { after, .. } | EditEvent::Set { after, .. } = event
                            && *after != shown
                        {
                            seconds = Some(*after);
                        }
                    }
                });
                Row::new().fill_width().show(ui, |ui, _| {
                    everywhere = Button::new(tl!("Use on Every Cut"))
                        .tooltip(tl!("Put this cut's transition on every cut between touching clips"))
                        .enabled(on.is_some())
                        .automation_key("claudeTransitions.all")
                        .show(ui)
                        .clicked();
                    if Button::new(tl!("Remove Transition")).enabled(on.is_some()).automation_key("claudeTransitions.remove").show(ui).clicked() {
                        footer = Some(("transitions.clear", json!({})));
                    }
                });
                prepare = smooth.show(ui, "claudeTransitions");
            });
        })
        .show(&mut child, |ui, _| {
            Row::new().fill_width().show(ui, |ui, _| {
                Text::new(heading.clone()).role(TypeRole::Caption).shade(Shade::Muted).sizing(Sizing::FillWidth).show(ui);
                window = claude_common::window_buttons(ui, docked, "claudeTransitions");
            });
            Text::new(tl!("Click a transition, or drag it onto a cut")).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
            picked = gallery(ui, &textures, worn_id, app_seconds);
        });
    if let Some(seconds) = seconds {
        app.ui.transition_seconds = Some(seconds);
        if on.is_some() {
            footer = Some(("transitions.setDuration", json!({"seconds": seconds})));
        }
    }
    if everywhere {
        footer = Some(("transitions.copyToAll", json!({})));
    }
    let chosen = claude_common::on_release(ui, "transitions", picked).and_then(filmcraft_engine::transition_templates::find).map(|template| {
        let id = template.id;
        let mut params = json!({"template": id});
        // a transition already there keeps its length
        if let (None, Some(seconds)) = (length, app.ui.transition_seconds) {
            params["seconds"] = json!(seconds);
        }
        (crate::i18n::t(template.name).to_string(), params)
    });
    if let Some((title, params)) = chosen
        && claude_common::run(app, &ctx, "transitions.applyTemplate", params)
    {
        claude_common::applied(app, &ctx, tlf!("{name} applied", name = title));
    }
    if let Some((command, params)) = footer {
        claude_common::run(app, &ctx, command, params);
    }
    claude_common::run_smooth(app, &ctx, prepare, &ends, true);
    claude_common::run_window(app, PanelKind::ClaudeTransitions, window, WINDOW);
}

/// The templates, with the one in use (`worn`) marked, and the one picked this pass: one click applies, as does Enter.
fn gallery(ui: &mut egui::Ui, textures: &[egui::TextureId], worn: Option<&'static str>, seconds: Option<f64>) -> Option<&'static str> {
    let keys: Vec<&'static str> = TEMPLATES.iter().map(|template| template.id).collect();
    let source = keyed(&keys, |key: &&'static str| *key);
    let out = TileGrid::new(tl!("Claude Transitions"))
        .automation_key("claudeTransitions.templates")
        .aspect(16.0 / 9.0)
        .zoom(GridZoom::Fixed(1.0))
        .card()
        .card_text(CardText::Library)
        .select(SelectMode::Single)
        .selection(Bind::given(worn.map(Selection::single).unwrap_or_default()))
        .drag_payload(move |drag: &ListDrag<&'static str>| Some(crate::drag::DragPayload::Transition { template: drag.grabbed, seconds }))
        .show_items(ui, &source, &mut |_, cx| {
            let (template, texture) = (&TEMPLATES[cx.at], textures[cx.at]);
            Tile::new(crate::i18n::t(template.name).to_string())
                .automation_key(format!("claudeTransitions.templates.{}", template.id))
                .tooltip(crate::i18n::t(template.description).to_string())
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

/// A template's picture: the transition part way between two sample pictures.
fn picture(app: &mut FilmcraftApp, ctx: &egui::Context, template: &Template) -> egui::TextureId {
    let name = format!("claude-transition-{}", template.id);
    if let Some((id, _)) = app.texture_existing(&name) {
        return id;
    }
    let (w, h) = PICTURE;
    // a fade to black or white is all black or white in the middle: the first shows on its way out, the second just before
    let progress = match template.id {
        "blackFade" => 0.3,
        "whiteFlash" => 0.44,
        _ => 0.42,
    };
    let image = match template.effect() {
        Some(effect) => filmcraft_render::lumetri_presets::between(&effect, progress, w, h),
        None => filmcraft_render::Image::filled(w, h, [0.0, 0.0, 0.0, 1.0]),
    };
    let rgba = crate::frames::Rgba { w, h, px: image.over_black_rgba8() };
    let key = crate::frames::FrameKey {
        target: crate::frames::Target::Item(filmcraft_project::ItemId(u64::MAX)),
        frame: 0,
        size: w as u32,
        revision: 0,
        draft: false,
    };
    app.texture_for(ctx, &name, key, &rgba)
}
