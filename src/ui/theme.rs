//! DeskMD 视觉 Token 与 egui 主题（严格对应 UI_DESIGN_SPEC.md 第 2 节）。
//!
//! 设计语言：克制的浅色工作台——中性灰阶铺底，系统蓝只用于选中 / 强调 / 链接。
//! 所有颜色集中在此，egui 多 viewport 共享 Context，启动时应用一次即可覆盖全部窗口。
//!
//! 注意：列表 / 树的选中态不用 egui 默认 selection（蓝底白字），
//! 而是在组件层用 ACCENT_TINT 手动铺底、文字保持 TEXT_PRIMARY。
//!
//! 部分 Token 属于 spec 定义的完整色板 / 尺寸体系，当前组件尚未全部用到，
//! 保留以保证设计规范完整、后续 M2/M3 可直接引用。
#![allow(dead_code)]

use egui::style::{Selection, WidgetVisuals, Widgets};
use egui::{Color32, CornerRadius, Shadow, Stroke, Theme, Visuals};

// ---- 颜色 Token（UI_DESIGN_SPEC.md 2.1）----
/// 系统蓝：强调、选中图标、链接、主按钮、聚焦描边
pub const ACCENT: Color32 = Color32::from_rgb(0, 122, 255);
/// 主按钮 hover 底色
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(43, 140, 255);
/// 主按钮按下底色
pub const ACCENT_PRESSED: Color32 = Color32::from_rgb(0, 102, 214);
/// 列表行 / 树节点选中态浅蓝底
pub const ACCENT_TINT: Color32 = Color32::from_rgb(231, 241, 255);
/// 选中行按下态底色
pub const ACCENT_TINT_PRESSED: Color32 = Color32::from_rgb(214, 232, 255);
/// 蓝底之上的文字 / 图标
pub const ACCENT_ON: Color32 = Color32::from_rgb(255, 255, 255);
/// 窗口清屏底、面板底色
pub const BACKGROUND: Color32 = Color32::from_rgb(246, 246, 248);
/// 输入框、预览卡片、次按钮、激活分段
pub const SURFACE: Color32 = Color32::from_rgb(255, 255, 255);
/// 标题条、工具栏
pub const BAR_BG: Color32 = Color32::from_rgb(238, 238, 241);
/// 分段控件轨道底：比 BAR_BG 深一档，保证控件边界可见（spec 3.7）
pub const SEGMENT_TRACK: Color32 = Color32::from_rgb(227, 227, 232);
/// 控件 hover 填充
pub const HOVER_BG: Color32 = Color32::from_rgb(236, 236, 240);
/// 1px 描边、分隔线
pub const SEPARATOR: Color32 = Color32::from_rgb(218, 218, 222);
/// 输入框 hover 描边（比默认深一档）
pub const BORDER_HOVER: Color32 = Color32::from_rgb(199, 199, 204);
/// 行内代码、代码块、等宽区域底
pub const CODE_BG: Color32 = Color32::from_rgb(240, 240, 243);
/// 正文、标题、默认文字
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(28, 28, 30);
/// 次要文字、未激活图标、元信息
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(134, 134, 139);
/// 占位符、空状态、快捷键提示
pub const TEXT_TERTIARY: Color32 = Color32::from_rgb(174, 174, 178);
/// 错误、保存失败
pub const MAC_RED: Color32 = Color32::from_rgb(255, 59, 48);
/// 已保存、成功、绿色圆点
pub const MAC_GREEN: Color32 = Color32::from_rgb(40, 167, 69);
/// 未保存 / 保存中、警告、橙色圆点
pub const MAC_ORANGE: Color32 = Color32::from_rgb(255, 149, 0);

// ---- 圆角 Token（2.3）----
/// 大窗口圆角
pub const RADIUS_WINDOW: u8 = 10;
/// 按钮、输入框、工具栏、代码块、预览卡片
pub const RADIUS_WIDGET: u8 = 6;
/// 列表行、树节点行、图标按钮 hover 底
pub const RADIUS_ROW: u8 = 5;
/// 分段控件内部激活段
pub const RADIUS_SEGMENT: u8 = 4;
/// 行内代码底色圆角
pub const RADIUS_CODE_INLINE: u8 = 3;

// ---- 间距与尺寸 Token（2.4）----
pub const SPACING_ITEM_X: f32 = 6.0;
pub const SPACING_ITEM_Y: f32 = 5.0;
pub const SPACING_BUTTON_X: f32 = 8.0;
pub const SPACING_BUTTON_Y: f32 = 4.0;
pub const PANEL_MARGIN_X: f32 = 8.0;
pub const PANEL_MARGIN_Y: f32 = 6.0;
pub const ROW_HEIGHT: f32 = 22.0;
pub const SEARCH_HEIGHT: f32 = 26.0;
pub const TITLEBAR_HEIGHT: f32 = 28.0;
pub const TOOLBAR_HEIGHT: f32 = 34.0;
pub const TREE_INDENT: f32 = 12.0;
pub const PREVIEW_PADDING_X: f32 = 14.0;
pub const PREVIEW_PADDING_Y: f32 = 10.0;
pub const SPLIT_GUTTER: f32 = 8.0;

