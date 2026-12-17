use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Shape, Stroke, Ui, Vec2};
use std::collections::{HashMap, VecDeque};

use crate::theme::Palette;

/// Render a Mermaid diagram natively via `egui::Painter` (F12).
/// Supports basic `flowchart`/`graph` and `sequenceDiagram`, with a clean fallback card.
pub fn render_mermaid(ui: &mut Ui, source: &str, max_width: f32, zoom: f32, palette: &Palette) {
    let trimmed = source.trim();
    let first_line = trimmed.lines().next().unwrap_or("").trim();

    if first_line.starts_with("graph") || first_line.starts_with("flowchart") {
        let horizontal = first_line.contains("LR") || first_line.contains("RL");
        let (nodes, edges) = parse_flowchart(trimmed);
        if !nodes.is_empty() {
            draw_flowchart(ui, &nodes, &edges, horizontal, max_width, zoom, palette);
            return;
        }
    } else if first_line.starts_with("sequenceDiagram") {
        let (participants, messages) = parse_sequence(trimmed);
        if !participants.is_empty() {
            draw_sequence(ui, &participants, &messages, max_width, zoom, palette);
            return;
        }
    }

    // Fallback card for unsupported Mermaid diagram types
    egui::Frame::new()
        .fill(palette.code_bg)
        .stroke(Stroke::new(1.0_f32, palette.code_border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(12.0 * zoom)
        .show(ui, |ui| {
            ui.set_max_width(max_width);
            ui.label(
                egui::RichText::new("Mermaid (anteprima sorgente)")
                    .small()
                    .color(palette.muted),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(trimmed)
                    .font(FontId::monospace(13.0 * zoom))
                    .color(palette.text),
            );
        });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NodeShape {
    Rect,
    Round,
    Diamond,
    Circle,
}

struct FlowNode {
    id: String,
    label: String,
    shape: NodeShape,
}

struct FlowEdge {
    from: String,
    to: String,
    label: Option<String>,
    dashed: bool,
}

fn parse_flowchart(src: &str) -> (Vec<FlowNode>, Vec<FlowEdge>) {
    let mut node_map: HashMap<String, usize> = HashMap::new();
    let mut nodes: Vec<FlowNode> = Vec::new();
    let mut edges: Vec<FlowEdge> = Vec::new();

    let mut upsert = |token: &str| -> Option<String> {
        let t = token.trim().trim_end_matches(';');
        if t.is_empty() {
            return None;
        }
        let (id, label, shape) = parse_node_token(t);
        if id.is_empty() {
            return None;
        }
        if let Some(&idx) = node_map.get(&id) {
            if label != id {
                nodes[idx].label = label;
                nodes[idx].shape = shape;
            }
        } else {
            let idx = nodes.len();
            node_map.insert(id.clone(), idx);
            nodes.push(FlowNode {
                id: id.clone(),
                label,
                shape,
            });
        }
        Some(id)
    };

    for line in src.lines().skip(1) {
        let line = line.trim();
        if line.is_empty()
            || line.starts_with("%%")
            || line.starts_with("subgraph")
            || line == "end"
            || line.starts_with("style ")
            || line.starts_with("classDef ")
        {
            continue;
        }

        if let Some((lhs, rhs, edge_label, dashed)) = split_edge(line) {
            if let (Some(from), Some(to)) = (upsert(lhs), upsert(rhs)) {
                edges.push(FlowEdge {
                    from,
                    to,
                    label: edge_label,
                    dashed,
                });
            }
        } else {
            let _ = upsert(line);
        }
    }

    (nodes, edges)
}

fn split_edge(line: &str) -> Option<(&str, &str, Option<String>, bool)> {
    for (arrow, dashed) in [
        ("-.->", true),
        ("==>", false),
        ("-->", false),
        ("---", false),
        ("->", false),
    ] {
        if let Some(pos) = line.find(arrow) {
            let lhs = &line[..pos];
            let mut rest = line[pos + arrow.len()..].trim();
            let mut label = None;
            if let Some(stripped) = rest.strip_prefix('|') {
                if let Some(end) = stripped.find('|') {
                    label = Some(stripped[..end].trim().to_string());
                    rest = stripped[end + 1..].trim();
                }
            }
            return Some((lhs, rest, label, dashed));
        }
    }
    None
}

fn parse_node_token(tok: &str) -> (String, String, NodeShape) {
    let tok = tok.trim();
    for (open, close, shape) in [
        ("((", "))", NodeShape::Circle),
        ("([", "])", NodeShape::Round),
        ("[[", "]]", NodeShape::Rect),
        ("[", "]", NodeShape::Rect),
        ("(", ")", NodeShape::Round),
        ("{", "}", NodeShape::Diamond),
    ] {
        if let Some(start) = tok.find(open) {
            if let Some(end) = tok.rfind(close) {
                if end > start {
                    let id = tok[..start].trim().to_string();
                    let label = tok[start + open.len()..end]
                        .trim()
                        .trim_matches('"')
                        .replace("<br/>", "\n")
                        .replace("<br>", "\n");
                    return (id, label, shape);
                }
            }
        }
    }
    let id = tok.split_whitespace().next().unwrap_or(tok).to_string();
    (id.clone(), id, NodeShape::Rect)
}

fn draw_flowchart(
    ui: &mut Ui,
    nodes: &[FlowNode],
    edges: &[FlowEdge],
    horizontal: bool,
    max_width: f32,
    zoom: f32,
    palette: &Palette,
) {
    let idx_of: HashMap<&str, usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.as_str(), i))
        .collect();
    let n = nodes.len();
    let mut adj = vec![Vec::new(); n];
    let mut indeg = vec![0usize; n];
    for e in edges {
        if let (Some(&u), Some(&v)) = (idx_of.get(e.from.as_str()), idx_of.get(e.to.as_str())) {
            adj[u].push(v);
            indeg[v] += 1;
        }
    }

    // BFS layering
    let mut layer = vec![0usize; n];
    let mut visited = vec![false; n];
    let mut q = VecDeque::new();
    for i in 0..n {
        if indeg[i] == 0 {
            visited[i] = true;
            q.push_back(i);
        }
    }
    if q.is_empty() && n > 0 {
        visited[0] = true;
        q.push_back(0);
    }
    while let Some(u) = q.pop_front() {
        for &v in &adj[u] {
            if layer[v] < layer[u] + 1 {
                layer[v] = layer[u] + 1;
            }
            if !visited[v] {
                visited[v] = true;
                q.push_back(v);
            }
        }
    }
    let max_layer = layer.iter().copied().max().unwrap_or(0);
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); max_layer + 1];
    for (i, &l) in layer.iter().enumerate() {
        layers[l].push(i);
    }

    let font_size = 13.0 * zoom;
    let node_w = 130.0 * zoom;
    let node_h = 46.0 * zoom;
    let gap_x = 44.0 * zoom;
    let gap_y = 48.0 * zoom;
    let pad = 20.0 * zoom;

    let max_in_layer = layers.iter().map(|l| l.len()).max().unwrap_or(1);
    let (content_w, content_h) = if horizontal {
        (
            pad * 2.0 + (layers.len() as f32) * node_w + (layers.len().saturating_sub(1) as f32) * gap_x,
            pad * 2.0 + (max_in_layer as f32) * node_h + (max_in_layer.saturating_sub(1) as f32) * gap_y,
        )
    } else {
        (
            pad * 2.0 + (max_in_layer as f32) * node_w + (max_in_layer.saturating_sub(1) as f32) * gap_x,
            pad * 2.0 + (layers.len() as f32) * node_h + (layers.len().saturating_sub(1) as f32) * gap_y,
        )
    };

    let scale = if content_w > max_width && max_width > 120.0 {
        max_width / content_w
    } else {
        1.0
    };
    let draw_w = content_w * scale;
    let draw_h = content_h * scale;

    egui::Frame::new()
        .fill(palette.card_bg)
        .stroke(Stroke::new(1.0_f32, palette.code_border))
        .corner_radius(CornerRadius::same(6))
        .show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(draw_w, draw_h), egui::Sense::hover());
            let painter = ui.painter_at(rect);

            let mut centers = vec![Pos2::ZERO; n];
            for (li, group) in layers.iter().enumerate() {
                for (gi, &ni) in group.iter().enumerate() {
                    let (cx, cy) = if horizontal {
                        let group_h = (group.len() as f32) * node_h
                            + (group.len().saturating_sub(1) as f32) * gap_y;
                        let start_y = (content_h - group_h) * 0.5;
                        (
                            pad + (li as f32) * (node_w + gap_x) + node_w * 0.5,
                            start_y + (gi as f32) * (node_h + gap_y) + node_h * 0.5,
                        )
                    } else {
                        let group_w = (group.len() as f32) * node_w
                            + (group.len().saturating_sub(1) as f32) * gap_x;
                        let start_x = (content_w - group_w) * 0.5;
                        (
                            start_x + (gi as f32) * (node_w + gap_x) + node_w * 0.5,
                            pad + (li as f32) * (node_h + gap_y) + node_h * 0.5,
                        )
                    };
                    centers[ni] = rect.min + Vec2::new(cx * scale, cy * scale);
                }
            }

            let sw = node_w * scale;
            let sh = node_h * scale;
            let edge_color = palette.muted;

            // Draw edges
            for e in edges {
                if let (Some(&u), Some(&v)) = (idx_of.get(e.from.as_str()), idx_of.get(e.to.as_str()))
                {
                    let a = centers[u];
                    let b = centers[v];
                    let dir = (b - a).normalized();
                    let start = a + dir * (if horizontal { sw * 0.5 } else { sh * 0.5 });
                    let end = b - dir * (if horizontal { sw * 0.5 } else { sh * 0.5 });
                    let stroke = Stroke::new(1.5 * scale.max(0.75), edge_color);
                    if e.dashed {
                        painter.add(Shape::dashed_line(&[start, end], stroke, 6.0 * scale, 4.0 * scale));
                    } else {
                        painter.line_segment([start, end], stroke);
                    }
                    draw_arrowhead(&painter, end, dir, 7.0 * scale.max(0.75), edge_color);

                    if let Some(lbl) = &e.label {
                        let mid = start.lerp(end, 0.5);
                        painter.text(
                            mid,
                            Align2::CENTER_CENTER,
                            lbl,
                            FontId::proportional((font_size * 0.82 * scale).max(9.0)),
                            palette.text,
                        );
                    }
                }
            }

            // Draw nodes
            let fill = palette.bg;
            let border = Stroke::new(1.5_f32, palette.accent);
            for (i, node) in nodes.iter().enumerate() {
                let c = centers[i];
                let r = Rect::from_center_size(c, Vec2::new(sw, sh));
                match node.shape {
                    NodeShape::Rect => {
                        painter.rect(r, CornerRadius::same(4), fill, border, egui::StrokeKind::Middle);
                    }
                    NodeShape::Round => {
                        painter.rect(
                            r,
                            CornerRadius::same((sh * 0.45) as u8),
                            fill,
                            border,
                            egui::StrokeKind::Middle,
                        );
                    }
                    NodeShape::Circle => {
                        painter.circle(c, sh * 0.55, fill, border);
                    }
                    NodeShape::Diamond => {
                        let pts = vec![
                            Pos2::new(c.x, r.top() - 4.0 * scale),
                            Pos2::new(r.right() + 4.0 * scale, c.y),
                            Pos2::new(c.x, r.bottom() + 4.0 * scale),
                            Pos2::new(r.left() - 4.0 * scale, c.y),
                        ];
                        painter.add(Shape::convex_polygon(pts, fill, border));
                    }
                }
                painter.text(
                    c,
                    Align2::CENTER_CENTER,
                    &node.label,
                    FontId::proportional((font_size * scale).max(9.0)),
                    palette.heading,
                );
            }
        });
}

