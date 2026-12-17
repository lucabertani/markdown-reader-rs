use std::fs;
use std::path::Path;

use crate::markdown::{Block, Document, Inline};

const PAGE_W: f32 = 595.28; // A4 width in pt
const PAGE_H: f32 = 841.89; // A4 height in pt
const MARGIN_X: f32 = 54.0;
const MARGIN_TOP: f32 = 56.0;
const MARGIN_BOTTOM: f32 = 54.0;
const CONTENT_W: f32 = PAGE_W - 2.0 * MARGIN_X;

#[derive(Clone, Copy)]
enum PdfFont {
    Regular,    // F1: Helvetica
    Bold,       // F2: Helvetica-Bold
    Italic,     // F3: Helvetica-Oblique
    Mono,       // F4: Courier
}

impl PdfFont {
    fn id(self) -> &'static str {
        match self {
            Self::Regular => "F1",
            Self::Bold => "F2",
            Self::Italic => "F3",
            Self::Mono => "F4",
        }
    }

    fn avg_char_width(self) -> f32 {
        match self {
            Self::Regular => 0.50,
            Self::Bold => 0.53,
            Self::Italic => 0.50,
            Self::Mono => 0.60,
        }
    }
}

struct PdfBuilder {
    pages: Vec<Vec<u8>>,
    y: f32,
}

impl PdfBuilder {
    fn new() -> Self {
        Self {
            pages: vec![Vec::new()],
            y: PAGE_H - MARGIN_TOP,
        }
    }

    fn cur(&mut self) -> &mut Vec<u8> {
        self.pages.last_mut().unwrap()
    }

    fn new_page(&mut self) {
        self.pages.push(Vec::new());
        self.y = PAGE_H - MARGIN_TOP;
    }

    fn ensure_space(&mut self, needed: f32) {
        if self.y - needed < MARGIN_BOTTOM {
            self.new_page();
        }
    }

    fn draw_text_line(&mut self, x: f32, y: f32, text: &str, font: PdfFont, size: f32, gray: f32) {
        let encoded = encode_pdf_string(text);
        let cmd = format!(
            "BT {gray:.3} g /{} {size:.2} Tf {x:.2} {y:.2} Td ",
            font.id()
        );
        let cur = self.cur();
        cur.extend_from_slice(cmd.as_bytes());
        cur.push(b'(');
        cur.extend_from_slice(&encoded);
        cur.extend_from_slice(b") Tj ET\n");
    }

    fn draw_wrapped(&mut self, text: &str, indent: f32, font: PdfFont, size: f32, leading: f32, gray: f32) {
        let max_w = (CONTENT_W - indent).max(100.0);
        let max_chars = ((max_w / (size * font.avg_char_width())).floor() as usize).max(12);
        for raw_line in text.split('\n') {
            if raw_line.trim().is_empty() {
                self.y -= leading * 0.6;
                continue;
            }
            for line in wrap_text(raw_line, max_chars) {
                self.ensure_space(leading);
                let y = self.y;
                self.draw_text_line(MARGIN_X + indent, y, &line, font, size, gray);
                self.y -= leading;
            }
        }
    }

    fn draw_rect(&mut self, x: f32, y_bottom: f32, w: f32, h: f32, fill_gray: f32, stroke_gray: Option<f32>) {
        let mut cmd = format!("{fill_gray:.3} g {x:.2} {y_bottom:.2} {w:.2} {h:.2} re ");
        if let Some(sg) = stroke_gray {
            cmd.push_str(&format!("{sg:.3} G 0.5 w B\n"));
        } else {
            cmd.push_str("f\n");
        }
        self.cur().extend_from_slice(cmd.as_bytes());
    }

    fn draw_hline(&mut self, x0: f32, x1: f32, y: f32, gray: f32, width: f32) {
        let cmd = format!("{gray:.3} G {width:.2} w {x0:.2} {y:.2} m {x1:.2} {y:.2} l S\n");
        self.cur().extend_from_slice(cmd.as_bytes());
    }

