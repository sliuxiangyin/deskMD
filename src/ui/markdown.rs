//! 将 pulldown-cmark 事件流渲染为 egui 控件。
//!
//! 支持标题、段落、粗斜体、行内/代码块、列表、任务列表、引用、链接、分隔线和表格。
//! 代码块语法高亮属于 M2，本期仅用等宽字体展示。

use crate::ui::theme;
use egui::{RichText, TextStyle, Ui};
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

/// 解析并渲染 Markdown；链接点击时把 URL 交给 `on_link`。
pub fn render(ui: &mut Ui, source: &str, on_link: &dyn Fn(&str)) {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_STRIKETHROUGH);

    let parser = Parser::new_ext(source, options);
    let mut ctx = RenderCtx {
        ui,
        on_link,
        inline: Inline::default(),
        heading: None,
        list_depth: 0,
        blockquote: 0,
        code: None,
        table: false,
        table_head: false,
    };

    for event in parser {
        ctx.handle(event);
    }
    ctx.flush_inline();
}

#[derive(Default)]
struct Inline {
    text: String,
    strong: bool,
    emphasis: bool,
    strike: bool,
    code: bool,
    link: Option<String>,
}

struct RenderCtx<'a> {
    ui: &'a mut Ui,
    on_link: &'a dyn Fn(&str),
    inline: Inline,
    heading: Option<u32>,
    list_depth: usize,
    blockquote: usize,
    code: Option<String>,
    table: bool,
    table_head: bool,
}

impl RenderCtx<'_> {
    fn handle(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag_end) => self.end(tag_end),
            Event::Text(text) => {
                if let Some(code) = &mut self.code {
                    code.push_str(&text);
                } else {
                    self.inline.push(&text);
                }
            }
            Event::Code(text) => {
                self.inline.code = true;
                self.inline.push(&text);
                self.inline.code = false;
            }
            Event::SoftBreak | Event::HardBreak => {
                if self.code.is_some() {
                    if let Some(code) = &mut self.code {
                        code.push('\n');
                    }
                } else {
                    self.inline.push(" ");
                }
            }
            Event::Rule => {
                self.flush_inline();
                self.ui.add_space(8.0);
                self.ui.separator();
                self.ui.add_space(8.0);
            }
            Event::TaskListMarker(checked) => {
                self.inline.push(if checked { "[x] " } else { "[ ] " });
            }
            Event::Html(_) | Event::InlineHtml(_) => {}
            Event::FootnoteReference(_) => {}
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph => {}
            Tag::Heading { level, .. } => {
                self.flush_inline();
                self.heading = Some(heading_level(level));
            }
            Tag::BlockQuote => {
                self.flush_inline();
                self.blockquote += 1;
            }
            Tag::CodeBlock(kind) => {
                self.flush_inline();
                let info = match kind {
                    CodeBlockKind::Indented => String::new(),
                    CodeBlockKind::Fenced(info) => info.into_string(),
                };
                self.code = Some(info);
            }
            Tag::List(_) => {
                self.flush_inline();
                self.list_depth += 1;
            }
            Tag::Item => {
                // 列表符号作为行内前缀，与正文合并渲染；每级缩进 14px（用空格近似）。
                let indent = "  ".repeat(self.list_depth.saturating_sub(1));
                self.inline.push(&format!("{indent}• "));
            }
            Tag::Emphasis => self.inline.emphasis = true,
            Tag::Strong => self.inline.strong = true,
            Tag::Strikethrough => self.inline.strike = true,
            Tag::Link { dest_url, .. } => {
                self.inline.link = Some(dest_url.into_string());
            }
            Tag::Image { .. } => {}
            Tag::FootnoteDefinition(_) => {}
            Tag::HtmlBlock | Tag::MetadataBlock(_) => {}
            Tag::Table(_) => {
                self.flush_inline();
                self.table = true;
            }
            Tag::TableHead => self.table_head = true,
            Tag::TableRow => {}
            Tag::TableCell => {}
        }
    }

    fn end(&mut self, tag_end: TagEnd) {
        match tag_end {
            TagEnd::Paragraph => self.flush_inline(),
            TagEnd::Heading(_) => {
                let level = self.heading.take().unwrap_or(1);
                self.flush_heading(level);
            }
            TagEnd::BlockQuote => {
                self.flush_inline();
                self.blockquote = self.blockquote.saturating_sub(1);
            }
            TagEnd::CodeBlock => self.flush_code(),
            TagEnd::List(_) => {
                self.flush_inline();
                self.list_depth = self.list_depth.saturating_sub(1);
            }
            TagEnd::Item => self.flush_inline(),
            TagEnd::Emphasis => self.inline.emphasis = false,
            TagEnd::Strong => self.inline.strong = false,
            TagEnd::Strikethrough => self.inline.strike = false,
            TagEnd::Link => self.inline.link = None,
            TagEnd::Table => {
                self.flush_inline();
                self.table = false;
            }
            TagEnd::TableHead => self.table_head = false,
            TagEnd::TableRow => self.flush_inline(),
            TagEnd::TableCell => self.flush_inline(),
            TagEnd::FootnoteDefinition => {}
            TagEnd::HtmlBlock | TagEnd::Image | TagEnd::MetadataBlock(_) => {}
        }
    }

    fn flush_inline(&mut self) {
        if self.inline.text.is_empty() {
            return;
        }
        let inline = std::mem::take(&mut self.inline);
        let mut rich = RichText::new(inline.text.clone()).size(theme::FONT_BODY);
        if inline.strong {
            rich = rich.strong();
        }
        if inline.emphasis {
            rich = rich.italics();
        }
        if inline.strike {
            rich = rich.strikethrough();
        }
        if inline.code {
            rich = rich
                .text_style(TextStyle::Monospace)
                .size(theme::FONT_CODE)
                .color(theme::TEXT_PRIMARY)
                .background_color(theme::CODE_BG);
        }
        if self.blockquote > 0 {
            // 引用：12px 灰斜体 + 左缩进 12（不画竖线）。
            rich = rich
                .size(theme::FONT_META)
                .color(theme::TEXT_SECONDARY)
                .italics();
            self.ui.add_space(12.0);
        }
        if self.table_head {
            rich = rich.strong();
        }

        if let Some(url) = inline.link.as_deref() {
            let response = self.ui.link(rich);
            if response.clicked() {
                (self.on_link)(url);
            }
        } else {
            let _ = self.ui.label(rich);
        }
    }

    fn flush_heading(&mut self, level: u32) {
        if self.inline.text.is_empty() {
            return;
        }
        let text = std::mem::take(&mut self.inline).text;
        let (above, size) = heading_spacing(level);
        let rich = RichText::new(text)
            .size(size)
            .strong()
            .color(theme::TEXT_PRIMARY);
        self.ui.add_space(above);
        let _ = self.ui.label(rich);
        self.ui.add_space(4.0);
    }

    fn flush_code(&mut self) {
        let Some(code) = self.code.take() else {
            return;
        };
        let text = code.trim_end_matches('\n').to_owned();
        // 代码块：CODE_BG 底，圆角 6，内边距 10，12px 等宽。
        egui::Frame::new()
            .fill(theme::CODE_BG)
            .inner_margin(egui::Margin::same(10))
            .corner_radius(egui::CornerRadius::same(theme::RADIUS_WIDGET))
            .show(self.ui, |ui| {
                let _ = ui.label(
                    RichText::new(text)
                        .text_style(TextStyle::Monospace)
                        .size(theme::FONT_CODE)
                        .color(theme::TEXT_PRIMARY),
                );
            });
    }
}

