//! 小面板 UI：标题条（含设置齿轮）、搜索框、统一树、Git 底部栏；新建/删除走右键菜单。
//! 严格按 UI_DESIGN_SPEC.md 第 3、4 节实现；图标按 ui_icons.svg 线性自绘（见 icons.rs）。

use crate::config::Config;
use crate::platform::drag_resize;
use crate::search::TitleIndex;
use crate::state::{GitStatus, InputDialogState};
use crate::ui::icons::{self, Icon};
use crate::ui::theme;
use crate::vault::notes::NoteEntry;
use crate::vault::tree::CategoryNode;
use egui::{Color32, Pos2, RichText, Sense, Ui, Vec2};
use std::collections::HashMap;

/// 底部固定区块高度：分隔线 1 + Git 栏上间距 6 + Git 行 24 + 下间距 6。
/// 新建笔记 / 新建分类入口已收进右键菜单，底部只保留 Git 栏。
const BOTTOM_BLOCK_HEIGHT: f32 = 37.0;

pub struct PanelView<'a> {
    pub config: &'a mut Config,
    pub tree: &'a CategoryNode,
    pub notes: &'a [NoteEntry],
    pub index: &'a TitleIndex,
    pub search_query: &'a mut String,
    pub pending_new_category: &'a mut Option<InputDialogState>,
    pub status: &'a str,
    /// 当前打开的笔记（用于列表选中态高亮）。
    pub selected_note: Option<&'a str>,
    /// 右键菜单状态（打开位置 + 目标行）。
    pub ctx_menu: &'a mut Option<CtxMenuState>,
    /// v0.1 Git 状态仅展示；命令结果由 app 层回填。
    pub git_status: GitStatus,
    pub git_branch: &'a str,
}

/// 右键菜单指向的目标。
#[derive(Debug, Clone)]
pub enum CtxTarget {
    Note(String),
    Category(String),
    /// 树区空白处：新建落在 vault 根目录，不提供删除。
    Blank,
}

/// 右键菜单状态：屏幕坐标 + 目标行。
#[derive(Debug, Clone)]
pub struct CtxMenuState {
    pub pos: Pos2,
    pub target: CtxTarget,
}

/// 菜单尺寸（不随面板宽度拉伸）。
const CTX_MENU_WIDTH: f32 = 120.0;
const CTX_MENU_ITEM_HEIGHT: f32 = 24.0;
const CTX_MENU_SEPARATOR_HEIGHT: f32 = 9.0;
const CTX_MENU_PADDING: f32 = 4.0;

/// 面板动作，由 app 层执行（避免在 UI 层做文件 IO 或窗口操作）。
#[derive(Debug)]
pub enum PanelAction {
    ToggleAlwaysOnTop,
    ToggleLocked,
    Minimize,
    OpenNote(String),
    /// 在指定目录（相对路径，空串＝vault 根）下新建文档。
    NewNoteIn(String),
    /// 在指定目录下新建子分类（弹输入框）。
    NewCategoryIn(String),
    /// 点击目录行：选中该分类并就地展开/收起（统一树交互）。
    OpenCategory(String),
    CreateCategory {
        parent: String,
        name: String,
    },
    ToggleExpanded(String),
    DeleteCategory(String),
    DeleteNote(String),
    OpenSettings,
    GitPull,
    GitPush,
    GitSync,
}

