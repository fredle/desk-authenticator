//! The app's look: colours for light and dark, type, spacing, fonts and the
//! few painted pieces (cards, buttons, pills, icons, progress, the segmented
//! control). Everything visual that is not layout lives here, so the window
//! code in `app.rs` only says what goes where.
//!
//! The build stage owns this file: pick the app's own accent (the six
//! `accent*`/`on_accent` values in each palette), add the painted pieces the
//! app needs, and delete the ones it does not use. The contrast test at the
//! bottom must keep passing.

#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Sense, Shape, Stroke,
    StrokeKind, TextStyle, Theme, Vec2, pos2, vec2,
};

/// Corner radius of cards.
pub const CARD_RADIUS: u8 = 12;
/// Corner radius of buttons, inputs and the segmented control.
pub const CONTROL_RADIUS: u8 = 8;
/// Height of buttons and single-line controls.
pub const CONTROL_HEIGHT: f32 = 32.0;
/// Height of the main button.
pub const PRIMARY_HEIGHT: f32 = 44.0;
/// Text sizes.
pub const BODY_SIZE: f32 = 14.5;
pub const SMALL_SIZE: f32 = 12.5;
pub const TITLE_SIZE: f32 = 20.0;

/// Font family for headings and the main button. Always defined; it falls
/// back to the regular face when Segoe UI Semibold is missing.
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

pub fn body() -> FontId {
    FontId::new(BODY_SIZE, FontFamily::Proportional)
}

pub fn small() -> FontId {
    FontId::new(SMALL_SIZE, FontFamily::Proportional)
}

pub fn title() -> FontId {
    FontId::new(TITLE_SIZE, semibold())
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// Window background.
    pub bg: Color32,
    /// Cards and inputs.
    pub surface: Color32,
    /// A row under the pointer.
    pub hover: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    /// Fills: the main button, the selected segment, progress.
    pub accent: Color32,
    /// Accent-coloured text, dark enough to read on surfaces and on
    /// `accent_soft`.
    pub accent_text: Color32,
    /// Text on an accent fill.
    pub on_accent: Color32,
    /// Accent at low strength, for tiles, pills and highlights.
    pub accent_soft: Color32,
    /// Resting fill of secondary buttons.
    pub control: Color32,
    pub control_hover: Color32,
    /// Unchecked boxes, progress tracks and the segmented control's track.
    pub track: Color32,
    pub success: Color32,
    pub success_soft: Color32,
    pub warn: Color32,
    pub warn_soft: Color32,
    pub error: Color32,
    pub error_soft: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

const LIGHT: Palette = Palette {
    bg: hex(0xF5F6F8),
    surface: hex(0xFFFFFF),
    hover: hex(0xF7F3FC),
    border: hex(0xE2E5EB),
    text: hex(0x1A1C22),
    muted: hex(0x5F6471),
    accent: hex(0x7E22CE),
    accent_text: hex(0x6B21A8),
    on_accent: hex(0xFFFFFF),
    accent_soft: hex(0xF3E8FF),
    control: hex(0xFFFFFF),
    control_hover: hex(0xEFF1F5),
    track: hex(0xE9EBF0),
    success: hex(0x17794A),
    success_soft: hex(0xE5F4EC),
    warn: hex(0x8F5600),
    warn_soft: hex(0xFBF0DC),
    error: hex(0xC0302E),
    error_soft: hex(0xFCEBEA),
};

const DARK: Palette = Palette {
    bg: hex(0x121318),
    surface: hex(0x1B1D24),
    hover: hex(0x22252E),
    border: hex(0x2C2F3A),
    text: hex(0xEAECF1),
    muted: hex(0x989DAB),
    accent: hex(0xC084FC),
    accent_text: hex(0xD8B4FE),
    on_accent: hex(0x1A0B2E),
    accent_soft: hex(0x2E1F45),
    control: hex(0x23262F),
    control_hover: hex(0x2C303B),
    track: hex(0x2E313C),
    success: hex(0x5CCB8F),
    success_soft: hex(0x1B3328),
    warn: hex(0xE5AE55),
    warn_soft: hex(0x3A2E19),
    error: hex(0xFF8A85),
    error_soft: hex(0x3E2226),
};

pub fn palette(ctx: &egui::Context) -> Palette {
    match ctx.theme() {
        Theme::Dark => DARK,
        Theme::Light => LIGHT,
    }
}

fn visuals(p: Palette, mut v: egui::Visuals) -> egui::Visuals {
    let radius = CornerRadius::same(CONTROL_RADIUS);
    v.panel_fill = p.bg;
    v.window_fill = p.surface;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(CARD_RADIUS);
    v.menu_corner_radius = CornerRadius::same(CONTROL_RADIUS);
    v.extreme_bg_color = p.surface;
    v.faint_bg_color = p.bg;
    v.hyperlink_color = p.accent_text;
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.error;
    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.0, p.on_accent);
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Circle;

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.surface;
    w.noninteractive.weak_bg_fill = p.surface;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    w.noninteractive.corner_radius = radius;

    w.inactive.bg_fill = p.track;
    w.inactive.weak_bg_fill = p.control;
    w.inactive.bg_stroke = Stroke::new(1.0, p.border);
    w.inactive.fg_stroke = Stroke::new(1.0, p.text);
    w.inactive.corner_radius = radius;

    w.hovered.bg_fill = p.control_hover;
    w.hovered.weak_bg_fill = p.control_hover;
    w.hovered.bg_stroke = Stroke::new(1.0, p.accent);
    w.hovered.fg_stroke = Stroke::new(1.5, p.text);
    w.hovered.corner_radius = radius;
    w.hovered.expansion = 0.0;

    w.active.bg_fill = p.accent_soft;
    w.active.weak_bg_fill = p.accent_soft;
    w.active.bg_stroke = Stroke::new(1.0, p.accent);
    w.active.fg_stroke = Stroke::new(1.5, p.text);
    w.active.corner_radius = radius;
    w.active.expansion = 0.0;

    w.open.bg_fill = p.control_hover;
    w.open.weak_bg_fill = p.control_hover;
    w.open.bg_stroke = Stroke::new(1.0, p.accent);
    w.open.fg_stroke = Stroke::new(1.0, p.text);
    w.open.corner_radius = radius;
    v
}

