use egui::text::{LayoutJob, TextFormat};
use egui::{
    Color32, CornerRadius, CursorIcon, Galley, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use syntect::easy::HighlightLines;
use syntect::highlighting::ThemeSet;
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

use crate::icons::{paint_icon, Icon};
use crate::images::{ImageCache, ImageEntry};
use crate::markdown::{Block, Document, Inline};
use crate::mermaid::render_mermaid;
use crate::theme::{font_id, Palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DocPos {
    pub block: usize,
    pub ch: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub anchor: DocPos,
    pub head: DocPos,
}

impl Selection {
    pub fn ordered(self) -> (DocPos, DocPos) {
        if self.anchor <= self.head {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        }
    }

    pub fn is_empty(self) -> bool {
        self.anchor == self.head
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SearchMatch {
    pub block: usize,
    pub start: usize, // char index
    pub end: usize,   // char index
}

pub struct RenderedBlock {
    pub block_idx: usize,
    pub pos: Pos2,
    pub rect: Rect,
    pub galley: Arc<Galley>,
    pub links: Vec<(usize, usize, String)>, // char_start, char_end, url
}

pub struct RenderOutput {
    pub clicked_link: Option<String>,
    pub copied_code: Option<String>,
    pub heading_rects: HashMap<String, Rect>,
    pub match_rects: Vec<Rect>,
}

pub struct Renderer {
    syntax_set: SyntaxSet,
    theme_set: ThemeSet,
    pub selection: Option<Selection>,
    pub is_dragging: bool,
    pub last_blocks: Vec<RenderedBlock>,
    pub search_matches: Vec<SearchMatch>,
    pub active_match: usize,
    last_search_query: String,
    last_search_case: bool,
    last_search_blocks_len: usize,
}

impl Default for Renderer {
    fn default() -> Self {
        Self {
            syntax_set: SyntaxSet::load_defaults_newlines(),
            theme_set: ThemeSet::load_defaults(),
            selection: None,
            is_dragging: false,
            last_blocks: Vec::new(),
            search_matches: Vec::new(),
            active_match: 0,
            last_search_query: String::new(),
            last_search_case: false,
            last_search_blocks_len: 0,
        }
    }
}

impl Renderer {
    pub fn clear_selection(&mut self) {
        self.selection = None;
        self.is_dragging = false;
    }

    pub fn invalidate_search(&mut self) {
        self.last_search_query.clear();
        self.last_search_blocks_len = usize::MAX;
        self.search_matches.clear();
        self.active_match = 0;
    }

    pub fn select_all(&mut self) {
        if let Some(last) = self.last_blocks.last() {
            let end_ch = last.galley.text().chars().count();
            self.selection = Some(Selection {
                anchor: DocPos { block: 0, ch: 0 },
                head: DocPos {
                    block: last.block_idx,
                    ch: end_ch,
                },
            });
        }
    }

    pub fn selected_text(&self) -> Option<String> {
        let sel = self.selection?;
        if sel.is_empty() {
            return None;
        }
        let (start, end) = sel.ordered();
        let mut out = String::new();
        for rb in &self.last_blocks {
            if rb.block_idx < start.block || rb.block_idx > end.block {
                continue;
            }
            if !out.is_empty() {
                out.push('\n');
            }
            let chars: Vec<char> = rb.galley.text().chars().collect();
            let s = if rb.block_idx == start.block {
                start.ch.min(chars.len())
            } else {
                0
            };
            let e = if rb.block_idx == end.block {
                end.ch.min(chars.len())
            } else {
                chars.len()
            };
            if s < e {
                out.extend(&chars[s..e]);
            }
        }
        if out.is_empty() { None } else { Some(out) }
    }

    pub fn update_search(&mut self, query: &str, case_sensitive: bool) {
        let blocks_len = self.last_blocks.len();
        if query == self.last_search_query
            && case_sensitive == self.last_search_case
            && blocks_len == self.last_search_blocks_len
        {
            return;
        }
        self.last_search_query = query.to_string();
        self.last_search_case = case_sensitive;
        self.last_search_blocks_len = blocks_len;
        self.search_matches.clear();
        self.active_match = 0;

        if query.is_empty() {
            return;
        }

        let needle: Vec<char> = if case_sensitive {
            query.chars().collect()
        } else {
            query.to_lowercase().chars().collect()
        };
        if needle.is_empty() {
            return;
        }

        for rb in &self.last_blocks {
            let text = rb.galley.text();
            let hay: Vec<char> = if case_sensitive {
                text.chars().collect()
            } else {
                text.to_lowercase().chars().collect()
            };
            if hay.len() < needle.len() {
                continue;
            }
            let mut i = 0;
            while i + needle.len() <= hay.len() {
                if hay[i..i + needle.len()] == needle[..] {
                    self.search_matches.push(SearchMatch {
                        block: rb.block_idx,
                        start: i,
                        end: i + needle.len(),
                    });
                    i += needle.len();
                } else {
                    i += 1;
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_document(
        &mut self,
        ui: &mut Ui,
        doc: &Document,
        palette: &Palette,
        zoom: f32,
        full_width: bool,
        base_dir: Option<&Path>,
        allow_remote_images: bool,
        images: &mut ImageCache,
        scroll_to_slug: Option<&str>,
        scroll_to_match: Option<usize>,
    ) -> RenderOutput {
        let avail_w = ui.available_width();
        let col_w = if full_width {
            (avail_w - 48.0).max(240.0)
        } else {
            (820.0 * zoom).min(avail_w - 48.0).max(240.0)
        };
        let side_pad = ((avail_w - col_w) * 0.5).max(16.0);

        let mut output = RenderOutput {
            clicked_link: None,
            copied_code: None,
            heading_rects: HashMap::new(),
            match_rects: Vec::new(),
        };

        let mut new_blocks: Vec<RenderedBlock> = Vec::new();
        let mut next_block_idx = 0usize;

        let selection = self.selection;
        let search_matches = &self.search_matches;
        let active_match = self.active_match;
        let syntax_set = &self.syntax_set;
        let theme_set = &self.theme_set;

        ui.add_space(18.0 * zoom);
        ui.horizontal(|ui| {
            ui.add_space(side_pad);
            ui.vertical(|ui| {
                ui.set_width(col_w);
                let mut ctx = DrawCtx {
                    palette,
                    zoom,
                    base_dir,
                    allow_remote_images,
                    images,
                    syntax_set,
                    theme_set,
                    selection,
                    search_matches,
                    active_match,
                    next_block_idx: &mut next_block_idx,
                    rendered_blocks: &mut new_blocks,
                    output: &mut output,
                };
                ctx.draw_blocks(ui, &doc.blocks, col_w);
            });
        });
        ui.add_space(64.0 * zoom);

        self.last_blocks = new_blocks;

        // Scroll to requested heading slug
        if let Some(slug) = scroll_to_slug {
            if let Some(rect) = output.heading_rects.get(slug) {
                let target = Rect::from_min_size(
                    Pos2::new(rect.left(), rect.top() - 16.0),
                    rect.size(),
                );
                ui.scroll_to_rect(target, Some(egui::Align::TOP));
            }
        }

        // Scroll to requested search match
        if let Some(mi) = scroll_to_match {
            if let Some(m) = self.search_matches.get(mi) {
                if let Some(rb) = self.last_blocks.get(m.block) {
                    if let Some(r) = first_rect_for_range(rb.pos, &rb.galley, m.start, m.end) {
                        ui.scroll_to_rect(r.expand(24.0), Some(egui::Align::Center));
                    }
                }
            }
        }

        // Handle pointer selection & links
        self.handle_pointer(ui, &mut output);

        output
    }

    fn handle_pointer(&mut self, ui: &mut Ui, output: &mut RenderOutput) {
        let clip_rect = ui.clip_rect();
        let ctx = ui.ctx().clone();
        let pointer_pos = ctx.input(|i| i.pointer.interact_pos());
        let primary_pressed = ctx.input(|i| i.pointer.primary_pressed());
        let primary_down = ctx.input(|i| i.pointer.primary_down());
        let primary_released = ctx.input(|i| i.pointer.primary_released());
        let double_clicked = ctx.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary));
        let triple_clicked = ctx.input(|i| i.pointer.button_triple_clicked(egui::PointerButton::Primary));

        // Update hover cursor for links / text
        if let Some(hover) = ctx.input(|i| i.pointer.hover_pos()) {
            if clip_rect.contains(hover) && !ctx.is_using_pointer() {
                if let Some((rb, ch)) = self.hit_test_exact(hover) {
                    if let Some((_, _, url)) = rb.links.iter().find(|(s, e, _)| ch >= *s && ch < *e)
                    {
                        ctx.set_cursor_icon(CursorIcon::PointingHand);
                        egui::show_tooltip_text(&ctx, ui.layer_id(), egui::Id::new("md_link_tip"), url);
                    } else {
                        ctx.set_cursor_icon(CursorIcon::Text);
                    }
                }
            }
        }

        let Some(pos) = pointer_pos else {
            if !primary_down {
                self.is_dragging = false;
            }
            return;
        };

        let in_canvas = clip_rect.contains(pos)
            && pos.x < clip_rect.right() - 14.0
            && !ctx.memory(|m| m.any_popup_open())
            && ctx.layer_id_at(pos) == Some(ui.layer_id());

        if primary_pressed && in_canvas {
            if triple_clicked {
                if let Some((rb, _)) = self.hit_test_exact(pos) {
                    let len = rb.galley.text().chars().count();
                    self.selection = Some(Selection {
                        anchor: DocPos { block: rb.block_idx, ch: 0 },
                        head: DocPos { block: rb.block_idx, ch: len },
                    });
                    self.is_dragging = false;
                    return;
                }
            } else if double_clicked {
                if let Some((rb, ch)) = self.hit_test_exact(pos) {
                    let (ws, we) = word_bounds(rb.galley.text(), ch);
                    self.selection = Some(Selection {
                        anchor: DocPos { block: rb.block_idx, ch: ws },
                        head: DocPos { block: rb.block_idx, ch: we },
                    });
                    self.is_dragging = false;
                    return;
                }
            }
            if let Some(doc_pos) = self.hit_test_nearest(pos) {
                self.selection = Some(Selection {
                    anchor: doc_pos,
                    head: doc_pos,
                });
                self.is_dragging = true;
            }
        }

        if self.is_dragging && primary_down {
            if let Some(doc_pos) = self.hit_test_nearest(pos) {
                if let Some(sel) = &mut self.selection {
                    sel.head = doc_pos;
                }
            }
        }

        if primary_released {
            let was_empty_click = self.is_dragging
                && self.selection.is_some_and(|s| s.is_empty());
            self.is_dragging = false;
            if was_empty_click && clip_rect.contains(pos) && output.copied_code.is_none() {
                if let Some((rb, ch)) = self.hit_test_exact(pos) {
                    if let Some((_, _, url)) = rb.links.iter().find(|(s, e, _)| ch >= *s && ch < *e)
                    {
                        output.clicked_link = Some(url.clone());
                    }
                }
            }
        }
    }

    fn hit_test_exact(&self, pos: Pos2) -> Option<(&RenderedBlock, usize)> {
        for rb in &self.last_blocks {
            if rb.rect.contains(pos) {
                let rel = pos - rb.pos;
                let cc = rb.galley.cursor_from_pos(rel);
                return Some((rb, cc.ccursor.index));
            }
        }
        None
    }

    fn hit_test_nearest(&self, pos: Pos2) -> Option<DocPos> {
        if self.last_blocks.is_empty() {
            return None;
        }
        if let Some((rb, ch)) = self.hit_test_exact(pos) {
            return Some(DocPos {
                block: rb.block_idx,
                ch,
            });
        }
        // Find nearest block vertically
        let mut best_idx = 0usize;
        let mut best_dist = f32::INFINITY;
        for (i, rb) in self.last_blocks.iter().enumerate() {
            let dy = if pos.y < rb.rect.top() {
                rb.rect.top() - pos.y
            } else if pos.y > rb.rect.bottom() {
                pos.y - rb.rect.bottom()
            } else {
                0.0
            };
            if dy < best_dist {
                best_dist = dy;
                best_idx = i;
            }
        }
        let rb = &self.last_blocks[best_idx];
        let rel = pos - rb.pos;
        let cc = rb.galley.cursor_from_pos(rel);
        Some(DocPos {
            block: rb.block_idx,
            ch: cc.ccursor.index,
        })
    }
}

struct DrawCtx<'a> {
    palette: &'a Palette,
    zoom: f32,
    base_dir: Option<&'a Path>,
    allow_remote_images: bool,
    images: &'a mut ImageCache,
    syntax_set: &'a SyntaxSet,
    theme_set: &'a ThemeSet,
    selection: Option<Selection>,
    search_matches: &'a [SearchMatch],
    active_match: usize,
    next_block_idx: &'a mut usize,
    rendered_blocks: &'a mut Vec<RenderedBlock>,
    output: &'a mut RenderOutput,
}

impl<'a> DrawCtx<'a> {
    fn draw_blocks(&mut self, ui: &mut Ui, blocks: &[Block], width: f32) {
        let z = self.zoom;
        for block in blocks {
            match block {
                Block::Heading {
                    level,
                    slug,
                    inlines,
                } => {
                    let (size, top_gap, bottom_gap) = match level {
                        1 => (30.0 * z, 22.0 * z, 10.0 * z),
                        2 => (24.0 * z, 20.0 * z, 8.0 * z),
                        3 => (19.5 * z, 16.0 * z, 6.0 * z),
                        4 => (16.5 * z, 14.0 * z, 5.0 * z),
                        5 => (15.0 * z, 12.0 * z, 4.0 * z),
                        _ => (14.0 * z, 10.0 * z, 4.0 * z),
                    };
                    ui.add_space(top_gap);
                    let rect = self.draw_inlines(ui, inlines, size, true, self.palette.heading, width);
                    self.output.heading_rects.insert(slug.clone(), rect);
                    if *level <= 2 {
                        ui.add_space(4.0 * z);
                        let (hr_rect, _) =
                            ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
                        ui.painter()
                            .rect_filled(hr_rect, 0.0, self.palette.hr);
                    }
                    ui.add_space(bottom_gap);
                }
                Block::Paragraph(inlines) => {
                    self.draw_inlines(ui, inlines, 16.0 * z, false, self.palette.text, width);
                    ui.add_space(10.0 * z);
                }
                Block::CodeBlock { lang, code } => {
                    self.draw_code_block(ui, lang, code, width);
                    ui.add_space(12.0 * z);
                }
                Block::Mermaid { source } => {
                    render_mermaid(ui, source, width, z, self.palette);
                    ui.add_space(12.0 * z);
                }
                Block::MathBlock { rendered, .. } => {
                    egui::Frame::new()
                        .fill(self.palette.card_bg)
                        .stroke(Stroke::new(1.0_f32, self.palette.code_border))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Vec2::new(16.0 * z, 12.0 * z))
                        .show(ui, |ui| {
                            let inner_w = (width - 32.0 * z).max(80.0);
                            ui.set_width(inner_w);
                            let mut job = LayoutJob::default();
                            job.wrap.max_width = inner_w;
                            job.append(
                                rendered,
                                0.0,
                                TextFormat {
                                    font_id: font_id(18.0 * z, false, true, false),
                                    color: self.palette.heading,
                                    line_height: Some(26.0 * z),
                                    ..Default::default()
                                },
                            );
                            ui.vertical_centered(|ui| {
                                self.emit_galley(ui, job, Vec::new(), &[]);
                            });
                        });
                    ui.add_space(12.0 * z);
                }
                Block::BlockQuote(inner) => {
                    let palette = self.palette;
                    let inner_w = (width - 28.0 * z).max(100.0);
                    let resp = egui::Frame::new()
                        .fill(palette.quote_bg)
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(egui::Margin {
                            left: (16.0 * z) as i8,
                            right: (12.0 * z) as i8,
                            top: (8.0 * z) as i8,
                            bottom: (4.0 * z) as i8,
                        })
                        .show(ui, |ui| {
                            ui.set_width(inner_w);
                            self.draw_blocks(ui, inner, inner_w);
                        });
                    let bar = Rect::from_min_max(
                        resp.response.rect.left_top(),
                        Pos2::new(resp.response.rect.left() + 3.5, resp.response.rect.bottom()),
                    );
                    ui.painter().rect_filled(bar, 2.0, palette.quote_border);
                    ui.add_space(10.0 * z);
                }
                Block::List { start, items } => {
                    let indent = 24.0 * z;
                    let inner_w = (width - indent).max(100.0);
                    for (i, item) in items.iter().enumerate() {
                        ui.horizontal_top(|ui| {
                            ui.set_width(width);
                            let (m_rect, _) = ui.allocate_exact_size(
                                Vec2::new(indent, 22.0 * z),
                                Sense::hover(),
                            );
                            match item.task {
                                Some(checked) => {
                                    let box_rect = Rect::from_center_size(
                                        Pos2::new(m_rect.right() - 11.0 * z, m_rect.top() + 11.5 * z),
                                        Vec2::splat(16.0 * z),
                                    );
                                    let (ic, col) = if checked {
                                        (Icon::CheckboxChecked, self.palette.accent)
                                    } else {
                                        (Icon::CheckboxUnchecked, self.palette.muted)
                                    };
                                    paint_icon(ui.painter(), box_rect, ic, col);
                                }
                                None => {
                                    let marker = match start {
                                        Some(n) => format!("{}.", n + i as u64),
                                        None => "•".to_string(),
                                    };
                                    ui.painter().text(
                                        Pos2::new(m_rect.right() - 6.0 * z, m_rect.top() + 3.0 * z),
                                        egui::Align2::RIGHT_TOP,
                                        marker,
                                        font_id(15.5 * z, false, false, false),
                                        self.palette.muted,
                                    );
                                }
                            }
                            ui.vertical(|ui| {
                                ui.set_width(inner_w);
                                self.draw_blocks(ui, &item.blocks, inner_w);
                            });
                        });
                    }
                    ui.add_space(6.0 * z);
                }
                Block::Table {
                    headers,
                    rows,
                    ..
                } => {
                    let cols = headers
                        .len()
                        .max(rows.iter().map(|r| r.len()).max().unwrap_or(0));
                    if cols == 0 {
                        continue;
                    }
                    let col_w = (width / cols as f32).max(60.0);
                    let pad = 8.0 * z;
                    let palette = self.palette;

                    egui::Frame::new()
                        .stroke(Stroke::new(1.0_f32, palette.table_border))
                        .corner_radius(CornerRadius::same(4))
                        .show(ui, |ui| {
                            if !headers.is_empty() {
                                egui::Frame::new()
                                    .fill(palette.table_header_bg)
                                    .inner_margin(pad * 0.5)
                                    .show(ui, |ui| {
                                        ui.horizontal_top(|ui| {
                                            ui.spacing_mut().item_spacing.x = 0.0;
                                            for c in 0..cols {
                                                ui.vertical(|ui| {
                                                    let cw = (col_w - pad).max(40.0);
                                                    ui.set_width(col_w - pad / cols as f32);
                                                    if let Some(cell) = headers.get(c) {
                                                        self.draw_inlines(
                                                            ui,
                                                            cell,
                                                            14.5 * z,
                                                            true,
                                                            palette.heading,
                                                            cw,
                                                        );
                                                    }
                                                });
                                            }
                                        });
                                    });
                            }
                            for (ri, row) in rows.iter().enumerate() {
                                let bg = if ri % 2 == 1 {
                                    palette.table_alt_bg
                                } else {
                                    palette.bg
                                };
                                egui::Frame::new()
                                    .fill(bg)
                                    .stroke(Stroke::new(0.5_f32, palette.table_border))
                                    .inner_margin(pad * 0.5)
                                    .show(ui, |ui| {
                                        ui.horizontal_top(|ui| {
                                            ui.spacing_mut().item_spacing.x = 0.0;
                                            for c in 0..cols {
                                                ui.vertical(|ui| {
                                                    let cw = (col_w - pad).max(40.0);
                                                    ui.set_width(col_w - pad / cols as f32);
                                                    if let Some(cell) = row.get(c) {
                                                        self.draw_inlines(
                                                            ui,
                                                            cell,
                                                            14.5 * z,
                                                            false,
                                                            palette.text,
                                                            cw,
                                                        );
                                                    }
                                                });
                                            }
                                        });
                                    });
                            }
                        });
                    ui.add_space(12.0 * z);
                }
                Block::Image { url, alt } => {
                    let ctx = ui.ctx().clone();
                    match self.images.get_or_load(
                        &ctx,
                        url,
                        self.base_dir,
                        self.allow_remote_images,
                    ) {
                        ImageEntry::Loading => {
                            ui.label(
                                egui::RichText::new(format!("Caricamento immagine: {url}…"))
                                    .italics()
                                    .color(self.palette.muted),
                            );
                        }
                        ImageEntry::Ready(tex) => {
                            let orig = tex.size_vec2();
                            let scale = if orig.x > width { width / orig.x } else { 1.0 };
                            let size = orig * scale;
                            ui.add(
                                egui::Image::new((tex.id(), size))
                                    .corner_radius(CornerRadius::same(4)),
                            );
                            if !alt.is_empty() {
                                ui.label(
                                    egui::RichText::new(alt)
                                        .small()
                                        .italics()
                                        .color(self.palette.muted),
                                );
                            }
                        }
                        ImageEntry::Failed(err) => {
                            egui::Frame::new()
                                .fill(self.palette.card_bg)
                                .stroke(Stroke::new(1.0_f32, self.palette.code_border))
                                .corner_radius(CornerRadius::same(4))
                                .inner_margin(8.0)
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "[Immagine: {}] — {}",
                                            if alt.is_empty() { url } else { alt },
                                            err
                                        ))
                                        .small()
                                        .color(self.palette.muted),
                                    );
                                });
                        }
                    }
                    ui.add_space(10.0 * z);
                }
                Block::ThematicBreak => {
                    ui.add_space(8.0 * z);
                    let (r, _) = ui.allocate_exact_size(Vec2::new(width, 1.5), Sense::hover());
                    ui.painter().rect_filled(r, 1.0, self.palette.hr);
                    ui.add_space(14.0 * z);
                }
            }
        }
    }

    fn draw_inlines(
        &mut self,
        ui: &mut Ui,
        inlines: &[Inline],
        size: f32,
        force_bold: bool,
        base_color: Color32,
        max_width: f32,
    ) -> Rect {
        let mut job = LayoutJob::default();
        job.wrap.max_width = max_width;
        let mut links = Vec::new();
        let mut code_ranges = Vec::new();
        let mut char_cursor = 0usize;

        for inline in inlines {
            let bold = force_bold || inline.style.bold;
            let italic = inline.style.italic;
            let code = inline.style.code;
            let fsize = if code { size * 0.90 } else { size };
            let color = if inline.style.link.is_some() {
                self.palette.link
            } else {
                base_color
            };
            let underline = if inline.style.link.is_some() {
                Stroke::new(1.0_f32, self.palette.link)
            } else {
                Stroke::NONE
            };
            let strikethrough = if inline.style.strike {
                Stroke::new(1.2_f32, color)
            } else {
                Stroke::NONE
            };

            let len = inline.text.chars().count();
            if code && len > 0 {
                code_ranges.push((char_cursor, char_cursor + len));
            }
            if let Some(url) = &inline.style.link {
                links.push((char_cursor, char_cursor + len, url.clone()));
            }
            char_cursor += len;

            job.append(
                &inline.text,
                0.0,
                TextFormat {
                    font_id: font_id(fsize, bold, italic, code),
                    color,
                    // Keep transparent so selection/search highlights painted before the galley stay visible
                    background: Color32::TRANSPARENT,
                    underline,
                    strikethrough,
                    line_height: Some(size * 1.48),
                    ..Default::default()
                },
            );
        }

        self.emit_galley(ui, job, links, &code_ranges)
    }

    fn draw_code_block(&mut self, ui: &mut Ui, lang: &str, code: &str, width: f32) {
        let z = self.zoom;
        let palette = self.palette;
        let pad = 12.0 * z;

        egui::Frame::new()
            .fill(palette.code_bg)
            .stroke(Stroke::new(1.0_f32, palette.code_border))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(pad)
            .show(ui, |ui| {
                let inner_w = (width - pad * 2.0).max(100.0);
                ui.set_width(inner_w);

                // Header bar with language tag and Copy button (F5)
                ui.horizontal(|ui| {
                    let label = if lang.is_empty() { "text" } else { lang };
                    ui.label(
                        egui::RichText::new(label)
                            .font(font_id(11.5 * z, true, false, true))
                            .color(palette.muted),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let btn = egui::Button::new(
                            egui::RichText::new("Copia")
                                .font(font_id(11.5 * z, false, false, false))
                                .color(palette.muted),
                        )
                        .frame(false);
                        if ui.add(btn).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            self.output.copied_code = Some(code.to_string());
                        }
                    });
                });
                ui.add_space(4.0 * z);

                let job = self.highlight_code(lang, code, 13.5 * z, inner_w);
                self.emit_galley(ui, job, Vec::new(), &[]);
            });
    }

    fn highlight_code(&self, lang: &str, code: &str, size: f32, max_width: f32) -> LayoutJob {
        let mut job = LayoutJob::default();
        job.wrap.max_width = max_width;

        let syntax = if lang.is_empty() {
            self.syntax_set.find_syntax_plain_text()
        } else {
            self.syntax_set
                .find_syntax_by_token(lang)
                .unwrap_or_else(|| self.syntax_set.find_syntax_plain_text())
        };
        let theme = self
            .theme_set
            .themes
            .get(self.palette.syntect_theme)
            .or_else(|| self.theme_set.themes.values().next());

        if let Some(theme) = theme {
            let mut h = HighlightLines::new(syntax, theme);
            for line in LinesWithEndings::from(code) {
                if let Ok(ranges) = h.highlight_line(line, self.syntax_set) {
                    for (style, slice) in ranges {
                        let fg = style.foreground;
                        let color = Color32::from_rgba_unmultiplied(fg.r, fg.g, fg.b, fg.a);
                        job.append(
                            slice,
                            0.0,
                            TextFormat {
                                font_id: font_id(size, false, false, true),
                                color,
                                line_height: Some(size * 1.42),
                                ..Default::default()
                            },
                        );
                    }
                    continue;
                }
                job.append(
                    line,
                    0.0,
                    TextFormat {
                        font_id: font_id(size, false, false, true),
                        color: self.palette.text,
                        line_height: Some(size * 1.42),
                        ..Default::default()
                    },
                );
            }
        } else {
            job.append(
                code,
                0.0,
                TextFormat {
                    font_id: font_id(size, false, false, true),
                    color: self.palette.text,
                    line_height: Some(size * 1.42),
                    ..Default::default()
                },
            );
        }

        job
    }

    fn emit_galley(
        &mut self,
        ui: &mut Ui,
        job: LayoutJob,
        links: Vec<(usize, usize, String)>,
        code_ranges: &[(usize, usize)],
    ) -> Rect {
        let block_idx = *self.next_block_idx;
        *self.next_block_idx += 1;

        let galley = ui.fonts(|f| f.layout_job(job));
        let desired = galley.size();
        let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
        let pos = rect.min;
        let painter = ui.painter();

        // 1. Paint inline code backgrounds first (lowest layer)
        for &(s, e) in code_ranges {
            paint_char_range(painter, pos, &galley, s, e, self.palette.code_inline_bg, false);
        }

        // 2. Paint search highlights behind text (above inline code backgrounds)
        for (mi, m) in self.search_matches.iter().enumerate() {
            if m.block == block_idx {
                let color = if mi == self.active_match {
                    self.palette.search_active_bg
                } else {
                    self.palette.search_bg
                };
                paint_char_range(painter, pos, &galley, m.start, m.end, color, mi == self.active_match);
                if let Some(r) = first_rect_for_range(pos, &galley, m.start, m.end) {
                    self.output.match_rects.push(r);
                }
            }
        }

        // Paint selection highlight behind text
        if let Some(sel) = self.selection {
            if !sel.is_empty() {
                let (start, end) = sel.ordered();
                if block_idx >= start.block && block_idx <= end.block {
                    let len = galley.text().chars().count();
                    let s = if block_idx == start.block { start.ch } else { 0 };
                    let e = if block_idx == end.block { end.ch } else { len };
                    if s < e {
                        paint_char_range(painter, pos, &galley, s, e, self.palette.selection_bg, false);
                    }
                }
            }
        }

        painter.galley(pos, galley.clone(), self.palette.text);

        self.rendered_blocks.push(RenderedBlock {
            block_idx,
            pos,
            rect,
            galley,
            links,
        });

        rect
    }
}

