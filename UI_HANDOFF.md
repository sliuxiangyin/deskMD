# DeskMD UI 开发交接说明（给 AI / Rust 工程师）

> 目标框架：egui / eframe 0.37，Windows 常驻轻量 Markdown 便签。
> 本文件是落地入口；完整状态表与排版细节见 `UI_DESIGN_SPEC.md`，可视原型见 `ui_prototype.html`，图标源见 `ui_icons.svg`。

## 1. 交付文件清单

| 文件 | 作用 |
| :--- | :--- |
| `ui_prototype.html` | 高保真原型：小面板 + 大窗口同页对照，内联全部 SVG 图标，浏览器直接打开 |
| `ui_icons.svg` | 独立图标库（16×16 viewBox，stroke 风格），symbol id 见第 5 节 |
| `UI_DESIGN_SPEC.md` | 完整规范：颜色 / 字号 / 圆角 / 间距 / 各组件五态 / 布局标注 / 落地清单 |
| `UI_HANDOFF.md` | 本文件，开发入口与速查表 |

代码落点：常量进 `src/ui/theme.rs`；小面板 `src/ui/panel.rs`；大窗口 `src/ui/note_window.rs`；Markdown 渲染 `src/ui/markdown.rs`。

## 2. 设计语言

克制的浅色工作台：中性灰阶铺底，系统蓝只用于选中 / 强调 / 链接；状态色（红绿橙）只承担保存与 Git 状态。层级靠间距和底色，不靠描边、阴影或动画。普通控件无阴影，阴影只给窗口和弹出层。

## 3. Token 速查

### 3.1 颜色（hex，唯一色值，一一映射到 `theme.rs` 常量）

| Token | Hex | 角色 |
| :--- | :--- | :--- |
| `ACCENT` | `#007AFF` | 强调、选中图标、链接、主按钮 |
| `ACCENT_HOVER` | `#2B8CFF` | 主按钮 hover |
| `ACCENT_PRESSED` | `#0066D6` | 主按钮按下 |
| `ACCENT_TINT` | `#E7F1FF` | 列表 / 树选中行浅蓝底 |
| `ACCENT_TINT_PRESSED` | `#D6E8FF` | 选中行按下 |
| `ACCENT_ON` | `#FFFFFF` | 蓝底文字 |
| `BACKGROUND` | `#F6F6F8` | 窗口 / 面板底色 |
| `SURFACE` | `#FFFFFF` | 输入框、预览卡片、次按钮 |
| `BAR_BG` | `#EEEEF1` | 标题条、工具栏、分段轨道 |
| `HOVER_BG` | `#ECECF0` | 控件 hover 填充 |
| `SEPARATOR` | `#DADADD` | 1px 描边、分隔线 |
| `BORDER_HOVER` | `#C7C7CC` | 输入框 hover 描边 |
| `CODE_BG` | `#F0F0F3` | 行内代码、代码块 |
| `TEXT_PRIMARY` | `#1C1C1E` | 正文 |
| `TEXT_SECONDARY` | `#86868B` | 次要文字、未激活图标 |
| `TEXT_TERTIARY` | `#AEAEB2` | 占位符、空状态、快捷键 |
| `MAC_RED` | `#FF3B30` | 错误、删除图标 hover |
| `MAC_GREEN` | `#28A745` | 已保存、已同步 |
| `MAC_ORANGE` | `#FF9500` | 未保存、警告、可拉取 |

### 3.2 尺寸

| 项 | 值 |
| :--- | :--- |
| 窗口圆角 | 10px |
| 控件圆角 | 6px |
| 行 / 图标按钮圆角 | 5px |
| 分段激活段圆角 | 4px |
| 行高 | 22px |
| 搜索框高 | 26px |
| 标题条高 | 28px |
| 工具栏高 | 34px |
| 控件间距 | 水平 6 / 垂直 5 |
| 按钮内边距 | 水平 8 / 垂直 4 |
| 树缩进 | 12px / 层级 |
| 预览内边距 | 水平 14 / 垂直 10 |
| 分栏间距 | 8px |

