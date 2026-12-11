//! 应用状态机：实现 eframe::App，协调配置、vault、UI 与平台事件。

use crate::config::{Config, ViewMode};
use crate::git::{self, GitOp, GitOutcome};
use crate::platform::PlatformEvent;
use crate::search::TitleIndex;
use crate::state::{
    DeleteTarget, GitStatus, InputDialogState, SettingsDraft, SharedNote, WindowEvent,
    AUTOSAVE_DELAY, GEOMETRY_SAVE_DELAY,
};
use crate::ui::note_window;
use crate::ui::panel::{self, PanelAction, PanelView};
use crate::vault::notes::{self, NoteEntry};
use crate::vault::tree::{self, CategoryNode};
use crate::vault::Vault;
use egui::viewport::{ViewportCommand, WindowLevel};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Instant;

/// 应用初始化参数，集中传递以避免过长的构造函数签名。
pub struct AppInit {
    pub config: Config,
    pub vault: Vault,
    pub tree: CategoryNode,
    pub title_index: TitleIndex,
    pub platform_rx: Receiver<PlatformEvent>,
    pub platform_tx: Sender<PlatformEvent>,
    pub window_rx: Receiver<WindowEvent>,
    pub window_tx: Sender<WindowEvent>,
    pub git_rx: Receiver<crate::git::GitOutcome>,
    pub git_tx: Sender<crate::git::GitOutcome>,
}

pub struct DeskMDApp {
    pub config: Config,
    pub vault: Vault,
    pub tree: CategoryNode,
    pub title_index: TitleIndex,
    pub search_query: String,
    pub open_windows: HashMap<String, SharedNote>,
    pub pending_new_category: Option<InputDialogState>,
    pub pending_delete: Option<DeleteTarget>,
    pub settings_open: bool,
    pub settings_draft: Option<SettingsDraft>,
    pub git_status: GitStatus,
    /// 当前分支名（由 git 回填，未知时显示配置里的分支）。
    pub git_branch: String,
    /// 是否已有 git 命令在后台跑（避免并发执行）。
    pub git_busy: bool,
    /// 启动后是否已做过一次状态探测。
    pub git_checked: bool,
    /// 自动推送的节流时间点，避免每次自动保存都 commit+push。
    pub last_auto_push: Option<Instant>,
    /// 启动时自动拉取的待执行标记（等首次状态探测结束）。
    pub git_auto_pull_pending: bool,
    pub status: String,
    pub platform_rx: Receiver<PlatformEvent>,
    pub platform_tx: Sender<PlatformEvent>,
    pub window_rx: Receiver<WindowEvent>,
    pub window_tx: Sender<WindowEvent>,
    pub git_rx: Receiver<crate::git::GitOutcome>,
    pub git_tx: Sender<crate::git::GitOutcome>,
    pub last_config_save: Option<Instant>,
    pub last_geometry_save: Instant,
    pub quit_requested: bool,
    pub panel_visible: bool,
    pub position_checked: bool,
    /// 当前聚焦的笔记 rel_path，用于面板列表选中态高亮。
    pub active_note: Option<String>,
    /// 面板行的右键菜单（打开位置 + 目标行）。
    pub ctx_menu: Option<panel::CtxMenuState>,
}

impl DeskMDApp {
    pub fn new(init: AppInit) -> Self {
        let panel_visible = init.config.panel.visible;
        let git_branch = init.config.git.branch.clone();
        Self {
            config: init.config,
            vault: init.vault,
            tree: init.tree,
            title_index: init.title_index,
            search_query: String::new(),
            open_windows: HashMap::new(),
            pending_new_category: None,
            pending_delete: None,
            settings_open: false,
            settings_draft: None,
            git_status: GitStatus::NotConnected,
            git_branch,
            git_busy: false,
            git_checked: false,
            last_auto_push: None,
            git_auto_pull_pending: false,
            status: String::new(),
            platform_rx: init.platform_rx,
            platform_tx: init.platform_tx,
            window_rx: init.window_rx,
            window_tx: init.window_tx,
            git_rx: init.git_rx,
            git_tx: init.git_tx,
            last_config_save: None,
            last_geometry_save: Instant::now(),
            quit_requested: false,
            panel_visible,
            position_checked: false,
            active_note: None,
            ctx_menu: None,
        }
    }

