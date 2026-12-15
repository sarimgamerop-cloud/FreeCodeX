//! Palette and custom-painted widgets: glass cards, round buttons, ticks,
//! glow bars, progress ring and the logo mark.

use std::f32::consts::{PI, TAU};

use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Frame, Id, Margin, Pos2,
    Rect, Response, Sense, Shape, Stroke, TextStyle, Ui, Vec2,
};

use crate::state::StepState;

// ---------------------------------------------------------------- palette

#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub bg: Color32,
    pub panel: Color32,
    pub raised: Color32,
    pub border: Color32,
    pub track: Color32,
    pub fg: Color32,
    pub dim: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub warn: Color32,
    pub err: Color32,
}

impl Theme {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                dark,
                bg: Color32::from_rgb(9, 11, 10),
                panel: Color32::from_rgba_unmultiplied(255, 255, 255, 9),
                raised: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
                border: Color32::from_rgba_unmultiplied(255, 255, 255, 28),
                track: Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                fg: Color32::from_rgb(233, 238, 235),
                dim: Color32::from_rgb(145, 156, 149),
                faint: Color32::from_rgb(84, 94, 88),
                accent: Color32::from_rgb(52, 227, 64),
                on_accent: Color32::from_rgb(5, 22, 8),
                warn: Color32::from_rgb(244, 190, 64),
                err: Color32::from_rgb(255, 96, 96),
            }
        } else {
            Self {
                dark,
                bg: Color32::from_rgb(235, 241, 236),
                panel: Color32::from_rgba_unmultiplied(255, 255, 255, 210),
                raised: Color32::from_rgb(255, 255, 255),
                border: Color32::from_rgba_unmultiplied(0, 0, 0, 30),
                track: Color32::from_rgba_unmultiplied(0, 0, 0, 22),
                fg: Color32::from_rgb(14, 22, 17),
                dim: Color32::from_rgb(88, 102, 93),
                faint: Color32::from_rgb(160, 172, 164),
                accent: Color32::from_rgb(18, 160, 48),
                on_accent: Color32::from_rgb(255, 255, 255),
                warn: Color32::from_rgb(190, 126, 0),
                err: Color32::from_rgb(208, 48, 48),
            }
        }
    }

    pub fn glow(&self, alpha: u8) -> Color32 {
        with_alpha(self.accent, alpha)
    }
}

pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn apply_style(ctx: &egui::Context, t: &Theme) {
    ctx.set_theme(if t.dark {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    });
    let mut style = (*ctx.global_style()).clone();
    let mut visuals = if t.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let round = CornerRadius::same(12);
    visuals.panel_fill = t.bg;
    visuals.window_fill = t.bg;
    visuals.extreme_bg_color = t.raised;
    visuals.text_edit_bg_color = Some(t.raised);
    visuals.faint_bg_color = t.panel;
    visuals.window_stroke = Stroke::new(1.0, t.border);
    visuals.window_corner_radius = CornerRadius::same(16);
    visuals.menu_corner_radius = round;
    visuals.window_shadow = egui::epaint::Shadow::NONE;
    visuals.popup_shadow = egui::epaint::Shadow::NONE;
    visuals.hyperlink_color = t.accent;
    visuals.warn_fg_color = t.warn;
    visuals.error_fg_color = t.err;
    visuals.selection.bg_fill = with_alpha(t.accent, 90);
    visuals.selection.stroke = Stroke::new(1.0, t.accent);
    visuals.override_text_color = Some(t.fg);

    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = round;
        widget.expansion = 0.0;
    }
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, t.border);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, t.border);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, with_alpha(t.accent, 160));
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, t.accent);

    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    style.spacing.button_padding = Vec2::new(14.0, 8.0);
    style.spacing.interact_size = Vec2::new(40.0, 30.0);
    style.spacing.scroll = egui::style::ScrollStyle::floating();
    style.text_styles.clear();
    for (name, size, family) in [
        (TextStyle::Heading, 28.0, FontFamily::Proportional),
        (TextStyle::Body, 14.5, FontFamily::Proportional),
        (TextStyle::Button, 14.0, FontFamily::Proportional),
        (TextStyle::Small, 12.0, FontFamily::Proportional),
        (TextStyle::Monospace, 12.5, FontFamily::Monospace),
    ] {
        style.text_styles.insert(name, FontId::new(size, family));
    }
    ctx.set_global_style(style);
}

