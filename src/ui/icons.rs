//! 线性图标：按 `ui_icons.svg`（16×16 viewBox，stroke 1.5，round 线帽）用 egui 绘图原语自绘。
//!
//! 不引入 SVG 资源管线 / 自定义字体图标；每个图标直接映射到 PathShape、line_segment、
//! circle_stroke 等 egui 原语，落在给定矩形内。颜色为单色（currentColor 由调用方传入）。

use egui::epaint::PathStroke;
use egui::{pos2, Color32, Pos2, Rect, Shape, Stroke, Ui, Vec2};

/// 图标绘制目标矩形按 viewBox 16×16 等比缩放；线宽同比例缩放，最少 1px。
struct Canvas<'a> {
    ui: &'a Ui,
    rect: Rect,
    scale: f32,
    width: f32,
    color: Color32,
}

impl<'a> Canvas<'a> {
    fn new(ui: &'a Ui, rect: Rect, color: Color32) -> Self {
        let scale = rect.width().min(rect.height()) / 16.0;
        Self {
            ui,
            rect,
            scale,
            width: (1.5 * scale).max(1.0),
            color,
        }
    }

    /// viewBox 坐标 -> 屏幕坐标（矩形内等比居中）。
    fn pt(&self, x: f32, y: f32) -> Pos2 {
        pos2(
            self.rect.min.x + x * self.scale,
            self.rect.min.y + y * self.scale,
        )
    }

    /// 折线（open path）；closed 时首尾相连。
    fn path(&self, points: &[(f32, f32)], closed: bool) {
        let mut pts: Vec<Pos2> = points.iter().map(|&(x, y)| self.pt(x, y)).collect();
        if closed {
            pts.push(pts[0]);
        }
        self.ui
            .painter()
            .add(Shape::line(pts, PathStroke::new(self.width, self.color)));
    }

    /// 单线。两端画半径 = 线宽/2 的圆点，模拟 round 线帽。
    fn line(&self, a: (f32, f32), b: (f32, f32)) {
        let pa = self.pt(a.0, a.1);
        let pb = self.pt(b.0, b.1);
        self.ui
            .painter()
            .line_segment([pa, pb], Stroke::new(self.width, self.color));
        let r = self.width / 2.0;
        self.ui.painter().circle_filled(pa, r, self.color);
        self.ui.painter().circle_filled(pb, r, self.color);
    }

    /// 圆环（stroke 圆）。
    fn circle(&self, cx: f32, cy: f32, r: f32) {
        self.ui.painter().add(Shape::circle_stroke(
            self.pt(cx, cy),
            r * self.scale,
            Stroke::new(self.width, self.color),
        ));
    }

    /// 圆角矩形轮廓。
    fn round_rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let rect = Rect::from_min_size(self.pt(x, y), Vec2::new(w * self.scale, h * self.scale));
        self.ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same((r * self.scale).round().max(1.0) as u8),
            Stroke::new(self.width, self.color),
            egui::StrokeKind::Middle,
        );
    }
}

/// 图标种类，一一对应 `ui_icons.svg` 的 `<g id="i-*">`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Pin,
    Lock,
    Minimize,
    Search,
    ChevronRight,
    ChevronDown,
    Note,
    Folder,
    Gear,
    Trash,
    Download,
    Upload,
    Refresh,
    Branch,
    Close,
    Check,
    FolderOpen,
}