// ---- 字号 Token（2.2）----
pub const FONT_APP_TITLE: f32 = 13.0;
pub const FONT_BODY: f32 = 13.0;
pub const FONT_META: f32 = 12.0;
pub const FONT_HINT: f32 = 12.0;
pub const FONT_STATUS: f32 = 11.0;
pub const FONT_EDITOR: f32 = 13.0;
pub const FONT_H1: f32 = 20.0;
pub const FONT_H2: f32 = 16.0;
pub const FONT_H3: f32 = 14.0;
pub const FONT_H4: f32 = 13.0;
pub const FONT_CODE: f32 = 12.0;

// ---- 兼容旧代码的别名（panel / note_window 逐步迁移后可移除）----
pub const TITLEBAR_BG: Color32 = BAR_BG;
pub const WIDGET_RADIUS: u8 = RADIUS_WIDGET;
pub const WINDOW_RADIUS: u8 = RADIUS_WINDOW;

/// 构造 DeskMD 浅色视觉。
pub fn mac_light_visuals() -> Visuals {
    let separator_stroke = Stroke::new(1.0, SEPARATOR);

    Visuals {
        dark_mode: false,
        override_text_color: None,
        weak_text_color: Some(TEXT_SECONDARY),
        widgets: Widgets {
            // 非交互文本 / 分隔线
            noninteractive: WidgetVisuals {
                weak_bg_fill: BACKGROUND,
                bg_fill: BACKGROUND,
                bg_stroke: separator_stroke,
                fg_stroke: Stroke::new(1.0, TEXT_PRIMARY),
                corner_radius: CornerRadius::same(RADIUS_WIDGET),
                expansion: 0.0,
            },
            // 次按钮：白底 + SEPARATOR 描边
            inactive: WidgetVisuals {
                weak_bg_fill: SURFACE,
                bg_fill: SURFACE,
                bg_stroke: separator_stroke,
                fg_stroke: Stroke::new(1.0, TEXT_PRIMARY),
                corner_radius: CornerRadius::same(RADIUS_WIDGET),
                expansion: 0.0,
            },
            // hover：HOVER_BG，文字 TEXT_PRIMARY（不再是蓝底蓝字）
            hovered: WidgetVisuals {
                weak_bg_fill: HOVER_BG,
                bg_fill: HOVER_BG,
                bg_stroke: separator_stroke,
                fg_stroke: Stroke::new(1.0, TEXT_PRIMARY),
                corner_radius: CornerRadius::same(RADIUS_WIDGET),
                expansion: 0.0,
            },
            // active（按下）：浅蓝按压底，文字保持深色
            active: WidgetVisuals {
                weak_bg_fill: ACCENT_TINT_PRESSED,
                bg_fill: ACCENT_TINT_PRESSED,
                bg_stroke: Stroke::new(1.0, BORDER_HOVER),
                fg_stroke: Stroke::new(1.0, TEXT_PRIMARY),
                corner_radius: CornerRadius::same(RADIUS_WIDGET),
                expansion: 0.0,
            },
            open: WidgetVisuals {
                weak_bg_fill: HOVER_BG,
                bg_fill: HOVER_BG,
                bg_stroke: separator_stroke,
                fg_stroke: Stroke::new(1.0, TEXT_PRIMARY),
                corner_radius: CornerRadius::same(RADIUS_WIDGET),
                expansion: 0.0,
            },
        },
        // 仅用于文本选中；树 / 列表行选中由组件层手动铺 ACCENT_TINT。
        selection: Selection {
            bg_fill: ACCENT,
            stroke: Stroke::new(1.0, ACCENT_ON),
        },
        hyperlink_color: ACCENT,
        faint_bg_color: CODE_BG,
        extreme_bg_color: SURFACE,
        text_edit_bg_color: Some(SURFACE),
        code_bg_color: CODE_BG,
        warn_fg_color: MAC_ORANGE,
        error_fg_color: MAC_RED,
        window_corner_radius: CornerRadius::same(RADIUS_WINDOW),
        window_shadow: Shadow {
            offset: [4, 8],
            blur: 16,
            spread: 0,
            color: Color32::from_black_alpha(36),
        },
        window_fill: BACKGROUND,
        window_stroke: separator_stroke,
        window_highlight_topmost: false,
        menu_corner_radius: CornerRadius::same(RADIUS_WIDGET),
        panel_fill: BACKGROUND,
        popup_shadow: Shadow {
            offset: [4, 8],
            blur: 12,
            spread: 0,
            color: Color32::from_black_alpha(48),
        },
        resize_corner_size: 12.0,
        button_frame: true,
        collapsing_header_frame: false,
        indent_has_left_vline: false,
        striped: false,
        ..Visuals::light()
    }
}

/// 在启动时应用到 Context：强制浅色，不跟随系统深色模式。
pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(Theme::Light);
    ctx.set_visuals_of(Theme::Light, mac_light_visuals());

    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(SPACING_ITEM_X, SPACING_ITEM_Y);
        style.spacing.button_padding = egui::vec2(SPACING_BUTTON_X, SPACING_BUTTON_Y);
        style.spacing.window_margin = egui::Margin::same(10);
        style.spacing.indent = TREE_INDENT;
    });
}