    fn refresh_tree(&mut self) {
        match tree::scan_tree(&self.vault) {
            Ok(tree) => self.tree = tree,
            Err(error) => self.set_status(format!("扫描分类失败: {error}")),
        }
    }

    fn refresh_index(&mut self) {
        match notes::scan_all_notes(&self.vault) {
            Ok(notes) => self.title_index.replace_all(notes),
            Err(error) => self.set_status(format!("扫描笔记失败: {error}")),
        }
    }

    fn set_status(&mut self, text: impl Into<String>) {
        self.status = text.into();
        tracing::info!(status = %self.status, "状态更新");
    }

    /// 实际使用的仓库工作区路径（配置为空时回落到笔记库目录）。
    fn git_repo(&self) -> std::path::PathBuf {
        git::repo_path(&self.config.git.repo, &self.config.vault_path)
    }

    /// 在后台线程执行一个 git 操作；同一时刻只允许一个。
    fn spawn_git(&mut self, ctx: &egui::Context, op: GitOp) {
        if self.git_busy {
            self.set_status("Git 操作进行中，请稍候");
            return;
        }
        let repo = self.git_repo();
        let remote = self.config.git.remote.clone();
        let branch = self.config.git.branch.clone();

        if op != GitOp::Refresh && !git::is_repo(&repo) {
            self.git_status = GitStatus::NotConnected;
            self.git_branch = branch;
            self.set_status(format!(
                "{} 不是 Git 仓库，请在设置里指定仓库路径或先 git init",
                repo.display()
            ));
            return;
        }

        self.git_busy = true;
        self.git_status = GitStatus::Busy;
        let tx = self.git_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let outcome = git::run(&repo, &remote, &branch, op);
            // 接收端已销毁说明程序在退出，忽略发送失败。
            let _ = tx.send(outcome);
            ctx.request_repaint();
        });
    }

    fn handle_git_outcome(&mut self, outcome: GitOutcome) {
        let pulled = matches!(outcome.op, Some(GitOp::Pull) | Some(GitOp::Sync))
            && !matches!(
                outcome.status,
                GitStatus::Failed | GitStatus::NotConnected
            );
        self.git_busy = false;
        self.git_status = outcome.status;
        if !outcome.branch.is_empty() {
            self.git_branch = outcome.branch;
        }
        if !outcome.message.is_empty() {
            self.set_status(outcome.message);
        }
        // 拉取可能带进新笔记，重新扫树与索引，否则侧栏看不到。
        if pulled {
            self.refresh_tree();
            self.refresh_index();
        }
    }

    fn visible_notes(&self) -> Vec<NoteEntry> {
        // 空查询返回全库笔记：统一树需要按目录分组渲染全部笔记。
        self.title_index
            .search(&self.search_query)
            .into_iter()
            .cloned()
            .collect()
    }

    /// 展开/收起某个分类（统一树的就地展开状态）。
    fn toggle_expanded(&mut self, rel: &str) {
        if let Some(pos) = self
            .config
            .tree
            .expanded
            .iter()
            .position(|item| item == rel)
        {
            self.config.tree.expanded.remove(pos);
        } else {
            self.config.tree.expanded.push(rel.to_owned());
        }
    }

    fn open_note(&mut self, rel: &str) {
        if self.open_windows.contains_key(rel) {
            let id = note_window::viewport_id(rel);
            self.window_tx_dummy();
            let ctx = egui::Context::default();
            let _ = (id, ctx);
            return;
        }
        let content = match notes::read_note(&self.vault, rel) {
            Ok(content) => content,
            Err(error) => {
                self.set_status(format!("打开笔记失败: {error}"));
                return;
            }
        };
        let (mode, initial_size, initial_pos) = self.config.note_windows.get(rel).map_or(
            (ViewMode::Edit, crate::config::DEFAULT_NOTE_SIZE, None),
            |saved| (saved.mode, saved.size, saved.pos),
        );
        let mut note_state = crate::state::NoteWindowState::new(
            rel.to_owned(),
            content,
            note_window::viewport_id(rel),
            mode,
        );
        note_state.initial_size = initial_size;
        note_state.initial_pos = initial_pos;
        let shared = std::sync::Arc::new(std::sync::Mutex::new(note_state));
        self.config.touch_note_window(rel);
        self.open_windows.insert(rel.to_owned(), shared);
        self.active_note = Some(rel.to_owned());
        self.set_status(format!("已打开 {}", rel));
    }

    /// 聚焦已打开的窗口。实际命令在 update 中通过 ctx 发出，这里仅占位以说明意图。
    fn window_tx_dummy(&self) {}

    fn focus_note(&self, ctx: &egui::Context, rel: &str) {
        if self.open_windows.contains_key(rel) {
            ctx.send_viewport_cmd_to(note_window::viewport_id(rel), ViewportCommand::Focus);
        }
    }

    fn handle_panel_action(&mut self, ctx: &egui::Context, action: PanelAction) {
        match action {
            PanelAction::ToggleAlwaysOnTop => {
                let on_top = !self.config.panel.always_on_top;
                self.config.panel.always_on_top = on_top;
                ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if on_top {
                    WindowLevel::AlwaysOnTop
                } else {
                    WindowLevel::Normal
                }));
            }
            PanelAction::ToggleLocked => {
                let locked = !self.config.panel.locked;
                self.config.panel.locked = locked;
                ctx.send_viewport_cmd(ViewportCommand::Resizable(!locked));
            }
            PanelAction::Minimize => {
                self.panel_visible = false;
                self.config.panel.visible = false;
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            }
            PanelAction::OpenNote(rel) => {
                if self.open_windows.contains_key(&rel) {
                    self.focus_note(ctx, &rel);
                } else {
                    self.open_note(&rel);
                }
            }
            PanelAction::NewNoteIn(dir) => {
                match notes::create_note(&self.vault, &dir) {
                    Ok(note) => {
                        // 新建后展开所在目录，否则新笔记会藏在折叠的目录里。
                        if !dir.is_empty() && !self.config.tree.expanded.contains(&dir) {
                            self.config.tree.expanded.push(dir.clone());
                        }
                        self.refresh_index();
                        self.open_note(&note.rel_path);
                    }
                    Err(error) => self.set_status(format!("新建笔记失败: {error}")),
                }
            }
            PanelAction::NewCategoryIn(parent) => {
                self.pending_new_category = Some(InputDialogState {
                    parent: parent.clone(),
                    parent_hint: Some(if parent.is_empty() {
                        "vault 根目录".to_owned()
                    } else {
                        parent
                    }),
                    ..Default::default()
                });
            }
            PanelAction::CreateCategory { parent, name } => {
                match tree::create_category(&self.vault, &parent, &name) {
                    Ok(rel) => {
                        self.config.tree.selected = rel.clone();
                        if !self.config.tree.expanded.contains(&parent) {
                            self.config.tree.expanded.push(parent);
                        }
                        self.pending_new_category = None;
                        self.refresh_tree();
                        self.set_status(format!("已创建文件夹 {}", rel));
                    }
                    Err(error) => {
                        if let Some(dialog) = self.pending_new_category.as_mut() {
                            dialog.error = Some(error.to_string());
                        } else {
                            self.set_status(format!("新建文件夹失败: {error}"));
                        }
                    }
                }
            }
            PanelAction::OpenCategory(rel) => {
                // 统一树：点目录行＝选中 + 就地展开/收起。
                self.config.tree.selected = rel.clone();
                self.search_query.clear();
                self.toggle_expanded(&rel);
            }
            PanelAction::ToggleExpanded(rel) => {
                self.toggle_expanded(&rel);
            }
            PanelAction::DeleteCategory(rel) => {
                self.pending_delete = Some(DeleteTarget::Category(rel));
            }
            PanelAction::DeleteNote(rel) => {
                self.pending_delete = Some(DeleteTarget::Note(rel));
            }
            PanelAction::OpenSettings => {
                // 仓库路径为空时回填笔记库目录，方便直接选。
                let repo = git::repo_path(&self.config.git.repo, &self.config.vault_path)
                    .to_string_lossy()
                    .into_owned();
                let draft = SettingsDraft {
                    vault_path: self.config.vault_path.to_string_lossy().into_owned(),
                    git_repo: repo,
                    git_remote: self.config.git.remote.clone(),
                    git_branch: self.config.git.branch.clone(),
                    auto_push: self.config.git.auto_push,
                    auto_pull: self.config.git.auto_pull,
                    always_on_top: self.config.panel.always_on_top,
                    locked: self.config.panel.locked,
                    error: None,
                };
                self.settings_draft = Some(draft);
                self.settings_open = true;
            }
            PanelAction::GitPull => self.spawn_git(ctx, GitOp::Pull),
            PanelAction::GitPush => self.spawn_git(ctx, GitOp::Push),
            PanelAction::GitSync => self.spawn_git(ctx, GitOp::Sync),
        }
    }

    /// 处理弹窗结果（设置 / 删除确认）。
    fn handle_dialog_action(
        &mut self,
        ctx: &egui::Context,
        action: crate::ui::dialogs::DialogAction,
    ) {
        use crate::ui::dialogs::DialogAction;
        match action {
            DialogAction::CloseSettings => {
                self.settings_open = false;
                self.settings_draft = None;
            }
            DialogAction::ApplySettings(draft) => {
                // 通用设置：置顶与锁定即时生效。
                self.config.panel.always_on_top = draft.always_on_top;
                self.config.panel.locked = draft.locked;
                ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if draft.always_on_top {
                    WindowLevel::AlwaysOnTop
                } else {
                    WindowLevel::Normal
                }));
                ctx.send_viewport_cmd(ViewportCommand::Resizable(!draft.locked));
                // vault 路径变更：校验目录有效后更新并重新扫描。
                let new_vault = std::path::PathBuf::from(&draft.vault_path);
                if !draft.vault_path.trim().is_empty() && new_vault.is_dir() {
                    if new_vault != self.config.vault_path {
                        self.config.vault_path = new_vault.clone();
                        self.vault = Vault::new(new_vault);
                        self.refresh_tree();
                        self.refresh_index();
                    }
                } else if !draft.vault_path.trim().is_empty() {
                    self.set_status("笔记库文件夹不存在，已保留原路径");
                }
                // Git 配置：仓库路径 / 远端 / 分支 / 自动行为，保存后立即重新探测。
                let repo = std::path::PathBuf::from(draft.git_repo.trim());
                self.config.git.repo = if repo.is_dir() {
                    repo
                } else {
                    if !draft.git_repo.trim().is_empty() {
                        self.set_status("Git 仓库路径不存在，已保留原设置");
                    }
                    self.config.git.repo.clone()
                };
                self.config.git.remote = if draft.git_remote.trim().is_empty() {
                    "origin".to_owned()
                } else {
                    draft.git_remote.trim().to_owned()
                };
                self.config.git.branch = if draft.git_branch.trim().is_empty() {
                    "main".to_owned()
                } else {
                    draft.git_branch.trim().to_owned()
                };
                self.config.git.auto_push = draft.auto_push;
                self.config.git.auto_pull = draft.auto_pull;
                self.git_checked = true;
                self.spawn_git(ctx, GitOp::Refresh);

                self.settings_open = false;
                self.settings_draft = None;
                self.save_config();
                self.set_status("设置已保存");
            }
            DialogAction::CancelDelete => {
                self.pending_delete = None;
            }
            DialogAction::ConfirmDelete(target) => {
                let rel = target.path().to_owned();
                let result = match target {
                    DeleteTarget::Category(rel) => {
                        // 分类下有子项则拒绝删除。
                        match self.vault.join_rel(&rel) {
                            Ok(p) => match std::fs::read_dir(&p) {
                                Ok(entries) => {
                                    if entries.count() > 0 {
                                        Err(anyhow::anyhow!("分类非空，请先移出子项"))
                                    } else {
                                        std::fs::remove_dir(&p)
                                            .map_err(|e| anyhow::anyhow!(e.to_string()))
                                    }
                                }
                                Err(e) => Err(anyhow::anyhow!(e.to_string())),
                            },
                            Err(e) => Err(e),
                        }
                    }
                    DeleteTarget::Note(rel) => self.vault.join_rel(&rel).and_then(|p| {
                        std::fs::remove_file(&p).map_err(|e| anyhow::anyhow!(e.to_string()))
                    }),
                };
                match result {
                    Ok(()) => {
                        self.open_windows.remove(&rel);
                        self.config.note_windows.remove(&rel);
                        self.refresh_tree();
                        self.refresh_index();
                        self.set_status(format!("已删除 {rel}"));
                    }
                    Err(error) => self.set_status(format!("删除失败: {error}")),
                }
                self.pending_delete = None;
            }
        }
    }

    fn handle_platform_event(&mut self, ctx: &egui::Context, event: PlatformEvent) {
        match event {
            PlatformEvent::ShowPanel => {
                self.panel_visible = true;
                self.config.panel.visible = true;
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            PlatformEvent::TogglePanel => {
                self.panel_visible = !self.panel_visible;
                self.config.panel.visible = self.panel_visible;
                ctx.send_viewport_cmd(ViewportCommand::Visible(self.panel_visible));
                if self.panel_visible {
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
            }
            PlatformEvent::ToggleAlwaysOnTop => {
                let on_top = !self.config.panel.always_on_top;
                self.config.panel.always_on_top = on_top;
                ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if on_top {
                    WindowLevel::AlwaysOnTop
                } else {
                    WindowLevel::Normal
                }));
            }
            PlatformEvent::Quit => {
                self.quit_requested = true;
            }
        }
    }

    fn poll_events(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.platform_rx.try_recv() {
            self.handle_platform_event(ctx, event);
        }
        while let Ok(event) = self.window_rx.try_recv() {
            match event {
                WindowEvent::Close(rel) => {
                    self.save_note(&rel);
                    self.open_windows.remove(&rel);
                }
            }
        }
        while let Ok(outcome) = self.git_rx.try_recv() {
            self.handle_git_outcome(outcome);
        }
    }

    /// 写盘；返回本次是否真的写了文件（用于自动推送判断）。
    fn save_note(&mut self, rel: &str) -> bool {
        let content = match self.open_windows.get(rel) {
            Some(shared) => {
                let mut note = shared.lock().expect("note state lock poisoned");
                note.dirty = note.content != note.saved_content;
                if !note.dirty {
                    return false;
                }
                note.save_status = crate::state::SaveStatus::Saving;
                note.content.clone()
            }
            None => return false,
        };
        match notes::write_note(&self.vault, rel, &content) {
            Ok(()) => {
                if let Some(shared) = self.open_windows.get(rel) {
                    let mut note = shared.lock().expect("note state lock poisoned");
                    note.mark_saved();
                }
                self.set_status(format!("已保存 {}", rel));
                true
            }
            Err(error) => {
                if let Some(shared) = self.open_windows.get(rel) {
                    let mut note = shared.lock().expect("note state lock poisoned");
                    note.error = Some(error.to_string());
                }
                self.set_status(format!("保存失败: {error}"));
                false
            }
        }
    }

    /// 主线程统一处理自动保存、Ctrl+S 与几何防抖保存。
    fn tick_background(&mut self, ctx: &egui::Context) {
        let rels: Vec<String> = self.open_windows.keys().cloned().collect();
        let mut wrote_any = false;
        for rel in rels {
            let (dirty, force, elapsed) = {
                let shared = self.open_windows.get(&rel).expect("collected key");
                let note = shared.lock().expect("note state lock poisoned");
                let elapsed = note.last_edit.map(|at| at.elapsed());
                (note.dirty, note.force_save, elapsed)
            };
            if force || (dirty && elapsed.is_some_and(|d| d >= AUTOSAVE_DELAY)) {
                if let Some(shared) = self.open_windows.get(&rel) {
                    shared.lock().expect("note state lock poisoned").force_save = false;
                }
                wrote_any |= self.save_note(&rel);
            }
        }

        // 勾选「保存后自动推送」时，写盘后异步提交并推送（10s 节流，避免狂刷远端）。
        if wrote_any && self.config.git.auto_push && !self.git_busy {
            let due = self
                .last_auto_push
                .is_none_or(|at| at.elapsed() >= std::time::Duration::from_secs(10));
            if due {
                self.last_auto_push = Some(Instant::now());
                self.spawn_git(ctx, GitOp::Push);
            }
        }

        let now = Instant::now();
        let mut geometry_changed = false;
        for shared in self.open_windows.values() {
            let mut note = shared.lock().expect("note state lock poisoned");
            let entry = self
                .config
                .note_windows
                .entry(note.rel_path.clone())
                .or_default();
            // 视图模式即时持久化，不依赖几何变化。
            if entry.mode != note.mode {
                entry.mode = note.mode;
                geometry_changed = true;
            }
            if note.save_geometry {
                if let Some(rect) = note.inner_rect {
                    entry.size = [rect.width().max(200.0), rect.height().max(200.0)];
                    entry.pos = Some([rect.min.x, rect.min.y]);
                    geometry_changed = true;
                }
                note.save_geometry = false;
            }
        }

        // 采集主面板几何：outer_rect 含标题栏，用于位置记忆。
        let panel_rect = ctx.input(|i| i.viewport().outer_rect);
        if let Some(rect) = panel_rect {
            let new_pos = [rect.min.x, rect.min.y];
            let new_size = [rect.width().max(160.0), rect.height().max(200.0)];
            if self.config.panel.pos != Some(new_pos) || self.config.panel.size != new_size {
                self.config.panel.pos = Some(new_pos);
                self.config.panel.size = new_size;
                geometry_changed = true;
            }
        }

        let geometry_interval = now.duration_since(self.last_geometry_save);
        if geometry_changed && geometry_interval >= GEOMETRY_SAVE_DELAY {
            self.last_geometry_save = now;
            self.save_config();
        }
    }

    fn save_config(&mut self) {
        if let Err(error) = self.config.save() {
            tracing::error!(%error, "保存配置失败");
            self.set_status(format!("保存配置失败: {error}"));
        }
        self.last_config_save = Some(Instant::now());
    }

    /// 退出前强制保存所有打开笔记与配置。
    pub fn shutdown(&mut self) {
        let rels: Vec<String> = self.open_windows.keys().cloned().collect();
        for rel in rels {
            self.save_note(&rel);
        }
        self.save_config();
    }

    pub fn should_quit(&self) -> bool {
        self.quit_requested
    }
}