pub fn font(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}

// ---------------------------------------------------------------- backdrop

/// Dark checker like a transparency grid, with a soft green glow in the corners.
pub fn paint_backdrop(ui: &Ui, t: &Theme, rect: Rect) {
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, t.bg);

    let tone = if t.dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 5)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 6)
    };
    let cell = 28.0;
    let cols = (rect.width() / cell).ceil() as i32;
    let rows = (rect.height() / cell).ceil() as i32;
    for row in 0..rows {
        for col in 0..cols {
            if (row + col) % 2 == 0 {
                let min = rect.min + Vec2::new(col as f32 * cell, row as f32 * cell);
                painter.rect_filled(Rect::from_min_size(min, Vec2::splat(cell)), 0.0, tone);
            }
        }
    }

    let layers = 16;
    for (center, radius) in [
        (rect.left_top() + Vec2::new(120.0, 40.0), 560.0),
        (rect.right_bottom() - Vec2::new(60.0, 20.0), 460.0),
    ] {
        for i in 0..layers {
            let k = i as f32 / layers as f32;
            let alpha = if t.dark { 3 } else { 2 };
            painter.circle_filled(center, radius * (1.0 - k), t.glow(alpha));
        }
    }
}

// ---------------------------------------------------------------- containers

/// Glass card with rounded corners and a bright top edge.
pub fn card<R>(ui: &mut Ui, t: &Theme, pad: i8, add: impl FnOnce(&mut Ui) -> R) -> R {
    let out = Frame::new()
        .fill(t.panel)
        .stroke(Stroke::new(1.0, t.border))
        .corner_radius(CornerRadius::same(20))
        .inner_margin(Margin::same(pad))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        });
    let r = out.response.rect;
    let shine = if t.dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 46)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 200)
    };
    ui.painter().line_segment(
        [
            Pos2::new(r.left() + 22.0, r.top() + 0.5),
            Pos2::new(r.right() - 22.0, r.top() + 0.5),
        ],
        Stroke::new(1.0, shine),
    );
    out.inner
}

/// Small uppercase caption above a block.
pub fn caption(ui: &mut Ui, t: &Theme, text: &str) {
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .size(11.0)
            .color(t.dim)
            .extra_letter_spacing(1.2),
    );
}

