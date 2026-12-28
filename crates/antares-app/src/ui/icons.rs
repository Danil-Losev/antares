//! Procedural crisp vector outline icons drawn directly via `egui::Painter`
//! matching the exact thin-stroke SVG icon style of `ui_examples/test.html`.

use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Stroke, pos2, vec2};

/// Outline icon identifiers matching `ui_examples/test.html`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Save,
    Undo,
    Redo,
    Cursor,
    Rectangle,
    Circle,
    CustomContour,
    Fillet,
    Chamfer,
    Cutout,
    EdgeBand,
    Drill,
    ClusterGroup,
    ClusterUngroup,
    ClusterEdit,
    Copies,
    BoolUnion,
    SplitPanel,
    AlignFaces,
    Distance,
    Mirror,
    Ruler,
    DoorWizard,
    DrawerWizard,
    Cloud,
    Snapshot,
    Settings,
    Hinge,
    Slide,
    Handle,
    Fastener,
    Profile,
    Hook,
    Check,
    Warning,
    Nesting,
    GCode,
    Export3D,
    Orbit,
    Pan,
    Zoom,
    FitAll,
    Cube,
    ChevronLeft,
    ChevronRight,
    Play,
    Trash,
}

/// Paints a crisp outline vector [`Icon`] centered inside `rect`.
pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height());
    let c = rect.center();
    let p = |nx: f32, ny: f32| pos2(c.x + (nx - 0.5) * s, c.y + (ny - 0.5) * s);
    let st = Stroke::new((s * 0.085).clamp(1.2, 1.8), color);

    match icon {
        Icon::Save => {
            let r = Rect::from_min_max(p(0.16, 0.14), p(0.84, 0.86));
            painter.rect_stroke(r, CornerRadius::same(2), st, egui::StrokeKind::Middle);
            painter.rect_stroke(
                Rect::from_min_max(p(0.30, 0.52), p(0.70, 0.86)),
                CornerRadius::ZERO,
                st,
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.30, 0.14), p(0.64, 0.36)),
                CornerRadius::ZERO,
                st,
                egui::StrokeKind::Middle,
            );
        }
        Icon::Undo => {
            painter.line_segment([p(0.36, 0.24), p(0.18, 0.42)], st);
            painter.line_segment([p(0.18, 0.42), p(0.36, 0.60)], st);
            painter.line_segment([p(0.18, 0.42), p(0.68, 0.42)], st);
            painter.line_segment([p(0.68, 0.42), p(0.82, 0.56)], st);
            painter.line_segment([p(0.82, 0.56), p(0.68, 0.76)], st);
            painter.line_segment([p(0.68, 0.76), p(0.45, 0.76)], st);
        }
        Icon::Redo => {
            painter.line_segment([p(0.64, 0.24), p(0.82, 0.42)], st);
            painter.line_segment([p(0.82, 0.42), p(0.64, 0.60)], st);
            painter.line_segment([p(0.82, 0.42), p(0.32, 0.42)], st);
            painter.line_segment([p(0.32, 0.42), p(0.18, 0.56)], st);
            painter.line_segment([p(0.18, 0.56), p(0.32, 0.76)], st);
            painter.line_segment([p(0.32, 0.76), p(0.55, 0.76)], st);
        }
        Icon::Cursor => {
            let pts = vec![
                p(0.22, 0.14),
                p(0.80, 0.52),
                p(0.52, 0.57),
                p(0.38, 0.84),
                p(0.22, 0.14),
            ];
            painter.add(egui::Shape::line(pts, st));
        }
        Icon::Rectangle => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.14, 0.20), p(0.86, 0.80)),
                CornerRadius::same(1),
                st,
                egui::StrokeKind::Middle,
            );
        }
        Icon::Circle => {
            painter.circle_stroke(c, s * 0.36, st);
        }
        Icon::CustomContour => {
            let pts = vec![
                p(0.16, 0.82),
                p(0.16, 0.22),
                p(0.58, 0.22),
                p(0.78, 0.32),
                p(0.84, 0.52),
                p(0.84, 0.82),
                p(0.16, 0.82),
            ];
            painter.add(egui::Shape::line(pts, st));
        }
        Icon::Fillet => {
            let pts = vec![
                p(0.18, 0.84),
                p(0.18, 0.48),
                p(0.28, 0.28),
                p(0.48, 0.18),
                p(0.84, 0.18),
            ];
            painter.add(egui::Shape::line(pts, st));
        }
        Icon::Chamfer => {
            let pts = vec![p(0.18, 0.84), p(0.18, 0.44), p(0.44, 0.18), p(0.84, 0.18)];
            painter.add(egui::Shape::line(pts, st));
        }
        Icon::Cutout => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.14, 0.14), p(0.86, 0.86)),
                CornerRadius::same(1),
                st,
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.34, 0.34), p(0.66, 0.66)),
                CornerRadius::ZERO,
                st,
                egui::StrokeKind::Middle,
            );
        }
        Icon::EdgeBand => {
            painter.add(egui::Shape::line(
                vec![p(0.18, 0.18), p(0.82, 0.18), p(0.82, 0.82)],
                st,
            ));
            painter.add(egui::Shape::line(
                vec![p(0.18, 0.38), p(0.62, 0.38), p(0.62, 0.82)],
                Stroke::new(st.width * 0.8, color.linear_multiply(0.65)),
            ));
        }
        Icon::Drill => {
            painter.circle_stroke(c, s * 0.28, st);
            painter.circle_filled(c, s * 0.08, color);
            painter.line_segment([p(0.50, 0.08), p(0.50, 0.22)], st);
            painter.line_segment([p(0.50, 0.78), p(0.50, 0.92)], st);
        }
        Icon::ClusterGroup | Icon::ClusterUngroup => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.14, 0.14), p(0.44, 0.44)),
                CornerRadius::ZERO,
                st,
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.56, 0.14), p(0.86, 0.44)),
                CornerRadius::ZERO,
                st,
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.32, 0.56), p(0.68, 0.86)),
                CornerRadius::ZERO,
                st,
                egui::StrokeKind::Middle,
            );
            if icon == Icon::ClusterGroup {
                painter.line_segment([p(0.29, 0.44), p(0.29, 0.52)], st);
                painter.line_segment([p(0.29, 0.52), p(0.71, 0.52)], st);
                painter.line_segment([p(0.71, 0.44), p(0.71, 0.52)], st);
            }
        }
        Icon::ClusterEdit | Icon::Settings => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.16, 0.16), p(0.84, 0.84)),
                CornerRadius::same(2),
                st,
                egui::StrokeKind::Middle,
            );
            painter.circle_stroke(c, s * 0.15, st);
        }
        Icon::Copies => {
            for y in [0.18, 0.44, 0.70] {
                painter.rect_stroke(
                    Rect::from_min_max(p(0.14, y), p(0.86, y + 0.14)),
                    CornerRadius::ZERO,
                    st,
                    egui::StrokeKind::Middle,
                );
            }
        }
        Icon::BoolUnion => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.16, 0.16), p(0.62, 0.62)),
                CornerRadius::ZERO,
                st,
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.38, 0.38), p(0.84, 0.84)),
                CornerRadius::ZERO,
                st,
                egui::StrokeKind::Middle,
            );
        }
        Icon::SplitPanel => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.14, 0.18), p(0.42, 0.82)),
                CornerRadius::ZERO,
                st,
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.58, 0.18), p(0.86, 0.82)),
                CornerRadius::ZERO,
                st,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([p(0.50, 0.10), p(0.50, 0.90)], st);
        }
        Icon::AlignFaces => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.14, 0.22), p(0.42, 0.78)),
                CornerRadius::ZERO,
                st,
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.58, 0.22), p(0.86, 0.78)),
                CornerRadius::ZERO,
                st,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([p(0.42, 0.50), p(0.58, 0.50)], st);
        }
        Icon::Distance => {
            painter.line_segment([p(0.18, 0.18), p(0.18, 0.82)], st);
            painter.line_segment([p(0.82, 0.18), p(0.82, 0.82)], st);
            painter.line_segment([p(0.18, 0.50), p(0.82, 0.50)], st);
        }
        Icon::Mirror => {
            painter.line_segment([p(0.50, 0.12), p(0.50, 0.88)], st);
            painter.add(egui::Shape::line(
                vec![p(0.14, 0.30), p(0.38, 0.50), p(0.14, 0.70), p(0.14, 0.30)],
                st,
            ));
            painter.add(egui::Shape::line(
                vec![p(0.86, 0.30), p(0.62, 0.50), p(0.86, 0.70), p(0.86, 0.30)],
                st,
            ));
        }
        Icon::Ruler => {
            painter.line_segment([p(0.18, 0.74), p(0.74, 0.18)], st);
            painter.line_segment([p(0.28, 0.84), p(0.84, 0.28)], st);
            painter.line_segment([p(0.18, 0.74), p(0.28, 0.84)], st);
            painter.line_segment([p(0.74, 0.18), p(0.84, 0.28)], st);
        }
        Icon::DoorWizard => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.22, 0.12), p(0.78, 0.88)),
                CornerRadius::same(1),
                st,
                egui::StrokeKind::Middle,
            );
            painter.circle_filled(p(0.66, 0.50), s * 0.06, color);
        }
        Icon::DrawerWizard => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.14, 0.18), p(0.86, 0.46)),
                CornerRadius::same(1),
                st,
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.14, 0.54), p(0.86, 0.82)),
                CornerRadius::same(1),
                st,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([p(0.42, 0.32), p(0.58, 0.32)], st);
            painter.line_segment([p(0.42, 0.68), p(0.58, 0.68)], st);
        }
        Icon::Cloud => {
            painter.circle_stroke(p(0.42, 0.48), s * 0.20, st);
            painter.circle_stroke(p(0.64, 0.54), s * 0.16, st);
            painter.line_segment([p(0.24, 0.70), p(0.78, 0.70)], st);
        }
        Icon::Snapshot => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.12, 0.28), p(0.88, 0.82)),
                CornerRadius::same(2),
                st,
                egui::StrokeKind::Middle,
            );
            painter.circle_stroke(p(0.50, 0.55), s * 0.16, st);
        }
        Icon::Hinge => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.16, 0.18), p(0.42, 0.82)),
                CornerRadius::ZERO,
                st,
                egui::StrokeKind::Middle,
            );
            painter.rect_stroke(
                Rect::from_min_max(p(0.58, 0.18), p(0.84, 0.82)),
                CornerRadius::ZERO,
                st,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([p(0.42, 0.35), p(0.58, 0.35)], st);
            painter.line_segment([p(0.42, 0.65), p(0.58, 0.65)], st);
        }
        Icon::Slide | Icon::Profile => {
            painter.line_segment([p(0.14, 0.36), p(0.86, 0.36)], st);
            painter.line_segment([p(0.14, 0.64), p(0.86, 0.64)], st);
            painter.circle_filled(p(0.32, 0.50), s * 0.06, color);
            painter.circle_filled(p(0.68, 0.50), s * 0.06, color);
        }
        Icon::Handle => {
            painter.line_segment([p(0.20, 0.38), p(0.80, 0.38)], st);
            painter.line_segment([p(0.28, 0.38), p(0.28, 0.66)], st);
            painter.line_segment([p(0.72, 0.38), p(0.72, 0.66)], st);
        }
        Icon::Fastener => {
            painter.line_segment([p(0.50, 0.14), p(0.50, 0.64)], st);
            painter.line_segment([p(0.32, 0.28), p(0.68, 0.28)], st);
            painter.circle_stroke(p(0.50, 0.78), s * 0.12, st);
        }
        Icon::Hook => {
            painter.line_segment([p(0.50, 0.18), p(0.50, 0.58)], st);
            painter.circle_stroke(p(0.42, 0.66), s * 0.14, st);
        }
        Icon::Check => {
            painter.line_segment([p(0.20, 0.52), p(0.42, 0.74)], st);
            painter.line_segment([p(0.42, 0.74), p(0.82, 0.26)], st);
        }
        Icon::Warning => {
            painter.add(egui::Shape::line(
                vec![p(0.50, 0.14), p(0.88, 0.82), p(0.12, 0.82), p(0.50, 0.14)],
                st,
            ));
            painter.line_segment([p(0.50, 0.38), p(0.50, 0.58)], st);
            painter.circle_filled(p(0.50, 0.70), s * 0.05, color);
        }
        Icon::Nesting => {
            painter.rect_stroke(
                Rect::from_min_max(p(0.14, 0.14), p(0.86, 0.86)),
                CornerRadius::ZERO,
                st,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([p(0.14, 0.46), p(0.86, 0.46)], st);
            painter.line_segment([p(0.50, 0.46), p(0.50, 0.86)], st);
        }
        Icon::GCode => {
            painter.add(egui::Shape::line(
                vec![p(0.36, 0.28), p(0.16, 0.50), p(0.36, 0.72)],
                st,
            ));
            painter.add(egui::Shape::line(
                vec![p(0.64, 0.28), p(0.84, 0.50), p(0.64, 0.72)],
                st,
            ));
        }
        Icon::Export3D | Icon::Cube => {
            let pts = vec![
                p(0.50, 0.12),
                p(0.86, 0.32),
                p(0.86, 0.68),
                p(0.50, 0.88),
                p(0.14, 0.68),
                p(0.14, 0.32),
                p(0.50, 0.12),
            ];
            painter.add(egui::Shape::line(pts, st));
            painter.line_segment([p(0.50, 0.88), p(0.50, 0.50)], st);
            painter.line_segment([p(0.14, 0.32), p(0.50, 0.50)], st);
            painter.line_segment([p(0.86, 0.32), p(0.50, 0.50)], st);
        }
        Icon::Orbit => {
            painter.circle_stroke(c, s * 0.34, st);
            painter.line_segment([p(0.66, 0.16), p(0.84, 0.22)], st);
        }
        Icon::Pan => {
            painter.line_segment([p(0.16, 0.50), p(0.84, 0.50)], st);
            painter.line_segment([p(0.50, 0.16), p(0.50, 0.84)], st);
        }
        Icon::Zoom => {
            painter.circle_stroke(p(0.44, 0.44), s * 0.26, st);
            painter.line_segment([p(0.64, 0.64), p(0.84, 0.84)], st);
        }
        Icon::FitAll => {
            for (x, y, dx, dy) in [
                (0.16, 0.16, 0.18, 0.18),
                (0.84, 0.16, -0.18, 0.18),
                (0.16, 0.84, 0.18, -0.18),
                (0.84, 0.84, -0.18, -0.18),
            ] {
                painter.line_segment([p(x, y), p(x + dx, y)], st);
                painter.line_segment([p(x, y), p(x, y + dy)], st);
            }
        }
        Icon::ChevronLeft => {
            painter.add(egui::Shape::line(
                vec![p(0.62, 0.22), p(0.36, 0.50), p(0.62, 0.78)],
                st,
            ));
        }
        Icon::ChevronRight => {
            painter.add(egui::Shape::line(
                vec![p(0.38, 0.22), p(0.64, 0.50), p(0.38, 0.78)],
                st,
            ));
        }
        Icon::Play => {
            painter.add(egui::Shape::line(
                vec![p(0.28, 0.20), p(0.78, 0.50), p(0.28, 0.80), p(0.28, 0.20)],
                st,
            ));
        }
        Icon::Trash => {
            painter.line_segment([p(0.20, 0.26), p(0.80, 0.26)], st);
            painter.rect_stroke(
                Rect::from_min_max(p(0.28, 0.26), p(0.72, 0.84)),
                CornerRadius::same(1),
                st,
                egui::StrokeKind::Middle,
            );
        }
    }
}

