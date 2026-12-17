use egui::{Color32, CornerRadius, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

use crate::theme::Palette;

#[derive(Clone, Copy)]
pub enum Icon {
    Sidebar,
    ChevronLeft,
    ChevronRight,
    ChevronDown,
    ChevronUp,
    Search,
    Edit,
    Sun,
    Moon,
    ThemeAuto,
    MoreHoriz,
    Minus,
    Plus,
    Close,
    Check,
    CheckboxUnchecked,
    CheckboxChecked,
}

/// Draw a crisp 16x16-style vector icon centered inside `rect`.
pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.5;
    let stroke = Stroke::new((s * 0.21).max(1.3), color);
    let thin = Stroke::new((s * 0.18).max(1.1), color);

    match icon {
        Icon::Sidebar => {
            let r = Rect::from_center_size(c, Vec2::new(s * 1.65, s * 1.35));
            painter.rect_stroke(r, CornerRadius::same(2), stroke, StrokeKind::Middle);
            let x = r.left() + r.width() * 0.34;
            painter.line_segment([Pos2::new(x, r.top()), Pos2::new(x, r.bottom())], thin);
        }
        Icon::ChevronLeft => {
            let d = s * 0.38;
            painter.line_segment([Pos2::new(c.x + d * 0.5, c.y - d), Pos2::new(c.x - d * 0.6, c.y)], stroke);
            painter.line_segment([Pos2::new(c.x - d * 0.6, c.y), Pos2::new(c.x + d * 0.5, c.y + d)], stroke);
        }
        Icon::ChevronRight => {
            let d = s * 0.38;
            painter.line_segment([Pos2::new(c.x - d * 0.5, c.y - d), Pos2::new(c.x + d * 0.6, c.y)], stroke);
            painter.line_segment([Pos2::new(c.x + d * 0.6, c.y), Pos2::new(c.x - d * 0.5, c.y + d)], stroke);
        }
        Icon::ChevronDown => {
            let d = s * 0.35;
            painter.line_segment([Pos2::new(c.x - d, c.y - d * 0.4), Pos2::new(c.x, c.y + d * 0.6)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y + d * 0.6), Pos2::new(c.x + d, c.y - d * 0.4)], stroke);
        }
        Icon::ChevronUp => {
            let d = s * 0.35;
            painter.line_segment([Pos2::new(c.x - d, c.y + d * 0.4), Pos2::new(c.x, c.y - d * 0.6)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y - d * 0.6), Pos2::new(c.x + d, c.y + d * 0.4)], stroke);
        }
        Icon::Search => {
            let gc = Pos2::new(c.x - s * 0.16, c.y - s * 0.16);
            let gr = s * 0.52;
            painter.circle_stroke(gc, gr, stroke);
            let dir = Vec2::new(0.707, 0.707);
            painter.line_segment([gc + dir * gr, c + dir * (s * 0.85)], stroke);
        }
        Icon::Edit => {
            // Simple diagonal pencil
            let p1 = Pos2::new(c.x - s * 0.65, c.y + s * 0.65);
            let p2 = Pos2::new(c.x + s * 0.55, c.y - s * 0.55);
            painter.line_segment([p1, p2], stroke);
            // Tip
            painter.line_segment(
                [p1, Pos2::new(p1.x + s * 0.35, p1.y)],
                thin,
            );
            painter.line_segment(
                [p1, Pos2::new(p1.x, p1.y - s * 0.35)],
                thin,
            );
            // Eraser cap
            let p3 = Pos2::new(c.x + s * 0.32, c.y - s * 0.72);
            let p4 = Pos2::new(c.x + s * 0.72, c.y - s * 0.32);
            painter.line_segment([p3, p4], stroke);
        }
        Icon::Sun => {
            let r = s * 0.38;
            painter.circle_stroke(c, r, stroke);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                let dir = Vec2::new(a.cos(), a.sin());
                painter.line_segment([c + dir * (s * 0.62), c + dir * (s * 0.86)], thin);
            }
        }
        Icon::Moon => {
            // Crescent approximated with two arcs via polyline
            let r = s * 0.62;
            let pts: Vec<Pos2> = (0..=18)
                .map(|i| {
                    let a = -0.35 * std::f32::consts::PI
                        + (i as f32 / 18.0) * 1.25 * std::f32::consts::PI;
                    Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r)
                })
                .collect();
            painter.add(egui::Shape::line(pts, stroke));
            let inner: Vec<Pos2> = (0..=12)
                .map(|i| {
                    let a = 0.05 * std::f32::consts::PI
                        + (i as f32 / 12.0) * 0.85 * std::f32::consts::PI;
                    Pos2::new(c.x + s * 0.25 + a.cos() * (r * 0.72), c.y - s * 0.15 + a.sin() * (r * 0.72))
                })
                .collect();
            painter.add(egui::Shape::line(inner, thin));
        }
        Icon::ThemeAuto => {
            let r = s * 0.62;
            painter.circle_stroke(c, r, stroke);
            // Filled right half
            let mut pts = Vec::with_capacity(14);
            for i in 0..=12 {
                let a = -std::f32::consts::FRAC_PI_2
                    + (i as f32 / 12.0) * std::f32::consts::PI;
                pts.push(Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r));
            }
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::MoreHoriz => {
            let r = (s * 0.16).max(1.25);
            for dx in [-s * 0.55, 0.0, s * 0.55] {
                painter.circle_filled(Pos2::new(c.x + dx, c.y), r, color);
            }
        }
        Icon::Minus => {
            painter.line_segment([Pos2::new(c.x - s * 0.55, c.y), Pos2::new(c.x + s * 0.55, c.y)], stroke);
        }
        Icon::Plus => {
            painter.line_segment([Pos2::new(c.x - s * 0.55, c.y), Pos2::new(c.x + s * 0.55, c.y)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y - s * 0.55), Pos2::new(c.x, c.y + s * 0.55)], stroke);
        }
        Icon::Close => {
            let d = s * 0.45;
            painter.line_segment([Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)], stroke);
            painter.line_segment([Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)], stroke);
        }
        Icon::Check => {
            let p1 = Pos2::new(c.x - s * 0.55, c.y + s * 0.05);
            let p2 = Pos2::new(c.x - s * 0.15, c.y + s * 0.48);
            let p3 = Pos2::new(c.x + s * 0.58, c.y - s * 0.42);
            painter.line_segment([p1, p2], stroke);
            painter.line_segment([p2, p3], stroke);
        }
        Icon::CheckboxUnchecked => {
            let r = Rect::from_center_size(c, Vec2::splat(s * 1.45));
            painter.rect_stroke(r, CornerRadius::same(3), thin, StrokeKind::Middle);
        }
        Icon::CheckboxChecked => {
            let r = Rect::from_center_size(c, Vec2::splat(s * 1.45));
            painter.rect_filled(r, CornerRadius::same(3), color);
            let chk = Stroke::new((s * 0.22).max(1.3), Color32::WHITE);
            let p1 = Pos2::new(c.x - s * 0.40, c.y + s * 0.04);
            let p2 = Pos2::new(c.x - s * 0.10, c.y + s * 0.36);
            let p3 = Pos2::new(c.x + s * 0.44, c.y - s * 0.30);
            painter.line_segment([p1, p2], chk);
            painter.line_segment([p2, p3], chk);
        }
    }
}