    fn render_blocks(&mut self, blocks: &[Block], indent: f32) {
        for block in blocks {
            match block {
                Block::Heading { level, inlines, .. } => {
                    let (size, gap_before) = match level {
                        1 => (22.0, 14.0),
                        2 => (17.5, 12.0),
                        3 => (14.5, 10.0),
                        4 => (12.5, 8.0),
                        5 => (11.5, 7.0),
                        _ => (10.5, 6.0),
                    };
                    self.y -= gap_before;
                    self.ensure_space(size * 1.6);
                    let text = Inline::plain_text(inlines);
                    self.draw_wrapped(&text, indent, PdfFont::Bold, size, size * 1.32, 0.08);
                    if *level <= 2 {
                        let y = self.y + 4.0;
                        self.draw_hline(MARGIN_X + indent, PAGE_W - MARGIN_X, y, 0.80, 0.6);
                        self.y -= 4.0;
                    }
                    self.y -= 4.0;
                }
                Block::Paragraph(inlines) => {
                    let text = Inline::plain_text(inlines);
                    let is_only_italic = inlines.iter().all(|i| i.style.italic);
                    let is_only_bold = inlines.iter().all(|i| i.style.bold);
                    let font = if is_only_bold {
                        PdfFont::Bold
                    } else if is_only_italic {
                        PdfFont::Italic
                    } else {
                        PdfFont::Regular
                    };
                    self.draw_wrapped(&text, indent, font, 10.5, 15.5, 0.14);
                    self.y -= 6.0;
                }
                Block::CodeBlock { lang, code } => {
                    let size = 8.5;
                    let leading = 11.8;
                    let max_chars = (((CONTENT_W - indent - 16.0) / (size * PdfFont::Mono.avg_char_width())) as usize).max(20);
                    let mut wrapped = Vec::new();
                    if !lang.is_empty() {
                        wrapped.push(format!("[{lang}]"));
                    }
                    for line in code.lines() {
                        if line.is_empty() {
                            wrapped.push(String::new());
                        } else {
                            wrapped.extend(wrap_hard(line, max_chars));
                        }
                    }
                    let pad = 8.0;
                    // Draw in chunks that fit on a page
                    let mut idx = 0;
                    while idx < wrapped.len() {
                        let avail = (self.y - MARGIN_BOTTOM - pad * 2.0).max(0.0);
                        let cap = (avail / leading).floor() as usize;
                        if cap == 0 {
                            self.new_page();
                            continue;
                        }
                        let take = cap.min(wrapped.len() - idx);
                        let box_h = take as f32 * leading + pad * 2.0;
                        let y_bottom = self.y - box_h + 4.0;
                        self.draw_rect(
                            MARGIN_X + indent,
                            y_bottom,
                            CONTENT_W - indent,
                            box_h,
                            0.95,
                            Some(0.82),
                        );
                        self.y -= pad;
                        for line in &wrapped[idx..idx + take] {
                            let y = self.y;
                            self.draw_text_line(MARGIN_X + indent + pad, y, line, PdfFont::Mono, size, 0.15);
                            self.y -= leading;
                        }
                        self.y -= pad + 4.0;
                        idx += take;
                    }
                    self.y -= 4.0;
                }
                Block::Mermaid { source } => {
                    self.render_blocks(
                        &[Block::CodeBlock {
                            lang: "mermaid".to_string(),
                            code: source.clone(),
                        }],
                        indent,
                    );
                }
                Block::MathBlock { raw, .. } => {
                    self.ensure_space(28.0);
                    self.draw_wrapped(raw.trim(), indent + 18.0, PdfFont::Italic, 11.0, 16.0, 0.12);
                    self.y -= 6.0;
                }
                Block::BlockQuote(inner) => {
                    let start_y = self.y + 4.0;
                    let start_page = self.pages.len();
                    self.render_blocks(inner, indent + 16.0);
                    let end_y = self.y + 6.0;
                    if self.pages.len() == start_page {
                        let x = MARGIN_X + indent + 5.0;
                        let cmd = format!("0.55 G 2.0 w {x:.2} {start_y:.2} m {x:.2} {end_y:.2} l S\n");
                        self.cur().extend_from_slice(cmd.as_bytes());
                    }
                    self.y -= 4.0;
                }
                Block::List { start, items } => {
                    for (i, item) in items.iter().enumerate() {
                        let marker = match item.task {
                            Some(true) => "[x] ".to_string(),
                            Some(false) => "[ ] ".to_string(),
                            None => match start {
                                Some(n) => format!("{}. ", n + i as u64),
                                None => "- ".to_string(),
                            },
                        };
                        self.ensure_space(16.0);
                        let y = self.y;
                        self.draw_text_line(MARGIN_X + indent + 4.0, y, &marker, PdfFont::Regular, 10.5, 0.25);
                        self.render_blocks(&item.blocks, indent + 20.0);
                    }
                    self.y -= 4.0;
                }
                Block::Table { headers, rows, .. } => {
                    let cols = headers
                        .len()
                        .max(rows.iter().map(|r| r.len()).max().unwrap_or(0));
                    if cols == 0 {
                        continue;
                    }
                    let col_w = (CONTENT_W - indent) / cols as f32;
                    let row_h = 18.0;
                    if !headers.is_empty() {
                        self.ensure_space(row_h);
                        let yb = self.y - row_h + 5.0;
                        self.draw_rect(MARGIN_X + indent, yb, CONTENT_W - indent, row_h, 0.92, Some(0.75));
                        for (c, cell) in headers.iter().enumerate() {
                            let txt = truncate_to_width(&Inline::plain_text(cell), col_w - 8.0, 9.5);
                            let y = self.y - 8.0;
                            self.draw_text_line(MARGIN_X + indent + c as f32 * col_w + 4.0, y, &txt, PdfFont::Bold, 9.5, 0.1);
                        }
                        self.y -= row_h;
                    }
                    for (ri, row) in rows.iter().enumerate() {
                        self.ensure_space(row_h);
                        let yb = self.y - row_h + 5.0;
                        let bg = if ri % 2 == 1 { 0.97 } else { 1.0 };
                        self.draw_rect(MARGIN_X + indent, yb, CONTENT_W - indent, row_h, bg, Some(0.82));
                        for (c, cell) in row.iter().enumerate() {
                            let txt = truncate_to_width(&Inline::plain_text(cell), col_w - 8.0, 9.0);
                            let y = self.y - 8.0;
                            self.draw_text_line(MARGIN_X + indent + c as f32 * col_w + 4.0, y, &txt, PdfFont::Regular, 9.0, 0.15);
                        }
                        self.y -= row_h;
                    }
                    self.y -= 8.0;
                }
                Block::Image { alt, url } => {
                    let label = if alt.is_empty() {
                        format!("[Immagine: {url}]")
                    } else {
                        format!("[Immagine: {alt}]")
                    };
                    self.draw_wrapped(&label, indent, PdfFont::Italic, 9.5, 14.0, 0.40);
                    self.y -= 4.0;
                }
                Block::ThematicBreak => {
                    self.ensure_space(16.0);
                    self.y -= 6.0;
                    let y = self.y;
                    self.draw_hline(MARGIN_X + indent, PAGE_W - MARGIN_X, y, 0.72, 0.8);
                    self.y -= 10.0;
                }
            }
        }
    }