/// Colours, type sizes and spacing. Call once at start.
pub fn apply(ctx: &egui::Context) {
    ctx.set_visuals_of(Theme::Light, visuals(LIGHT, egui::Visuals::light()));
    ctx.set_visuals_of(Theme::Dark, visuals(DARK, egui::Visuals::dark()));
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(12.0, 6.0);
        style.spacing.interact_size.y = CONTROL_HEIGHT;
        style.spacing.slider_width = 150.0;
        style.spacing.icon_width = 18.0;
        style.spacing.combo_width = 110.0;
        for (text_style, size) in [
            (TextStyle::Body, BODY_SIZE),
            (TextStyle::Button, BODY_SIZE),
            (TextStyle::Small, 12.0),
            (TextStyle::Heading, TITLE_SIZE),
        ] {
            style
                .text_styles
                .insert(text_style, FontId::new(size, FontFamily::Proportional));
        }
    });
}

/// Uses Windows' Segoe UI for the interface, so the app looks at home, with
/// Windows' East Asian fonts behind it so file names in any script show.
/// egui's built-in fonts stay as the last fallback.
pub fn install_fonts(ctx: &egui::Context, languages: &[crate::i18n::Lang]) {
    let fonts_dir = PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()))
        .join("Fonts");
    let mut fonts = egui::FontDefinitions::default();
    let add = |fonts: &mut egui::FontDefinitions, file: &str, shift: f32| -> bool {
        if fonts.font_data.contains_key(file) {
            return true;
        }
        let Ok(bytes) = std::fs::read(fonts_dir.join(file)) else {
            return false;
        };
        let data = egui::FontData::from_owned(bytes).tweak(egui::FontTweak {
            y_offset_factor: shift,
            ..Default::default()
        });
        fonts.font_data.insert(file.to_owned(), Arc::new(data));
        true
    };

    let mut regular = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if add(&mut fonts, "segoeui.ttf", 0.0) {
        regular.insert(0, "segoeui.ttf".to_owned());
    }
    let mut strong = regular.clone();
    if add(&mut fonts, "seguisb.ttf", 0.0) {
        strong.insert(0, "seguisb.ttf".to_owned());
    }
    for lang in languages {
        // The shift puts mixed text on one baseline: some of these fonts sit
        // higher on the line than the Latin font.
        let found = lang
            .system_fonts()
            .iter()
            .find(|(file, shift)| add(&mut fonts, file, *shift));
        if let Some((file, _)) = found {
            for list in [&mut regular, &mut strong] {
                if !list.iter().any(|name| name == file) {
                    list.push((*file).to_owned());
                }
            }
        }
    }
    for file in ["YuGothR.ttc", "msyh.ttc", "malgun.ttf"] {
        if add(&mut fonts, file, 0.0) {
            for list in [&mut regular, &mut strong] {
                if !list.iter().any(|name| name == file) {
                    list.push(file.to_owned());
                }
            }
        }
    }
    fonts.families.insert(FontFamily::Proportional, regular);
    fonts.families.insert(semibold(), strong);
    ctx.set_fonts(fonts);
}

/// A rounded panel that groups related things.
pub fn card(p: Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CARD_RADIUS)
        .inner_margin(egui::Margin::symmetric(16, 12))
}

/// A small heading above a group of controls.
pub fn section_label(ui: &mut egui::Ui, text: &str, p: Palette) {
    ui.label(
        egui::RichText::new(text)
            .family(semibold())
            .size(SMALL_SIZE)
            .color(p.muted),
    );
}

/// Tells a screen reader what a drawn control is and what it is called.
pub fn named(response: &egui::Response, kind: egui::WidgetType, label: &str) {
    let enabled = response.enabled();
    response.widget_info(|| egui::WidgetInfo::labeled(kind, enabled, label));
}

/// The same for something that is ticked or chosen.
pub fn named_toggle(response: &egui::Response, kind: egui::WidgetType, on: bool, label: &str) {
    let enabled = response.enabled();
    response.widget_info(|| egui::WidgetInfo::selected(kind, enabled, on, label));
}

/// The one filled button on the screen: the thing to press next.
pub fn primary_button<'a>(p: Palette, text: impl Into<String>, enabled: bool, width: f32) -> egui::Button<'a> {
    let label = egui::RichText::new(text)
        .family(semibold())
        .size(15.5)
        .color(if enabled { p.on_accent } else { p.muted });
    egui::Button::new(label)
        .fill(if enabled { p.accent } else { p.track })
        .stroke(Stroke::NONE)
        .corner_radius(10)
        .min_size(Vec2::new(width, PRIMARY_HEIGHT))
}

/// A quiet bordered button for everything that is not the next step.
pub fn secondary_button<'a>(p: Palette, text: impl Into<String>) -> egui::Button<'a> {
    egui::Button::new(egui::RichText::new(text).color(p.text))
        .fill(p.control)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CONTROL_RADIUS)
        .min_size(Vec2::new(0.0, CONTROL_HEIGHT))
}

/// A one-line text cut to `width` with an ellipsis.
pub fn truncated(
    painter: &egui::Painter,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(1.0));
    painter.layout_job(job)
}

/// A small rounded label such as a status, laid out like a widget.
pub fn pill(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) -> egui::Response {
    let max = ui.available_width().max(40.0);
    let galley = truncated(ui.painter(), text, FontId::new(12.0, semibold()), fg, max - 20.0);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 20.0, 24.0), Sense::hover());
    ui.painter().rect_filled(rect, 12, bg);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
    response
}

/// Icons drawn with lines, so they never depend on a font having a glyph.
/// Never put emoji or symbol characters in labels: draw the icon here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Close,
    Plus,
    Search,
    Settings,
    Lock,
    Back,
    More,
    Copy,
    Edit,
    Qr,
    Trash,
    Up,
    Down,
    Screen,
    Picture,
    Key,
    Shield,
    Fingerprint,
    Check,
    Warning,
    Next,
    Save,
    Open,
    ChevronRight,
    ChevronDown,
    Info,
}

