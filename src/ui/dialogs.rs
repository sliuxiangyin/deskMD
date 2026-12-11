//! 弹窗：设置（通用 + Git 仓库）与删除确认。
//! 严格按 UI_DESIGN_SPEC.md 第 3.10 / 4.3 节实现。

use crate::state::{DeleteTarget, GitStatus, InputDialogState, SettingsDraft};
use crate::ui::icons::{self, Icon};
use crate::ui::theme;
use egui::{Color32, RichText, Ui, Vec2};

/// 弹窗内容到边框的统一内边距（左右上下同值，不贴边）。
const DIALOG_PADDING: i8 = 12;

/// 弹窗结果：由 app 层执行实际状态变更。
pub enum DialogAction {
    /// 设置弹窗「确定」，携带编辑后的草稿。
    ApplySettings(SettingsDraft),
    /// 设置弹窗关闭（取消 / ✕）。
    CloseSettings,
    /// 确认删除，携带目标。
    ConfirmDelete(DeleteTarget),
    /// 取消删除。
    CancelDelete,
}

/// 弹窗统一承载：独立 viewport，宽度不受小面板（224px）约束。
///
/// 小面板只有 224px 宽，`egui::Window` 会被 viewport 裁剪，输入框必然被压扁；
/// 因此设置 / 删除 / 新建分类一律用独立视口承载，内部只画弹窗内容。
/// 视口本身画 1px 描边，内容四周统一留 12px 内边距（不贴边框）。
pub fn show_modal<T>(
    ctx: &egui::Context,
    key: &str,
    size: Vec2,
    build: impl FnOnce(&mut Ui) -> T,
) -> T {
    let viewport_id = egui::ViewportId::from_hash_of(key);
    let builder = egui::ViewportBuilder::default()
        .with_title("DeskMD")
        .with_decorations(false)
        .with_resizable(false)
        .with_inner_size([size.x, size.y])
        .with_min_inner_size([size.x, size.y])
        .with_window_level(egui::viewport::WindowLevel::AlwaysOnTop);

    let mut build = Some(build);
    ctx.show_viewport_immediate(viewport_id, builder, |ctx, _class| {
        let build = build.take().expect("modal build 只调用一次");
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::SURFACE)
                    .stroke(egui::Stroke::new(1.0, theme::SEPARATOR))
                    .inner_margin(egui::Margin::same(DIALOG_PADDING)),
            )
            .show(ctx, |ui| build(ui))
            .inner
    })
}

/// 面板遮罩：弹窗打开时在面板整块区域铺 28% 黑，并吃掉鼠标事件。
pub fn paint_modal_overlay(ui: &Ui) {
    let rect = ui.max_rect();
    ui.painter().rect_filled(
        rect,
        egui::CornerRadius::same(theme::RADIUS_WINDOW),
        Color32::from_black_alpha(46),
    );
    // 阻断底层交互：整块区域接管点击。
    let _ = ui.interact(
        rect,
        ui.scope_id().with("modal_blocker"),
        egui::Sense::click_and_drag(),
    );
}

/// 新建分类弹窗内容（独立视口，280 宽）。返回 (确认, 关闭)。
pub fn new_category_ui(
    ui: &mut Ui,
    dialog: &mut InputDialogState,
    parent_label: &str,
) -> (bool, bool) {
    let mut close = false;
    let mut confirm = false;

    dialog_header(ui, "新建文件夹", &mut close);

    ui.add_space(2.0);
    ui.label(
        RichText::new(format!("在「{parent_label}」下创建子文件夹："))
            .size(theme::FONT_META)
            .color(theme::TEXT_SECONDARY),
    );
    ui.add_space(4.0);

    let response = ui.add(
        egui::TextEdit::singleline(&mut dialog.value)
            .hint_text("文件夹名称")
            .desired_width(f32::INFINITY)
            .min_size(Vec2::new(0.0, theme::SEARCH_HEIGHT)),
    );
    response.request_focus();
    let stroke = if response.has_focus() {
        theme::ACCENT
    } else if response.hovered() {
        theme::BORDER_HOVER
    } else {
        theme::SEPARATOR
    };
    ui.painter().rect_stroke(
        response.rect,
        egui::CornerRadius::same(theme::RADIUS_WIDGET),
        egui::Stroke::new(1.0, stroke),
        egui::StrokeKind::Inside,
    );

    if let Some(error) = &dialog.error {
        ui.add_space(2.0);
        ui.label(
            RichText::new(error)
                .size(theme::FONT_STATUS)
                .color(theme::MAC_RED),
        );
    }
    if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        confirm = true;
    }

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if primary_button(ui, "创建").clicked() {
                confirm = true;
            }
            if secondary_button(ui, "取消").clicked() {
                close = true;
            }
        });
    });

    (confirm, close)
}