impl eframe::App for DeskMDApp {
    /// 窗口清屏背景：eframe 默认返回近黑色，这里改为 Mac 浅灰，
    /// 保证小面板与大窗口在未铺满控件处也不会露出黑色。
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        crate::ui::theme::BACKGROUND.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // 泵入托盘与热键事件。
        let tx = self.platform_tx.clone();
        crate::platform::pump_all(&tx);
        self.poll_events(&ctx);

        // 启动时一次性校验面板位置是否落在可见显示器内，越界则回退到左上角。
        if !self.position_checked {
            self.position_checked = true;
            if let Some(pos) = self.config.panel.pos {
                let monitor = ctx.input(|i| i.viewport().monitor_size);
                let clamped = crate::platform::drag_resize::clamp_position(pos, monitor);
                if clamped != pos {
                    ctx.send_viewport_cmd(ViewportCommand::OuterPosition(egui::Pos2::new(
                        clamped[0], clamped[1],
                    )));
                }
            }
        }

        // 启动后探测一次真实 Git 状态；勾了「启动时自动拉取」则紧接着拉一次。
        if !self.git_checked {
            self.git_checked = true;
            self.git_branch = self.config.git.branch.clone();
            self.git_auto_pull_pending = self.config.git.auto_pull;
            self.spawn_git(&ctx, GitOp::Refresh);
        } else if self.git_auto_pull_pending && !self.git_busy {
            self.git_auto_pull_pending = false;
            if git::is_repo(&self.git_repo()) {
                self.spawn_git(&ctx, GitOp::Pull);
            }
        }