fn polyline(painter: &egui::Painter, points: &[Pos2], stroke: Stroke) {
    painter.add(Shape::line(points.to_vec(), stroke));
}

fn arc(painter: &egui::Painter, c: Pos2, r: f32, from: f32, to: f32, stroke: Stroke) {
    let n = 24;
    let points: Vec<Pos2> = (0..=n)
        .map(|i| {
            let a = from + (to - from) * i as f32 / n as f32;
            c + vec2(a.cos() * r, a.sin() * r)
        })
        .collect();
    painter.add(Shape::line(points, stroke));
}

pub fn paint_icon(painter: &egui::Painter, centre: Pos2, icon: Icon, color: Color32) {
    use std::f32::consts::PI;
    let stroke = Stroke::new(1.6, color);
    let c = centre;
    match icon {
        Icon::Close => {
            let d = 4.5;
            painter.line_segment([c + vec2(-d, -d), c + vec2(d, d)], stroke);
            painter.line_segment([c + vec2(d, -d), c + vec2(-d, d)], stroke);
        }
        Icon::Plus => {
            let d = 5.5;
            painter.line_segment([c + vec2(-d, 0.0), c + vec2(d, 0.0)], stroke);
            painter.line_segment([c + vec2(0.0, -d), c + vec2(0.0, d)], stroke);
        }
        Icon::Search => {
            painter.circle_stroke(c + vec2(-1.5, -1.5), 4.8, stroke);
            painter.line_segment([c + vec2(2.0, 2.0), c + vec2(6.0, 6.0)], Stroke::new(1.9, color));
        }
        Icon::Settings => {
            // Three sliders: quieter than a gear and easy to read small.
            for (i, knob) in [(-4.5f32, 2.0f32), (0.0, -2.5), (4.5, 1.0)] {
                painter.line_segment([c + vec2(-6.5, i), c + vec2(6.5, i)], stroke);
                painter.circle_filled(c + vec2(knob, i), 2.2, color);
            }
        }
        Icon::Lock => {
            let body = Rect::from_center_size(c + vec2(0.0, 2.5), vec2(12.0, 9.0));
            painter.rect_stroke(body, 2, stroke, StrokeKind::Middle);
            arc(painter, c + vec2(0.0, -2.0), 3.6, PI, 2.0 * PI, stroke);
            painter.circle_filled(c + vec2(0.0, 2.5), 1.3, color);
        }
        Icon::Back => {
            polyline(painter, &[c + vec2(2.5, -5.5), c + vec2(-3.0, 0.0), c + vec2(2.5, 5.5)], Stroke::new(1.8, color));
        }
        Icon::More => {
            for dx in [-5.0, 0.0, 5.0] {
                painter.circle_filled(c + vec2(dx, 0.0), 1.5, color);
            }
        }
        Icon::Copy => {
            let back = Rect::from_min_size(c + vec2(-5.5, -5.5), vec2(8.0, 9.0));
            let front = Rect::from_min_size(c + vec2(-2.0, -2.5), vec2(8.0, 9.0));
            polyline(painter, &[back.left_bottom(), back.left_top(), back.right_top()], stroke);
            painter.rect_stroke(front, 1.5, stroke, StrokeKind::Middle);
        }
        Icon::Edit => {
            let a = c + vec2(-5.0, 5.0);
            let b = c + vec2(4.0, -4.0);
            painter.line_segment([a, b], Stroke::new(3.2, color));
            painter.line_segment([a, a + vec2(-0.8, 0.8)], stroke);
        }
        Icon::Qr => {
            for corner in [vec2(-4.0, -4.0), vec2(4.0, -4.0), vec2(-4.0, 4.0)] {
                painter.rect_stroke(Rect::from_center_size(c + corner, vec2(5.0, 5.0)), 0.5, Stroke::new(1.4, color), StrokeKind::Middle);
            }
            painter.rect_filled(Rect::from_center_size(c + vec2(3.0, 3.0), vec2(2.2, 2.2)), 0, color);
            painter.rect_filled(Rect::from_center_size(c + vec2(5.6, 5.6), vec2(2.2, 2.2)), 0, color);
        }
        Icon::Trash => {
            painter.line_segment([c + vec2(-6.0, -4.0), c + vec2(6.0, -4.0)], stroke);
            painter.line_segment([c + vec2(-2.0, -6.0), c + vec2(2.0, -6.0)], stroke);
            polyline(painter, &[c + vec2(-4.5, -4.0), c + vec2(-3.6, 6.0), c + vec2(3.6, 6.0), c + vec2(4.5, -4.0)], stroke);
        }
        Icon::Up | Icon::Down | Icon::ChevronRight | Icon::ChevronDown => {
            let s = 4.0;
            let pts = match icon {
                Icon::Up => [c + vec2(-s, 2.0), c + vec2(0.0, -2.0), c + vec2(s, 2.0)],
                Icon::Down | Icon::ChevronDown => [c + vec2(-s, -2.0), c + vec2(0.0, 2.0), c + vec2(s, -2.0)],
                _ => [c + vec2(-2.0, -s), c + vec2(2.0, 0.0), c + vec2(-2.0, s)],
            };
            polyline(painter, &pts, Stroke::new(1.7, color));
        }
        Icon::Screen => {
            let r = Rect::from_center_size(c + vec2(0.0, -1.5), vec2(15.0, 10.0));
            painter.rect_stroke(r, 1.5, stroke, StrokeKind::Middle);
            painter.line_segment([c + vec2(-3.5, 6.5), c + vec2(3.5, 6.5)], stroke);
            painter.line_segment([c + vec2(0.0, 3.5), c + vec2(0.0, 6.5)], stroke);
        }
        Icon::Picture => {
            let r = Rect::from_center_size(c, vec2(15.0, 12.0));
            painter.rect_stroke(r, 1.5, stroke, StrokeKind::Middle);
            polyline(painter, &[c + vec2(-6.0, 4.5), c + vec2(-1.5, 0.0), c + vec2(1.5, 3.0), c + vec2(3.5, 1.0), c + vec2(6.0, 3.5)], stroke);
            painter.circle_filled(c + vec2(3.0, -2.5), 1.4, color);
        }
        Icon::Key => {
            painter.circle_stroke(c + vec2(-3.5, 0.0), 3.5, stroke);
            painter.line_segment([c + vec2(0.0, 0.0), c + vec2(7.0, 0.0)], stroke);
            painter.line_segment([c + vec2(5.0, 0.0), c + vec2(5.0, 3.0)], stroke);
            painter.line_segment([c + vec2(2.8, 0.0), c + vec2(2.8, 2.5)], stroke);
        }
        Icon::Shield => {
            let pts = [
                c + vec2(0.0, -7.0),
                c + vec2(6.0, -4.5),
                c + vec2(5.5, 1.5),
                c + vec2(0.0, 7.0),
                c + vec2(-5.5, 1.5),
                c + vec2(-6.0, -4.5),
                c + vec2(0.0, -7.0),
            ];
            polyline(painter, &pts, stroke);
        }
        Icon::Fingerprint => {
            for (i, r) in [2.0f32, 4.5, 7.0].iter().enumerate() {
                let spread = 0.9 - i as f32 * 0.12;
                arc(painter, c + vec2(0.0, 2.0), *r, PI * (1.0 + 0.5 - spread), PI * (1.5 + spread), stroke);
            }
            painter.line_segment([c + vec2(0.0, 2.0), c + vec2(0.0, 6.0)], stroke);
        }
        Icon::Check => {
            polyline(painter, &[c + vec2(-5.0, 0.0), c + vec2(-1.5, 3.5), c + vec2(5.0, -3.5)], Stroke::new(1.9, color));
        }
        Icon::Warning => {
            let pts = [c + vec2(0.0, -6.5), c + vec2(7.0, 6.0), c + vec2(-7.0, 6.0), c + vec2(0.0, -6.5)];
            polyline(painter, &pts, stroke);
            painter.line_segment([c + vec2(0.0, -2.0), c + vec2(0.0, 2.0)], stroke);
            painter.circle_filled(c + vec2(0.0, 4.0), 1.0, color);
        }
        Icon::Next => {
            arc(painter, c, 5.5, -0.4, PI * 1.5, stroke);
            let end = c + vec2((-0.4f32).cos() * 5.5, (-0.4f32).sin() * 5.5);
            painter.line_segment([end, end + vec2(-0.5, -4.0)], stroke);
            painter.line_segment([end, end + vec2(-4.0, 0.5)], stroke);
        }
        Icon::Save => {
            painter.line_segment([c + vec2(0.0, -6.0), c + vec2(0.0, 3.0)], stroke);
            polyline(painter, &[c + vec2(-3.5, -0.5), c + vec2(0.0, 3.0), c + vec2(3.5, -0.5)], stroke);
            polyline(painter, &[c + vec2(-6.0, 3.0), c + vec2(-6.0, 6.0), c + vec2(6.0, 6.0), c + vec2(6.0, 3.0)], stroke);
        }
        Icon::Open => {
            painter.line_segment([c + vec2(0.0, 3.0), c + vec2(0.0, -6.0)], stroke);
            polyline(painter, &[c + vec2(-3.5, -2.5), c + vec2(0.0, -6.0), c + vec2(3.5, -2.5)], stroke);
            polyline(painter, &[c + vec2(-6.0, 3.0), c + vec2(-6.0, 6.0), c + vec2(6.0, 6.0), c + vec2(6.0, 3.0)], stroke);
        }
        Icon::Info => {
            painter.circle_stroke(c, 6.5, stroke);
            painter.line_segment([c + vec2(0.0, -0.5), c + vec2(0.0, 3.5)], stroke);
            painter.circle_filled(c + vec2(0.0, -3.0), 1.0, color);
        }
    }
}