/// 自绘复选框：14×14 圆角4，选中 ACCENT 底 + 白对勾，标签 13px；方框与标签同一行。
fn checkbox(ui: &mut Ui, checked: &mut bool, label: &str) {
    let size = 14.0;
    let mut toggled = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (rect, response) = ui.allocate_exact_size(egui::vec2(size, 20.0), egui::Sense::click());
        if response.clicked() {
            toggled = true;
        }
        let box_rect = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(size));
        let bg = if *checked {
            theme::ACCENT
        } else {
            theme::SURFACE
        };
        let stroke = if *checked {
            theme::ACCENT
        } else {
            theme::SEPARATOR
        };
        ui.painter()
            .rect_filled(box_rect, egui::CornerRadius::same(4), bg);
        ui.painter().rect_stroke(
            box_rect,
            egui::CornerRadius::same(4),
            egui::Stroke::new(1.0, stroke),
            egui::StrokeKind::Inside,
        );
        if *checked {
            icons::paint_centered(
                ui,
                Icon::Check,
                box_rect.center(),
                11.0,
                theme::ACCENT_ON,
            );
        }
        // 标签与方框同一行、垂直居中。
        ui.label(
            RichText::new(label)
                .size(theme::FONT_BODY)
                .color(theme::TEXT_PRIMARY),
        );
    });
    if toggled {
        *checked = !*checked;
    }
}

/// 分区标签：11px TEXT_SECONDARY。
fn section_label(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(
        RichText::new(text)
            .size(theme::FONT_STATUS)
            .color(theme::TEXT_SECONDARY),
    );
}

/// 字段标题：12px TEXT_SECONDARY，独占一行（避免标签与输入框挤在一行被压扁）。
fn field_label(ui: &mut Ui, label: &str) {
    ui.label(
        RichText::new(label)
            .size(theme::FONT_META)
            .color(theme::TEXT_SECONDARY),
    );
    ui.add_space(2.0);
}

/// 输入框 + 聚焦/hover 描边（灰 → 深灰 → 蓝）。
fn bordered_input(ui: &mut Ui, value: &mut String, hint: &str, width: f32) -> egui::Response {
    let field = ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(hint)
            .desired_width(width)
            .min_size(egui::vec2(0.0, theme::SEARCH_HEIGHT)),
    );
    let stroke = if field.has_focus() {
        theme::ACCENT
    } else if field.hovered() {
        theme::BORDER_HOVER
    } else {
        theme::SEPARATOR
    };
    ui.painter().rect_stroke(
        field.rect,
        egui::CornerRadius::same(theme::RADIUS_WIDGET),
        egui::Stroke::new(1.0, stroke),
        egui::StrokeKind::Inside,
    );
    field
}