// ---------------------------------------------------------------- buttons

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Btn {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

/// Fully round button: filled, outlined (green), quiet, or red.
pub fn pill_button(ui: &mut Ui, t: &Theme, label: &str, kind: Btn, enabled: bool) -> Response {
    let f = font(14.0);
    let width = ui
        .painter()
        .layout_no_wrap(label.to_string(), f.clone(), Color32::WHITE)
        .size()
        .x;
    let size = Vec2::new(width + 44.0, 40.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let hot = ui.ctx().animate_bool_with_time(
        response.id.with("hot"),
        enabled && (response.hovered() || response.has_focus()),
        0.16,
    );
    let press = enabled && response.is_pointer_button_down_on();
    let rect = if press { rect.shrink(1.0) } else { rect };
    let radius = CornerRadius::same(255);
    let painter = ui.painter();

    let (fill, stroke, text) = match kind {
        Btn::Primary => (t.accent, Stroke::NONE, t.on_accent),
        Btn::Secondary => (
            with_alpha(t.accent, (hot * 34.0) as u8),
            Stroke::new(1.4, t.accent),
            t.accent,
        ),
        Btn::Ghost => (
            with_alpha(t.fg, (hot * 20.0) as u8),
            Stroke::new(1.0, if hot > 0.5 { t.dim } else { t.border }),
            t.fg,
        ),
        Btn::Danger => (
            with_alpha(t.err, (hot * 40.0) as u8),
            Stroke::new(1.4, t.err),
            t.err,
        ),
    };
    let glow = if kind == Btn::Danger { t.err } else { t.accent };

    if enabled && hot > 0.0 && kind != Btn::Ghost {
        for i in 1..=4 {
            let grow = i as f32 * 2.5;
            painter.rect_stroke(
                rect.expand(grow),
                radius,
                Stroke::new(2.0, with_alpha(glow, (hot * (46.0 - i as f32 * 10.0)) as u8)),
                egui::StrokeKind::Outside,
            );
        }
    }
    painter.rect_filled(rect, radius, fill);
    if stroke.width > 0.0 {
        painter.rect_stroke(rect, radius, stroke, egui::StrokeKind::Inside);
    }
    let text = if enabled { text } else { with_alpha(text, 90) };
    if !enabled {
        painter.rect_filled(rect, radius, with_alpha(t.fg, 8));
    }
    painter.text(rect.center(), Align2::CENTER_CENTER, label, f, text);
    if enabled {
        response.on_hover_cursor(CursorIcon::PointingHand)
    } else {
        response
    }
}

/// Small selectable pill (modes, toggles).
pub fn chip(ui: &mut Ui, t: &Theme, label: &str, active: bool) -> Response {
    let f = font(13.0);
    let width = ui
        .painter()
        .layout_no_wrap(label.to_string(), f.clone(), Color32::WHITE)
        .size()
        .x;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width + 28.0, 32.0), Sense::click());
    let hot = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hot"), response.hovered(), 0.14);
    let on = ui
        .ctx()
        .animate_bool_with_time(response.id.with("on"), active, 0.18);
    let radius = CornerRadius::same(255);
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        radius,
        with_alpha(t.accent, (on * 40.0 + hot * 14.0) as u8),
    );
    painter.rect_stroke(
        rect,
        radius,
        Stroke::new(
            1.2,
            if active {
                t.accent
            } else if hot > 0.5 {
                t.dim
            } else {
                t.border
            },
        ),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        f,
        if active { t.accent } else { t.fg },
    );
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Read-only pill with an optional icon-free label.
pub fn badge(ui: &mut Ui, t: &Theme, label: &str, color: Color32, filled: bool) {
    let f = font(12.0);
    let width = ui
        .painter()
        .layout_no_wrap(label.to_string(), f.clone(), Color32::WHITE)
        .size()
        .x;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width + 20.0, 24.0), Sense::hover());
    let radius = CornerRadius::same(255);
    let painter = ui.painter();
    if filled {
        painter.rect_filled(rect, radius, color);
    } else {
        painter.rect_filled(rect, radius, with_alpha(color, 22));
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, with_alpha(color, 120)),
            egui::StrokeKind::Inside,
        );
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        f,
        if filled { t.on_accent } else { color },
    );
}

// ---------------------------------------------------------------- icons

/// Tick mark as a polyline around `c`, `s` is the icon size.
pub fn check_points(c: Pos2, s: f32) -> Vec<Pos2> {
    vec![
        c + Vec2::new(-0.27, 0.02) * s,
        c + Vec2::new(-0.07, 0.22) * s,
        c + Vec2::new(0.29, -0.20) * s,
    ]
}

/// The first `k` (0..1) of a polyline.
pub fn partial_line(points: &[Pos2], k: f32) -> Vec<Pos2> {
    let total: f32 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = total * k.clamp(0.0, 1.0);
    let mut out = vec![points[0]];
    for pair in points.windows(2) {
        let len = pair[0].distance(pair[1]);
        if len <= 0.0 {
            continue;
        }
        if left >= len {
            out.push(pair[1]);
            left -= len;
        } else {
            out.push(pair[0] + (pair[1] - pair[0]) * (left / len));
            break;
        }
    }
    out
}