/// A round, borderless icon button with a soft hover disc.
pub fn icon_button(ui: &mut egui::Ui, icon: Icon, name: &str, p: Palette) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    named(&response, egui::WidgetType::Button, name);
    let hot = ui
        .ctx()
        .animate_bool_with_time(response.id, response.hovered(), 0.12);
    if hot > 0.0 {
        ui.painter()
            .circle_filled(rect.center(), rect.width() / 2.0, p.track.gamma_multiply(hot));
    }
    let color = if response.hovered() { p.text } else { p.muted };
    paint_icon(ui.painter(), rect.center(), icon, color);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A rounded progress track. `None` is an unknown amount: a short segment
/// sweeps along the track instead.
pub fn progress_track(painter: &egui::Painter, rect: Rect, fraction: Option<f32>, time: f64, p: Palette) {
    let radius = rect.height() / 2.0;
    painter.rect_filled(rect, radius, p.track);
    let fill = match fraction {
        Some(f) => Rect::from_min_size(rect.min, vec2(rect.width() * f.clamp(0.0, 1.0), rect.height())),
        None => {
            let span = rect.width() * 0.3;
            let t = (time * 0.8).fract() as f32;
            let left = rect.left() - span + (rect.width() + span) * t;
            Rect::from_x_y_ranges(left.max(rect.left())..=(left + span).min(rect.right()), rect.y_range())
        }
    };
    if fill.width() > 0.5 {
        painter.rect_filled(fill, radius, p.accent);
    }
}

/// Choices side by side on one track; the chosen one is filled with the
/// accent, which slides when the choice changes. Returns the newly chosen
/// index, if any.
pub fn segmented(ui: &mut egui::Ui, id: egui::Id, labels: &[&str], selected: usize, p: Palette) -> Option<usize> {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, CONTROL_HEIGHT), Sense::hover());
    let enabled = ui.is_enabled();
    ui.painter().rect_filled(rect, CONTROL_RADIUS, p.track);
    let n = labels.len().max(1) as f32;
    let inner = rect.shrink(3.0);
    let seg_w = inner.width() / n;
    let slide = ui.ctx().animate_value_with_time(id, selected as f32, 0.15);
    let knob = Rect::from_min_size(pos2(inner.left() + seg_w * slide, inner.top()), vec2(seg_w, inner.height()));
    let knob_fill = if enabled { p.accent } else { p.muted };
    ui.painter().rect_filled(knob, CONTROL_RADIUS - 2, knob_fill);
    let mut chosen = None;
    for (i, label) in labels.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(inner.left() + seg_w * i as f32, inner.top()), vec2(seg_w, inner.height()));
        let response = ui.interact(cell, id.with(i), Sense::click());
        if response.clicked() && i != selected {
            chosen = Some(i);
        }
        let on = i == selected;
        named_toggle(&response, egui::WidgetType::RadioButton, on, label);
        if response.hovered() && !on {
            ui.painter().rect_filled(cell, CONTROL_RADIUS - 2, p.surface.gamma_multiply(0.7));
        }
        let fg = if on { p.on_accent } else { p.text };
        let galley = truncated(ui.painter(), label, FontId::new(13.5, semibold()), fg, cell.width() - 8.0);
        ui.painter().galley(cell.center() - galley.size() / 2.0, galley, fg);
        let _ = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    chosen
}