struct SeqMsg {
    from: usize,
    to: usize,
    label: String,
    dashed: bool,
}

fn parse_sequence(src: &str) -> (Vec<String>, Vec<SeqMsg>) {
    let mut participants: Vec<String> = Vec::new();
    let mut messages: Vec<SeqMsg> = Vec::new();

    let mut get_or_add = |name: &str| -> usize {
        let name = name.trim().to_string();
        if let Some(pos) = participants.iter().position(|p| p == &name) {
            pos
        } else {
            participants.push(name);
            participants.len() - 1
        }
    };

    for line in src.lines().skip(1) {
        let line = line.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        if let Some(rest) = line.strip_prefix("participant ") {
            let label = rest.split(" as ").last().unwrap_or(rest).trim();
            let _ = get_or_add(label);
            continue;
        }
        for (arrow, dashed) in [("-->>", true), ("->>", false), ("-->", true), ("->", false)] {
            if let Some(pos) = line.find(arrow) {
                let from_name = &line[..pos];
                let rest = &line[pos + arrow.len()..];
                let (to_name, label) = if let Some(colon) = rest.find(':') {
                    (&rest[..colon], rest[colon + 1..].trim())
                } else {
                    (rest, "")
                };
                let from = get_or_add(from_name);
                let to = get_or_add(to_name);
                messages.push(SeqMsg {
                    from,
                    to,
                    label: label.to_string(),
                    dashed,
                });
                break;
            }
        }
    }
    (participants, messages)
}

