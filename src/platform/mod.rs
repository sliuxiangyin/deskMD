//! 平台集成：托盘、全局热键、无边框窗口拖动与缩放。
//!
//! 托盘与热键在各自线程产生事件，统一经 `mpsc` 通道转发到 egui 主线程处理，
//! 避免跨线程直接操作 egui 状态。

pub mod drag_resize;
pub mod hotkey;
pub mod tray;

use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
use std::sync::mpsc::Sender;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformEvent {
    /// 托盘左键或全局热键：显示并聚焦小面板。
    ShowPanel,
    /// 托盘右键菜单：切换小面板显示/隐藏。
    TogglePanel,
    /// 托盘右键菜单：切换置顶。
    ToggleAlwaysOnTop,
    /// 托盘右键菜单：保存并退出。
    Quit,
}

/// 每帧由 egui 主线程调用，把托盘与热键事件泵入事件通道。
/// 托盘与热键的事件循环由各自 crate 内部线程维护，这里只做非阻塞轮询。
pub fn pump_all(event_tx: &Sender<PlatformEvent>) {
    tray::pump_events(event_tx);
    while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
        if event.state == HotKeyState::Pressed {
            let _ = event_tx.send(PlatformEvent::ShowPanel);
        }
    }
}