/// 带标签的输入字段 + 浏览按钮：标签一行，输入框与浏览按钮一行。
fn path_field(ui: &mut Ui, label: &str, value: &mut String, browse_tooltip: &str) {
    field_label(ui, label);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let browse_w = 26.0;
        let width = (ui.available_width() - browse_w - 6.0).max(90.0);
        bordered_input(ui, value, "", width);
        let browse = ui.add(
            egui::Button::new("")
                .fill(theme::SURFACE)
                .stroke(egui::Stroke::new(1.0, theme::SEPARATOR))
                .min_size(Vec2::new(browse_w, theme::SEARCH_HEIGHT))
                .corner_radius(egui::CornerRadius::same(theme::RADIUS_WIDGET)),
        );
        let browse_color = if browse.hovered() || browse.is_pointer_button_down_on() {
            theme::TEXT_PRIMARY
        } else {
            theme::TEXT_SECONDARY
        };
        icons::paint_centered(
            ui,
            Icon::FolderOpen,
            browse.rect.center(),
            14.0,
            browse_color,
        );
        if browse.on_hover_text(browse_tooltip).clicked() {
            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                *value = folder.to_string_lossy().into_owned();
            }
        }
    });
    ui.add_space(6.0);
}

/// 普通输入字段（无浏览按钮）：标签一行，输入框一行。
fn text_field(ui: &mut Ui, label: &str, value: &mut String, hint: &str) {
    field_label(ui, label);
    let width = ui.available_width();
    bordered_input(ui, value, hint, width);
    ui.add_space(6.0);
}

/// Git 状态行：圆点 + 文案（复用 4.1 配色）。
fn git_status_row(ui: &mut Ui, status: GitStatus) {
    let (label, color_name) = status.label_and_color();
    let color = match color_name {
        "green" => theme::MAC_GREEN,
        "orange" => theme::MAC_ORANGE,
        "red" => theme::MAC_RED,
        _ => theme::TEXT_TERTIARY,
    };
    ui.horizontal(|ui| {
        if status != GitStatus::NotConnected {
            ui.label(RichText::new("●").size(6.0).color(color));
        }
        ui.label(RichText::new(label).size(theme::FONT_STATUS).color(color));
    });
}

/// 通用弹窗标题栏：高 36px，标题 13px strong 左对齐，右侧 24×24 关闭按钮。
fn dialog_header(ui: &mut Ui, title: &str, on_close: &mut bool) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.label(
            RichText::new(title)
                .size(theme::FONT_BODY)
                .strong()
                .color(theme::TEXT_PRIMARY),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(24.0, 24.0), egui::Sense::click());
            if response.hovered() || response.is_pointer_button_down_on() {
                ui.painter().rect_filled(
                    rect,
                    egui::CornerRadius::same(theme::RADIUS_ROW),
                    theme::HOVER_BG,
                );
            }
            icons::paint_centered(ui, Icon::Close, rect.center(), 12.0, theme::TEXT_SECONDARY);
            if response.on_hover_text("关闭").clicked() {
                *on_close = true;
            }
        });
    });
    ui.painter().hline(
        ui.available_rect_before_wrap().x_range(),
        ui.cursor().min.y - 2.0,
        egui::Stroke::new(1.0, theme::SEPARATOR),
    );
    ui.add_space(4.0);
}

/// 主按钮（ACCENT 实底白字）。
fn primary_button(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(text)
                .size(theme::FONT_BODY)
                .color(theme::ACCENT_ON),
        )
        .fill(theme::ACCENT)
        .min_size(egui::vec2(60.0, 24.0))
        .corner_radius(egui::CornerRadius::same(theme::RADIUS_WIDGET)),
    )
}

/// 次按钮（白底描边黑字）。
fn secondary_button(ui: &mut Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).size(theme::FONT_BODY))
            .fill(theme::SURFACE)
            .stroke(egui::Stroke::new(1.0, theme::SEPARATOR))
            .min_size(egui::vec2(60.0, 24.0))
            .corner_radius(egui::CornerRadius::same(theme::RADIUS_WIDGET)),
    )
}

