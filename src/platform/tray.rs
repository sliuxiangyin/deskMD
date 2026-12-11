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

/// 托盘图标：复用应用图标的 32×32 PNG，保证托盘 / 窗口 / exe 三处是同一张图。
fn make_icon() -> Result<Icon> {
    let bytes = include_bytes!("../../assets/icon/deskmd-32.png");
    let decoded = image::load_from_memory(bytes).context("解码内嵌托盘图标失败")?;
    let rgba = decoded.to_rgba8();
    let (width, height) = (rgba.width(), rgba.height());
    Icon::from_rgba(rgba.into_raw(), width, height).context("生成托盘图标失败")
}
