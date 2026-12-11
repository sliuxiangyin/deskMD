//! 配置加载与持久化。
//!
//! 所有状态写入单个 JSON 文件（Windows 下为 `%APPDATA%\\DeskMD\\config.json`）。
//! 解析失败时备份旧文件为 `config.json.bak` 并回退到默认配置，避免配置损坏导致程序无法启动。

use anyhow::{Context, Result};
use directories::BaseDirs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const DEFAULT_PANEL_SIZE: [f32; 2] = [224.0, 500.0];
/// 面板最小宽度：左右各 8px 内边距 + 足够放下底部 Git 栏，低于此值内容会被挤压。
pub const PANEL_MIN_WIDTH: f32 = 224.0;
pub const PANEL_MIN_HEIGHT: f32 = 240.0;
pub const DEFAULT_NOTE_SIZE: [f32; 2] = [800.0, 600.0];
pub const MAX_NOTE_WINDOWS: usize = 200;

/// 大窗口的三种视图模式，对应配置文件中的 `edit` / `split` / `preview`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ViewMode {
    #[default]
    Edit,
    Split,
    Preview,
}

impl ViewMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Edit => "编辑",
            Self::Split => "分栏",
            Self::Preview => "预览",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelConfig {
    /// 物理像素坐标；`None` 表示交给系统决定初始位置。
    pub pos: Option<[f32; 2]>,
    pub size: [f32; 2],
    pub always_on_top: bool,
    pub locked: bool,
    pub visible: bool,
}