/// 在给定矩形内绘制线性图标。
pub fn paint(ui: &Ui, icon: Icon, rect: Rect, color: Color32) {
    let c = Canvas::new(ui, rect, color);
    match icon {
        Icon::Pin => {
            // M8.5 1.5h4l-1.8 4 2.3 2.5H5l2.3-2.5z + M8 8v5
            c.path(
                &[
                    (8.5, 1.5),
                    (12.5, 1.5),
                    (10.7, 5.5),
                    (13.0, 8.0),
                    (5.0, 8.0),
                    (7.3, 5.5),
                ],
                true,
            );
            c.line((8.0, 8.0), (8.0, 13.0));
        }
        Icon::Lock => {
            // rect x3.5 y7 w9 h6 rx1.2 + M5.5 7V5a2.5 2.5 0 0 1 5 0v2
            c.round_rect(3.5, 7.0, 9.0, 6.0, 1.2);
            c.path(
                &[
                    (5.5, 7.0),
                    (5.5, 5.0),
                    (6.2, 3.6),
                    (8.0, 2.6),
                    (9.8, 3.6),
                    (10.5, 5.0),
                    (10.5, 7.0),
                ],
                false,
            );
        }
        Icon::Minimize => c.line((4.0, 8.0), (12.0, 8.0)),
        Icon::Search => {
            c.circle(7.0, 7.0, 3.5);
            c.line((9.5, 9.5), (13.0, 13.0));
        }
        Icon::ChevronRight => c.path(&[(6.0, 4.0), (10.0, 8.0), (6.0, 12.0)], false),
        Icon::ChevronDown => c.path(&[(4.0, 6.0), (8.0, 10.0), (12.0, 6.0)], false),
        Icon::Note => {
            // M4 2h5.5L13 5.5V14H4z + M9.5 2v3.5H13 + M6.5 9h3M6.5 11.5h3
            c.path(
                &[
                    (4.0, 2.0),
                    (9.5, 2.0),
                    (13.0, 5.5),
                    (13.0, 14.0),
                    (4.0, 14.0),
                ],
                true,
            );
            c.path(&[(9.5, 2.0), (9.5, 5.5), (13.0, 5.5)], false);
            c.line((6.5, 9.0), (9.5, 9.0));
            c.line((6.5, 11.5), (9.5, 11.5));
        }
        Icon::Folder => {
            // M2 4.5h4l1.5 2h6.5V12H2z
            c.path(
                &[
                    (2.0, 4.5),
                    (6.0, 4.5),
                    (7.5, 6.5),
                    (14.0, 6.5),
                    (14.0, 12.0),
                    (2.0, 12.0),
                ],
                true,
            );
        }
        Icon::Gear => {
            // circle 8 8 r2.2 + 八根辐条
            c.circle(8.0, 8.0, 2.2);
            c.line((8.0, 1.8), (8.0, 3.6));
            c.line((8.0, 12.4), (8.0, 14.2));
            c.line((1.8, 8.0), (3.6, 8.0));
            c.line((12.4, 8.0), (14.2, 8.0));
            c.line((3.6, 3.6), (4.9, 4.9));
            c.line((11.1, 11.1), (12.4, 12.4));
            c.line((12.4, 3.6), (11.1, 4.9));
            c.line((4.9, 11.1), (3.6, 12.4));
        }
        Icon::Trash => {
            // M4 5h8M6 5V3.5h4V5M5 5l.5 7h5L11 5M7.5 8v3M9.5 8v3
            c.line((4.0, 5.0), (12.0, 5.0));
            c.path(&[(6.0, 5.0), (6.0, 3.5), (10.0, 3.5), (10.0, 5.0)], false);
            c.path(&[(5.0, 5.0), (5.5, 12.0), (10.5, 12.0), (11.0, 5.0)], false);
            c.line((7.5, 8.0), (7.5, 11.0));
            c.line((9.5, 8.0), (9.5, 11.0));
        }
        Icon::Download => {
            // M8 3v7M5 7.5l3 3 3-3M3.5 13.5h9
            c.line((8.0, 3.0), (8.0, 10.0));
            c.path(&[(5.0, 7.5), (8.0, 10.5), (11.0, 7.5)], false);
            c.line((3.5, 13.5), (12.5, 13.5));
        }
        Icon::Upload => {
            // M8 12V5M5 7.5l3-3 3 3M3.5 3.5h9
            c.line((8.0, 12.0), (8.0, 5.0));
            c.path(&[(5.0, 7.5), (8.0, 4.5), (11.0, 7.5)], false);
            c.line((3.5, 3.5), (12.5, 3.5));
        }
        Icon::Refresh => {
            // M13 8a5 5 0 1 1-1.5-3.5M13 2v3h-3 —— 圆弧用折线近似
            let arc: Vec<(f32, f32)> = (0..=12)
                .map(|i| {
                    let t = std::f32::consts::PI * (0.15 + 1.7 * i as f32 / 12.0);
                    (8.0 + 5.0 * t.cos(), 8.0 - 5.0 * t.sin())
                })
                .collect();
            c.path(&arc, false);
            c.path(&[(13.0, 2.0), (13.0, 5.0), (10.0, 5.0)], false);
        }
        Icon::Branch => {
            // 三个圆 + M5 5.5v5M10 7.5 6.5 5.5
            c.circle(5.0, 4.0, 1.5);
            c.circle(5.0, 12.0, 1.5);
            c.circle(11.0, 8.0, 1.5);
            c.line((5.0, 5.5), (5.0, 10.5));
            c.line((10.0, 7.5), (6.5, 5.5));
        }
        Icon::Close => {
            c.line((4.0, 4.0), (12.0, 12.0));
            c.line((12.0, 4.0), (4.0, 12.0));
        }
        Icon::Check => c.path(&[(3.0, 8.5), (6.5, 12.0), (13.0, 5.0)], false),
        Icon::FolderOpen => {
            // M2 4.5h4l1.5 2H13l-1.5 5.5H3.5z + M2 12h11.5
            c.path(
                &[
                    (2.0, 4.5),
                    (6.0, 4.5),
                    (7.5, 6.5),
                    (13.0, 6.5),
                    (11.5, 12.0),
                    (3.5, 12.0),
                ],
                true,
            );
            c.line((2.0, 12.0), (13.5, 12.0));
        }
    }
}

/// 以中心点绘制指定边长的图标。
pub fn paint_centered(ui: &Ui, icon: Icon, center: Pos2, size: f32, color: Color32) {
    let half = size / 2.0;
    let rect = Rect::from_min_size(pos2(center.x - half, center.y - half), Vec2::splat(size));
    paint(ui, icon, rect, color);
}