        if self.panel_visible {
            let notes = self.visible_notes();
            let mut view = PanelView {
                config: &mut self.config,
                tree: &self.tree,
                notes: &notes,
                index: &self.title_index,
                search_query: &mut self.search_query,
                pending_new_category: &mut self.pending_new_category,
                status: &self.status,
                selected_note: self.active_note.as_deref(),
                ctx_menu: &mut self.ctx_menu,
                git_status: self.git_status,
                git_branch: &self.git_branch,
            };
            // 左右各留 8px 边距：内容不贴窗口边缘，树行高亮也有呼吸感。
            let action = egui::Frame::new()
                .inner_margin(egui::Margin {
                    left: crate::ui::theme::PANEL_MARGIN_X as i8,
                    right: crate::ui::theme::PANEL_MARGIN_X as i8,
                    top: 0,
                    bottom: 0,
                })
                .show(ui, |ui| panel::show(ui, &mut view))
                .inner;
            if let Some(action) = action {
                self.handle_panel_action(&ctx, action);
            }

            // 弹窗打开时：面板整体压暗并阻断底层交互。
            if self.settings_open
                || self.pending_delete.is_some()
                || self.pending_new_category.is_some()
            {
                crate::ui::dialogs::paint_modal_overlay(ui);
            }
        }

        note_window::show_all(&ctx, &self.open_windows, &self.window_tx);

        // ---- 弹窗：设置 / 删除确认（独立视口，宽度不受 200px 面板限制） ----
        if self.settings_open {
            let git_status = self.git_status;
            let action = self.settings_draft.as_mut().and_then(|draft| {
                crate::ui::dialogs::show_modal(
                    &ctx,
                    "deskmd_settings",
                    egui::Vec2::new(340.0, 520.0),
                    |ui| crate::ui::dialogs::settings_ui(ui, draft, git_status),
                )
            });
            if let Some(action) = action {
                self.handle_dialog_action(&ctx, action);
            }
        }
        if let Some(target) = self.pending_delete.clone() {
            let action = crate::ui::dialogs::show_modal(
                &ctx,
                "deskmd_delete_confirm",
                egui::Vec2::new(300.0, 156.0),
                |ui| crate::ui::dialogs::delete_confirm_ui(ui, &target),
            );
            if let Some(action) = action {
                self.handle_dialog_action(&ctx, action);
            }
        }

        self.tick_background(&ctx);

        if self.should_quit() {
            self.shutdown();
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        let _ = frame;
    }
}