/// Paints the colored 3D `Z-up` axis triad inside the "Плоскости" widget.
pub fn paint_axis_triad(painter: &Painter, center: Pos2) {
    let x_col = Color32::from_rgb(239, 68, 68);
    let y_col = Color32::from_rgb(34, 197, 94);
    let z_col = Color32::from_rgb(59, 130, 246);

    let z_end = center + vec2(0.0, -22.0);
    let x_end = center + vec2(20.0, 11.0);
    let y_end = center + vec2(-20.0, 11.0);

    painter.line_segment([center, z_end], Stroke::new(2.0_f32, z_col));
    painter.circle_filled(z_end, 6.0, z_col);
    painter.text(
        z_end,
        egui::Align2::CENTER_CENTER,
        "Z",
        egui::FontId::proportional(8.5),
        Color32::WHITE,
    );

    painter.line_segment([center, x_end], Stroke::new(2.0_f32, x_col));
    painter.circle_filled(x_end, 6.0, x_col);
    painter.text(
        x_end,
        egui::Align2::CENTER_CENTER,
        "X",
        egui::FontId::proportional(8.5),
        Color32::WHITE,
    );

    painter.line_segment([center, y_end], Stroke::new(2.0_f32, y_col));
    painter.circle_filled(y_end, 6.0, y_col);
    painter.text(
        y_end,
        egui::Align2::CENTER_CENTER,
        "Y",
        egui::FontId::proportional(8.5),
        Color32::WHITE,
    );

    painter.circle_filled(center, 3.0, Color32::from_rgb(229, 231, 235));
}