pub fn show(ui: &mut Ui, view: &mut PanelView<'_>) -> Option<PanelAction> {
    let mut action = None;
    let locked = view.config.panel.locked;

    ui.add_space(theme::PANEL_MARGIN_Y);

    // ---- 1. 标题条：28px，BAR_BG，线性图标按钮，无三色圆点 ----
    let title_rect = ui.available_rect_before_wrap();
    let bar_rect = egui::Rect::from_min_size(
        title_rect.min,
        Vec2::new(title_rect.width(), theme::TITLEBAR_HEIGHT),
    );
    drag_resize::drag_title_bar(ui, bar_rect, ui.scope_id().with("title_bar"), locked);

    ui.allocate_ui(bar_rect.size(), |ui| {
        egui::Frame::new()
            .fill(theme::BAR_BG)
            .corner_radius(egui::CornerRadius::same(theme::RADIUS_ROW))
            .inner_margin(egui::Margin::symmetric(12, 0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ui.label(
                        RichText::new("DeskMD")
                            .size(theme::FONT_META)
                            .color(theme::TEXT_SECONDARY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        if chrome_button(ui, Icon::Minimize, "最小化到托盘", false).clicked()
                        {
                            action = Some(PanelAction::Minimize);
                        }
                        let locked_now = view.config.panel.locked;
                        if chrome_button(
                            ui,
                            Icon::Lock,
                            if locked_now {
                                "解锁位置"
                            } else {
                                "锁定位置"
                            },
                            locked_now,
                        )
                        .clicked()
                        {
                            action = Some(PanelAction::ToggleLocked);
                        }
                        let on_top = view.config.panel.always_on_top;
                        if chrome_button(
                            ui,
                            Icon::Pin,
                            if on_top { "取消置顶" } else { "置顶" },
                            on_top,
                        )
                        .clicked()
                        {
                            action = Some(PanelAction::ToggleAlwaysOnTop);
                        }
                        // 设置入口从底部图标行移到标题条，与窗口控件同排。
                        if chrome_button(ui, Icon::Gear, "设置", false).clicked() {
                            action = Some(PanelAction::OpenSettings);
                        }
                    });
                });
            });
    });

    ui.add_space(4.0);

    // ---- 2. 搜索框：26px 白底，左侧放大镜图标，三档描边 ----
    let search_id = ui.scope_id().with("search_box");
    let search_rect = ui.available_rect_before_wrap();
    let search_hover = ui
        .interact(search_rect, search_id.with("hover"), Sense::hover())
        .hovered();
    let focused = ui.memory(|m| m.has_focus(search_id.with("edit")));
    let stroke_color = if focused {
        theme::ACCENT
    } else if search_hover {
        theme::BORDER_HOVER
    } else {
        theme::SEPARATOR
    };
    let response = ui.add(
        egui::TextEdit::singleline(view.search_query)
            .id(search_id.with("edit"))
            .hint_text("搜索标题…")
            .margin(egui::Margin {
                left: 26,
                right: 6,
                top: 5,
                bottom: 5,
            })
            .desired_width(f32::INFINITY),
    );
    ui.painter().rect_stroke(
        response.rect,
        egui::CornerRadius::same(theme::RADIUS_WIDGET),
        egui::Stroke::new(1.0, stroke_color),
        egui::StrokeKind::Inside,
    );
    icons::paint_centered(
        ui,
        Icon::Search,
        Pos2::new(response.rect.min.x + 11.0, response.rect.center().y),
        12.0,
        theme::TEXT_TERTIARY,
    );

    ui.add_space(6.0);

    // ---- 3. 中部：统一树（目录与文件同层，点目录就地展开文件） ----
    // ---- 4/5. 底部：操作图标行 + Git 栏固定在面板底部 ----
    let available = ui.available_rect_before_wrap();
    let bottom_top = available.max.y - BOTTOM_BLOCK_HEIGHT;
    // 字段先拷出来：闭包里要可变借用 view.config，不能再借 view 本体。
    let notes = view.notes;
    let tree = view.tree;
    let selected_note = view.selected_note;
    let searching = !view.search_query.trim().is_empty();

    let area_h = (bottom_top - ui.cursor().min.y - 2.0).max(64.0);
    let tree_top = ui.cursor().min.y;
    // 记录本帧是否有行被 hover：空白处右键只在没压到行时才弹菜单。
    let mut row_hovered = false;
    egui::ScrollArea::vertical()
        .id_salt("tree_scroll")
        .max_height(area_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if searching {
                // 搜索结果：扁平列表，标题来自全库索引。
                if notes.is_empty() {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("（没有匹配的笔记）")
                            .size(theme::FONT_HINT)
                            .color(theme::TEXT_TERTIARY),
                    );
                }
                for note in notes {
                    if let Some(result) =
                        note_row(ui, note, 0, selected_note, view.ctx_menu, &mut row_hovered)
                    {
                        action = Some(result);
                    }
                }
            } else {
                // 按父目录分组，目录展开时就地渲染其下的笔记。
                let mut by_parent: HashMap<&str, Vec<&NoteEntry>> = HashMap::new();
                for note in notes {
                    let parent = note.rel_path.rsplit_once('/').map_or("", |(p, _)| p);
                    by_parent.entry(parent).or_default().push(note);
                }

                // vault 根目录下的散装笔记排在最前。
                if let Some(root_notes) = by_parent.get("") {
                    for note in root_notes {
                        if let Some(result) =
                            note_row(ui, note, 0, selected_note, view.ctx_menu, &mut row_hovered)
                        {
                            action = Some(result);
                        }
                    }
                }

                if let Some(result) = show_tree(
                    ui,
                    view.config,
                    tree,
                    0,
                    &by_parent,
                    selected_note,
                    view.ctx_menu,
                    &mut row_hovered,
                ) {
                    action = Some(result);
                }

                if tree.children.is_empty() && notes.is_empty() {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("（还没有分类和笔记）")
                            .size(theme::FONT_HINT)
                            .color(theme::TEXT_TERTIARY),
                    );
                }
            }
        });

    // 树区空白处右键：没有压到任何行时，在根目录新建。
    {
        let tree_rect = egui::Rect::from_min_max(
            egui::pos2(available.min.x, tree_top),
            egui::pos2(available.max.x, tree_top + area_h),
        );
        let pointer = ui.ctx().pointer_interact_pos();
        let secondary_clicked = ui.input(|i| i.pointer.secondary_clicked());
        if !row_hovered && secondary_clicked {
            if let Some(pos) = pointer.filter(|p| tree_rect.contains(*p)) {
                *view.ctx_menu = Some(CtxMenuState {
                    pos,
                    target: CtxTarget::Blank,
                });
            }
        }
    }

    // 右键菜单：最后绘制，浮在内容之上。
    if let Some(result) = show_context_menu(ui.ctx(), view.ctx_menu) {
        action = Some(result);
    }

    // 底部区块用固定矩形落位（不依赖光标 + item_spacing），保证永远精确贴在面板底边。
    let block_rect = egui::Rect::from_min_size(
        egui::pos2(available.min.x, bottom_top),
        egui::Vec2::new(available.width(), BOTTOM_BLOCK_HEIGHT),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(block_rect), |ui| {
        // 关键：块内竖向间距必须为 0，否则每两个元素之间会额外插入 item_spacing.y，
        // 累积几像素后整块高度超过 BOTTOM_BLOCK_HEIGHT，Git 行被顶出窗口底边。
        ui.spacing_mut().item_spacing.y = 0.0;

        // Git 底部栏：顶部 1px 分隔线 + 上下各 6px 内边距，行高 24（与参考图一致）
        let git_rect = ui.available_rect_before_wrap();
        ui.painter().hline(
            git_rect.x_range(),
            git_rect.min.y,
            egui::Stroke::new(1.0, theme::SEPARATOR),
        );
        ui.add_space(theme::PANEL_MARGIN_Y);
        ui.allocate_ui(Vec2::new(ui.available_width(), 24.0), |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                // 分支图标单独占 12px 槽位，避免与文字重叠。
                let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                icons::paint_centered(
                    ui,
                    Icon::Branch,
                    icon_rect.center(),
                    12.0,
                    theme::TEXT_SECONDARY,
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(view.git_branch)
                            .size(theme::FONT_STATUS)
                            .color(theme::TEXT_SECONDARY),
                    )
                    .truncate(),
                );

                let (label, color_name) = view.git_status.label_and_color();
                let color = match color_name {
                    "green" => theme::MAC_GREEN,
                    "orange" => theme::MAC_ORANGE,
                    "red" => theme::MAC_RED,
                    _ => theme::TEXT_TERTIARY,
                };
                if view.git_status != GitStatus::NotConnected {
                    ui.label(RichText::new("●").size(6.0).color(color));
                }
                ui.add(egui::Label::new(
                    RichText::new(label).size(theme::FONT_STATUS).color(color),
                ))
                .on_hover_text(if view.status.is_empty() {
                    label.to_owned()
                } else {
                    view.status.to_owned()
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if git_icon_button(ui, Icon::Refresh, "同步", view.git_status).clicked() {
                        action = Some(PanelAction::GitSync);
                    }
                    if git_icon_button(ui, Icon::Upload, "推送", view.git_status).clicked() {
                        action = Some(PanelAction::GitPush);
                    }
                    if git_icon_button(ui, Icon::Download, "拉取", view.git_status).clicked() {
                        action = Some(PanelAction::GitPull);
                    }
                });
            });
        });
        ui.add_space(theme::PANEL_MARGIN_Y);
    });

    // ---- 新建分类输入框 ----
    if view.pending_new_category.is_some() {
        show_new_category_dialog(ui.ctx(), view.pending_new_category, &mut action);
    }

    // 边缘 resize 热区（最后绘制，不影响布局）。
    drag_resize::resize_handles(ui, locked);

    let _ = view.index;
    action
}

