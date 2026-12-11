//! 全局运行状态与笔记窗口共享状态。

use crate::config::ViewMode;
use egui::{Rect, ViewportId};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// 内容停止编辑多久后自动写盘。
pub const AUTOSAVE_DELAY: Duration = Duration::from_secs(2);
/// 几何变化后多久写入配置，避免拖动时频繁 IO。
pub const GEOMETRY_SAVE_DELAY: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveStatus {
    Saved,
    Saving,
    Dirty,
}

impl SaveStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Saved => "已保存",
            Self::Saving => "保存中",
            Self::Dirty => "有未保存更改",
        }
    }
}

/// 单个笔记大窗口的共享状态。deferred viewport 回调通过 `Arc<Mutex<_>>` 访问。
pub struct NoteWindowState {
    pub rel_path: String,
    pub content: String,
    pub saved_content: String,
    pub dirty: bool,
    pub last_edit: Option<Instant>,
    pub mode: ViewMode,
    pub viewport_id: ViewportId,
    pub save_status: SaveStatus,
    pub error: Option<String>,
    /// 由 viewport 回调采集的实际 inner rect，用于防抖保存几何。
    pub inner_rect: Option<Rect>,
    pub geometry_changed_at: Option<Instant>,
    pub save_geometry: bool,
    pub request_close: bool,
    /// Ctrl+S 触发，主线程在下一帧强制执行保存。
    pub force_save: bool,
    /// 打开时用于构造 ViewportBuilder 的初始几何，避免每帧读磁盘。
    pub initial_size: [f32; 2],
    pub initial_pos: Option<[f32; 2]>,
}

impl NoteWindowState {
    pub fn new(rel_path: String, content: String, viewport_id: ViewportId, mode: ViewMode) -> Self {
        let saved_content = content.clone();
        Self {
            initial_size: crate::config::DEFAULT_NOTE_SIZE,
            initial_pos: None,
            rel_path,
            content,
            saved_content,
            dirty: false,
            last_edit: None,
            mode,
            viewport_id,
            save_status: SaveStatus::Saved,
            error: None,
            inner_rect: None,
            geometry_changed_at: None,
            save_geometry: false,
            request_close: false,
            force_save: false,
        }
    }

    pub fn title(&self) -> &str {
        crate::vault::notes::note_title(&self.rel_path)
    }

    pub fn mark_edited(&mut self, text: String) {
        if text != self.content {
            self.content = text;
            self.dirty = self.content != self.saved_content;
            self.last_edit = Some(Instant::now());
            self.save_status = if self.dirty {
                SaveStatus::Dirty
            } else {
                SaveStatus::Saved
            };
        }
    }

    pub fn mark_saved(&mut self) {
        self.saved_content = self.content.clone();
        self.dirty = false;
        self.last_edit = None;
        self.save_status = SaveStatus::Saved;
    }
}

pub type SharedNote = Arc<Mutex<NoteWindowState>>;

/// 从 deferred viewport 回调发往主线程的事件。
#[derive(Debug)]
pub enum WindowEvent {
    Close(String),
}

/// 新建分类输入框的状态。
#[derive(Debug, Default)]
pub struct InputDialogState {
    pub value: String,
    pub error: Option<String>,
    /// 新建分类的父目录相对路径（空串＝vault 根）。
    pub parent: String,
    /// 新建分类时显示的父分类名。
    pub parent_hint: Option<String>,
}

/// Git 同步状态：由后台 git 命令回填（见 `crate::git`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GitStatus {
    Synced,
    Uncommitted,
    Pullable,
    /// 本地有未推送提交。
    Ahead,
    /// 有 git 命令正在后台执行。
    Busy,
    Failed,
    #[default]
    NotConnected,
}

impl GitStatus {
    /// 返回 (圆点/文字颜色, 文案)。颜色由调用方按 token 映射。
    pub fn label_and_color(self) -> (&'static str, &'static str) {
        match self {
            Self::Synced => ("已同步", "green"),
            Self::Uncommitted => ("有未提交", "orange"),
            Self::Pullable => ("可拉取", "orange"),
            Self::Ahead => ("待推送", "orange"),
            Self::Busy => ("同步中…", "tertiary"),
            Self::Failed => ("同步失败", "red"),
            Self::NotConnected => ("未连接 Git", "tertiary"),
        }
    }

    /// 是否可点（未连接与执行中禁用）。
    pub fn is_actionable(self) -> bool {
        !matches!(self, Self::NotConnected | Self::Busy)
    }
}

/// 删除确认目标：分类或笔记，携带相对路径。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeleteTarget {
    Category(String),
    Note(String),
}

impl DeleteTarget {
    pub fn path(&self) -> &str {
        match self {
            Self::Category(p) | Self::Note(p) => p,
        }
    }
}

/// 设置弹窗的编辑态（v0.1 Git 字段仅持久化与展示，不执行真实同步）。
#[derive(Debug, Clone, Default)]
pub struct SettingsDraft {
    pub vault_path: String,
    /// 始终置顶（对应 panel.always_on_top）
    pub always_on_top: bool,
    /// 锁定面板位置（对应 panel.locked）
    pub locked: bool,
    pub git_repo: String,
    pub git_remote: String,
    pub git_branch: String,
    pub auto_push: bool,
    pub auto_pull: bool,
    pub error: Option<String>,
}