### 3.3 字号

正文 / 列表 13px；元信息 12px；占位 12px；状态与快捷键 11px；编辑区等宽 13px；预览 H1 20 / H2 16 / H3 14 / H4 13 strong；代码 12px 等宽。

## 4. 布局与组件要点

### 4.1 小面板 224×500（自上而下）

0. **窗口与边距**：默认 224×500，最小 224×240（再窄 Git 栏会被挤压）；内容区左右各 8px 内边距（在面板外层套 `Frame::inner_margin(left/right = PANEL_MARGIN_X)`），标题条、搜索框、树行高亮、Git 栏都内缩，不贴窗口边缘。
1. **标题条** 28px，`BAR_BG`；左侧 `DeskMD` 12px 次要灰；右侧置顶 / 锁定 / 最小化三个 28×20 图标按钮，`frame(false)`，图标统一 `TEXT_SECONDARY`，hover 铺 `HOVER_BG`。**不画 macOS 三色圆点。**
2. **搜索框** 26px 白底，默认描边 `SEPARATOR`，hover `BORDER_HOVER`，聚焦 `ACCENT`；占位 `搜索标题…`。
3. **统一树**（占满搜索框到 Git 栏之间的全部高度，单个 `ScrollArea::vertical`）：目录与文件同处一棵树，点目录行即就地展开其文件，不再分「分类树 + 笔记列表」两格。目录行 = `[16px 箭头][12px 文件夹图标] 名称`；文件行 = 跳过 16px 箭头位后 `[12px 文档图标] 标题`，图标与上级目录图标同列。行内**不放**常驻删除按钮。行高 22px；选中行 `ACCENT_TINT` 底、图标转 `ACCENT`。
4. **搜索态**：输入关键词后放弃树形，改为扁平结果列表（全库标题索引匹配），行样式同上；无结果显示 `（没有匹配的笔记）`。
5. **没有底部操作图标行**：新建入口全部收进右键菜单（见 3.11），设置齿轮移到标题条右侧（20×20，与置顶/锁定/最小化同排）。
6. **Git 底部栏**：顶部 1px `SEPARATOR`，行高 24px + 上下各 6px 内边距（底部区块按 37px 预留）；左侧 12px 分支图标**独占 12×12 槽位** + 分支名 + 状态点 / 文案（超长截断）；右侧拉取 / 推送 / 同步三个 22×22 图标按钮。整个底部块用**固定矩形**落在 `bottom_top..面板底边`（`scope_builder(UiBuilder::new().max_rect(block_rect))`），并在块内把 `item_spacing.y` 置 0——若靠「光标 + add_space + allocate_ui」堆，egui 会在每个元素间插 4px 间距，累计 8~12px 把 Git 行顶出窗口底边。

**右键菜单（唯一的新建 + 删除入口）**：行上或树区空白处右键弹出菜单——文件夹/文件行是「新建文档 / 新建文件夹 / 分隔线 / 删除」，空白处只有两项新建，12px 垃圾桶图标 + 13px 文字同为 `MAC_RED`，hover 铺 `HOVER_BG`；点它再弹确认框，确认后才删文件。分类下有笔记时提示先移出子项。菜单用自绘 `Area`（`Order::Foreground` + 固定 120 宽 + `Frame` 白底/1px 描边/圆角 8/投影），不要用 `Response::context_menu`——默认菜单会被拉伸到整条面板宽、底色也压不住。

**Git 状态**：绿点 `已同步`；橙点 `有未提交` / `可拉取` / `待推送`；红点 `同步失败`；执行中 `同步中…`（无圆点、按钮置灰）；未初始化仓库显示 `未连接 Git`，按钮置灰。三个按钮**真实执行** `git` CLI：`src/git/mod.rs` 封装 `git -C <repo>`（`GIT_TERMINAL_PROMPT=0`、`GIT_ASKPASS=echo`，禁止后台线程弹认证卡死），拉取 `--ff-only`、推送 `add -A` + 有差异才 `commit` + `push`、同步再带 `--rebase`；命令在 `thread::spawn` 里跑，结果经 `git_tx/git_rx` 回主线程，失败取 stderr 首行写状态文字。启动探测一次、`auto_pull` 探测后自动拉、`auto_push` 在自动保存写盘后 10s 节流推送；拉取成功后必须重扫树与索引，否则远端新增的笔记不会出现。