/// 新建分类对话框：独立视口承载，宽 280。
fn show_new_category_dialog(
    ctx: &egui::Context,
    slot: &mut Option<InputDialogState>,
    action: &mut Option<PanelAction>,
) {
    let Some(dialog) = slot.as_mut() else {
        return;
    };
    let parent_label = dialog
        .parent_hint
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "当前分类".to_owned());

    let (confirm, close) =
        crate::ui::dialogs::show_modal(ctx, "deskmd_new_category", Vec2::new(280.0, 168.0), |ui| {
            crate::ui::dialogs::new_category_ui(ui, dialog, &parent_label)
        });

    if confirm && !dialog.value.trim().is_empty() {
        *action = Some(PanelAction::CreateCategory {
            parent: dialog.parent.clone(),
            name: dialog.value.trim().to_owned(),
        });
    }
    // 取消立即关闭；确认交由 app：成功时清空，失败时保留并显示错误。
    if close {
        *slot = None;
    }
}

/// 标题条窗口控件按钮：透明底，灰色图标，hover 铺 HOVER_BG。
fn chrome_button(ui: &mut Ui, icon: Icon, tooltip: &str, active: bool) -> egui::Response {
    let color = if active {
        theme::TEXT_PRIMARY
    } else {
        theme::TEXT_SECONDARY
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(20.0, 20.0), Sense::click());
    if response.hovered() || response.is_pointer_button_down_on() {
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::same(theme::RADIUS_ROW),
            theme::HOVER_BG,
        );
    }
    icons::paint_centered(ui, icon, rect.center(), 14.0, color);
    response.on_hover_text(tooltip)
}