/// 设置弹窗内容（独立视口内，宽 340）。返回可选动作。
pub fn settings_ui(
    ui: &mut Ui,
    draft: &mut SettingsDraft,
    git_status: GitStatus,
) -> Option<DialogAction> {
    let mut action = None;
    let mut close = false;
    let mut apply = false;

    dialog_header(ui, "设置", &mut close);

    // 内容区可滚动：仓库路径较长时也不会把按钮挤出可视区。
    // 必须先给底部按钮预留高度，否则 ScrollArea 会吃掉整块高度、按钮被顶到视口外。
    let footer_h = 8.0 + 1.0 + 8.0 + 24.0;
    egui::ScrollArea::vertical()
        .id_salt("settings_scroll")
        .max_height((ui.available_height() - footer_h).max(80.0))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // ---- 通用 ----
            section_label(ui, "通用");
            path_field(
                ui,
                "笔记库文件夹",
                &mut draft.vault_path,
                "选择笔记库文件夹",
            );
            checkbox(ui, &mut draft.always_on_top, "始终置顶");
            checkbox(ui, &mut draft.locked, "锁定面板位置");

            // ---- Git 仓库 ----
            section_label(ui, "Git 仓库");
            path_field(ui, "仓库路径", &mut draft.git_repo, "选择 Git 仓库");
            text_field(
                ui,
                "远端地址",
                &mut draft.git_remote,
                "git@example.com:user/notes.git",
            );
            text_field(ui, "默认分支", &mut draft.git_branch, "main");
            checkbox(ui, &mut draft.auto_push, "保存后自动推送");
            checkbox(ui, &mut draft.auto_pull, "启动时自动拉取");
            git_status_row(ui, git_status);

            if let Some(error) = &draft.error {
                ui.add_space(2.0);
                ui.label(
                    RichText::new(error)
                        .size(theme::FONT_STATUS)
                        .color(theme::MAC_RED),
                );
            }
            ui.add_space(8.0);
        });

    // ---- 底部按钮：固定在弹窗底部 ----
    ui.painter().hline(
        ui.available_rect_before_wrap().x_range(),
        ui.cursor().min.y,
        egui::Stroke::new(1.0, theme::SEPARATOR),
    );
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if primary_button(ui, "确定").clicked() {
                apply = true;
            }
            if secondary_button(ui, "取消").clicked() {
                close = true;
            }
        });
    });

    if apply {
        // ApplySettings 由 app 层执行「保存并关闭」。
        action = Some(DialogAction::ApplySettings(draft.clone()));
    } else if close {
        action = Some(DialogAction::CloseSettings);
    }
    action
}

/// 删除确认弹窗内容（独立视口内，宽 300）。
pub fn delete_confirm_ui(ui: &mut Ui, target: &DeleteTarget) -> Option<DialogAction> {
    let mut action = None;
    let mut cancel = false;
    let is_category = matches!(target, DeleteTarget::Category(_));
    let title = if is_category {
        "删除文件夹"
    } else {
        "删除笔记"
    };
    let message = if is_category {
        format!(
            "确定删除文件夹「{}」？\n若其中有文档或子文件夹，请先移出子项。",
            target.path()
        )
    } else {
        format!("确定删除笔记「{}」？此操作不可撤销。", target.path())
    };

    dialog_header(ui, title, &mut cancel);
    ui.add_space(2.0);
    ui.label(
        RichText::new(message)
            .size(theme::FONT_BODY)
            .color(theme::TEXT_PRIMARY),
    );
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("删除")
                            .size(theme::FONT_BODY)
                            .color(theme::ACCENT_ON),
                    )
                    .fill(theme::MAC_RED)
                    .min_size(egui::vec2(60.0, 24.0))
                    .corner_radius(egui::CornerRadius::same(theme::RADIUS_WIDGET)),
                )
                .clicked()
            {
                action = Some(DialogAction::ConfirmDelete(target.clone()));
            }
            if secondary_button(ui, "取消").clicked() {
                cancel = true;
            }
        });
    });

    if action.is_none() && cancel {
        action = Some(DialogAction::CancelDelete);
    }
    action
}
