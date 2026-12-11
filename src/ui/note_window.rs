//! 笔记大窗口：编辑 / 分栏 / 预览三态、保存状态、Markdown 渲染。
//! 严格按 UI_DESIGN_SPEC.md 第 3.7 / 3.8 / 4.2 节实现。

use crate::config::ViewMode;
use crate::state::{SaveStatus, SharedNote, WindowEvent};
use crate::ui::{markdown, theme};
use egui::viewport::{ViewportBuilder, ViewportCommand};
use egui::{Color32, Pos2, RichText, TextEdit, TextStyle, Ui, Vec2, ViewportClass, ViewportId};
use std::sync::mpsc::Sender;

/// 内嵌的应用图标（64×64 PNG，构建时编进二进制），供各 viewport 设置窗口/任务栏图标。
pub fn app_icon() -> egui::IconData {
    let bytes = include_bytes!("../../assets/icon/deskmd-64.png");
    let decoded = image::load_from_memory(bytes).expect("内嵌图标解码失败");
    let rgba = decoded.to_rgba8();
    egui::IconData {
        rgba: rgba.as_raw().clone(),
        width: rgba.width(),
        height: rgba.height(),
    }
}

/// 在主 viewport 的每帧调用，声明所有已打开笔记的 deferred viewport。
pub fn show_all(
    ctx: &egui::Context,
    windows: &std::collections::HashMap<String, SharedNote>,
    window_tx: &Sender<WindowEvent>,
) {
    for shared in windows.values() {
        let (viewport_id, builder) = {
            let note = shared.lock().expect("note state lock poisoned");
            let mut builder = ViewportBuilder::default()
                .with_title(format!("{} - DeskMD", note.title()))
                .with_icon(app_icon())
                .with_resizable(true)
                .with_inner_size(Vec2::new(note.initial_size[0], note.initial_size[1]));
            if let Some(pos) = note.initial_pos {
                builder = builder.with_position(Pos2::new(pos[0], pos[1]));
            }
            (note.viewport_id, builder)
        };

        let note_for_cb = shared.clone();
        let tx = window_tx.clone();
        ctx.show_viewport_deferred(
            viewport_id,
            builder,
            move |ui: &mut Ui, class: ViewportClass| {
                if class == ViewportClass::Deferred {
                    let close = ui.input(|i| i.viewport().close_requested());
                    if close {
                        let mut note = note_for_cb.lock().expect("note state lock poisoned");
                        note.request_close = true;
                        let _ = tx.send(WindowEvent::Close(note.rel_path.clone()));
                        ui.ctx()
                            .send_viewport_cmd_to(viewport_id, ViewportCommand::CancelClose);
                    }
                }
                render_window(ui, &note_for_cb);
            },
        );
    }
}

fn render_window(ui: &mut Ui, shared: &SharedNote) {
    let (_title, save_status, error, mode) = {
        let note = shared.lock().expect("note state lock poisoned");
        (
            note.title().to_owned(),
            note.save_status,
            note.error.clone(),
            note.mode,
        )
    };

    // ---- 工具栏：34px，BAR_BG 底，自绘分段轨道 ----
    let toolbar = egui::Frame::new()
        .fill(theme::BAR_BG)
        .corner_radius(egui::CornerRadius::same(theme::RADIUS_WIDGET))
        .inner_margin(egui::Margin::symmetric(10, 5));
    toolbar.show(ui, |ui| {
        ui.horizontal(|ui| {
            // 分段控件：先铺 SEGMENT_TRACK 轨道（6px 圆角 + 2px 内边距），
            // 激活段用 SURFACE 覆盖，控件边界才看得清。
            let seg_w = 46.0;
            let seg_h = 22.0;
            let track_pad = 2.0;
            let track_w = seg_w * 3.0 + 2.0 * 2.0 + track_pad * 2.0;
            let track_h = seg_h + track_pad * 2.0;
            let (track_rect, _) =
                ui.allocate_exact_size(Vec2::new(track_w, track_h), egui::Sense::hover());
            ui.painter().rect_filled(
                track_rect,
                egui::CornerRadius::same(theme::RADIUS_SEGMENT),
                theme::SEGMENT_TRACK,
            );
            let inner = track_rect.shrink(track_pad);
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(inner)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for candidate in [ViewMode::Edit, ViewMode::Split, ViewMode::Preview] {
                        let selected = mode == candidate;
                        // 手动分配矩形：先铺底色，再绘制文字，避免默认 Button 文字被后画的背景覆盖。
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::new(seg_w, seg_h), egui::Sense::click());
                        let bg = if selected {
                            theme::SURFACE
                        } else if response.hovered() || response.is_pointer_button_down_on() {
                            theme::HOVER_BG
                        } else {
                            Color32::TRANSPARENT
                        };
                        if bg != Color32::TRANSPARENT {
                            ui.painter().rect_filled(
                                rect,
                                egui::CornerRadius::same(theme::RADIUS_SEGMENT),
                                bg,
                            );
                        }
                        let text_color = if selected {
                            theme::TEXT_PRIMARY
                        } else {
                            theme::TEXT_SECONDARY
                        };
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            candidate.label(),
                            egui::FontId::proportional(theme::FONT_META),
                            text_color,
                        );
                        if response.clicked() && !selected {
                            let mut note = shared.lock().expect("note state lock poisoned");
                            note.mode = candidate;
                        }
                    }
                },
            );

            // 竖分隔线（左右各 8px）
            ui.add_space(8.0);
            ui.painter().vline(
                ui.cursor().min.x,
                egui::Rangef::new(ui.cursor().min.y - 4.0, ui.cursor().min.y + 18.0),
                egui::Stroke::new(1.0, theme::SEPARATOR),
            );
            ui.add_space(8.0);

            // 保存状态：6px 圆点 + 11px 文字；间距显式设置，避免与快捷键粘连。
            ui.spacing_mut().item_spacing.x = 4.0;
            let (dot_color, text_color) = save_status_colors(save_status);
            ui.label(RichText::new("●").size(6.0).color(dot_color));
            ui.label(
                RichText::new(save_status.label())
                    .size(theme::FONT_STATUS)
                    .color(text_color),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("Ctrl+S 保存")
                    .size(theme::FONT_STATUS)
                    .color(theme::TEXT_TERTIARY),
            );
            // 右侧不再重复文档标题（系统标题栏已有），避免信息冗余。
        });
        if let Some(error) = &error {
            ui.label(
                RichText::new(error)
                    .size(theme::FONT_STATUS)
                    .color(theme::MAC_RED),
            );
        }
    });

    ui.add_space(6.0);

    // ---- 内容区 ----
    match mode {
        ViewMode::Edit => editor(ui, shared),
        ViewMode::Preview => preview(ui, shared),
        ViewMode::Split => {
            // columns 之间用 split-gutter 作为间距。
            ui.columns(2, |columns| {
                columns[0].spacing_mut().item_spacing.x = theme::SPLIT_GUTTER;
                editor(&mut columns[0], shared);
                preview(&mut columns[1], shared);
            });
        }
    }

    // 采集几何变化。
    let rect = ui.ctx().input(|i| i.viewport().inner_rect);
    if let Some(rect) = rect {
        let mut note = shared.lock().expect("note state lock poisoned");
        if note.inner_rect != Some(rect) {
            note.inner_rect = Some(rect);
            note.geometry_changed_at = Some(std::time::Instant::now());
            note.save_geometry = true;
        }
    }
}

