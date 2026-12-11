//! 系统托盘：左键切换面板，右键菜单控制显示、置顶与退出。

use crate::platform::PlatformEvent;
use anyhow::{Context, Result};
use std::sync::mpsc::Sender;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

const MENU_SHOW: &str = "deskmd.show";
const MENU_TOP: &str = "deskmd.top";
const MENU_QUIT: &str = "deskmd.quit";

/// 持有 `TrayIcon` 以保持托盘图标存在。
pub struct TrayGuard {
    _icon: TrayIcon,
}

impl TrayGuard {
    pub fn new(event_tx: Sender<PlatformEvent>) -> Result<Self> {
        let menu = Menu::new();
        let show = MenuItem::with_id(MenuId::new(MENU_SHOW), "显示 / 隐藏", true, None);
        let top = MenuItem::with_id(MenuId::new(MENU_TOP), "置顶开关", true, None);
        let quit = MenuItem::with_id(MenuId::new(MENU_QUIT), "退出", true, None);
        menu.append(&show).context("添加托盘菜单项失败")?;
        menu.append(&top).context("添加托盘菜单项失败")?;
        menu.append(&PredefinedMenuItem::separator())
            .context("添加分隔线失败")?;
        menu.append(&quit).context("添加托盘菜单项失败")?;

        let icon = make_icon()?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("DeskMD - Markdown 便签")
            .with_icon(icon)
            .build()
            .context("创建托盘图标失败")?;

        // 持有 sender 的克隆：事件泵函数由主线程调用，这里仅确保通道在函数间可用。
        let _ = event_tx;
        Ok(Self { _icon: tray })
    }
}

/// 由 egui 主线程每帧调用，把托盘事件转发为 `PlatformEvent`。
pub fn pump_events(event_tx: &Sender<PlatformEvent>) {
    while let Ok(event) = TrayIconEvent::receiver().try_recv() {
        if let TrayIconEvent::Click {
            button: tray_icon::MouseButton::Left,
            button_state: tray_icon::MouseButtonState::Up,
            ..
        } = event
        {
            let _ = event_tx.send(PlatformEvent::TogglePanel);
        }
    }
    while let Ok(event) = MenuEvent::receiver().try_recv() {
        let kind = if event.id == MenuId::new(MENU_SHOW) {
            Some(PlatformEvent::TogglePanel)
        } else if event.id == MenuId::new(MENU_TOP) {
            Some(PlatformEvent::ToggleAlwaysOnTop)
        } else if event.id == MenuId::new(MENU_QUIT) {
            Some(PlatformEvent::Quit)
        } else {
            None
        };
        if let Some(kind) = kind {
            let _ = event_tx.send(kind);
        }
    }
}

/// 生成 16x16 的蓝色方块图标，避免依赖外部图片资源。
fn make_icon() -> Result<Icon> {
    let (size, scale) = (16usize, 16u32);
    let mut rgba = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let border = x < 2 || y < 2 || x >= size - 2 || y >= size - 2;
            let (r, g, b, a) = if border {
                (32, 96, 180, 255)
            } else {
                (64, 140, 230, 255)
            };
            rgba.extend_from_slice(&[r, g, b, a]);
        }
    }
    Icon::from_rgba(rgba, scale, scale).context("生成托盘图标失败")
}