impl Inline {
    fn push(&mut self, text: &str) {
        self.text.push_str(text);
    }
}

fn heading_level(level: pulldown_cmark::HeadingLevel) -> u32 {
    match level {
        pulldown_cmark::HeadingLevel::H1 => 1,
        pulldown_cmark::HeadingLevel::H2 => 2,
        pulldown_cmark::HeadingLevel::H3 => 3,
        pulldown_cmark::HeadingLevel::H4 => 4,
        pulldown_cmark::HeadingLevel::H5 => 5,
        pulldown_cmark::HeadingLevel::H6 => 6,
    }
}

/// 返回（上方间距, 字号）：见 UI_DESIGN_SPEC.md 3.9。
fn heading_spacing(level: u32) -> (f32, f32) {
    match level {
        1 => (8.0, theme::FONT_H1),
        2 => (6.0, theme::FONT_H2),
        3 => (6.0, theme::FONT_H3),
        _ => (4.0, theme::FONT_H4),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heading_level_mapping() {
        assert_eq!(heading_level(pulldown_cmark::HeadingLevel::H1), 1);
        assert_eq!(heading_level(pulldown_cmark::HeadingLevel::H6), 6);
        assert!(heading_spacing(1).1 > heading_spacing(6).1);
    }

    #[test]
    fn parser_emits_expected_events_for_common_markdown() {
        let source = "# 标题\n\n**粗体** 与 `代码`\n\n- [x] 完成\n";
        let options = Options::ENABLE_TASKLISTS;
        let events: Vec<_> = Parser::new_ext(source, options).collect();
        assert!(events
            .iter()
            .any(|e| matches!(e, Event::Start(Tag::Heading { .. }))));
        assert!(events
            .iter()
            .any(|e| matches!(e, Event::Start(Tag::Strong))));
        assert!(events.iter().any(|e| matches!(e, Event::Code(_))));
        assert!(events
            .iter()
            .any(|e| matches!(e, Event::TaskListMarker(true))));
    }
}
