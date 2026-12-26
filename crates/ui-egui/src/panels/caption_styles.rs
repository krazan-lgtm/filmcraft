//! Claude Caption Styles panel: ready-made looks for the captions on screen, and the controls to change them. It works on one
//! caption track's style, which the Program monitor and the export draw. Every action is a `captions.*` command, so the
//! panel, the CLI and MCP share one path. The panel opens in a window of its own, for a second screen.
//!
//! Automation ids: `captionStyles.track`, `captionStyles.templates.<id>`, `captionStyles.size`, `.color`, `.position`,
//! `.margin`, `.uppercase`, `.highlight`, `.highlightColor`, `.words`, `.pop`, `.outline`, `.outlineColor`, `.shadow`,
//! `.shadowColor`, `.box`, `.boxColor`, `.corner`, `.float`.

use craft::behavior::{EditEvent, IconId, Selection, SelectionChange, keyed};
use craft::color_ui::ui::{ColorPopover, PickedColor};
use craft::ui::buttons::Button;
use craft::ui::choice::{Checkbox, Segmented};
use craft::ui::contract::{
    Bind, CollectionEvent, Entry, FieldLayout, Gap, LeadSource, Pad, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _, Sizing,
};
use craft::ui::display::{Shade, Text};
use craft::ui::form::{Field, SliderField, SliderFieldLayout};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::list::ThumbAspect;
use craft::ui::notices::{NoticeAction, NoticeIcon};
use craft::ui::pickers::Select;
use craft::ui::primitives::IconSpec;
use craft::ui::style::TypeRole;
use craft::ui::tile_grid::{CardText, GridZoom, Tile, TileGrid};
use egui::{Rect, pos2};
use filmcraft_captions::templates::{TEMPLATES, Template};
use filmcraft_project::{Caption, CaptionAnchor, CaptionHighlight, CaptionStyle, ClipId};
use filmcraft_time::Tick;
use serde_json::{Value, json};

use crate::FilmcraftApp;
use crate::dock::{self, LayoutExt as _, PanelKind};

/// Where the panel first floats, as `[x, y, width, height]`: room for the styles three across, over the controls.
const WINDOW: [f32; 4] = [120.0, 90.0, 460.0, 680.0];
/// The height of a template's picture, in pixels.
const PICTURE_H: usize = 126;
/// How much larger than on a real frame the picture draws the text, so that it reads at this size.
const PICTURE_ZOOM: f32 = 2.4;

/// Show the templates and the controls of one caption track's style.
pub fn show(app: &mut FilmcraftApp, ui: &mut egui::Ui, rect: Rect) {
    let project = app.session.project.clone();
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    let Some(seq) = app.session.state.active_sequence.and_then(|id| project.sequence(id)) else {
        crate::panels::empty_state(tl!("Open a sequence to style its captions")).show(&mut child);
        return;
    };
    let picked = app.ui.caption_track.and_then(|id| seq.caption_tracks.iter().find(|track| track.id == id));
    let Some(track) = picked.or(seq.caption_tracks.first()) else {
        let from_speech = if app.transcript_cache.content(&app.session).words().is_empty() { "sequence.transcribe" } else { "transcript.createCaptions" };
        let notice = crate::panels::empty_state(tl!("Styles change the captions on screen. Make captions from the speech, or import a caption file."))
            .icon(NoticeIcon::Custom(IconSpec::svg(IconId::new("captions"))))
            .title(tl!("Add captions first"))
            .action(NoticeAction::command(from_speech).part("fromSpeech"))
            .action(NoticeAction::command("captions.import").part("import"))
            .automation_key("captionStyles.empty");
        crate::panels::show_feature_empty_state(notice, &mut child);
        return;
    };

    let ctx = ui.ctx().clone();
    let sample = tl!("Your captions here").to_string();
    let textures: Vec<_> = TEMPLATES.iter().map(|template| picture(app, &ctx, template, &sample)).collect();
    // marked while the style is as the template made it
    let (w, h) = (seq.settings.width, seq.settings.height);
    let worn = TEMPLATES.iter().find(|template| template.style(w, h) == track.style).map(|template| template.id);
    let docked = app.ui.dock.is_docked(PanelKind::CaptionStyles);
    let mut actions = Actions { track: track.id.0, run: Vec::new() };
    let mut footer_actions = Actions { track: track.id.0, run: Vec::new() };
    let mut float = false;
    let mut chosen = None;
    let tracks: Vec<_> = seq.caption_tracks.iter().map(|track| Entry::new(track.id, track.name.clone())).collect();
    Stack::new()
        .fill()
        .pad(Pad::Control)
        .footer(|ui, _| {
            Stack::new().fill_width().room_height(rect.height() * 0.55).scroll(craft::ui::contract::Scroll::vertical()).show(ui, |ui, _| {
                controls(ui, &track.style, &mut footer_actions);
            });
        })
        .show(&mut child, |ui, _| {
            Row::new().fill_width().show(ui, |ui, _| {
                if tracks.len() > 1 {
                    chosen = Select::new(tl!("Caption track"), Bind::given(track.id), &tracks).automation_key("captionStyles.track").show(ui).value().copied();
                } else {
                    Text::new(tl!("Click a style to use it")).role(TypeRole::Caption).shade(Shade::Muted).sizing(Sizing::FillWidth).show(ui);
                }
                if docked {
                    float = Button::new(tl!("Open in Its Own Window"))
                        .tooltip(tl!("Move this panel to a window you can drag to another screen"))
                        .automation_key("captionStyles.float")
                        .show(ui)
                        .clicked();
                }
            });
            templates(ui, &textures, worn, &mut actions);
        });
    if let Some(id) = chosen {
        app.ui.caption_track = Some(id);
    }
    for (command, params) in actions.run.into_iter().chain(footer_actions.run) {
        if let Err(e) = crate::menus::invoke(app, &ctx, command, params) {
            app.ui.status = e;
        }
    }
    if float && let Err(e) = app.apply_dock(craft::behavior::dock::Action::float(PanelKind::CaptionStyles, dock::rect_of(WINDOW))) {
        app.ui.status = e;
    }
}