fn draw_sequence(
    ui: &mut Ui,
    participants: &[String],
    messages: &[SeqMsg],
    max_width: f32,
    zoom: f32,
    palette: &Palette,
) {
    let col_w = (150.0 * zoom).min((max_width - 32.0) / participants.len().max(1) as f32).max(90.0);
    let box_h = 34.0 * zoom;
    let row_h = 40.0 * zoom;
    let pad = 20.0 * zoom;
    let total_w = pad * 2.0 + col_w * participants.len() as f32;
    let total_h = pad * 2.0 + box_h + row_h * (messages.len().max(1) as f32) + 16.0 * zoom;

    egui::Frame::new()
        .fill(palette.card_bg)
        .stroke(Stroke::new(1.0_f32, palette.code_border))
        .corner_radius(CornerRadius::same(6))
        .show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(total_w, total_h), egui::Sense::hover());
            let painter = ui.painter_at(rect);

            let xs: Vec<f32> = (0..participants.len())
                .map(|i| rect.left() + pad + col_w * (i as f32 + 0.5))
                .collect();
            let top_y = rect.top() + pad;
            let lifeline_top = top_y + box_h;
            let lifeline_bottom = rect.bottom() - pad;

            for (i, name) in participants.iter().enumerate() {
                let x = xs[i];
                let r = Rect::from_center_size(
                    Pos2::new(x, top_y + box_h * 0.5),
                    Vec2::new(col_w - 16.0, box_h),
                );
                painter.rect(
                    r,
                    CornerRadius::same(4),
                    palette.bg,
                    Stroke::new(1.5_f32, palette.accent),
                    egui::StrokeKind::Middle,
                );
                painter.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    name,
                    FontId::proportional(12.5 * zoom),
                    palette.heading,
                );
                painter.add(Shape::dashed_line(
                    &[Pos2::new(x, lifeline_top), Pos2::new(x, lifeline_bottom)],
                    Stroke::new(1.0_f32, palette.code_border),
                    5.0,
                    4.0,
                ));
            }

            for (mi, msg) in messages.iter().enumerate() {
                let y = lifeline_top + row_h * (mi as f32 + 0.65);
                let x1 = xs[msg.from];
                let x2 = xs[msg.to];
                let stroke = Stroke::new(1.5_f32, palette.muted);
                let a = Pos2::new(x1, y);
                let b = Pos2::new(x2, y);
                if msg.dashed {
                    painter.add(Shape::dashed_line(&[a, b], stroke, 5.0, 4.0));
                } else {
                    painter.line_segment([a, b], stroke);
                }
                let dir = if x2 >= x1 { Vec2::X } else { -Vec2::X };
                draw_arrowhead(&painter, b, dir, 6.5, palette.muted);
                if !msg.label.is_empty() {
                    painter.text(
                        Pos2::new((x1 + x2) * 0.5, y - 9.0 * zoom),
                        Align2::CENTER_BOTTOM,
                        &msg.label,
                        FontId::proportional(11.5 * zoom),
                        palette.text,
                    );
                }
            }
        });
}

fn draw_arrowhead(painter: &egui::Painter, tip: Pos2, dir: Vec2, size: f32, color: Color32) {
    let perp = Vec2::new(-dir.y, dir.x);
    let left = tip - dir * size + perp * (size * 0.55);
    let right = tip - dir * size - perp * (size * 0.55);
    painter.add(Shape::convex_polygon(vec![tip, left, right], color, Stroke::NONE));
}
