# DeskMD UI 问题清单（基于 2026-12-11 实录截图核查）

> **修复状态（2026-12-11）**：下表问题已全部落地到源码并通过 `cargo build`（无警告）。两处与原始提议不同：
> 1. 弹窗采用 `ctx.show_viewport_immediate` 独立视口（不是 `show_viewport_deferred`），这样可以直接借用 `&mut SettingsDraft`，不必把状态塞进 `Arc<Mutex<>>`；
> 2. 原「分类树 40% + 笔记列表 42%」两格已按新需求合并为**一棵统一树**（点目录就地展开其文件），因此第 8、11 条的「分栏间距/树高自适应」改为「单滚动区 + 目录内联文件」。

> 每条含：现象 → 根因（文件:行）→ 修法。P0 必须修，P1 影响观感，P2 打磨项。

## P0 — 功能/布局错误

### 1. 设置弹窗被塞进小面板，宽度被压到约 200px

- **现象**：弹窗内所有输入框被截断成 `D:\wodc…`，弹窗几乎铺满整个窄面板。
- **根因**：`src/app.rs:574` 在面板 viewport 的 `ui()` 里调用 `show_settings(&ctx, …)`，`egui::Window` 被限制在当前 viewport（200px 宽）内，`min_width(340)` 无法生效。
- **修法**：设置弹窗改为独立 viewport —— `ctx.show_viewport_deferred(settings_viewport_id, ViewportBuilder::default().with_inner_size([340.0, 520.0]).with_resizable(false).with_decorations(false), …)`，不要托管在面板 viewport 里。

### 2. 设置弹窗出现两个「设置」标题

- **现象**：系统/egui 窗口标题栏一个「设置」，弹窗内又画了一个「设置」。
- **根因**：`dialogs.rs:224` `egui::Window::new("设置")` 自带标题栏；`dialogs.rs:232` 又调 `dialog_header(ui, "设置", …)`。
- **修法**：`.title_bar(false)` 关掉原生标题栏，只保留自绘 header（与规范 3.10 一致）。

### 3. 遮罩画在了弹窗自己身上，导致弹窗内部发灰

- **现象**：设置弹窗内部整体偏灰，背后的面板并没有变暗。
- **根因**：`dialogs.rs:22-29` `dim_background` 用 `ui.max_rect()`，此时 `ui` 已是弹窗内容区，等于在弹窗矩形内铺了 28% 黑。
- **修法**：遮罩要在**父窗口**层面画 —— 在面板 `ui` 里、弹窗渲染之前，用 `ui.ctx().input(|i| i.viewport().inner_rect)` 取整个窗口矩形铺 `from_black_alpha(46)`。

### 4. 复选框方框在上、文字在下，纵向堆叠

- **现象**：`☑` 一行、`始终置顶` 另起一行，整个弹窗被撑得很高。
- **根因**：`dialogs.rs:32-65` `checkbox()` 里 `allocate_exact_size(14×14)` 之后直接 `ui.label(label)`，两者是顺排的两个控件。
- **修法**：整体包进 `ui.horizontal(|ui| { 方框; ui.add_space(6.0); 标签 })`，行高固定 20px。

### 5. 小面板底部操作行与 Git 栏没贴底

- **现象**：Git 栏下方留大片空白，两个底部块浮在面板中部。
- **根因**：`panel.rs:216` 直接 `allocate_ui(BOTTOM_BLOCK_HEIGHT)` 紧接内容之后分配；`panel.rs:292-294` 的补白放在了底部块**之后**。
- **修法**：把 `ui.add_space(bottom_top - ui.cursor().min.y)` 移到分配底部块**之前**；或直接用 `egui::TopBottomPanel::bottom("panel_bottom")` 承载操作行 + Git 栏。

### 6. 笔记列表选中态永远不亮

- **现象**：点开笔记后列表没有任何高亮行。
- **根因**：`panel.rs:199` `selectable_row(ui, row_id, &note.title, false)` —— `selected` 硬编码 `false`，三态配色代码（`panel.rs:528-536`）成了死代码。
- **修法**：传入当前打开笔记的 `rel_path` 比较结果；配置里加 `selected_note: Option<String>`。

