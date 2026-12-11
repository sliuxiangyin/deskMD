# DeskMD

一个基于 Rust + egui/eframe 的 Windows 桌面常驻 Markdown 便签面板。

DeskMD 以小面板形式常驻桌面，通过全局热键快速唤起，支持 Markdown 渲染、笔记分类树、标题搜索、Git 同步状态提示，以及 Mac 风格浅色主题。

## 功能特性

- **桌面常驻小面板**：轻量无边框窗口，可拖拽、可调整大小，随时收起
- **全局热键**：一键唤起 / 隐藏便签面板
- **系统托盘**：托盘图标常驻，快速访问与退出
- **Markdown 笔记**：使用 pulldown-cmark 渲染，支持标题、列表、代码块等常用语法
- **Vault 管理**：选择一个文件夹作为笔记库，自动扫描分类树与标题索引
- **搜索**：按笔记标题快速定位
- **Git 状态**：后台线程检测笔记库的 Git 状态并显示
- **浅色主题**：克制的 Mac 风格设计语言，图标 / 排版细节见 `UI_DESIGN_SPEC.md`

## 构建

需要 Rust 1.85 或更高版本（见 `rust-toolchain.toml`）。

```bash
cargo build --release
```

构建产物位于 `target/release/deskmd.exe`。

## 项目结构

| 路径 | 说明 |
| :--- | :--- |
| `src/app.rs` | 应用主逻辑与状态 |
| `src/vault/` | 笔记库扫描、分类树与笔记管理 |
| `src/ui/` | 面板、大窗口、Markdown 渲染、主题与图标 |
| `src/platform/` | 托盘、全局热键、窗口拖拽缩放 |
| `src/git/` | Git 状态检测（后台线程） |
| `src/search/` | 标题索引与搜索 |
| `src/config/` | 配置读写 |

UI 设计规范与交付物：`UI_DESIGN_SPEC.md`、`UI_DESIGN_BRIEF.md`、`UI_HANDOFF.md`、`UI_ISSUES.md`、`ui_prototype.html`、`ui_icons.svg`。

## 许可证

MIT OR Apache-2.0