/// Git 栏图标按钮：透明底，hover 铺 HOVER_BG；未连接 Git 置灰。
fn git_icon_button(ui: &mut Ui, icon: Icon, tooltip: &str, status: GitStatus) -> egui::Response {
    let enabled = status.is_actionable();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::click());
    if enabled && (response.hovered() || response.is_pointer_button_down_on()) {
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::same(theme::RADIUS_ROW),
            theme::HOVER_BG,
        );
    }
    icons::paint_centered(
        ui,
        icon,
        rect.center(),
        12.0,
        if enabled {
            theme::TEXT_SECONDARY
        } else {
            theme::TEXT_TERTIARY
        },
    );
    response.on_hover_text(tooltip)
}

/// 可选行：手动绘制背景（透明 / hover / 选中 ACCENT_TINT / 选中按下 ACCENT_TINT_PRESSED）。
/// `icon` 为行首 12px 线性图标；有图标时文字右移 16px，保证文字基线一致。
/// 返回整行 `Response`，供调用方接点击与右键菜单。
fn selectable_row(ui: &mut Ui, label: &str, selected: bool, icon: Option<Icon>) -> egui::Response {
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, theme::ROW_HEIGHT), Sense::click());
    let pressed = response.is_pointer_button_down_on();
    let hovered = response.hovered();
    let bg = if selected && pressed {
        theme::ACCENT_TINT_PRESSED
    } else if selected {
        theme::ACCENT_TINT
    } else if hovered || pressed {
        theme::HOVER_BG
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(theme::RADIUS_ROW), bg);
    }
    let text_offset = if let Some(icon) = icon {
        icons::paint_centered(
            ui,
            icon,
            rect.left_center() + Vec2::new(12.0, 0.0),
            12.0,
            if selected {
                theme::ACCENT
            } else {
                theme::TEXT_SECONDARY
            },
        );
        22.0
    } else {
        6.0
    };
    ui.painter().text(
        rect.left_center() + Vec2::new(text_offset, 0.0),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(theme::FONT_BODY),
        theme::TEXT_PRIMARY,
    );
    response
}

/// 行右键：记录目标与鼠标位置，菜单在帧末统一绘制。
fn open_context_menu(
    ui: &Ui,
    response: &egui::Response,
    target: CtxTarget,
    menu: &mut Option<CtxMenuState>,
) {
    if response.secondary_clicked() {
        let pos = ui
            .ctx()
            .pointer_interact_pos()
            .unwrap_or_else(|| response.rect.left_bottom());
        *menu = Some(CtxMenuState { pos, target });
    }
}

/// 右键菜单条目种类（具体动作在点击时按目标还原，避免在列表里塞 PanelAction）。
#[derive(Clone, Copy)]
enum MenuKind {
    NewNote,
    NewFolder,
    Delete,
}

