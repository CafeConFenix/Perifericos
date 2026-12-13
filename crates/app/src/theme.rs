//! Aspecto oscuro de la captura: fondo casi negro, tarjetas con borde fino,
//! barra lateral a la izquierda y verde como único color de acento.

use eframe::egui::{self, Color32, CornerRadius, Stroke};

pub const BG: Color32 = Color32::from_rgb(10, 10, 11);
pub const SIDEBAR: Color32 = Color32::from_rgb(10, 10, 11);
pub const CARD: Color32 = Color32::from_rgb(22, 22, 25);
pub const BORDER: Color32 = Color32::from_rgb(38, 38, 43);
pub const ITEM_ACTIVE: Color32 = Color32::from_rgb(26, 26, 30);
pub const TEXT: Color32 = Color32::from_rgb(244, 244, 245);
pub const MUTED: Color32 = Color32::from_rgb(139, 139, 148);
pub const ACCENT: Color32 = Color32::from_rgb(90, 222, 138);
pub const ON_ACCENT: Color32 = Color32::from_rgb(8, 24, 14);
pub const WARN: Color32 = Color32::from_rgb(230, 180, 80);

pub fn apply(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = CARD;
    v.extreme_bg_color = BG;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = ACCENT;
    v.selection.stroke = Stroke::new(1.0_f32, ON_ACCENT);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);

    let radius = CornerRadius::same(8);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
    ] {
        w.corner_radius = radius;
    }
    v.widgets.inactive.bg_fill = ITEM_ACTIVE;
    v.widgets.inactive.weak_bg_fill = ITEM_ACTIVE;
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(32, 32, 37);
    ctx.set_visuals(v);

    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(10.0, 10.0);
        s.spacing.button_padding = egui::vec2(14.0, 8.0);
    });
}

pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(egui::Margin::same(22))
}
