//! Colours, fonts and text styles.
//!
//! A dark theme in the manner of the reference plug-ins: neutral charcoal greys carry the layout,
//! one saturated accent (amber) marks the side signal and the width, a cool grey-blue marks the
//! mono and reference paths, and red is reserved for clipping. Everything is drawn as vectors in
//! points; egui renders text at the window's pixel density, so the editor is sharp at every
//! scale.

use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, TextFormat, text::LayoutJob};
use std::sync::Arc;

/// Window background.
pub const BG: Color32 = Color32::from_rgb(0x15, 0x16, 0x19);
/// Panel background.
pub const PANEL: Color32 = Color32::from_rgb(0x1d, 0x1f, 0x23);
/// Raised surfaces (buttons, knob bodies).
pub const RAISED: Color32 = Color32::from_rgb(0x2a, 0x2c, 0x32);
/// Hover state of raised surfaces.
pub const RAISED_HOVER: Color32 = Color32::from_rgb(0x34, 0x37, 0x3e);
/// Hairline dividers and outlines.
pub const LINE: Color32 = Color32::from_rgb(0x30, 0x33, 0x39);
/// Tracks of knobs, meters and bars.
pub const TRACK: Color32 = Color32::from_rgb(0x2b, 0x2e, 0x34);
/// Faint grid lines.
pub const GRID: Color32 = Color32::from_rgb(0x25, 0x27, 0x2c);

/// Primary text and values.
pub const TEXT: Color32 = Color32::from_rgb(0xe9, 0xe9, 0xeb);
/// Labels.
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x9b, 0x9e, 0xa6);
/// Inactive labels and scale numbers.
pub const TEXT_FAINT: Color32 = Color32::from_rgb(0x62, 0x66, 0x6e);

/// Accent: side signal, width, active states.
pub const ACCENT: Color32 = Color32::from_rgb(0xf2, 0xa6, 0x3b);
/// Cool secondary: mono fold-down and reference path.
pub const COOL: Color32 = Color32::from_rgb(0x86, 0xa8, 0xcc);
/// Clipping.
pub const RED: Color32 = Color32::from_rgb(0xe5, 0x4d, 0x4d);

/// Font family of the medium weight (values).
pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}

/// Font family of the semi-bold weight (headers, wordmark).
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

/// Installs the fonts (Inter, SIL Open Font License, `assets/fonts/OFL.txt`) and the base style.
pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let faces: [(&str, &'static [u8]); 3] = [
        (
            "inter-regular",
            include_bytes!("../../assets/fonts/Inter-Regular.ttf"),
        ),
        (
            "inter-medium",
            include_bytes!("../../assets/fonts/Inter-Medium.ttf"),
        ),
        (
            "inter-semibold",
            include_bytes!("../../assets/fonts/Inter-SemiBold.ttf"),
        ),
    ];
    for (name, bytes) in faces {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let with = |primary: &str| {
        std::iter::once(primary.to_string())
            .chain(fallback.iter().cloned())
            .collect::<Vec<_>>()
    };
    fonts
        .families
        .insert(FontFamily::Proportional, with("inter-regular"));
    fonts
        .families
        .insert(FontFamily::Monospace, with("inter-regular"));
    fonts.families.insert(medium(), with("inter-medium"));
    fonts.families.insert(semibold(), with("inter-semibold"));
    ctx.set_fonts(fonts);

    ctx.global_style_mut(|style| {
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = BG;
        style.visuals.window_fill = PANEL;
        style.visuals.override_text_color = Some(TEXT);
        style.interaction.tooltip_delay = 0.6;
        style.spacing.item_spacing = egui::vec2(0.0, 0.0);
    });
}

/// Regular text.
pub fn font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Medium-weight text.
pub fn font_medium(size: f32) -> FontId {
    FontId::new(size, medium())
}

/// Semi-bold text.
pub fn font_semibold(size: f32) -> FontId {
    FontId::new(size, semibold())
}

/// Uppercase, letter-spaced text (section headers and control labels).
pub fn caps(text: &str, font: FontId, color: Color32, spacing: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.append(
        &text.to_uppercase(),
        0.0,
        TextFormat {
            font_id: font,
            color,
            extra_letter_spacing: spacing,
            ..Default::default()
        },
    );
    job
}

/// `color` with its alpha scaled by `a` (premultiplied).
pub fn fade(color: Color32, a: f32) -> Color32 {
    color.gamma_multiply(a.clamp(0.0, 1.0))
}