/// A checkbox with squarer corners than the buttons: at this size the
/// button radius would make it look like a radio button.
pub fn checkbox(ui: &mut egui::Ui, checked: &mut bool, text: impl Into<egui::WidgetText>) -> egui::Response {
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        for state in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active] {
            state.corner_radius = CornerRadius::same(5);
        }
        ui.checkbox(checked, text)
    })
    .inner
}

// ------------------------------------------------- this app's pieces

/// Space between cards.
pub const CARD_GAP: f32 = 12.0;
/// Size of the digits of a sign-in code in the list.
pub const CODE_SIZE: f32 = 25.0;
/// Height of one account row.
pub const ROW_HEIGHT: f32 = 62.0;

pub fn code_font(size: f32) -> FontId {
    FontId::new(size, semibold())
}

/// A card filling the width, with controls 8 px apart inside it.
pub fn card_ui<R>(ui: &mut egui::Ui, p: Palette, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    card(p)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.0;
            add(ui)
        })
        .inner
}

/// The title of a card, as plain text.
pub fn card_title(text: &str, p: Palette) -> egui::RichText {
    egui::RichText::new(text).family(semibold()).size(BODY_SIZE).color(p.text)
}

/// Plain body text that wraps.
pub fn text(ui: &mut egui::Ui, text: &str, p: Palette) {
    ui.add(egui::Label::new(egui::RichText::new(text).color(p.text)).wrap());
}

/// Muted small text that wraps, for the odd line that needs explaining.
pub fn note(ui: &mut egui::Ui, text: &str, p: Palette) {
    ui.add(egui::Label::new(egui::RichText::new(text).font(small()).color(p.muted)).wrap());
}

/// A note with an icon in front, wrapped to the width.
pub fn icon_note(ui: &mut egui::Ui, icon: Icon, text: &str, icon_color: Color32, text_color: Color32) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
        paint_icon(ui.painter(), rect.center(), icon, icon_color);
        ui.add(egui::Label::new(egui::RichText::new(text).font(small()).color(text_color)).wrap());
    });
}

/// A full-width tinted strip for a state: done, warning or failed.
pub fn banner(ui: &mut egui::Ui, icon: Icon, text: &str, fg: Color32, bg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CONTROL_RADIUS)
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                paint_icon(ui.painter(), rect.center(), icon, fg);
                ui.add(egui::Label::new(egui::RichText::new(text).color(fg)).wrap());
            });
        });
}

/// A thin rule between rows inside a card.
pub fn rule(ui: &mut egui::Ui, p: Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0, p.border);
}

/// A text link in a given font, in the hyperlink colour (used by src/rate.rs).
pub fn link(ui: &mut egui::Ui, text: &str, font: FontId) -> egui::Response {
    let text = egui::RichText::new(text).font(font).color(ui.visuals().hyperlink_color);
    ui.add(egui::Label::new(text).sense(Sense::click()))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A text link in the accent colour.
pub fn accent_link(ui: &mut egui::Ui, text: &str, p: Palette) -> egui::Response {
    let response = ui.add(egui::Label::new(egui::RichText::new(text).color(p.accent_text)).sense(Sense::click()));
    named(&response, egui::WidgetType::Link, text);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A secondary button with a line icon before its text.
pub fn icon_text_button(ui: &mut egui::Ui, icon: Icon, text: &str, p: Palette) -> egui::Response {
    tinted_button(ui, icon, text, p.text, p.accent_text, p)
}

/// A quiet bordered button with words only, the same height and type as
/// the icon buttons beside it.
pub fn plain_button(ui: &mut egui::Ui, text: &str, p: Palette) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), body(), p.text);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 28.0, CONTROL_HEIGHT), Sense::click());
    named(&response, egui::WidgetType::Button, text);
    let enabled = ui.is_enabled();
    let hovered = response.hovered() && enabled;
    ui.painter().rect_filled(rect, CONTROL_RADIUS, if hovered { p.control_hover } else { p.control });
    ui.painter().rect_stroke(
        rect,
        CONTROL_RADIUS,
        Stroke::new(1.0, if hovered { p.accent } else { p.border }),
        StrokeKind::Inside,
    );
    let fg = if enabled { p.text } else { p.muted };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), body(), fg);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A secondary button for something that cannot be undone.
pub fn danger_button(ui: &mut egui::Ui, icon: Icon, text: &str, p: Palette) -> egui::Response {
    tinted_button(ui, icon, text, p.error, p.error, p)
}

fn tinted_button(ui: &mut egui::Ui, icon: Icon, text: &str, fg: Color32, icon_fg: Color32, p: Palette) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), body(), fg);
    let size = vec2(galley.size().x + 44.0, CONTROL_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    named(&response, egui::WidgetType::Button, text);
    let enabled = ui.is_enabled();
    let hovered = response.hovered() && enabled;
    ui.painter().rect_filled(rect, CONTROL_RADIUS, if hovered { p.control_hover } else { p.control });
    ui.painter().rect_stroke(
        rect,
        CONTROL_RADIUS,
        Stroke::new(1.0, if hovered { icon_fg } else { p.border }),
        StrokeKind::Inside,
    );
    let (fg, icon_fg) = if enabled { (fg, icon_fg) } else { (p.muted, p.muted) };
    paint_icon(ui.painter(), pos2(rect.left() + 20.0, rect.center().y), icon, icon_fg);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), body(), fg);
    ui.painter().galley(pos2(rect.left() + 34.0, rect.center().y - galley.size().y / 2.0), galley, fg);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The main button with an icon: filled with the accent.