    fn finish(mut self, title: &str) -> Vec<u8> {
        let total = self.pages.len();
        for i in 0..total {
            let footer = format!("Pagina {} / {}", i + 1, total);
            let encoded = encode_pdf_string(&footer);
            let cmd = format!("BT 0.500 g /F1 8.50 Tf {:.2} 28.00 Td ", PAGE_W * 0.5 - 24.0);
            self.pages[i].extend_from_slice(cmd.as_bytes());
            self.pages[i].push(b'(');
            self.pages[i].extend_from_slice(&encoded);
            self.pages[i].extend_from_slice(b") Tj ET\n");
        }

        // Objects:
        // 1: Catalog
        // 2: Pages
        // 3..=6: Fonts (F1..F4)
        // 7: Info
        // For each page i: content = 8 + i*2, page = 9 + i*2
        let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets: Vec<usize> = vec![0];

        let mut push_obj = |body: &[u8]| -> usize {
            offsets.push(out.len());
            let id = offsets.len() - 1;
            out.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendobj\n");
            id
        };

        push_obj(b"<< /Type /Catalog /Pages 2 0 R >>");

        let kids: String = (0..total)
            .map(|i| format!("{} 0 R", 9 + i * 2))
            .collect::<Vec<_>>()
            .join(" ");
        push_obj(format!("<< /Type /Pages /Kids [{kids}] /Count {total} >>").as_bytes());

        for base in ["Helvetica", "Helvetica-Bold", "Helvetica-Oblique", "Courier"] {
            push_obj(
                format!("<< /Type /Font /Subtype /Type1 /BaseFont /{base} /Encoding /WinAnsiEncoding >>")
                    .as_bytes(),
            );
        }

        let mut info = b"<< /Title (".to_vec();
        info.extend_from_slice(&encode_pdf_string(title));
        info.extend_from_slice(b") /Producer (markdown-preview-rs) >>");
        push_obj(&info);

        for stream in &self.pages {
            let mut content_obj = format!("<< /Length {} >>\nstream\n", stream.len()).into_bytes();
            content_obj.extend_from_slice(stream);
            content_obj.extend_from_slice(b"endstream");
            let content_id = push_obj(&content_obj);

            let page_obj = format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W:.2} {PAGE_H:.2}] \
                 /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R /F4 6 0 R >> >> \
                 /Contents {content_id} 0 R >>"
            );
            push_obj(page_obj.as_bytes());
        }

        let xref_pos = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n", offsets.len()).as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
        for off in offsets.iter().skip(1) {
            out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R /Info 7 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n",
                offsets.len()
            )
            .as_bytes(),
        );
        out
    }
}

