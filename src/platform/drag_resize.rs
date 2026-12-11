//! eframe 无边框窗口的拖动与边缘缩放命令封装。
//!
//! 命中边缘后发送 `ViewportCommand::BeginResize`，锁定状态下直接跳过。

use egui::viewport::{ResizeDirection, ViewportCommand};
use egui::{Id, Rect, Sense, Ui, Vec2};

const HANDLE: f32 = 8.0;

/// 在标题条区域检测拖拽起步并发送 `StartDrag`。
pub fn drag_title_bar(ui: &Ui, rect: Rect, id: Id, locked: bool) {
    let response = ui.interact(rect, id, Sense::drag());
    if response.drag_started() && !locked {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

/// 在窗口四边与四角放置 8px 热区，命中后发送 `BeginResize`。
/// 使用 `interact` 不影响已有控件布局。
pub fn resize_handles(ui: &Ui, locked: bool) {
    if locked {
        return;
    }
    let area = ui.max_rect();
    let x0 = area.min.x;
    let y0 = area.min.y;
    let x1 = area.max.x;
    let y1 = area.max.y;
    let t = HANDLE;

    let handles: [(Rect, ResizeDirection); 8] = [
        (
            Rect::from_min_max((x0, y0).into(), (x0 + t, y0 + t).into()),
            ResizeDirection::NorthWest,
        ),
        (
            Rect::from_min_max(
                ((x0 + x1 - t) / 2.0, y0).into(),
                ((x0 + x1 + t) / 2.0, y0 + t).into(),
            ),
            ResizeDirection::North,
        ),
        (
            Rect::from_min_max((x1 - t, y0).into(), (x1, y0 + t).into()),
            ResizeDirection::NorthEast,
        ),
        (
            Rect::from_min_max(
                (x1 - t, (y0 + y1 - t) / 2.0).into(),
                (x1, (y0 + y1 + t) / 2.0).into(),
            ),
            ResizeDirection::East,
        ),
        (
            Rect::from_min_max((x1 - t, y1 - t).into(), (x1, y1).into()),
            ResizeDirection::SouthEast,
        ),
        (
            Rect::from_min_max(
                ((x0 + x1 - t) / 2.0, y1 - t).into(),
                ((x0 + x1 + t) / 2.0, y1).into(),
            ),
            ResizeDirection::South,
        ),
        (
            Rect::from_min_max((x0, y1 - t).into(), (x0 + t, y1).into()),
            ResizeDirection::SouthWest,
        ),
        (
            Rect::from_min_max(
                (x0, (y0 + y1 - t) / 2.0).into(),
                (x0 + t, (y0 + y1 + t) / 2.0).into(),
            ),
            ResizeDirection::West,
        ),
    ];

    for (index, (rect, direction)) in handles.into_iter().enumerate() {
        let response = ui.interact(rect, ui.scope_id().with(("resize", index)), Sense::drag());
        if response.drag_started() {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }
}

/// 窗口位置合法性校验：越界则回到主屏左上角，避免多显示器变化后小面板丢失。
pub fn clamp_position(pos: [f32; 2], monitor_size: Option<Vec2>) -> [f32; 2] {
    match monitor_size {
        Some(monitor) if monitor.x > 0.0 && monitor.y > 0.0 => {
            let x = pos[0].clamp(0.0, (monitor.x - 40.0).max(0.0));
            let y = pos[1].clamp(0.0, (monitor.y - 40.0).max(0.0));
            [x, y]
        }
        _ => pos,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_keeps_valid_position() {
        assert_eq!(
            clamp_position([100.0, 120.0], Some(Vec2::new(1920.0, 1080.0))),
            [100.0, 120.0]
        );
    }

    #[test]
    fn clamp_recovers_out_of_screen_position() {
        assert_eq!(
            clamp_position([-50.0, 2000.0], Some(Vec2::new(1920.0, 1080.0))),
            [0.0, 1040.0]
        );
    }

    #[test]
    fn clamp_without_monitor_info_is_noop() {
        assert_eq!(clamp_position([-50.0, 2000.0], None), [-50.0, 2000.0]);
    }
}