fn arc(center: Pos2, radius: f32, from: f32, to: f32) -> Vec<Pos2> {
    let steps = (((to - from).abs() / TAU) * 72.0).ceil().max(2.0) as usize;
    (0..=steps)
        .map(|i| {
            let a = from + (to - from) * (i as f32 / steps as f32);
            center + Vec2::new(a.cos(), a.sin()) * radius
        })
        .collect()
}

/// Waiting ring, spinner, green tick, amber bang or red cross, centred at `c`.
pub fn paint_status(ui: &Ui, t: &Theme, id: Id, c: Pos2, size: f32, state: StepState) {
    let r = size / 2.0;
    let finished = matches!(state, StepState::Done | StepState::Warn | StepState::Failed);
    let k = ease_out(ui.ctx().animate_value_with_time(
        id.with("pop"),
        if finished { 1.0 } else { 0.0 },
        0.28,
    ));
    let painter = ui.painter();
    match state {
        StepState::Pending => {
            painter.circle_stroke(c, r - 1.0, Stroke::new(1.5, t.faint));
        }
        StepState::Active => {
            let time = ui.input(|i| i.time) as f32;
            painter.circle_stroke(c, r - 1.0, Stroke::new(2.0, t.track));
            let from = time * TAU * 0.85;
            painter.add(Shape::line(
                arc(c, r - 1.0, from, from + PI * 1.35),
                Stroke::new(2.4, t.accent),
            ));
            ui.ctx().request_repaint();
        }
        StepState::Done => {
            let rr = r * lerp(0.55, 1.0, k);
            painter.circle_filled(c, rr + 3.0, with_alpha(t.accent, (k * 36.0) as u8));
            painter.circle_filled(c, rr, t.accent);
            painter.add(Shape::line(
                partial_line(&check_points(c, size), k),
                Stroke::new((size * 0.1).max(1.8), t.on_accent),
            ));
        }
        StepState::Warn => {
            let rr = r * lerp(0.55, 1.0, k);
            painter.circle_filled(c, rr, t.warn);
            painter.text(
                c,
                Align2::CENTER_CENTER,
                "!",
                font(size * 0.72),
                Color32::from_rgb(40, 28, 0),
            );
        }
        StepState::Failed => {
            let rr = r * lerp(0.55, 1.0, k);
            painter.circle_filled(c, rr, t.err);
            let d = size * 0.17 * k;
            let stroke = Stroke::new((size * 0.1).max(1.8), Color32::WHITE);
            painter.line_segment([c + Vec2::new(-d, -d), c + Vec2::new(d, d)], stroke);
            painter.line_segment([c + Vec2::new(-d, d), c + Vec2::new(d, -d)], stroke);
        }
    }
}

pub fn status_icon(
    ui: &mut Ui,
    t: &Theme,
    id: impl std::hash::Hash + std::fmt::Debug,
    state: StepState,
    size: f32,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_status(ui, t, Id::unique(id), rect.center(), size, state);
    response
}

/// The logo: a ring around a tick. `k` draws it in (0..1).
pub fn paint_logo(painter: &egui::Painter, t: &Theme, c: Pos2, size: f32, k: f32) {
    let r = size / 2.0;
    let ring = (k / 0.65).clamp(0.0, 1.0);
    painter.circle_filled(c, r * 1.25, t.glow((ring * 16.0) as u8));
    painter.circle_filled(c, r, with_alpha(t.accent, (ring * 24.0) as u8));
    painter.circle_stroke(c, r, Stroke::new(size * 0.04, with_alpha(t.accent, 50)));
    if ring > 0.0 {
        painter.add(Shape::line(
            arc(c, r, -PI / 2.0, -PI / 2.0 + TAU * ring),
            Stroke::new(size * 0.075, t.accent),
        ));
    }
    let tick = ((k - 0.6) / 0.4).clamp(0.0, 1.0);
    if tick > 0.0 {
        painter.add(Shape::line(
            partial_line(&check_points(c, size * 0.95), tick),
            Stroke::new(size * 0.085, t.accent),
        ));
    }
}

// ---------------------------------------------------------------- progress