/// The commands this pass asked for, on one track.
struct Actions {
    track: u64,
    run: Vec<(&'static str, Value)>,
}

impl Actions {
    fn set(&mut self, key: &str, value: Value) {
        self.run.push(("captions.setStyle", json!({"track": self.track, key: value})));
    }

    /// The value an edit ended on, unless that is where it started.
    fn edited<'e, T: PartialEq + 'e>(&mut self, events: impl IntoIterator<Item = &'e EditEvent<T>>, now: &T, key: &str, value: impl Fn(&T) -> Value) {
        for event in events {
            if let EditEvent::Commit { after, .. } | EditEvent::Set { after, .. } = event
                && after != now
            {
                self.set(key, value(after));
            }
        }
    }
}

fn templates(ui: &mut egui::Ui, textures: &[egui::TextureId], worn: Option<&'static str>, actions: &mut Actions) {
    let keys: Vec<&'static str> = TEMPLATES.iter().map(|template| template.id).collect();
    let source = keyed(&keys, |key: &&'static str| *key);
    let out = TileGrid::new(tl!("Claude Caption Styles"))
        .automation_key("captionStyles.templates")
        .aspect(16.0 / 9.0)
        .zoom(GridZoom::Fixed(1.0))
        .card()
        .card_text(CardText::Library)
        .select(SelectMode::Single)
        .selection(Bind::given(worn.map(Selection::single).unwrap_or_default()))
        .show_items(ui, &source, &mut |_, cx| {
            let (template, texture) = (&TEMPLATES[cx.at], textures[cx.at]);
            Tile::new(crate::i18n::t(template.name).to_string())
                .automation_key(format!("captionStyles.templates.{}", template.id))
                .tooltip(crate::i18n::t(template.description).to_string())
                .thumb(ThumbAspect::new(16, 9), move |cx, rect| cx.picture(texture, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), 0.0))
        });
    // One click applies, as does Enter; a double click's Activate would only repeat it.
    let mut picked = None;
    for event in out.response.events {
        match event {
            CollectionEvent::Activate(id) | CollectionEvent::Picked { key: id, .. } => picked = Some(id),
            CollectionEvent::Selection { change: SelectionChange::Set(ids), by: LeadSource::Pointer, .. } if ids.len() == 1 => picked = ids.first().copied(),
            _ => {}
        }
    }
    if let Some(id) = picked {
        actions.run.push(("captions.applyTemplate", json!({"track": actions.track, "template": id})));
    }
}

fn controls(ui: &mut egui::Ui, style: &CaptionStyle, actions: &mut Actions) {
    let slider =
        |ui: &mut egui::Ui, actions: &mut Actions, label: &'static str, id: &str, key: &str, value: f32, scale: f64, range: (f64, f64), unit: &'static str| {
            let now = (f64::from(value) * scale * 10.0).round() / 10.0;
            Field::new(label).layout(FieldLayout::Above).show(ui, |ui, _| {
                let out = SliderField::new(label, Bind::given(now), range.0..=range.1)
                    .step(1.0)
                    .unit(unit)
                    .layout(SliderFieldLayout::Inline)
                    .automation_key(format!("captionStyles.{id}"))
                    .show(ui);
                actions.edited(out.events.iter(), &now, key, |v| json!(v / scale));
            });
        };
    let color = |ui: &mut egui::Ui, actions: &mut Actions, label: &'static str, id: &str, key: &str, value: [u8; 4], on: bool| {
        let channel = |v: u8| f32::from(v) / 255.0;
        let now = PickedColor::rgb(craft::theme::Srgba::new(channel(value[0]), channel(value[1]), channel(value[2]), channel(value[3])));
        Row::new().show(ui, |ui, _| {
            ui.add_enabled_ui(on, |ui| {
                let key_id = format!("captionStyles.{id}");
                let picker = format!("{key_id}.picker");
                let out = ColorPopover::new(label, Bind::given(now)).automation_key(key_id).picker(|p| p.alpha(true).automation_key(picker.clone())).show(ui);
                for event in &out.events {
                    if let EditEvent::Commit { after, .. } | EditEvent::Set { after, .. } = event {
                        actions.set(key, json!(after.color.to_rgba().0));
                    }
                }
            });
            Text::new(label).show(ui);
        });
    };
    let check = |ui: &mut egui::Ui, actions: &mut Actions, label: &'static str, id: &str, now: bool, value: &dyn Fn(bool) -> (&'static str, Value)| {
        let out = Checkbox::new(Bind::given(now)).label(label).automation_key(format!("captionStyles.{id}")).show(ui);
        for event in &out.events {
            if let EditEvent::Commit { after, .. } | EditEvent::Set { after, .. } = event {
                let (key, value) = value(*after);
                actions.set(key, value);
            }
        }
    };
    Stack::new().fill_width().gap(Gap::Section).show(ui, |ui, _| {
        slider(ui, actions, tl!("Text size"), "size", "size", style.size, 1.0, (12.0, 200.0), "px");
        Field::new(tl!("Position")).layout(FieldLayout::Above).show(ui, |ui, _| {
            let places = [
                Entry::new(CaptionAnchor::Top, tl!("Top")).full_key("captionStyles.position.top"),
                Entry::new(CaptionAnchor::Middle, tl!("Middle")).full_key("captionStyles.position.middle"),
                Entry::new(CaptionAnchor::Bottom, tl!("Bottom")).full_key("captionStyles.position.bottom"),
            ];
            let out = Segmented::new(tl!("Position"), Bind::given(style.anchor), &places).show(ui);
            actions.edited(out.events.iter(), &style.anchor, "anchor", |anchor| {
                json!(match anchor {
                    CaptionAnchor::Top => "top",
                    CaptionAnchor::Middle => "middle",
                    CaptionAnchor::Bottom => "bottom",
                })
            });
        });
        if style.anchor != CaptionAnchor::Middle {
            slider(ui, actions, tl!("Distance from the edge"), "margin", "margin", style.margin, 100.0, (0.0, 45.0), "%");
        }
        Field::new(tl!("Spoken word")).layout(FieldLayout::Above).show(ui, |ui, _| {
            let kinds: Vec<_> = CaptionHighlight::ALL
                .into_iter()
                .map(|kind| {
                    let label = match kind {
                        CaptionHighlight::None => tl!("No highlight"),
                        CaptionHighlight::Color => tl!("Changes color"),
                        CaptionHighlight::Box => tl!("Gets a box"),
                        CaptionHighlight::Spoken => tl!("Fills with color, and stays"),
                        CaptionHighlight::Reveal => tl!("Appears as it is spoken"),
                    };
                    Entry::new(kind, label)
                })
                .collect();
            let out = Select::new(tl!("Spoken word"), Bind::given(style.highlight), &kinds)
                .sizing(Sizing::FillWidth)
                .automation_key("captionStyles.highlight")
                .show(ui);
            if let Some(kind) = out.value() {
                actions.set("highlight", json!(kind.id()));
            }
        });
        Field::new(tl!("Words at a time")).layout(FieldLayout::Above).show(ui, |ui, _| {
            let mut counts: Vec<_> = (0..=8u8).map(|n| Entry::new(n, if n == 0 { tl!("Whole caption").to_string() } else { n.to_string() })).collect();
            if style.words_shown > 8 {
                counts.push(Entry::new(style.words_shown, style.words_shown.to_string()));
            }
            let out = Select::new(tl!("Words at a time"), Bind::given(style.words_shown), &counts)
                .sizing(Sizing::FillWidth)
                .automation_key("captionStyles.words")
                .show(ui);
            if let Some(n) = out.value() {
                actions.set("wordsShown", json!(n));
            }
        });
        check(ui, actions, tl!("Pop in"), "pop", style.pop, &|on| ("pop", json!(on)));
        check(ui, actions, tl!("All capitals"), "uppercase", style.uppercase, &|on| ("uppercase", json!(on)));
        check(ui, actions, tl!("Box behind the text"), "box", style.background, &|on| ("background", json!(on)));
        color(ui, actions, tl!("Text color"), "color", "color", style.color, true);
        let lit = matches!(style.highlight, CaptionHighlight::Color | CaptionHighlight::Box | CaptionHighlight::Spoken);
        color(ui, actions, tl!("Highlight color"), "highlightColor", "highlightColor", style.highlight_color, lit);
        color(ui, actions, tl!("Outline color"), "outlineColor", "outlineColor", style.outline_color, style.outline > 0.0);
        color(ui, actions, tl!("Shadow color"), "shadowColor", "shadowColor", style.shadow_color, style.shadow > 0.0);
        color(ui, actions, tl!("Box color"), "boxColor", "backgroundColor", style.background_color, style.background);
        slider(ui, actions, tl!("Outline"), "outline", "outline", style.outline, 1.0, (0.0, 40.0), "px");
        slider(ui, actions, tl!("Shadow"), "shadow", "shadow", style.shadow, 1.0, (0.0, 60.0), "px");
        slider(ui, actions, tl!("Rounded corners"), "corner", "corner", style.corner, 1.0, (0.0, 100.0), "px");
    });
}