/// 保存状态四态配色（spec 3.8）。
fn save_status_colors(status: SaveStatus) -> (egui::Color32, egui::Color32) {
    match status {
        SaveStatus::Saved => (theme::MAC_GREEN, theme::MAC_GREEN),
        SaveStatus::Saving | SaveStatus::Dirty => (theme::MAC_ORANGE, theme::MAC_ORANGE),
    }
}

fn editor(ui: &mut Ui, shared: &SharedNote) {
    let mut content = {
        let note = shared.lock().expect("note state lock poisoned");
        note.content.clone()
    };
    // 编辑区：透明底（继承窗口 BACKGROUND），Monospace 13px，不套卡片。
    let response = ui.add(
        TextEdit::multiline(&mut content)
            .font(TextStyle::Monospace)
            .desired_width(f32::INFINITY)
            .desired_rows(20)
            .frame(egui::Frame::new()),
    );
    if response.changed() {
        let mut note = shared.lock().expect("note state lock poisoned");
        note.mark_edited(content);
    }
    let save_shortcut = ui.input(|i| i.key_pressed(egui::Key::S) && i.modifiers.ctrl);
    if save_shortcut {
        let mut note = shared.lock().expect("note state lock poisoned");
        note.force_save = true;
    }
}

fn preview(ui: &mut Ui, shared: &SharedNote) {
    let content = shared
        .lock()
        .expect("note state lock poisoned")
        .content
        .clone();
    // 预览卡片：SURFACE 底 + 1px SEPARATOR 描边，圆角 6，内边距 14/10。
    // 描边是必要的：白卡片压在 #F5F5F7 窗口底上，无描边时边界几乎不可见。
    egui::Frame::new()
        .fill(theme::SURFACE)
        .stroke(egui::Stroke::new(1.0, theme::SEPARATOR))
        .corner_radius(egui::CornerRadius::same(theme::RADIUS_WIDGET))
        .inner_margin(egui::Margin::symmetric(
            theme::PREVIEW_PADDING_X as i8,
            theme::PREVIEW_PADDING_Y as i8,
        ))
        .show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                markdown::render(ui, &content, &|url| {
                    tracing::info!(url, "打开外部链接");
                    if let Err(error) = webbrowser::open(url) {
                        tracing::error!(%error, "打开链接失败");
                    }
                });
            });
        });
}

/// 供 app 初始化主面板 viewport 使用。
pub fn panel_viewport(config: &crate::config::Config) -> ViewportBuilder {
    let mut builder = ViewportBuilder::default()
        .with_title("DeskMD")
        .with_icon(app_icon())
        .with_decorations(false)
        .with_resizable(!config.panel.locked)
        .with_window_level(if config.panel.always_on_top {
            egui::viewport::WindowLevel::AlwaysOnTop
        } else {
            egui::viewport::WindowLevel::Normal
        });
    builder = builder
        .with_inner_size(Vec2::new(config.panel.size[0], config.panel.size[1]))
        // 锁死下限：再窄底部 Git 栏和树行就会被挤压。
        .with_min_inner_size(Vec2::new(
            crate::config::PANEL_MIN_WIDTH,
            crate::config::PANEL_MIN_HEIGHT,
        ));
    if let Some(pos) = config.panel.pos {
        builder = builder.with_position(Pos2::new(pos[0], pos[1]));
    }
    builder
}

/// 由相对路径生成稳定的 viewport id。
pub fn viewport_id(rel: &str) -> ViewportId {
    ViewportId::from_hash_of(rel)
}