pub fn primary_icon_button(ui: &mut egui::Ui, icon: Icon, text: &str, enabled: bool, width: f32, height: f32, p: Palette) -> egui::Response {
    let font = FontId::new(15.0, semibold());
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), p.on_accent);
    let w = width.max(galley.size().x + 52.0);
    let (rect, response) = ui.allocate_exact_size(vec2(w, height), if enabled { Sense::click() } else { Sense::hover() });
    named(&response, egui::WidgetType::Button, text);
    let hovered = response.hovered() && enabled;
    let fill = if !enabled {
        p.track
    } else if hovered {
        p.accent.gamma_multiply(0.92)
    } else {
        p.accent
    };
    ui.painter().rect_filled(rect, 10, fill);
    let fg = if enabled { p.on_accent } else { p.muted };
    let content_w = 18.0 + 8.0 + galley.size().x;
    let left = rect.center().x - content_w / 2.0;
    paint_icon(ui.painter(), pos2(left + 9.0, rect.center().y), icon, fg);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, fg);
    ui.painter().galley(pos2(left + 26.0, rect.center().y - galley.size().y / 2.0), galley, fg);
    if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

/// The main button with its words centred.
pub fn primary(ui: &mut egui::Ui, text: &str, enabled: bool, p: Palette) -> egui::Response {
    let width = ui.available_width();
    let font = FontId::new(15.0, semibold());
    let (rect, response) = ui.allocate_exact_size(vec2(width, PRIMARY_HEIGHT), if enabled { Sense::click() } else { Sense::hover() });
    named(&response, egui::WidgetType::Button, text);
    let hovered = response.hovered() && enabled;
    let fill = if !enabled {
        p.track
    } else if hovered {
        p.accent.gamma_multiply(0.92)
    } else {
        p.accent
    };
    ui.painter().rect_filled(rect, 10, fill);
    let fg = if enabled { p.on_accent } else { p.muted };
    let galley = truncated(ui.painter(), text, font, fg, rect.width() - 16.0);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
    if enabled { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}

/// A one-line text box with the house look.
pub fn text_field(ui: &mut egui::Ui, value: &mut String, hint: &str, password: bool, width: f32) -> egui::Response {
    ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(hint)
            .password(password)
            .font(body())
            .margin(vec2(10.0, 7.0))
            .min_size(vec2(width, CONTROL_HEIGHT))
            .desired_width(width),
    )
}

/// A labelled field: muted label above, box below.
pub fn field(ui: &mut egui::Ui, label: &str, value: &mut String, hint: &str, password: bool, p: Palette) -> egui::Response {
    let name = ui.label(egui::RichText::new(label).font(small()).color(p.muted));
    ui.add_space(-4.0);
    // Without the link a screen reader meets a text box with no name.
    text_field(ui, value, hint, password, ui.available_width()).labelled_by(name.id)
}

/// The search box: a magnifier, then the text.
pub fn search_field(ui: &mut egui::Ui, value: &mut String, hint: &str, width: f32, p: Palette) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(vec2(width, CONTROL_HEIGHT + 4.0), Sense::hover());
    let edit_rect = Rect::from_min_max(rect.min + vec2(30.0, 0.0), rect.max - vec2(6.0, 0.0));
    let response = ui.put(
        edit_rect,
        egui::TextEdit::singleline(value)
            .hint_text(egui::RichText::new(hint).color(p.muted))
            .font(body())
            .frame(egui::Frame::NONE)
            .margin(vec2(0.0, 0.0))
            .min_size(edit_rect.size())
            .vertical_align(egui::Align::Center)
            .desired_width(edit_rect.width()),
    );
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(hint));
    let focused = response.has_focus();
    ui.painter().rect_stroke(
        rect,
        CONTROL_RADIUS + 2,
        Stroke::new(1.0, if focused { p.accent } else { p.border }),
        StrokeKind::Inside,
    );
    paint_icon(ui.painter(), pos2(rect.left() + 16.0, rect.center().y), Icon::Search, p.muted);
    response
}

/// A quiet segmented choice for settings inside a card: the chosen option
/// is a raised chip with accent text, so the screen keeps one filled
/// button. Returns the newly chosen index, if any.
pub fn choice(ui: &mut egui::Ui, id: egui::Id, labels: &[&str], selected: usize, width: f32, p: Palette) -> Option<usize> {
    let (rect, _) = ui.allocate_exact_size(vec2(width, CONTROL_HEIGHT), Sense::hover());
    ui.painter().rect_filled(rect, CONTROL_RADIUS, p.track);
    let n = labels.len().max(1) as f32;
    let inner = rect.shrink(3.0);
    let seg_w = inner.width() / n;
    let slide = ui.ctx().animate_value_with_time(id, selected as f32, 0.12);
    let knob = Rect::from_min_size(pos2(inner.left() + seg_w * slide, inner.top()), vec2(seg_w, inner.height()));
    ui.painter().rect_filled(knob, CONTROL_RADIUS - 2, p.control);
    ui.painter().rect_stroke(knob, CONTROL_RADIUS - 2, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let mut chosen = None;
    for (i, label) in labels.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(inner.left() + seg_w * i as f32, inner.top()), vec2(seg_w, inner.height()));
        let response = ui.interact(cell, id.with(i), Sense::click());
        if response.clicked() && i != selected {
            chosen = Some(i);
        }
        let on = i == selected;
        named_toggle(&response, egui::WidgetType::RadioButton, on, label);
        let fg = if on { p.accent_text } else if response.hovered() { p.text } else { p.muted };
        let font = if on { FontId::new(13.5, semibold()) } else { FontId::new(13.5, FontFamily::Proportional) };
        let galley = truncated(ui.painter(), label, font, fg, cell.width() - 8.0);
        ui.painter().galley(cell.center() - galley.size() / 2.0, galley, fg);
        let _ = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    chosen
}