/// 目标对应的「新建落点目录」：文件 → 同目录，文件夹 → 该文件夹内，空白 → vault 根。
fn new_dir_of(target: &CtxTarget) -> String {
    match target {
        CtxTarget::Note(rel) => rel.rsplit_once('/').map_or("", |(p, _)| p).to_owned(),
        CtxTarget::Category(rel) => rel.clone(),
        CtxTarget::Blank => String::new(),
    }
}

/// 自绘右键菜单：固定 120 宽、白底、1px 描边、圆角 8、投影，
/// 不使用 egui 默认菜单（默认菜单会被拉伸到整条面板宽）。
/// 条目：新建文档 / 新建文件夹 /（分隔线）删除；空白处没有删除项。
#[allow(deprecated)]
fn show_context_menu(ctx: &egui::Context, menu: &mut Option<CtxMenuState>) -> Option<PanelAction> {
    let state = menu.clone()?;
    let mut action = None;

    let new_dir = new_dir_of(&state.target);
    let can_delete = !matches!(state.target, CtxTarget::Blank);
    let mut items: Vec<Option<(Icon, &'static str, Color32, MenuKind)>> = vec![
        Some((
            Icon::Note,
            "新建文档",
            theme::TEXT_PRIMARY,
            MenuKind::NewNote,
        )),
        Some((
            Icon::Folder,
            "新建文件夹",
            theme::TEXT_PRIMARY,
            MenuKind::NewFolder,
        )),
    ];
    if can_delete {
        items.push(None);
        items.push(Some((
            Icon::Trash,
            "删除",
            theme::MAC_RED,
            MenuKind::Delete,
        )));
    }

    // 位置夹到可视区域内，避免贴边被裁。
    let screen = ctx.content_rect();
    let total_w = CTX_MENU_WIDTH + CTX_MENU_PADDING * 2.0 + 2.0;
    let items_h: f32 = items
        .iter()
        .map(|item| match item {
            Some(_) => CTX_MENU_ITEM_HEIGHT,
            None => CTX_MENU_SEPARATOR_HEIGHT,
        })
        .sum();
    let total_h = items_h + CTX_MENU_PADDING * 2.0 + 2.0;
    let pos = Pos2::new(
        state
            .pos
            .x
            .min(screen.right() - total_w - 4.0)
            .max(screen.left() + 4.0),
        state
            .pos
            .y
            .min(screen.bottom() - total_h - 4.0)
            .max(screen.top() + 4.0),
    );

    let area = egui::Area::new(egui::Id::new("deskmd_ctx_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(theme::SURFACE)
                .stroke(egui::Stroke::new(1.0, theme::SEPARATOR))
                .corner_radius(egui::CornerRadius::same(8))
                .inner_margin(egui::Margin::same(CTX_MENU_PADDING as i8))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 6],
                    blur: 16,
                    spread: 0,
                    color: Color32::from_black_alpha(38),
                })
                .show(ui, |ui| {
                    ui.set_width(CTX_MENU_WIDTH);
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    for item in &items {
                        let Some((icon, label, color, kind)) = item else {
                            // 分隔线：上下各留 4px，总高 CTX_MENU_SEPARATOR_HEIGHT。
                            ui.add_space(4.0);
                            let y = ui.cursor().min.y;
                            ui.painter().hline(
                                ui.available_rect_before_wrap().x_range(),
                                y,
                                egui::Stroke::new(1.0, theme::SEPARATOR),
                            );
                            ui.add_space(4.0);
                            continue;
                        };
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(CTX_MENU_WIDTH, CTX_MENU_ITEM_HEIGHT),
                            Sense::click(),
                        );
                        if resp.hovered() || resp.is_pointer_button_down_on() {
                            ui.painter().rect_filled(
                                rect,
                                egui::CornerRadius::same(theme::RADIUS_ROW),
                                theme::HOVER_BG,
                            );
                        }
                        icons::paint_centered(
                            ui,
                            *icon,
                            rect.left_center() + Vec2::new(14.0, 0.0),
                            12.0,
                            *color,
                        );
                        ui.painter().text(
                            rect.left_center() + Vec2::new(28.0, 0.0),
                            egui::Align2::LEFT_CENTER,
                            *label,
                            egui::FontId::proportional(theme::FONT_BODY),
                            *color,
                        );
                        if resp
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            action = Some(match kind {
                                MenuKind::NewNote => PanelAction::NewNoteIn(new_dir.clone()),
                                MenuKind::NewFolder => PanelAction::NewCategoryIn(new_dir.clone()),
                                MenuKind::Delete => match &state.target {
                                    CtxTarget::Note(rel) => PanelAction::DeleteNote(rel.clone()),
                                    CtxTarget::Category(rel) => {
                                        PanelAction::DeleteCategory(rel.clone())
                                    }
                                    CtxTarget::Blank => unreachable!("空白菜单没有删除项"),
                                },
                            });
                        }
                    }
                });
        });

    // 点菜单外或按 Esc 关闭。
    let rect = area.response.rect;
    let left_press = ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary));
    let escaped = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let outside = ctx.pointer_interact_pos().is_none_or(|p| !rect.contains(p));
    if action.is_some() || escaped || (left_press && outside) {
        *menu = None;
    }

    action
}