fn paint_char_range(
    painter: &egui::Painter,
    galley_pos: Pos2,
    galley: &Galley,
    start_char: usize,
    end_char: usize,
    color: Color32,
    outline: bool,
) {
    let mut cursor = 0usize;
    for placed in &galley.rows {
        let len = placed.char_count_excluding_newline();
        let row_end = cursor + len;
        let s = start_char.max(cursor);
        let e = end_char.min(row_end);
        if s < e {
            let x0 = galley_pos.x + placed.x_offset(s - cursor);
            let x1 = galley_pos.x + placed.x_offset(e - cursor);
            let r = placed.rect.translate(galley_pos.to_vec2());
            let hl = Rect::from_min_max(Pos2::new(x0, r.top()), Pos2::new(x1, r.bottom()));
            painter.rect_filled(hl, 2.0, color);
            if outline {
                painter.rect_stroke(hl, 2.0, Stroke::new(1.0_f32, Color32::from_rgb(234, 88, 12)), StrokeKind::Outside);
            }
        }
        cursor = row_end + usize::from(placed.ends_with_newline);
    }
}

fn first_rect_for_range(
    galley_pos: Pos2,
    galley: &Galley,
    start_char: usize,
    end_char: usize,
) -> Option<Rect> {
    let mut cursor = 0usize;
    for placed in &galley.rows {
        let len = placed.char_count_excluding_newline();
        let row_end = cursor + len;
        let s = start_char.max(cursor);
        let e = end_char.min(row_end);
        if s < e {
            let x0 = galley_pos.x + placed.x_offset(s - cursor);
            let x1 = galley_pos.x + placed.x_offset(e - cursor);
            let r = placed.rect.translate(galley_pos.to_vec2());
            return Some(Rect::from_min_max(
                Pos2::new(x0, r.top()),
                Pos2::new(x1, r.bottom()),
            ));
        }
        cursor = row_end + usize::from(placed.ends_with_newline);
    }
    None
}