/// A key combination shown as a keycap; clicking it starts a rebind.
pub fn keycap(ui: &mut egui::Ui, text: &str, capturing: bool, p: Palette) -> egui::Response {
    let font = FontId::new(13.5, semibold());
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), p.text);
    let size = vec2((galley.size().x + 24.0).max(56.0), CONTROL_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    named(&response, egui::WidgetType::Button, text);
    let (fill, edge, fg) = if capturing {
        (p.accent_soft, p.accent, p.accent_text)
    } else if response.hovered() {
        (p.control_hover, p.accent, p.text)
    } else {
        (p.control, p.border, p.text)
    };
    let body = Rect::from_min_max(rect.min, rect.max - vec2(0.0, 2.0));
    ui.painter().rect_filled(rect, CONTROL_RADIUS, edge);
    ui.painter().rect_filled(body, CONTROL_RADIUS, fill);
    ui.painter().rect_stroke(body, CONTROL_RADIUS, Stroke::new(1.0, edge), StrokeKind::Inside);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, fg);
    ui.painter().galley(body.center() - galley.size() / 2.0, galley, fg);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The clickable header of a section whose body can be hidden.
pub fn disclosure(ui: &mut egui::Ui, label: &str, open: bool, p: Palette) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::click());
    named(&response, egui::WidgetType::Button, label);
    let chevron = if open { Icon::ChevronDown } else { Icon::ChevronRight };
    let color = if response.hovered() { p.text } else { p.muted };
    paint_icon(ui.painter(), pos2(rect.left() + 6.0, rect.center().y), chevron, color);
    let title = ui.painter().layout_no_wrap(label.to_owned(), FontId::new(13.5, semibold()), color);
    ui.painter().galley(pos2(rect.left() + 18.0, rect.center().y - title.size().y / 2.0), title, color);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A page's own header: a back arrow and the page name.
pub fn page_header(ui: &mut egui::Ui, title_text: &str, p: Palette) -> bool {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let back = icon_button(ui, Icon::Back, crate::i18n::t().back_tip, p).on_hover_text(crate::i18n::t().back_tip).clicked();
        ui.label(egui::RichText::new(title_text).font(FontId::new(18.0, semibold())).color(p.text));
        back
    })
    .inner
}

/// A row in a popup menu: icon and words, red for deleting.
pub fn menu_item(ui: &mut egui::Ui, icon: Icon, text: &str, danger: bool, p: Palette) -> egui::Response {
    let width = 190.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, 30.0), Sense::click());
    named(&response, egui::WidgetType::Button, text);
    if response.hovered() {
        ui.painter().rect_filled(rect, 6, p.hover);
    }
    let fg = if danger { p.error } else { p.text };
    paint_icon(ui.painter(), pos2(rect.left() + 16.0, rect.center().y), icon, if danger { p.error } else { p.muted });
    let galley = ui.painter().layout_no_wrap(text.to_owned(), body(), fg);
    ui.painter().galley(pos2(rect.left() + 34.0, rect.center().y - galley.size().y / 2.0), galley, fg);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A large choice tile with an icon, a title and one line under it. The