/// Rounded track with a green fill and a glowing dot at the end.
pub fn glow_bar(ui: &mut Ui, t: &Theme, id: impl std::hash::Hash + std::fmt::Debug, ratio: f32, size: Vec2) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let value = ui
        .ctx()
        .animate_value_with_time(Id::unique(id).with("bar"), ratio.clamp(0.0, 1.0), 0.45);
    let h = rect.height();
    let radius = CornerRadius::same((h / 2.0).min(127.0) as u8);
    let painter = ui.painter();
    painter.rect_filled(rect, radius, t.track);
    if value > 0.001 {
        let w = (rect.width() * value).max(h);
        let fill = Rect::from_min_size(rect.min, Vec2::new(w, h));
        painter.rect_filled(fill.expand(3.0), CornerRadius::same(255), t.glow(26));
        painter.rect_filled(fill, radius, t.accent);
        if h >= 8.0 {
            let dot = Pos2::new(fill.right() - h / 2.0, fill.center().y);
            painter.circle_filled(dot, h * 0.95, t.glow(60));
            painter.circle_filled(dot, h * 0.62, t.accent);
            painter.circle_filled(dot, h * 0.28, t.on_accent);
        }
    }
}

/// Circular progress with the percentage in the middle.
pub fn progress_ring(ui: &mut Ui, t: &Theme, id: impl std::hash::Hash + std::fmt::Debug, ratio: f32, diameter: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::hover());
    let value = ui
        .ctx()
        .animate_value_with_time(Id::unique(id).with("ring"), ratio.clamp(0.0, 1.0), 0.5);
    let c = rect.center();
    let thick = 10.0;
    let r = diameter / 2.0 - thick;
    let painter = ui.painter();
    painter.circle_filled(c, r + thick * 0.5, with_alpha(t.fg, 6));
    painter.circle_stroke(c, r, Stroke::new(thick, t.track));
    if value > 0.002 {
        let start = -PI / 2.0;
        let end = start + TAU * value.min(0.9995);
        painter.add(Shape::line(
            arc(c, r, start, end),
            Stroke::new(thick + 6.0, t.glow(28)),
        ));
        painter.add(Shape::line(arc(c, r, start, end), Stroke::new(thick, t.accent)));
        let cap = |a: f32| c + Vec2::new(a.cos(), a.sin()) * r;
        painter.circle_filled(cap(start), thick / 2.0, t.accent);
        painter.circle_filled(cap(end), thick / 2.0, t.accent);
    }
    painter.text(
        c + Vec2::new(0.0, -2.0),
        Align2::CENTER_CENTER,
        format!("{}%", (value * 100.0).round() as u32),
        font(diameter * 0.2),
        t.fg,
    );
}

/// Shorten `text` with an ellipsis so it fits `max_width`.
pub fn fit_text(painter: &egui::Painter, text: &str, f: &FontId, max_width: f32) -> String {
    let width = |s: &str| {
        painter
            .layout_no_wrap(s.to_string(), f.clone(), Color32::WHITE)
            .size()
            .x
    };
    if width(text) <= max_width {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut keep = chars.len();
    while keep > 1 {
        keep -= 1;
        let candidate: String = chars[..keep].iter().collect::<String>() + "...";
        if width(&candidate) <= max_width {
            return candidate;
        }
    }
    "...".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_line_is_a_prefix() {
        let line = vec![Pos2::new(0.0, 0.0), Pos2::new(10.0, 0.0), Pos2::new(10.0, 10.0)];
        assert_eq!(partial_line(&line, 0.0).last().copied(), Some(Pos2::new(0.0, 0.0)));
        let half = partial_line(&line, 0.5);
        assert_eq!(half.last().copied(), Some(Pos2::new(10.0, 0.0)));
        assert_eq!(partial_line(&line, 1.0).last().copied(), Some(Pos2::new(10.0, 10.0)));
    }

    #[test]
    fn easing_bounds() {
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
        assert!(ease_out(0.5) > 0.5);
    }
}