pub fn export_pdf(doc: &Document, title: &str, dest: &Path) -> Result<(), String> {
    let mut builder = PdfBuilder::new();
    builder.render_blocks(&doc.blocks, 0.0);
    let bytes = builder.finish(title);
    fs::write(dest, bytes).map_err(|e| format!("Errore salvataggio PDF: {e}"))
}

pub fn print_document(doc: &Document, title: &str) -> Result<(), String> {
    let temp_dir = std::env::temp_dir();
    let pdf_path = temp_dir.join("markdown-preview-print.pdf");
    export_pdf(doc, title, &pdf_path)?;

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let path_str = pdf_path.to_string_lossy().replace('\'', "''");
        let status = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!("Start-Process -FilePath '{path_str}' -Verb Print"),
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("Errore avvio stampa: {e}"))?;
        if !status.success() {
            // Fallback: open the PDF so the user can print from their PDF viewer
            let _ = open::that(&pdf_path);
            return Err("Nessuna stampante/gestore PDF predefinito; aperto il PDF per la stampa manuale.".to_string());
        }
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let status = std::process::Command::new("lp").arg(&pdf_path).status();
        match status {
            Ok(s) if s.success() => Ok(()),
            _ => {
                let _ = open::that(&pdf_path);
                Err("Comando 'lp' non disponibile; aperto il PDF per la stampa manuale.".to_string())
            }
        }
    }
}

fn encode_pdf_string(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for c in s.chars() {
        let b = match c {
            '(' => {
                out.extend_from_slice(b"\\(");
                continue;
            }
            ')' => {
                out.extend_from_slice(b"\\)");
                continue;
            }
            '\\' => {
                out.extend_from_slice(b"\\\\");
                continue;
            }
            '\u{0020}'..='\u{00FF}' => c as u8, // WinAnsi matches Latin-1 here
            '€' => 0x80,
            '–' => 0x96,
            '—' => 0x97,
            '‘' => 0x91,
            '’' => 0x92,
            '“' => 0x93,
            '”' => 0x94,
            '•' => 0x95,
            '…' => 0x85,
            '→' => {
                out.extend_from_slice(b"->");
                continue;
            }
            '←' => {
                out.extend_from_slice(b"<-");
                continue;
            }
            '≤' => {
                out.extend_from_slice(b"<=");
                continue;
            }
            '≥' => {
                out.extend_from_slice(b">=");
                continue;
            }
            '≠' => {
                out.extend_from_slice(b"!=");
                continue;
            }
            '\t' => b' ',
            _ => b'?',
        };
        out.push(b);
    }
    out
}

fn wrap_text(line: &str, max_chars: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for word in line.split_whitespace() {
        if current.is_empty() {
            current.push_str(word);
        } else if current.chars().count() + 1 + word.chars().count() <= max_chars {
            current.push(' ');
            current.push_str(word);
        } else {
            out.push(std::mem::take(&mut current));
            current.push_str(word);
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

fn wrap_hard(line: &str, max_chars: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut count = 0;
    for c in line.chars() {
        buf.push(c);
        count += 1;
        if count >= max_chars {
            out.push(std::mem::take(&mut buf));
            count = 0;
        }
    }
    if !buf.is_empty() {
        out.push(buf);
    }
    out
}

fn truncate_to_width(s: &str, width: f32, font_size: f32) -> String {
    let max_chars = ((width / (font_size * 0.52)).floor() as usize).max(3);
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = chars[..max_chars.saturating_sub(1)].iter().collect();
        out.push('…');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::parse_markdown;

    #[test]
    fn generates_valid_pdf_header_and_eof() {
        let md = "# Titolo\n\nTesto con accenti: àèéìòù.\n\n```rust\nfn main() {}\n```\n";
        let doc = parse_markdown(md);
        let mut b = PdfBuilder::new();
        b.render_blocks(&doc.blocks, 0.0);
        let bytes = b.finish("Test");
        assert!(bytes.starts_with(b"%PDF-1.4\n"));
        assert!(bytes.ends_with(b"%%EOF\n"));
    }
}