/// 笔记行：缩进 + 文件图标 + 标题；左键打开，右键弹菜单。
fn note_row(
    ui: &mut Ui,
    note: &NoteEntry,
    depth: usize,
    selected_note: Option<&str>,
    menu: &mut Option<CtxMenuState>,
    row_hovered: &mut bool,
) -> Option<PanelAction> {
    let selected = selected_note == Some(note.rel_path.as_str());
    let mut row_clicked = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        // 跳过箭头占位（16px），让文件图标与目录图标同列对齐。
        ui.add_space(depth as f32 * theme::TREE_INDENT + 16.0);
        let response = selectable_row(ui, &note.title, selected, Some(Icon::Note));
        row_clicked = response.clicked();
        *row_hovered |= response.hovered();
        open_context_menu(ui, &response, CtxTarget::Note(note.rel_path.clone()), menu);
    });
    if row_clicked {
        Some(PanelAction::OpenNote(note.rel_path.clone()))
    } else {
        None
    }
}

/// 统一树递归渲染：目录行（chevron + 文件夹图标 + 名称），
/// 展开后就地先列出该目录下的笔记，再递归子目录。
#[allow(clippy::too_many_arguments)]
fn show_tree(
    ui: &mut Ui,
    config: &mut Config,
    node: &CategoryNode,
    depth: usize,
    by_parent: &HashMap<&str, Vec<&NoteEntry>>,
    selected_note: Option<&str>,
    menu: &mut Option<CtxMenuState>,
    row_hovered: &mut bool,
) -> Option<PanelAction> {
    let mut action = None;
    for child in &node.children {
        let expanded = config.tree.expanded.contains(&child.rel);
        let selected = config.tree.selected == child.rel;
        let has_items = !child.children.is_empty()
            || by_parent
                .get(child.rel.as_str())
                .is_some_and(|list| !list.is_empty());

        let mut toggle = false;
        let mut row_clicked = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(depth as f32 * theme::TREE_INDENT);
            if has_items {
                let (rect, arrow_resp) =
                    ui.allocate_exact_size(Vec2::new(16.0, theme::ROW_HEIGHT), Sense::click());
                icons::paint_centered(
                    ui,
                    if expanded {
                        Icon::ChevronDown
                    } else {
                        Icon::ChevronRight
                    },
                    rect.center(),
                    12.0,
                    if selected {
                        theme::ACCENT
                    } else {
                        theme::TEXT_SECONDARY
                    },
                );
                if arrow_resp.clicked() {
                    toggle = true;
                }
            } else {
                ui.add_space(16.0);
            }
            let response = selectable_row(ui, &child.name, selected, Some(Icon::Folder));
            row_clicked = response.clicked();
            *row_hovered |= response.hovered();
            open_context_menu(ui, &response, CtxTarget::Category(child.rel.clone()), menu);
        });

        if row_clicked {
            // 点目录行＝选中该分类并就地展开/收起。
            action = Some(PanelAction::OpenCategory(child.rel.clone()));
        } else if toggle {
            action = Some(PanelAction::ToggleExpanded(child.rel.clone()));
        }

        if expanded {
            if let Some(list) = by_parent.get(child.rel.as_str()) {
                for note in list {
                    if let Some(result) =
                        note_row(ui, note, depth + 1, selected_note, menu, row_hovered)
                    {
                        action = Some(result);
                    }
                }
            }
            if let Some(result) = show_tree(
                ui,
                config,
                child,
                depth + 1,
                by_parent,
                selected_note,
                menu,
                row_hovered,
            ) {
                action = Some(result);
            }
        }
    }
    action
}