/// A template's picture: the sample words in its style, part way through being spoken.
fn picture(app: &mut FilmcraftApp, ctx: &egui::Context, template: &Template, sample: &str) -> egui::TextureId {
    let name = format!("caption-style-{}-{sample}", template.id);
    if let Some((id, _)) = app.texture_existing(&name) {
        return id;
    }
    let (w, h) = (PICTURE_H * 16 / 9, PICTURE_H);
    let mut style = template.style(1920, 1080);
    // the large styles would leave the picture: each is drawn as large as it still reads whole
    let largest = if style.words_shown == 1 { 260.0 } else { 170.0 };
    let zoom = PICTURE_ZOOM.min(largest / style.size.max(1.0));
    style.size *= zoom;
    style.outline *= zoom;
    style.shadow *= zoom;
    style.corner *= zoom;
    style.anchor = CaptionAnchor::Middle;
    let caption = Caption {
        id: ClipId(0),
        start: Tick::ZERO,
        duration: Tick(100),
        text: sample.to_string(),
        speaker: None,
        cue_id: None,
        settings: String::new(),
        word_times: Vec::new(),
    };
    // a dusk of dark blue to warm grey, on which light text, outlines and dark boxes all show
    let mut px = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (across, down) = (x as f32 / w as f32, y as f32 / h as f32);
            px.extend([0.04 + 0.16 * across, 0.07 + 0.06 * down, 0.14 + 0.04 * (1.0 - down), 1.0]);
        }
    }
    // a pop has settled by then
    let at = Tick(filmcraft_time::TICKS_PER_SECOND);
    let caption = Caption { duration: Tick(at.0 * 2), ..caption };
    if let Some(overlay) = filmcraft_captions::burn::render_caption_at(&caption, &style, at, w, h) {
        overlay.composite_onto(&mut px, w, h);
    }
    let image = filmcraft_render::Image { w, h, px };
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