impl Default for PanelConfig {
    fn default() -> Self {
        Self {
            pos: None,
            size: DEFAULT_PANEL_SIZE,
            always_on_top: true,
            locked: false,
            visible: true,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TreeConfig {
    /// 已展开文件夹的相对路径（`/` 归一化）；根为 `""`。
    pub expanded: Vec<String>,
    /// 当前选中分类的相对路径；根为 `""`。
    pub selected: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NoteWindowConfig {
    pub pos: Option<[f32; 2]>,
    pub size: [f32; 2],
    pub mode: ViewMode,
    /// 最近一次打开的顺序号，用于超出上限时的 LRU 淘汰。
    pub last_opened: u64,
}

impl Default for NoteWindowConfig {
    fn default() -> Self {
        Self {
            pos: None,
            size: DEFAULT_NOTE_SIZE,
            mode: ViewMode::Edit,
            last_opened: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GitConfig {
    /// 仓库工作区路径；空表示直接用笔记库目录。
    pub repo: PathBuf,
    /// 远端名，默认 `origin`。
    pub remote: String,
    /// 分支名，默认 `main`。
    pub branch: String,
    /// 保存笔记后自动 add+commit+push。
    pub auto_push: bool,
    /// 启动时自动 pull。
    pub auto_pull: bool,
}

impl Default for GitConfig {
    fn default() -> Self {
        Self {
            repo: PathBuf::new(),
            remote: "origin".to_owned(),
            branch: "main".to_owned(),
            auto_push: false,
            auto_pull: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub vault_path: PathBuf,
    pub panel: PanelConfig,
    pub tree: TreeConfig,
    pub git: GitConfig,
    /// key 为相对 vault 的笔记路径（`/` 归一化）。
    pub note_windows: BTreeMap<String, NoteWindowConfig>,
    /// 热键字符串，v0.1 固定 Ctrl+Alt+N；保留字段供 M2 可配置热键。
    #[allow(dead_code)]
    pub hotkey: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            vault_path: PathBuf::new(),
            panel: PanelConfig::default(),
            tree: TreeConfig::default(),
            git: GitConfig::default(),
            note_windows: BTreeMap::new(),
            hotkey: "Ctrl+Alt+N".to_owned(),
        }
    }
}

impl Config {
    /// 默认配置文件路径。无法定位 AppData 时返回错误，由调用方回退到默认配置。
    pub fn path() -> Result<PathBuf> {
        let dirs = BaseDirs::new().context("无法定位用户目录（AppData）")?;
        Ok(dirs.config_dir().join("DeskMD").join("config.json"))
    }

    /// 从磁盘加载；文件缺失、损坏或字段缺失均安全回退。
    pub fn load() -> Self {
        match Self::path() {
            Ok(path) => Self::load_from(&path),
            Err(err) => {
                tracing::warn!(%err, "无法定位配置文件，使用默认配置");
                Self::default()
            }
        }
    }

    pub fn load_from(path: &Path) -> Self {
        let raw = match fs::read_to_string(path) {
            Ok(raw) => raw,
            Err(_) => return Self::default(),
        };
        match serde_json::from_str::<Self>(&raw) {
            Ok(mut config) => {
                config.clamp_panel_size();
                config
            }
            Err(err) => {
                tracing::error!(%err, path = %path.display(), "配置解析失败，备份后使用默认配置");
                let backup = path.with_extension("json.bak");
                if let Err(backup_err) = fs::copy(path, &backup) {
                    tracing::error!(%backup_err, "备份损坏配置失败");
                }
                Self::default()
            }
        }
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path()?;
        self.save_to(&path)
    }

    /// 旧版本配置里存的可能是 200px 窄面板；加载时抬到最小宽度，避免内容被挤压。
    fn clamp_panel_size(&mut self) {
        self.panel.size[0] = self.panel.size[0].max(PANEL_MIN_WIDTH);
        self.panel.size[1] = self.panel.size[1].max(PANEL_MIN_HEIGHT);
    }

    /// 先写临时文件再替换，避免写入中断产生半截 JSON。
    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("创建配置目录失败: {}", parent.display()))?;
        }
        let tmp = path.with_extension("json.tmp");
        let json = serde_json::to_string_pretty(self).context("序列化配置失败")?;
        fs::write(&tmp, json).with_context(|| format!("写入临时配置失败: {}", tmp.display()))?;
        if fs::rename(&tmp, path).is_err() {
            // 某些 Windows 文件系统不允许 rename 覆盖已存在文件。
            fs::remove_file(path).with_context(|| format!("删除旧配置失败: {}", path.display()))?;
            fs::rename(&tmp, path).with_context(|| format!("替换配置失败: {}", path.display()))?;
        }
        Ok(())
    }

    /// 记录一次笔记窗口打开，并按上限执行 LRU 淘汰。
    pub fn touch_note_window(&mut self, rel: &str) -> u64 {
        let seq = self
            .note_windows
            .values()
            .map(|v| v.last_opened)
            .max()
            .unwrap_or(0)
            + 1;
        if let Some(entry) = self.note_windows.get_mut(rel) {
            entry.last_opened = seq;
        } else {
            self.note_windows.insert(
                rel.to_owned(),
                NoteWindowConfig {
                    last_opened: seq,
                    ..Default::default()
                },
            );
        }
        while self.note_windows.len() > MAX_NOTE_WINDOWS {
            let oldest = self
                .note_windows
                .iter()
                .min_by_key(|(_, config)| config.last_opened)
                .map(|(key, _)| key.clone());
            match oldest {
                Some(key) => {
                    self.note_windows.remove(&key);
                }
                None => break,
            }
        }
        seq
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_matches_design() {
        let config = Config::default();
        assert_eq!(config.panel.size, DEFAULT_PANEL_SIZE);
        assert!(config.panel.always_on_top);
        assert!(!config.panel.locked);
        assert!(config.panel.visible);
        assert_eq!(config.hotkey, "Ctrl+Alt+N");
        assert!(config.vault_path.as_os_str().is_empty());
    }

    #[test]
    fn roundtrip_preserves_all_fields() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let mut config = Config {
            vault_path: PathBuf::from(r"C:\Users\me\Notes"),
            ..Config::default()
        };
        config.panel.pos = Some([100.0, 100.0]);
        config.panel.locked = true;
        config.tree.expanded = vec!["工作".into(), "学习/Rust".into()];
        config.tree.selected = "学习".into();
        config.note_windows.insert(
            "学习/Rust/所有权.md".into(),
            NoteWindowConfig {
                pos: Some([300.0, 200.0]),
                size: [900.0, 700.0],
                mode: ViewMode::Preview,
                last_opened: 7,
            },
        );

        config.save_to(&path).unwrap();
        let loaded = Config::load_from(&path);
        assert_eq!(loaded, config);
    }

    #[test]
    fn missing_fields_use_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(&path, r#"{"vault_path":"D:\\notes"}"#).unwrap();
        let loaded = Config::load_from(&path);
        assert_eq!(loaded.vault_path, PathBuf::from(r"D:\notes"));
        assert_eq!(loaded.panel.size, DEFAULT_PANEL_SIZE);
        assert_eq!(loaded.hotkey, "Ctrl+Alt+N");
    }

    #[test]
    fn corrupted_config_is_backed_up_and_defaulted() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(&path, "{ this is not json").unwrap();
        let loaded = Config::load_from(&path);
        assert_eq!(loaded, Config::default());
        assert!(path.with_extension("json.bak").exists());
    }

    #[test]
    fn lru_evicts_oldest_window() {
        let mut config = Config::default();
        for i in 0..MAX_NOTE_WINDOWS {
            config.touch_note_window(&format!("note-{i}.md"));
        }
        assert_eq!(config.note_windows.len(), MAX_NOTE_WINDOWS);
        config.touch_note_window("new.md");
        assert_eq!(config.note_windows.len(), MAX_NOTE_WINDOWS);
        assert!(!config.note_windows.contains_key("note-0.md"));
        assert!(config.note_windows.contains_key("new.md"));
        assert!(config
            .note_windows
            .contains_key(&format!("note-{}.md", MAX_NOTE_WINDOWS - 1)));
    }
}