/// Ghost/flat icon button with subtle rounded hover and active pill.
pub fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    size: Vec2,
    active: bool,
    enabled: bool,
    palette: &Palette,
) -> Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let hover = enabled && resp.hovered();
    let down = enabled && resp.is_pointer_button_down_on();

    if down {
        ui.painter().rect_filled(rect, CornerRadius::same(6), palette.hover_strong);
    } else if active {
        ui.painter().rect_filled(rect, CornerRadius::same(6), palette.active_pill);
    } else if hover {
        ui.painter().rect_filled(rect, CornerRadius::same(6), palette.hover_bg);
    }

    let color = if !enabled {
        palette.muted.gamma_multiply(0.45)
    } else if active {
        palette.accent
    } else if hover {
        palette.heading
    } else {
        palette.text
    };

    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(16.0));
    paint_icon(ui.painter(), icon_rect, icon, color);

    if hover {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Thin vertical hairline divider for toolbar groups.
pub fn toolbar_divider(ui: &mut Ui, palette: &Palette, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(10.0, height), Sense::hover());
    let x = rect.center().x;
    ui.painter().line_segment(
        [Pos2::new(x, rect.top() + 3.0), Pos2::new(x, rect.bottom() - 3.0)],
        Stroke::new(1.0_f32, palette.hr),
    );
}