### 4.2 大窗口 800×600

- 系统标题栏由 OS 绘制，不可改。
- **工具栏** 34px `BAR_BG`：左侧分段控件（编辑 / 分栏 / 预览），轨道 `SEGMENT_TRACK #E3E3E8` 圆角 6、内边距 2，激活段白底；竖分隔线后接保存状态 + `Ctrl+S 保存`；右侧**不放**文档标题（系统标题栏已有，避免重复）。
- **内容区**：编辑态等宽源码；分栏态左右等宽两栏、间距 8px；预览态白底卡片圆角 6、内边距 14/10。
- 保存状态：绿 `已保存` / 橙 `保存中…`·`有未保存更改` / 红 错误文案。

### 4.3 弹窗（设置 / 新建文件夹 / 删除确认）

- **遮罩**：所属窗口铺满 `from_black_alpha(46)` 纯色，不做模糊；弹窗居中，`SURFACE` 底、圆角 10、1px `SEPARATOR` 描边、`popup_shadow`。
- **标题栏**：高 36px，标题 13px strong 左对齐；右侧 24×24 关闭按钮，hover 铺 `HOVER_BG`。
- **设置弹窗**（宽 340，高约 460）：
  - 通用：笔记库文件夹（路径输入 + 浏览按钮）；复选框「始终置顶」「锁定面板位置」。
  - Git 仓库：仓库路径（输入 + 浏览）、远端地址、默认分支（默认 `main`）；复选框「保存后自动推送」「启动时自动拉取」；状态行复用 4.1 的 Git 状态配色。
  - 底部：`取消` 次按钮、`确定` 主按钮。
- **新建文件夹对话框**（宽 280，高 168）：提示语 `在「父文件夹」下创建子文件夹：` → 名称输入框 → 错误行（`MAC_RED` 11px）→ `取消` / `创建` 主按钮。
- 复选框：14×14 圆角 4，未选中白底 `SEPARATOR` 描边，选中 `ACCENT` 底 + 白色对勾；标签 13px。
- 输入框同搜索框三档描边（默认 `SEPARATOR` / hover `BORDER_HOVER` / 聚焦 `ACCENT`），高 26px 圆角 6。

### 4.4 Markdown 预览排版

见 `UI_DESIGN_SPEC.md` 3.9 节：标题层级、引用（灰斜体 + 左缩进 12，不画竖线）、行内代码 `CODE_BG` 圆角 3、代码块 `CODE_BG` 圆角 6 内边距 10、链接 `ACCENT`、列表缩进 14。v0.1 不做语法高亮。

## 5. 图标清单（SVG symbol id → Unicode 回退）

> 原型用 SVG；**egui v0.1 没有 SVG / 自定义字体图标管线**，落地时先用回退字符渲染；后续引入图标资源再替换为 `ui_icons.svg` 中的同款线性图标。图标统一 1.5px 描边、圆角线帽、`currentColor` 着色。

