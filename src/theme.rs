//! 9router Dashboard design tokens translated directly from `reference/9router/src/app/globals.css`.
//!
//! egui renders natively (no WebView/CSS engine), so this module acts as the single
//! stylesheet mirroring 9router's warm dark palette, brand orange accents, hairline
//! borders, generous corner radii, and component styling.

use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Ui};

// Brand scale (--color-brand-*)
pub const BRAND_400: Color32 = Color32::from_rgb(234, 120, 85); // #ea7855
pub const BRAND_500: Color32 = Color32::from_rgb(229, 106, 74); // #e56a4a (--color-primary)
pub const BRAND_700: Color32 = Color32::from_rgb(194, 74, 47); // #c24a2f (--color-primary-hover)

// Dark surfaces (Claude-like neutral warm from .dark in globals.css)
pub const BG: Color32 = Color32::from_rgb(26, 26, 26); // #1a1a1a (--color-bg)
pub const BG_ALT: Color32 = Color32::from_rgb(31, 31, 30); // #1f1f1e (--color-bg-alt)
pub const SURFACE: Color32 = Color32::from_rgb(38, 38, 38); // #262626 (--color-surface)
pub const SURFACE_2: Color32 = Color32::from_rgba_premultiplied(18, 18, 18, 18); // rgba(255,255,255,0.07)
pub const SURFACE_3: Color32 = Color32::from_rgba_premultiplied(31, 31, 31, 31); // rgba(255,255,255,0.12)

// Hairline borders
pub const BORDER: Color32 = Color32::from_rgba_premultiplied(23, 23, 23, 23); // rgba(255,255,255,0.09)
pub const BORDER_SUBTLE: Color32 = Color32::from_rgba_premultiplied(15, 15, 15, 15); // rgba(255,255,255,0.06)

// Text hierarchy
pub const TEXT_MAIN: Color32 = Color32::from_rgb(237, 237, 237); // #ededed
pub const TEXT_MUTED: Color32 = Color32::from_rgb(156, 163, 175); // #9ca3af
pub const TEXT_SUBTLE: Color32 = Color32::from_rgb(107, 114, 128); // #6b7280

// Semantic status tokens
pub const SUCCESS: Color32 = Color32::from_rgb(34, 197, 94); // #22c55e
pub const WARNING: Color32 = Color32::from_rgb(251, 191, 36); // #fbbf24
pub const DANGER: Color32 = Color32::from_rgb(248, 113, 113); // #f87171
pub const INFO: Color32 = Color32::from_rgb(96, 165, 250); // #60a5fa

// Radii (--radius-brand = 12px)
pub const RADIUS_SM: u8 = 8;
pub const RADIUS_MD: u8 = 12;

/// Soft tinted background helper matching CSS `rgba(r, g, b, alpha)`.
pub fn tint(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

/// Apply the 9router dark stylesheet to the egui context.
pub fn apply(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();

    visuals.panel_fill = BG;
    visuals.window_fill = BG;
    visuals.extreme_bg_color = Color32::from_rgb(20, 20, 20);
    visuals.faint_bg_color = BG_ALT;
    visuals.code_bg_color = SURFACE;

    visuals.override_text_color = Some(TEXT_MAIN);
    visuals.hyperlink_color = BRAND_400;
    visuals.warn_fg_color = WARNING;
    visuals.error_fg_color = DANGER;

    visuals.selection.bg_fill = tint(BRAND_500, 96);
    visuals.selection.stroke = Stroke::new(1.0, BRAND_500);

    visuals.window_corner_radius = CornerRadius::same(RADIUS_MD);
    visuals.menu_corner_radius = CornerRadius::same(RADIUS_SM);
    visuals.window_stroke = Stroke::new(1.0, BORDER);

    // Non-interactive (labels, panels)
    visuals.widgets.noninteractive.bg_fill = BG;
    visuals.widgets.noninteractive.weak_bg_fill = SURFACE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_MAIN);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(RADIUS_SM);

    // Inactive buttons/inputs
    visuals.widgets.inactive.bg_fill = SURFACE;
    visuals.widgets.inactive.weak_bg_fill = SURFACE_2;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_MAIN);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(RADIUS_SM);

    // Hovered
    visuals.widgets.hovered.bg_fill = SURFACE_3;
    visuals.widgets.hovered.weak_bg_fill = SURFACE_3;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, tint(BRAND_500, 140));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(RADIUS_SM);

    // Active / pressed
    visuals.widgets.active.bg_fill = BRAND_500;
    visuals.widgets.active.weak_bg_fill = BRAND_500;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, BRAND_400);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(RADIUS_SM);

    // Open dropdowns
    visuals.widgets.open.bg_fill = SURFACE;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, BRAND_500);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT_MAIN);
    visuals.widgets.open.corner_radius = CornerRadius::same(RADIUS_SM);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(6.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.interact_size.y = 26.0;
    style.spacing.scroll.bar_width = 5.0;
    style.spacing.scroll.handle_min_length = 24.0;
    ctx.set_style(style);
}