fn word_bounds(text: &str, ch: usize) -> (usize, usize) {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return (0, 0);
    }
    let idx = ch.min(chars.len().saturating_sub(1));
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    if !is_word(chars[idx]) {
        return (idx, (idx + 1).min(chars.len()));
    }
    let mut s = idx;
    while s > 0 && is_word(chars[s - 1]) {
        s -= 1;
    }
    let mut e = idx + 1;
    while e < chars.len() && is_word(chars[e]) {
        e += 1;
    }
    (s, e)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::parse_markdown;
    use crate::theme::{setup_fonts, Palette};

    #[test]
    fn drag_selects_text_inside_scroll_area() {
        let ctx = egui::Context::default();
        setup_fonts(&ctx);
        let doc = parse_markdown("# Titolo di prova\n\nCiao mondo selezionabile.\n");
        let palette = Palette::light();
        let mut renderer = Renderer::default();
        let mut images = ImageCache::default();

        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0));
        let run_frame = |events: Vec<egui::Event>,
                         renderer: &mut Renderer,
                         images: &mut ImageCache| {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("doc_scroll")
                        .drag_to_scroll(false)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            renderer.render_document(
                                ui, &doc, &palette, 1.0, false, None, false, images, None, None,
                            );
                        });
                });
            });
        };

        // Frame 1: initial layout
        run_frame(vec![], &mut renderer, &mut images);
        assert!(renderer.last_blocks.len() >= 2);
        let para = renderer.last_blocks[1].rect;
        let start = Pos2::new(para.left() + 2.0, para.center().y);
        let end = Pos2::new(para.right() - 2.0, para.center().y);

        // Frame 2: hover + press
        run_frame(
            vec![
                egui::Event::PointerMoved(start),
                egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            &mut renderer,
            &mut images,
        );

        // Frame 3: drag
        run_frame(vec![egui::Event::PointerMoved(end)], &mut renderer, &mut images);

        // Frame 4: release
        run_frame(
            vec![egui::Event::PointerButton {
                pos: end,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            &mut renderer,
            &mut images,
        );

        let selected = renderer.selected_text().expect("expected non-empty selection");
        assert!(
            selected.contains("Ciao") && selected.contains("mondo"),
            "unexpected selection: {selected:?}"
        );
    }
}
