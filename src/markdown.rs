use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use std::collections::HashMap;

use crate::math::latex_to_unicode;

#[derive(Debug, Clone, Default)]
pub struct Document {
    pub blocks: Vec<Block>,
    pub toc: Vec<TocEntry>,
    pub word_count: usize,
    pub reading_minutes: usize,
}

#[derive(Debug, Clone)]
pub struct TocEntry {
    pub level: u8,
    pub title: String,
    pub slug: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableAlign {
    None,
    Left,
    Center,
    Right,
}

impl From<Alignment> for TableAlign {
    fn from(a: Alignment) -> Self {
        match a {
            Alignment::None => Self::None,
            Alignment::Left => Self::Left,
            Alignment::Center => Self::Center,
            Alignment::Right => Self::Right,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Block {
    Heading {
        level: u8,
        slug: String,
        inlines: Vec<Inline>,
    },
    Paragraph(Vec<Inline>),
    CodeBlock {
        lang: String,
        code: String,
    },
    Mermaid {
        source: String,
    },
    MathBlock {
        raw: String,
        rendered: String,
    },
    BlockQuote(Vec<Block>),
    List {
        start: Option<u64>,
        items: Vec<ListItem>,
    },
    Table {
        #[allow(dead_code)]
        alignments: Vec<TableAlign>,
        headers: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
    },
    Image {
        url: String,
        alt: String,
    },
    ThematicBreak,
}

#[derive(Debug, Clone)]
pub struct ListItem {
    pub task: Option<bool>,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, Default)]
pub struct InlineStyle {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub link: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Inline {
    pub text: String,
    pub style: InlineStyle,
}

impl Inline {
    pub fn plain_text(inlines: &[Inline]) -> String {
        let mut s = String::new();
        for i in inlines {
            s.push_str(&i.text);
        }
        s
    }
}

enum Container {
    Root(Vec<Block>),
    Heading {
        level: u8,
        inlines: Vec<Inline>,
    },
    Paragraph(Vec<Inline>),
    BlockQuote(Vec<Block>),
    List {
        start: Option<u64>,
        items: Vec<ListItem>,
    },
    ListItem {
        task: Option<bool>,
        blocks: Vec<Block>,
        pending_inlines: Vec<Inline>,
    },
    CodeBlock {
        lang: String,
        code: String,
    },
    Table {
        #[allow(dead_code)]
        alignments: Vec<TableAlign>,
        headers: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
        in_head: bool,
        current_row: Vec<Vec<Inline>>,
        current_cell: Option<Vec<Inline>>,
    },
    Image {
        url: String,
        alt: String,
    },
}

pub fn parse_markdown(input: &str) -> Document {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_FOOTNOTES);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_TASKLISTS);
    opts.insert(Options::ENABLE_SMART_PUNCTUATION);
    opts.insert(Options::ENABLE_HEADING_ATTRIBUTES);
    opts.insert(Options::ENABLE_MATH);

    let parser = Parser::new_ext(input, opts);

    let mut stack: Vec<Container> = vec![Container::Root(Vec::new())];
    let mut style = InlineStyle::default();
    let mut link_stack: Vec<Option<String>> = Vec::new();
    let mut bold_depth = 0usize;
    let mut italic_depth = 0usize;
    let mut strike_depth = 0usize;

    let mut toc: Vec<TocEntry> = Vec::new();
    let mut slug_counts: HashMap<String, usize> = HashMap::new();

    for event in parser {
        match event {
            Event::Start(tag) => match tag {
                Tag::Heading { level, .. } => {
                    flush_list_item_inlines(&mut stack);
                    stack.push(Container::Heading {
                        level: heading_level_u8(level),
                        inlines: Vec::new(),
                    });
                }
                Tag::Paragraph => {
                    flush_list_item_inlines(&mut stack);
                    stack.push(Container::Paragraph(Vec::new()));
                }
                Tag::BlockQuote(_) => {
                    flush_list_item_inlines(&mut stack);
                    stack.push(Container::BlockQuote(Vec::new()));
                }
                Tag::List(start) => {
                    flush_list_item_inlines(&mut stack);
                    stack.push(Container::List {
                        start,
                        items: Vec::new(),
                    });
                }
                Tag::Item => {
                    stack.push(Container::ListItem {
                        task: None,
                        blocks: Vec::new(),
                        pending_inlines: Vec::new(),
                    });
                }
                Tag::CodeBlock(kind) => {
                    flush_list_item_inlines(&mut stack);
                    let lang = match kind {
                        CodeBlockKind::Fenced(l) => {
                            l.split_whitespace().next().unwrap_or("").to_string()
                        }
                        CodeBlockKind::Indented => String::new(),
                    };
                    stack.push(Container::CodeBlock {
                        lang,
                        code: String::new(),
                    });
                }
                Tag::Table(alignments) => {
                    flush_list_item_inlines(&mut stack);
                    stack.push(Container::Table {
                        alignments: alignments.into_iter().map(TableAlign::from).collect(),
                        headers: Vec::new(),
                        rows: Vec::new(),
                        in_head: false,
                        current_row: Vec::new(),
                        current_cell: None,
                    });
                }
                Tag::TableHead => {
                    if let Some(Container::Table {
                        in_head,
                        current_row,
                        ..
                    }) = stack.last_mut()
                    {
                        *in_head = true;
                        current_row.clear();
                    }
                }
                Tag::TableRow => {
                    if let Some(Container::Table { current_row, .. }) = stack.last_mut() {
                        current_row.clear();
                    }
                }
                Tag::TableCell => {
                    if let Some(Container::Table { current_cell, .. }) = stack.last_mut() {
                        *current_cell = Some(Vec::new());
                    }
                }
                Tag::Image { dest_url, .. } => {
                    stack.push(Container::Image {
                        url: dest_url.to_string(),
                        alt: String::new(),
                    });
                }
                Tag::Strong => {
                    bold_depth += 1;
                    style.bold = true;
                }
                Tag::Emphasis => {
                    italic_depth += 1;
                    style.italic = true;
                }
                Tag::Strikethrough => {
                    strike_depth += 1;
                    style.strike = true;
                }
                Tag::Link { dest_url, .. } => {
                    link_stack.push(style.link.clone());
                    style.link = Some(dest_url.to_string());
                }
                _ => {}
            },
            Event::End(tag_end) => match tag_end {
                TagEnd::Heading(_) => {
                    if let Some(Container::Heading { level, inlines }) = stack.pop() {
                        let title = Inline::plain_text(&inlines).trim().to_string();
                        let base_slug = slugify(&title);
                        let count = slug_counts.entry(base_slug.clone()).or_insert(0);
                        let slug = if *count == 0 {
                            base_slug
                        } else {
                            format!("{base_slug}-{count}")
                        };
                        *count += 1;
                        toc.push(TocEntry {
                            level,
                            title,
                            slug: slug.clone(),
                        });
                        push_block(&mut stack, Block::Heading { level, slug, inlines });
                    }
                }
                TagEnd::Paragraph => {
                    if let Some(Container::Paragraph(inlines)) = stack.pop() {
                        if !inlines.is_empty() {
                            push_block(&mut stack, Block::Paragraph(inlines));
                        }
                    }
                }
                TagEnd::BlockQuote(_) => {
                    if let Some(Container::BlockQuote(blocks)) = stack.pop() {
                        push_block(&mut stack, Block::BlockQuote(blocks));
                    }
                }
                TagEnd::List(_) => {
                    if let Some(Container::List { start, items }) = stack.pop() {
                        push_block(&mut stack, Block::List { start, items });
                    }
                }
                TagEnd::Item => {
                    flush_list_item_inlines(&mut stack);
                    if let Some(Container::ListItem { task, blocks, .. }) = stack.pop() {
                        if let Some(Container::List { items, .. }) = stack.last_mut() {
                            items.push(ListItem { task, blocks });
                        }
                    }
                }
                TagEnd::CodeBlock => {
                    if let Some(Container::CodeBlock { lang, mut code }) = stack.pop() {
                        if code.ends_with('\n') {
                            code.pop();
                        }
                        if lang.eq_ignore_ascii_case("mermaid") {
                            push_block(&mut stack, Block::Mermaid { source: code });
                        } else if lang.eq_ignore_ascii_case("math")
                            || lang.eq_ignore_ascii_case("latex")
                        {
                            let rendered = latex_to_unicode(&code);
                            push_block(
                                &mut stack,
                                Block::MathBlock {
                                    raw: code,
                                    rendered,
                                },
                            );
                        } else {
                            push_block(&mut stack, Block::CodeBlock { lang, code });
                        }
                    }
                }
                TagEnd::TableHead => {
                    if let Some(Container::Table {
                        in_head,
                        current_row,
                        headers,
                        ..
                    }) = stack.last_mut()
                    {
                        *headers = std::mem::take(current_row);
                        *in_head = false;
                    }
                }
                TagEnd::TableRow => {
                    if let Some(Container::Table {
                        in_head,
                        current_row,
                        rows,
                        headers,
                        ..
                    }) = stack.last_mut()
                    {
                        if *in_head {
                            *headers = std::mem::take(current_row);
                        } else {
                            rows.push(std::mem::take(current_row));
                        }
                    }
                }
                TagEnd::TableCell => {
                    if let Some(Container::Table {
                        current_cell,
                        current_row,
                        ..
                    }) = stack.last_mut()
                    {
                        if let Some(cell) = current_cell.take() {
                            current_row.push(cell);
                        }
                    }
                }
                TagEnd::Table => {
                    if let Some(Container::Table {
                        alignments,
                        headers,
                        rows,
                        ..
                    }) = stack.pop()
                    {
                        push_block(
                            &mut stack,
                            Block::Table {
                                alignments,
                                headers,
                                rows,
                            },
                        );
                    }
                }
                TagEnd::Image => {
                    if let Some(Container::Image { url, alt }) = stack.pop() {
                        // If inside a paragraph that only holds this image, emit as Image block later;
                        // for simplicity, if inside Paragraph, push a standalone Image block after flushing.
                        match stack.last_mut() {
                            Some(Container::Paragraph(inlines)) if inlines.is_empty() => {
                                // Emit after paragraph closes by putting placeholder? Better:
                                // temporarily pop paragraph, push image, re-push empty paragraph.
                                let _ = stack.pop();
                                push_block(&mut stack, Block::Image { url, alt });
                                stack.push(Container::Paragraph(Vec::new()));
                            }
                            Some(Container::Paragraph(_)) => {
                                // Flush text so far as paragraph, emit image, continue new paragraph.
                                if let Some(Container::Paragraph(inlines)) = stack.pop() {
                                    push_block(&mut stack, Block::Paragraph(inlines));
                                }
                                push_block(&mut stack, Block::Image { url, alt });
                                stack.push(Container::Paragraph(Vec::new()));
                            }
                            _ => {
                                push_block(&mut stack, Block::Image { url, alt });
                            }
                        }
                    }
                }
                TagEnd::Strong => {
                    bold_depth = bold_depth.saturating_sub(1);
                    style.bold = bold_depth > 0;
                }
                TagEnd::Emphasis => {
                    italic_depth = italic_depth.saturating_sub(1);
                    style.italic = italic_depth > 0;
                }
                TagEnd::Strikethrough => {
                    strike_depth = strike_depth.saturating_sub(1);
                    style.strike = strike_depth > 0;
                }
                TagEnd::Link => {
                    style.link = link_stack.pop().flatten();
                }
                _ => {}
            },
            Event::Text(text) => {
                if let Some(Container::Image { alt, .. }) = stack.last_mut() {
                    alt.push_str(&text);
                } else if let Some(Container::CodeBlock { code, .. }) = stack.last_mut() {
                    code.push_str(&text);
                } else {
                    push_inline(&mut stack, &text, &style);
                }
            }
            Event::Code(code) => {
                if let Some(Container::Image { alt, .. }) = stack.last_mut() {
                    alt.push_str(&code);
                } else {
                    let mut code_style = style.clone();
                    code_style.code = true;
                    push_inline(&mut stack, &code, &code_style);
                }
            }
            Event::InlineMath(math) => {
                let mut math_style = style.clone();
                math_style.italic = true;
                push_inline(&mut stack, &latex_to_unicode(&math), &math_style);
            }
            Event::DisplayMath(math) => {
                let raw = math.to_string();
                let rendered = latex_to_unicode(&raw);
                if matches!(stack.last(), Some(Container::Paragraph(_))) {
                    if let Some(Container::Paragraph(inlines)) = stack.pop() {
                        if !inlines.is_empty() {
                            push_block(&mut stack, Block::Paragraph(inlines));
                        }
                    }
                    push_block(&mut stack, Block::MathBlock { raw, rendered });
                    stack.push(Container::Paragraph(Vec::new()));
                } else {
                    flush_list_item_inlines(&mut stack);
                    push_block(&mut stack, Block::MathBlock { raw, rendered });
                }
            }
            Event::SoftBreak => {
                if let Some(Container::CodeBlock { code, .. }) = stack.last_mut() {
                    code.push('\n');
                } else {
                    push_inline(&mut stack, " ", &style);
                }
            }
            Event::HardBreak => {
                if let Some(Container::CodeBlock { code, .. }) = stack.last_mut() {
                    code.push('\n');
                } else {
                    push_inline(&mut stack, "\n", &style);
                }
            }
            Event::Rule => {
                flush_list_item_inlines(&mut stack);
                push_block(&mut stack, Block::ThematicBreak);
            }
            Event::TaskListMarker(checked) => {
                for c in stack.iter_mut().rev() {
                    if let Container::ListItem { task, .. } = c {
                        *task = Some(checked);
                        break;
                    }
                }
            }
            Event::Html(html) | Event::InlineHtml(html) => {
                let trimmed = html.trim();
                if trimmed.eq_ignore_ascii_case("<br>") || trimmed.eq_ignore_ascii_case("<br/>") {
                    push_inline(&mut stack, "\n", &style);
                }
            }
            Event::FootnoteReference(name) => {
                let mut fn_style = style.clone();
                fn_style.code = true;
                push_inline(&mut stack, &format!("[{name}]"), &fn_style);
            }
        }
    }

    let blocks = match stack.into_iter().next() {
        Some(Container::Root(b)) => b,
        _ => Vec::new(),
    };

    let word_count = count_words(&blocks);
    let reading_minutes = (word_count / 200).max(usize::from(word_count > 0));

    Document {
        blocks,
        toc,
        word_count,
        reading_minutes,
    }
}

fn push_block(stack: &mut [Container], block: Block) {
    match stack.last_mut() {
        Some(Container::Root(blocks)) | Some(Container::BlockQuote(blocks)) => {
            blocks.push(block);
        }
        Some(Container::ListItem { blocks, .. }) => {
            blocks.push(block);
        }
        _ => {}
    }
}

fn flush_list_item_inlines(stack: &mut [Container]) {
    if let Some(Container::ListItem {
        blocks,
        pending_inlines,
        ..
    }) = stack.last_mut()
    {
        if !pending_inlines.is_empty() {
            blocks.push(Block::Paragraph(std::mem::take(pending_inlines)));
        }
    }
}

fn push_inline(stack: &mut [Container], text: &str, style: &InlineStyle) {
    if text.is_empty() {
        return;
    }
    let target = match stack.last_mut() {
        Some(Container::Heading { inlines, .. })
        | Some(Container::Paragraph(inlines))
        | Some(Container::ListItem {
            pending_inlines: inlines,
            ..
        }) => Some(inlines),
        Some(Container::Table { current_cell, .. }) => current_cell.as_mut(),
        _ => None,
    };
    if let Some(inlines) = target {
        inlines.push(Inline {
            text: text.to_string(),
            style: style.clone(),
        });
    }
}

fn heading_level_u8(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

pub fn slugify(text: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for c in text.chars() {
        let lower = c.to_ascii_lowercase();
        if lower.is_alphanumeric() {
            out.push(lower);
            prev_dash = false;
        } else if (lower.is_whitespace() || lower == '-' || lower == '_') && !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    out.trim_matches('-').to_string()
}

fn count_words(blocks: &[Block]) -> usize {
    let mut total = 0;
    for b in blocks {
        match b {
            Block::Heading { inlines, .. } | Block::Paragraph(inlines) => {
                total += Inline::plain_text(inlines).split_whitespace().count();
            }
            Block::CodeBlock { code, .. } | Block::Mermaid { source: code } => {
                total += code.split_whitespace().count();
            }
            Block::MathBlock { raw, .. } => {
                total += raw.split_whitespace().count();
            }
            Block::BlockQuote(inner) => total += count_words(inner),
            Block::List { items, .. } => {
                for item in items {
                    total += count_words(&item.blocks);
                }
            }
            Block::Table { headers, rows, .. } => {
                for h in headers {
                    total += Inline::plain_text(h).split_whitespace().count();
                }
                for r in rows {
                    for c in r {
                        total += Inline::plain_text(c).split_whitespace().count();
                    }
                }
            }
            Block::Image { .. } | Block::ThematicBreak => {}
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_headings_and_toc() {
        let doc = parse_markdown("# Ciao Mondo\n\n## Sezione Uno\n\n## Sezione Uno\n");
        assert_eq!(doc.toc.len(), 3);
        assert_eq!(doc.toc[0].slug, "ciao-mondo");
        assert_eq!(doc.toc[1].slug, "sezione-uno");
        assert_eq!(doc.toc[2].slug, "sezione-uno-1");
    }

    #[test]
    fn parses_mermaid_and_math_blocks() {
        let doc = parse_markdown("```mermaid\ngraph TD\nA-->B\n```\n\n$$\nx^2 + y^2 = z^2\n$$\n");
        assert!(matches!(doc.blocks[0], Block::Mermaid { .. }));
        assert!(matches!(doc.blocks[1], Block::MathBlock { .. }));
    }
}