/// `main` one is filled with the accent: the screen's one primary action.
pub fn choice_tile(ui: &mut egui::Ui, icon: Icon, title_text: &str, line: &str, main: bool, p: Palette) -> egui::Response {
    // The line under the title may wrap to two lines, so the tile is sized from it.
    let tile = ui.available_width();
    let text_width = tile - 96.0;
    let sub_height = ui.painter().layout(line.to_owned(), small(), Color32::PLACEHOLDER, text_width).size().y;
    let title_height = ui.painter().layout_no_wrap(title_text.to_owned(), FontId::new(15.0, semibold()), Color32::PLACEHOLDER).size().y;
    let height = (title_height + sub_height + 22.0).max(64.0);
    let (rect, response) = ui.allocate_exact_size(vec2(tile, height), Sense::click());
    named(&response, egui::WidgetType::Button, &format!("{title_text}. {line}"));
    let hovered = response.hovered() && ui.is_enabled();
    let (fill, fg, sub, icon_fg, icon_bg) = if main {
        let fill = if hovered { p.accent.gamma_multiply(0.92) } else { p.accent };
        (fill, p.on_accent, p.on_accent, p.on_accent, p.on_accent.gamma_multiply(0.18))
    } else {
        (if hovered { p.hover } else { p.surface }, p.text, p.muted, p.accent_text, p.accent_soft)
    };
    ui.painter().rect_filled(rect, CARD_RADIUS, fill);
    if !main {
        ui.painter().rect_stroke(
            rect,
            CARD_RADIUS,
            Stroke::new(1.0, if hovered { p.accent } else { p.border }),
            StrokeKind::Inside,
        );
    }
    let icon_c = pos2(rect.left() + 34.0, rect.center().y);
    ui.painter().circle_filled(icon_c, 18.0, icon_bg);
    paint_icon(ui.painter(), icon_c, icon, icon_fg);
    let left = rect.left() + 64.0;
    let width = rect.right() - left - 32.0;
    let t = truncated(ui.painter(), title_text, FontId::new(15.0, semibold()), fg, width);
    let s = ui.painter().layout(line.to_owned(), small(), sub, width);
    let top = rect.center().y - (t.size().y + s.size().y + 2.0) / 2.0;
    let t_h = t.size().y;
    ui.painter().galley(pos2(left, top), t, fg);
    ui.painter().galley(pos2(left, top + t_h + 2.0), s, sub);
    paint_icon(ui.painter(), pos2(rect.right() - 20.0, rect.center().y), Icon::ChevronRight, sub);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Soft tints for the round letter badges in front of accounts, so the
/// list can be scanned by colour. (background, letter) pairs.
const AVATARS_LIGHT: [(u32, u32); 6] = [
    (0xF3E8FF, 0x6B21A8),
    (0xE0ECFF, 0x1D4ED8),
    (0xDDF4E7, 0x166534),
    (0xFDEFD7, 0x92400E),
    (0xFCE7EF, 0x9D174D),
    (0xDDF3F4, 0x0F5F66),
];
const AVATARS_DARK: [(u32, u32); 6] = [
    (0x33224D, 0xE2C7FF),
    (0x1E2B4A, 0xB8CEFF),
    (0x1D3528, 0xA7E3C0),
    (0x3B2E1A, 0xF3D19A),
    (0x3D2030, 0xF6B8CF),
    (0x1B3537, 0x9CDDE1),
];

/// A round badge with the account's first letter.
pub fn avatar(ui: &egui::Ui, centre: Pos2, letter: &str, seed: usize) {
    let dark = ui.ctx().theme() == Theme::Dark;
    let (bg, fg) = if dark { AVATARS_DARK[seed % 6] } else { AVATARS_LIGHT[seed % 6] };
    ui.painter().circle_filled(centre, 19.0, hex(bg));
    ui.painter()
        .text(centre, egui::Align2::CENTER_CENTER, letter, FontId::new(16.0, semibold()), hex(fg));
}

/// The countdown ring: a track and the time left as an arc that shrinks
/// clockwise from the top.
pub fn countdown_ring(painter: &egui::Painter, centre: Pos2, radius: f32, fraction: f32, color: Color32, p: Palette) {
    use std::f32::consts::{FRAC_PI_2, TAU};
    painter.circle_stroke(centre, radius, Stroke::new(3.0, p.track));
    let f = fraction.clamp(0.0, 1.0);
    if f <= 0.0 {
        return;
    }
    let n = (48.0 * f).ceil().max(2.0) as usize;
    let points: Vec<Pos2> = (0..=n)
        .map(|i| {
            let a = -FRAC_PI_2 + TAU * f * i as f32 / n as f32;
            centre + vec2(a.cos() * radius, a.sin() * radius)
        })
        .collect();
    painter.add(Shape::line(points, Stroke::new(3.0, color)));
}

/// A QR code, always dark on white with a quiet zone so phones can read it
/// in either theme.
pub fn qr_code(ui: &mut egui::Ui, side: usize, dark: &[bool], size: f32) {
    // Whole physical pixels per module, so every module is the same size.
    let ppp = ui.ctx().pixels_per_point();
    let quiet = 3.0;
    let module_px = ((size * ppp) / (side as f32 + quiet * 2.0)).floor().max(1.0);
    let module = module_px / ppp;
    let size = module * (side as f32 + quiet * 2.0);
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let rect = Rect::from_min_size(egui::pos2((rect.min.x * ppp).round() / ppp, (rect.min.y * ppp).round() / ppp), rect.size());
    ui.painter().rect_filled(rect, 8, Color32::WHITE);
    for y in 0..side {
        for x in 0..side {
            if dark[y * side + x] {
                let min = rect.min + vec2((x as f32 + quiet) * module, (y as f32 + quiet) * module);
                ui.painter()
                    .rect_filled(Rect::from_min_size(min, vec2(module, module)), 0, hex(0x111111));
            }
        }
    }
}

/// The empty-state drawing: a code card with a countdown ring, held by a
/// shield outline.
pub fn motif_codes(ui: &mut egui::Ui, p: Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 96.0), Sense::hover());
    let painter = ui.painter();
    let c = rect.center();
    // Back card, tilted look by offset.
    let back = Rect::from_center_size(c + vec2(14.0, -10.0), vec2(150.0, 56.0));
    painter.rect_filled(back, 10, p.surface);
    painter.rect_stroke(back, 10, Stroke::new(1.5, p.border), StrokeKind::Middle);
    let front = Rect::from_center_size(c + vec2(-6.0, 8.0), vec2(170.0, 60.0));
    painter.rect_filled(front, 10, p.surface);
    painter.rect_stroke(front, 10, Stroke::new(1.5, p.accent), StrokeKind::Middle);
    // Six digits as dots, in two groups.
    for i in 0..6 {
        let x = front.left() + 22.0 + i as f32 * 15.0 + if i >= 3 { 8.0 } else { 0.0 };
        painter.circle_filled(pos2(x, front.center().y), 4.5, if i < 3 { p.accent } else { p.muted.gamma_multiply(0.6) });
    }
    countdown_ring(painter, pos2(front.right() - 24.0, front.center().y), 10.0, 0.66, p.accent, p);
}

/// WCAG 2 contrast ratio between two colours (1 to 21).
#[cfg(test)]
fn contrast(a: Color32, b: Color32) -> f32 {
    fn channel(c: u8) -> f32 {
        let c = c as f32 / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    fn luminance(c: Color32) -> f32 {
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_of_known_pairs() {
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
        assert!((contrast(Color32::WHITE, Color32::WHITE) - 1.0).abs() < 0.01);
    }

    /// The letters on the account badges are readable in both looks.
    #[test]
    fn avatar_letters_are_readable() {
        for (bg, fg) in AVATARS_LIGHT.iter().chain(AVATARS_DARK.iter()) {
            let ratio = contrast(hex(*fg), hex(*bg));
            assert!(ratio >= 4.5, "{fg:06X} on {bg:06X}: {ratio:.2}");
        }
    }

    /// Every text colour reaches WCAG AA (4.5:1) on what it is drawn on.
    #[test]
    fn text_is_readable_in_both_palettes() {
        for (name, p) in [("light", LIGHT), ("dark", DARK)] {
            let pairs = [
                ("text/bg", p.text, p.bg),
                ("text/surface", p.text, p.surface),
                ("text/hover", p.text, p.hover),
                ("text/track", p.text, p.track),
                ("muted/bg", p.muted, p.bg),
                ("muted/surface", p.muted, p.surface),
                ("muted/hover", p.muted, p.hover),
                ("muted/track", p.muted, p.track),
                ("on_accent/accent", p.on_accent, p.accent),
                ("accent_text/surface", p.accent_text, p.surface),
                ("accent_text/accent_soft", p.accent_text, p.accent_soft),
                ("success/surface", p.success, p.surface),
                ("warn/surface", p.warn, p.surface),
                ("error/surface", p.error, p.surface),
                ("success/success_soft", p.success, p.success_soft),
                ("warn/warn_soft", p.warn, p.warn_soft),
                ("error/error_soft", p.error, p.error_soft),
                ("text/control", p.text, p.control),
            ];
            for (pair, fg, bg) in pairs {
                let ratio = contrast(fg, bg);
                assert!(ratio >= 4.5, "{name} {pair}: {ratio:.2}");
            }
        }
    }
}
