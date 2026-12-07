use eframe::egui::{self, Color32, Painter, Pos2, Rect, Stroke, Vec2};

#[derive(Debug, Clone, Copy)]
pub enum IconKind {
    Plus,
    Link,
    Folder,
    FolderCog,
    Pause,
    Play,
    Retry,
    Moon,
    Sun,
    Search,
    Close,
    Layers,
    Download,
    Clock,
    CheckCircle,
    UploadCloud,
    Activity,
    PauseCircle,
    Cpu,
    FilePlus,
    Gauge,
    Radio,
    Sliders,
    Update,
    Book,
    Tag,
    ChevronUp,
    ChevronDown,
    Trash,
    Copy,
    Refresh,
    Eye,
    Info,
    Users,
    ShieldCheck,
    Zap,
}

pub fn draw_icon(painter: &Painter, center: Pos2, size: f32, kind: IconKind, color: Color32) {
    let r = size * 0.42;
    let stroke = Stroke::new((size * 0.115).max(1.3), color);

    match kind {
        IconKind::Plus => {
            painter.line_segment(
                [
                    Pos2::new(center.x - r, center.y),
                    Pos2::new(center.x + r, center.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x, center.y - r),
                    Pos2::new(center.x, center.y + r),
                ],
                stroke,
            );
        }
        IconKind::Close => {
            let d = r * 0.72;
            painter.line_segment(
                [
                    Pos2::new(center.x - d, center.y - d),
                    Pos2::new(center.x + d, center.y + d),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - d, center.y + d),
                    Pos2::new(center.x + d, center.y - d),
                ],
                stroke,
            );
        }
        IconKind::Search => {
            let c = Pos2::new(center.x - r * 0.18, center.y - r * 0.18);
            painter.circle_stroke(c, r * 0.56, stroke);
            painter.line_segment(
                [
                    Pos2::new(c.x + r * 0.40, c.y + r * 0.40),
                    Pos2::new(center.x + r * 0.9, center.y + r * 0.9),
                ],
                stroke,
            );
        }
        IconKind::Folder | IconKind::FolderCog => {
            let rect = Rect::from_center_size(
                Pos2::new(center.x, center.y + r * 0.12),
                Vec2::new(r * 1.9, r * 1.35),
            );
            painter.rect_stroke(rect, 2.0, stroke, egui::StrokeKind::Middle);
            painter.line_segment(
                [
                    Pos2::new(rect.left(), rect.top()),
                    Pos2::new(rect.left() + r * 0.7, rect.top() - r * 0.35),
                ],
                stroke,
            );
            if matches!(kind, IconKind::FolderCog) {
                painter.circle_stroke(rect.center(), r * 0.25, stroke);
            }
        }
        IconKind::Link => {
            painter.line_segment(
                [
                    Pos2::new(center.x - r * 0.45, center.y + r * 0.45),
                    Pos2::new(center.x + r * 0.45, center.y - r * 0.45),
                ],
                stroke,
            );
            painter.circle_stroke(
                Pos2::new(center.x - r * 0.42, center.y + r * 0.32),
                r * 0.44,
                stroke,
            );
            painter.circle_stroke(
                Pos2::new(center.x + r * 0.42, center.y - r * 0.32),
                r * 0.44,
                stroke,
            );
        }
        IconKind::Pause | IconKind::PauseCircle => {
            if matches!(kind, IconKind::PauseCircle) {
                painter.circle_stroke(center, r, stroke);
            }
            let h = if matches!(kind, IconKind::PauseCircle) {
                r * 0.45
            } else {
                r * 0.78
            };
            let dx = r * 0.30;
            painter.line_segment(
                [
                    Pos2::new(center.x - dx, center.y - h),
                    Pos2::new(center.x - dx, center.y + h),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x + dx, center.y - h),
                    Pos2::new(center.x + dx, center.y + h),
                ],
                stroke,
            );
        }
        IconKind::Play => {
            let pts = vec![
                Pos2::new(center.x - r * 0.45, center.y - r * 0.72),
                Pos2::new(center.x + r * 0.78, center.y),
                Pos2::new(center.x - r * 0.45, center.y + r * 0.72),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Retry | IconKind::Refresh => {
            draw_arc(painter, center, r * 0.78, -2.35, 2.05, stroke);
            let a = 2.05f32;
            let tip = Pos2::new(center.x + r * 0.78 * a.cos(), center.y + r * 0.78 * a.sin());
            painter.line_segment([tip, Pos2::new(tip.x - r * 0.42, tip.y - r * 0.12)], stroke);
            painter.line_segment([tip, Pos2::new(tip.x + r * 0.08, tip.y - r * 0.42)], stroke);
        }
        IconKind::Moon => {
            painter.circle_stroke(center, r * 0.85, stroke);
            painter.circle_filled(
                Pos2::new(center.x + r * 0.25, center.y - r * 0.2),
                r * 0.26,
                color,
            );
        }
        IconKind::Sun => {
            painter.circle_stroke(center, r * 0.45, stroke);
            for i in 0..6 {
                let a = (i as f32) * std::f32::consts::TAU / 6.0;
                painter.line_segment(
                    [
                        Pos2::new(center.x + a.cos() * r * 0.72, center.y + a.sin() * r * 0.72),
                        Pos2::new(center.x + a.cos() * r * 1.0, center.y + a.sin() * r * 1.0),
                    ],
                    stroke,
                );
            }
        }
        IconKind::Layers => {
            for dy in [-r * 0.5, 0.0, r * 0.5] {
                painter.line_segment(
                    [
                        Pos2::new(center.x - r * 0.8, center.y + dy),
                        Pos2::new(center.x + r * 0.8, center.y + dy),
                    ],
                    stroke,
                );
            }
        }
        IconKind::Download | IconKind::Update => {
            painter.line_segment(
                [
                    Pos2::new(center.x, center.y - r * 0.85),
                    Pos2::new(center.x, center.y + r * 0.45),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - r * 0.48, center.y),
                    Pos2::new(center.x, center.y + r * 0.5),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x + r * 0.48, center.y),
                    Pos2::new(center.x, center.y + r * 0.5),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - r * 0.8, center.y + r * 0.85),
                    Pos2::new(center.x + r * 0.8, center.y + r * 0.85),
                ],
                stroke,
            );
        }
        IconKind::UploadCloud => {
            painter.line_segment(
                [
                    Pos2::new(center.x, center.y + r * 0.8),
                    Pos2::new(center.x, center.y - r * 0.55),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - r * 0.45, center.y - r * 0.1),
                    Pos2::new(center.x, center.y - r * 0.6),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x + r * 0.45, center.y - r * 0.1),
                    Pos2::new(center.x, center.y - r * 0.6),
                ],
                stroke,
            );
        }
        IconKind::Clock => {
            painter.circle_stroke(center, r * 0.88, stroke);
            painter.line_segment([center, Pos2::new(center.x, center.y - r * 0.5)], stroke);
            painter.line_segment(
                [center, Pos2::new(center.x + r * 0.4, center.y + r * 0.2)],
                stroke,
            );
        }
        IconKind::CheckCircle => {
            painter.circle_stroke(center, r * 0.88, stroke);
            painter.line_segment(
                [
                    Pos2::new(center.x - r * 0.4, center.y + r * 0.05),
                    Pos2::new(center.x - r * 0.08, center.y + r * 0.4),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - r * 0.08, center.y + r * 0.4),
                    Pos2::new(center.x + r * 0.48, center.y - r * 0.35),
                ],
                stroke,
            );
        }
        IconKind::Activity => {
            let pts = vec![
                Pos2::new(center.x - r * 0.9, center.y),
                Pos2::new(center.x - r * 0.35, center.y - r * 0.7),
                Pos2::new(center.x + r * 0.2, center.y + r * 0.7),
                Pos2::new(center.x + r * 0.9, center.y),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        IconKind::Cpu => {
            let box_rect = Rect::from_center_size(center, Vec2::splat(r * 1.4));
            painter.rect_stroke(box_rect, 2.0, stroke, egui::StrokeKind::Middle);
            let inner = Rect::from_center_size(center, Vec2::splat(r * 0.65));
            painter.rect_filled(inner, 1.0, color);
        }
        IconKind::FilePlus => {
            let rect = Rect::from_center_size(center, Vec2::new(r * 1.4, r * 1.75));
            painter.rect_stroke(rect, 2.0, stroke, egui::StrokeKind::Middle);
            painter.line_segment(
                [
                    Pos2::new(center.x - r * 0.35, center.y),
                    Pos2::new(center.x + r * 0.35, center.y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x, center.y - r * 0.35),
                    Pos2::new(center.x, center.y + r * 0.35),
                ],
                stroke,
            );
        }
        IconKind::Gauge => {
            draw_arc(
                painter,
                Pos2::new(center.x, center.y + r * 0.25),
                r * 0.95,
                std::f32::consts::PI,
                0.0,
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x, center.y + r * 0.25),
                    Pos2::new(center.x + r * 0.55, center.y - r * 0.45),
                ],
                stroke,
            );
        }
        IconKind::Radio => {
            painter.circle_filled(center, r * 0.24, color);
            painter.circle_stroke(center, r * 0.68, stroke);
        }
        IconKind::Sliders => {
            for dy in [-r * 0.45, 0.0, r * 0.45] {
                painter.line_segment(
                    [
                        Pos2::new(center.x - r * 0.85, center.y + dy),
                        Pos2::new(center.x + r * 0.85, center.y + dy),
                    ],
                    stroke,
                );
            }
            painter.circle_filled(
                Pos2::new(center.x - r * 0.25, center.y - r * 0.45),
                r * 0.22,
                color,
            );
            painter.circle_filled(Pos2::new(center.x + r * 0.3, center.y), r * 0.22, color);
            painter.circle_filled(
                Pos2::new(center.x - r * 0.1, center.y + r * 0.45),
                r * 0.22,
                color,
            );
        }
        IconKind::Book => {
            let rect = Rect::from_center_size(center, Vec2::new(r * 1.7, r * 1.4));
            painter.rect_stroke(rect, 2.0, stroke, egui::StrokeKind::Middle);
            painter.line_segment(
                [
                    Pos2::new(center.x, rect.top()),
                    Pos2::new(center.x, rect.bottom()),
                ],
                stroke,
            );
        }
        IconKind::Tag | IconKind::Info => {
            painter.circle_stroke(center, r * 0.88, stroke);
            painter.line_segment(
                [
                    Pos2::new(center.x, center.y - r * 0.1),
                    Pos2::new(center.x, center.y + r * 0.45),
                ],
                stroke,
            );
            painter.circle_filled(Pos2::new(center.x, center.y - r * 0.42), r * 0.14, color);
        }
        IconKind::ChevronUp => {
            painter.line_segment(
                [
                    Pos2::new(center.x - r * 0.65, center.y + r * 0.25),
                    Pos2::new(center.x, center.y - r * 0.4),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x + r * 0.65, center.y + r * 0.25),
                    Pos2::new(center.x, center.y - r * 0.4),
                ],
                stroke,
            );
        }
        IconKind::ChevronDown => {
            painter.line_segment(
                [
                    Pos2::new(center.x - r * 0.65, center.y - r * 0.25),
                    Pos2::new(center.x, center.y + r * 0.4),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x + r * 0.65, center.y - r * 0.25),
                    Pos2::new(center.x, center.y + r * 0.4),
                ],
                stroke,
            );
        }
        IconKind::Trash => {
            let body = Rect::from_center_size(
                Pos2::new(center.x, center.y + r * 0.22),
                Vec2::new(r * 1.15, r * 1.25),
            );
            painter.rect_stroke(body, 1.8, stroke, egui::StrokeKind::Middle);
            let lid_y = body.top() - r * 0.18;
            painter.line_segment(
                [
                    Pos2::new(center.x - r * 0.82, lid_y),
                    Pos2::new(center.x + r * 0.82, lid_y),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - r * 0.30, lid_y - r * 0.24),
                    Pos2::new(center.x + r * 0.30, lid_y - r * 0.24),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - r * 0.24, body.top() + r * 0.25),
                    Pos2::new(center.x - r * 0.24, body.bottom() - r * 0.22),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x + r * 0.24, body.top() + r * 0.25),
                    Pos2::new(center.x + r * 0.24, body.bottom() - r * 0.22),
                ],
                stroke,
            );
        }
        IconKind::Copy => {
            let front = Rect::from_center_size(
                Pos2::new(center.x + r * 0.15, center.y + r * 0.15),
                Vec2::new(r * 1.1, r * 1.3),
            );
            let back = Rect::from_center_size(
                Pos2::new(center.x - r * 0.2, center.y - r * 0.2),
                Vec2::new(r * 1.1, r * 1.3),
            );
            painter.rect_stroke(back, 1.5, stroke, egui::StrokeKind::Middle);
            painter.rect_stroke(front, 1.5, stroke, egui::StrokeKind::Middle);
        }
        IconKind::Eye => {
            painter.circle_stroke(center, r * 0.78, stroke);
            painter.circle_filled(center, r * 0.28, color);
        }
        IconKind::Users => {
            painter.circle_stroke(
                Pos2::new(center.x - r * 0.25, center.y - r * 0.28),
                r * 0.36,
                stroke,
            );
            painter.circle_stroke(
                Pos2::new(center.x + r * 0.38, center.y - r * 0.18),
                r * 0.28,
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - r * 0.78, center.y + r * 0.72),
                    Pos2::new(center.x + r * 0.28, center.y + r * 0.72),
                ],
                stroke,
            );
        }
        IconKind::ShieldCheck => {
            let rect = Rect::from_center_size(center, Vec2::new(r * 1.35, r * 1.55));
            painter.rect_stroke(rect, 3.0, stroke, egui::StrokeKind::Middle);
            painter.line_segment(
                [
                    Pos2::new(center.x - r * 0.32, center.y + r * 0.05),
                    Pos2::new(center.x - r * 0.05, center.y + r * 0.35),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(center.x - r * 0.05, center.y + r * 0.35),
                    Pos2::new(center.x + r * 0.38, center.y - r * 0.32),
                ],
                stroke,
            );
        }
        IconKind::Zap => {
            let pts = vec![
                Pos2::new(center.x + r * 0.15, center.y - r * 0.9),
                Pos2::new(center.x - r * 0.55, center.y + r * 0.05),
                Pos2::new(center.x + r * 0.05, center.y + r * 0.05),
                Pos2::new(center.x - r * 0.18, center.y + r * 0.9),
                Pos2::new(center.x + r * 0.55, center.y - r * 0.08),
                Pos2::new(center.x - r * 0.05, center.y - r * 0.08),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
    }
}

pub fn draw_arc(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    start_angle: f32,
    end_angle: f32,
    stroke: Stroke,
) {
    let steps = 28;
    let pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let a = start_angle + (end_angle - start_angle) * t;
            Pos2::new(center.x + radius * a.cos(), center.y + radius * a.sin())
        })
        .collect();
    painter.add(egui::Shape::line(pts, stroke));
}