/// 9router glass-like elevated card (`bg-surface`, 1px hairline border, 12px radius).
pub fn card(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(RADIUS_MD))
        .inner_margin(Margin::same(10))
        .show(ui, add_contents);
}

/// Compact muted inset card (`bg-alt`, subtle hairline border, 8px radius).
pub fn sub_card(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(BG_ALT)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(RADIUS_SM))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, add_contents);
}

/// Primary brand orange button (`--color-primary: #e56a4a`).
pub fn primary_button(ui: &mut Ui, text: &str) -> egui::Response {
    let btn = egui::Button::new(RichText::new(text).color(Color32::WHITE).strong())
        .fill(BRAND_500)
        .stroke(Stroke::new(1.0, tint(BRAND_400, 120)))
        .corner_radius(CornerRadius::same(RADIUS_SM));
    ui.add(btn)
}

/// Subtle ghost/outline button matching 9router secondary controls.
pub fn ghost_button(ui: &mut Ui, text: &str) -> egui::Response {
    let btn = egui::Button::new(RichText::new(text).color(TEXT_MAIN).size(12.0))
        .fill(SURFACE_2)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(RADIUS_SM));
    ui.add(btn)
}

/// Rounded status pill badge (e.g. `Online`, `Warning`, `Offline`).
pub fn status_pill(ui: &mut Ui, label: &str, color: Color32) {
    egui::Frame::new()
        .fill(tint(color, 32))
        .stroke(Stroke::new(1.0, tint(color, 110)))
        .corner_radius(CornerRadius::same(20))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(RichText::new("●").color(color).size(9.0));
                ui.label(RichText::new(label).color(color).size(11.0).strong());
            });
        });
}

/// Quota progress bar matching 9router's `QuotaProgressBar.js` (>70% green, 30-70% yellow, <30% red).
pub fn quota_bar(ui: &mut Ui, remaining_pct: f32, unlimited: bool) {
    let pct = remaining_pct.clamp(0.0, 100.0);
    let color = quota_color(pct);
    if unlimited {
        return;
    }

    let desired = egui::vec2(ui.available_width(), 7.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter();
    let radius = CornerRadius::same(4);

    // Track (bg-color/10)
    painter.rect_filled(rect, radius, tint(color, 34));

    // Filled bar
    if pct > 0.0 {
        let fill_w = (rect.width() * (pct / 100.0)).max(4.0).min(rect.width());
        let fill_rect = egui::Rect::from_min_size(rect.min, egui::vec2(fill_w, rect.height()));
        painter.rect_filled(fill_rect, radius, color);
    }
}

pub fn quota_color(remaining_pct: f32) -> Color32 {
    if remaining_pct > 70.0 {
        SUCCESS
    } else if remaining_pct >= 30.0 {
        WARNING
    } else {
        DANGER
    }
}

/// Compact KPI tile matching 9router overview stat cards.
pub fn kpi_tile(ui: &mut Ui, title: &str, value: &str, accent: Color32) {
    egui::Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(RADIUS_MD))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(title).color(TEXT_MUTED).size(10.5));
                ui.label(RichText::new(value).color(accent).size(18.0).strong());
            });
        });
}

/// Alert banner styled after 9router's warm error/warning callouts.
pub fn alert_banner(ui: &mut Ui, text: &str, color: Color32, add_action: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(tint(color, 28))
        .stroke(Stroke::new(1.0, tint(color, 110)))
        .corner_radius(CornerRadius::same(RADIUS_SM))
        .inner_margin(Margin::symmetric(9, 7))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(text).color(color).size(11.5));
                add_action(ui);
            });
        });
}