## P1 — 视觉不达标

### 7. 分段控件没有轨道，看起来像纯文字 tab

- **根因**：`note_window.rs:70` 注释写明「BAR_BG 底（与工具栏同色）」，实际未绘制 `#E9E9EE` 轨道。
- **修法**：先画 6px 圆角 `#E9E9EE` 轨道、内边距 2px，再在其中排三段；激活段 `SURFACE` + 4px 圆角。

### 8. 「已保存」和「Ctrl+S 保存」粘连

- **现象**：渲染成 `● 已保存Ctrl+S 保存`。
- **根因**：`note_window.rs:71` `ui.spacing_mut().item_spacing.x = 2.0` 作用于整行，未在分段组结束后恢复。
- **修法**：只在分段组 `ui.scope` 内设 2.0；出组后设回 `theme::SPACING_ITEM_X`(6)，状态与快捷键之间再 `add_space(8.0)`。

### 9. 预览卡片看不出边界

- **根因**：`note_window.rs:217-223` 卡片 `SURFACE`(#FFFFFF) 直接铺在 `BACKGROUND`(#F6F6F8) 上，对比度≈0。
- **修法**：卡片加 1px `SEPARATOR` 描边；或把窗口底色压深到 `#F0F0F3`。

### 10. 工具栏右侧又显示一遍文件名

- **现象**：标题栏 `blender/Blender 挤出模式详解 - DeskMD`，工具栏右侧重复 `blender/Blender 挤出模式详解`。
- **根因**：`note_window.rs:133-139`。
- **修法**：删掉工具栏右侧标题，位置让给保存状态；文件名只在系统标题栏出现。

### 11. 分类树与笔记列表无分隔，树区空档过大

- **现象**：分类和笔记视觉上连成一片；只有 2 个分类时中间留一大段空白。
- **根因**：`panel.rs:164-213` 两区按固定 40:42 切分，中间无分隔线。
- **修法**：两区之间加 1px `SEPARATOR`；树区高度改为 `min(内容高度, top_h * 0.4)`，剩余给列表。

### 12. 搜索框图标与占位文字过挤

- **根因**：`panel.rs:150` 图标用绝对坐标绘制，未与 `TextEdit` 的文本起点对齐。
- **修法**：图标 12px 居中于 `rect.center().y`，占位文字左内边距 ≥ 图标宽 + 6px（`Margin::symmetric(22, 0)`）。

## P2 — 打磨

### 13. 设置弹窗字段标签与输入框挤在同一行

- 规范 3.10 要求「标签在上、输入框整行」。
- **根因**：`dialogs.rs:78-90` `path_field` 用 `ui.horizontal` 把 label 与 input 并排，且 `desired_width(available - 34)` 在横向布局里越算越窄。
- **修法**：改为纵向 —— `ui.label(标签)` 一行，`ui.horizontal(输入框 + 浏览按钮)` 一行。

### 14. 设置弹窗内容过高，小屏会溢出

- **修法**：`dlg_body` 外层套 `ScrollArea::vertical().max_height(420.0)`。

### 15. 「未连接 Git」缺少下一步引导

- 状态文案是 `TEXT_TERTIARY` 且不可点。
- **修法**：右侧加「连接仓库」文字按钮，直接聚焦到 Git 分区的远端地址输入框。

### 16. 预览正文行宽过长

- 800px 全宽正文单行约 90+ 汉字，可读性差。
- **修法**：预览内容限宽 640px 居中（或按 `available_width * 0.8` 上限）。

### 17. 弹窗期阻断底层交互

- 当前遮罩只是视觉层，弹窗打开时面板仍可点击。
- **修法**：遮罩用一个 `Sense::click_and_drag()` 的全屏 `allocate_rect` 吃掉鼠标事件。

---

## 修复优先级建议

1. 先修 1–4（设置弹窗整体不可用，是最刺眼的问题）。
2. 再修 5、6（面板贴底 + 选中态，属核心交互缺失）。
3. 然后 7–9（工具栏与预览的观感差距）。
4. 最后 10–17。
