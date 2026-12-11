//! 全局热键：默认 `Ctrl+Alt+N` 唤出小面板。

use anyhow::{Context, Result};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::GlobalHotKeyManager;

/// 持有 manager 以保持热键注册；Drop 时自动注销。
pub struct HotKeyGuard {
    _manager: GlobalHotKeyManager,
    hotkey: HotKey,
}

impl HotKeyGuard {
    pub fn register_default() -> Result<Self> {
        let manager = GlobalHotKeyManager::new().context("初始化全局热键失败")?;
        let hotkey = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyN);
        manager.register(hotkey).context("注册 Ctrl+Alt+N 失败")?;
        Ok(Self {
            _manager: manager,
            hotkey,
        })
    }

    /// 热键 id，供 M2 支持多热键区分事件时使用；v0.1 固定单热键。
    #[allow(dead_code)]
    pub fn id(&self) -> u32 {
        self.hotkey.id()
    }
}
