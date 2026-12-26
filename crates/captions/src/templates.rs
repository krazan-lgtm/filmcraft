//! Ready-made caption styles: the looks most used on short videos and films, under names of our own.
//! A template fits the frame it is applied to ([`Template::style`]).

use filmcraft_project::{CaptionAnchor, CaptionHighlight, CaptionStyle};

/// One ready-made style.
#[derive(Clone, Copy, Debug)]
pub struct Template {
    /// Stable name in commands.
    pub id: &'static str,
    /// English name; the interface translates it.
    pub name: &'static str,
    /// What it looks like, in English.
    pub description: &'static str,
    /// The style on a 16:9 frame.
    base: fn() -> CaptionStyle,
}

impl Template {
    /// The style for a `w`×`h` frame. Sizes count from the frame's height, so on a square or an upright frame the text is
    /// smaller by that measure, to fill a like share of the width, and it stands higher, clear of the buttons that
    /// phone apps lay over the foot of a video.
    pub fn style(&self, w: u32, h: u32) -> CaptionStyle {
        let mut style = (self.base)();
        let aspect = f64::from(w.max(1)) / f64::from(h.max(1));
        let (size, lift) = if aspect < 0.8 {
            (0.6, 0.16)
        } else if aspect < 1.3 {
            (0.8, 0.04)
        } else {
            (1.0, 0.0)
        };
        style.size *= size;
        style.outline *= size;
        style.shadow *= size;
        style.corner *= size;
        style.margin = (style.margin + lift).min(0.45);
        style
    }
}

/// White bold text, no box, on the lower part of the frame: what most of the templates start from.
fn bold(size: f32) -> CaptionStyle {
    CaptionStyle { size, font_style: "Bold".into(), background: false, line_spacing: 1.15, margin: 0.1, ..Default::default() }
}

pub const TEMPLATES: [Template; 10] = [
    Template {
        id: "cleanBox",
        name: "Clean Box",
        description: "White text on a dark box. Reads on any picture.",
        base: || CaptionStyle { corner: 10.0, ..Default::default() },
    },
    Template {
        id: "boldOutline",
        name: "Bold Outline",
        description: "Big white text with a thick black outline.",
        base: || CaptionStyle { outline: 6.0, ..bold(72.0) },
    },
    Template {
        id: "wordColor",
        name: "Word Color",
        description: "Capitals, four words at a time, the spoken word in yellow.",
        base: || CaptionStyle {
            outline: 7.0,
            uppercase: true,
            words_shown: 4,
            highlight: CaptionHighlight::Color,
            highlight_color: [255, 221, 0, 255],
            ..bold(84.0)
        },
    },
    Template {
        id: "wordBox",
        name: "Word Box",
        description: "The spoken word stands on a colored box.",
        base: || CaptionStyle {
            outline: 3.0,
            words_shown: 5,
            highlight: CaptionHighlight::Box,
            highlight_color: [124, 58, 237, 255],
            corner: 14.0,
            ..bold(76.0)
        },
    },
    Template {
        id: "karaoke",
        name: "Karaoke",
        description: "Words fill with color as they are spoken.",
        base: || CaptionStyle { outline: 5.0, highlight: CaptionHighlight::Spoken, highlight_color: [34, 211, 238, 255], ..bold(68.0) },
    },
    Template {
        id: "oneWord",
        name: "One Word",
        description: "One huge word at a time, in the middle.",
        base: || CaptionStyle { outline: 9.0, uppercase: true, words_shown: 1, pop: true, anchor: CaptionAnchor::Middle, ..bold(150.0) },
    },
    Template {
        id: "punch",
        name: "Punch",
        description: "Three words pop in, the spoken one in green.",
        base: || CaptionStyle {
            outline: 7.0,
            shadow: 14.0,
            uppercase: true,
            words_shown: 3,
            pop: true,
            highlight: CaptionHighlight::Color,
            highlight_color: [74, 222, 128, 255],
            margin: 0.16,
            ..bold(100.0)
        },
    },
    Template {
        id: "cinema",
        name: "Cinema",
        description: "Small serif text with a soft shadow, as in films.",
        base: || CaptionStyle {
            font: "Noto Serif".into(),
            font_style: "Regular".into(),
            size: 46.0,
            color: [250, 246, 235, 255],
            background: false,
            shadow: 10.0,
            margin: 0.07,
            ..Default::default()
        },
    },
    Template {
        id: "neon",
        name: "Neon",
        description: "White text with a pink glow.",
        base: || CaptionStyle { shadow: 26.0, shadow_color: [255, 32, 160, 255], outline: 1.5, outline_color: [255, 120, 200, 255], ..bold(76.0) },
    },
    Template {
        id: "typewriter",
        name: "Typewriter",
        description: "Words appear as they are spoken, on a dark strip.",
        base: || CaptionStyle {
            font: "JetBrains Mono".into(),
            font_style: "Regular".into(),
            size: 48.0,
            color: [190, 242, 100, 255],
            background_color: [10, 14, 10, 225],
            highlight: CaptionHighlight::Reveal,
            ..Default::default()
        },
    },
];

/// The template called `id`.
pub fn find(id: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|template| template.id == id)
}