| symbol id | 语义 | 位置 | 尺寸 | Unicode 回退 | 备选 |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `i-pin` | 置顶 | 标题条 | 14px | `⌃` | `▲` |
| `i-lock` | 锁定 | 标题条 | 14px | `▣` | `◼` |
| `i-minimize` | 最小化到托盘 | 标题条 | 14px | `─` | `_` |
| `i-search` | 搜索 | 搜索框 | 12px | `⌕` | `⌖` |
| `i-chevron-right` | 分类折叠 | 树行首 | 12px | `›` | `▸` |
| `i-chevron-down` | 分类展开 | 树行首 | 12px | `⌄` | `▾` |
| `i-note` | 新建文档 | 右键菜单 | 12px | `+` | `＋` |
| `i-folder` | 新建文件夹 | 右键菜单 | 12px | `+` | `☰` |
| `i-gear` | 设置 | 标题条 | 14px | `⚙` | `⋯` |
| `i-trash` | 删除 | 行右键菜单项 | 12px | `🗑` | `✕` |
| `i-download` | 拉取 | Git 栏 | 12px | `⬇` | `↓` |
| `i-upload` | 推送 | Git 栏 | 12px | `⬆` | `↑` |
| `i-refresh` | 同步（拉取+推送） | Git 栏 | 12px | `↻` | `⟳` |
| `i-branch` | 当前分支 | Git 栏左 | 12px | `⑆` | `⎇` |
| `i-close` | 关闭弹窗 | 弹窗标题栏 | 12px | `✕` | `×` |
| `i-check` | 复选框选中对勾 | 复选框内 | 12px | `✓` | `√` |
| `i-folder-open` | 浏览路径 | 路径输入框右侧 | 12px | `☰` | `…` |

## 6. egui 落地约束（硬性）

**可以做**：纯色矩形、四角圆角、1px `Stroke`、窗口 / 弹出层阴影、文字字号 / 粗细 / 斜体 / 删除线 / 等宽、行 / 列 / 网格 / 滚动区 / 分隔线、各状态配色、圆点与短线等简单几何、Unicode 符号。

**不要做**：背景模糊 / 毛玻璃、渐变 / 发光 / 控件投影、过渡动画与缓动、自定义字体文件、SVG 图标资源管线（v0.1）、彩色 emoji 图标、可拖拽分割条、三栏及以上、绝对定位与 z-index、复杂图文混排。

## 7. 实现顺序建议

1. `theme.rs`：按第 3 节补齐 Token 常量与 `Visuals`（浅色、窗口圆角、窗口阴影）。
2. `panel.rs`：标题条（含设置齿轮）→ 搜索框 → 统一树（目录内联文件）→ Git 栏（贴底、行高 24）；新建/删除都走右键菜单（行上 + 空白处）。
3. `note_window.rs`：工具栏分段控件（`SEGMENT_TRACK` 轨道）→ 三态内容区切换 → 保存状态。
4. `markdown.rs`：标题 / 段落 / 引用 / 行内代码 / 代码块 / 列表 / 链接 / 分隔线 / 表格样式。
5. 弹窗：设置弹窗（通用 + Git 配置）、新建文件夹对话框都要跑在**独立 viewport**里（面板仅 224px 宽，`egui::Window` 会被裁死）；遮罩在面板层画并吃掉点击，复选框横向排布、字段标签独立成行。
6. 状态接线：选中行铺色不用默认 `selection` 蓝底白字；Git 命令结果回填状态文案。

## 8. 应用图标

资源在 `assets/icon/`：`deskmd-1024/512/256/128/64/48/32/16.png`（透明圆角，圆角半径 22.37%）、`deskmd.ico`（256/128/64/48/32/16 六尺寸打包）、`deskmd-source-1536.png`（原始大图，改色用）、`deskmd.rc`（图标 + 版本信息）。

三处接入，都指向同一张图：

- **exe 文件图标**：`build.rs` 用 `embed-resource` 把 `deskmd.rc` 编进资源段。`deskmd.rc` 必须存成 **UTF-16LE（带 BOM）**，否则中文 `FileDescription` 变成乱码（rc.exe 按 ANSI 代码页读 UTF-8 文件）。
- **窗口 / 任务栏 / Alt-Tab**：`ui::note_window::app_icon()` 解码内嵌的 `deskmd-64.png` 成 `egui::IconData`，在 `panel_viewport`、笔记窗口、模态弹窗三处 `ViewportBuilder::with_icon(...)`。
- **托盘**：`platform::tray::make_icon()` 解码 `deskmd-32.png` 交给 `tray_icon`。

`image` 依赖只开 `png` feature（`default-features = false`），仅用于这三处解码，不引入其它编解码器。


