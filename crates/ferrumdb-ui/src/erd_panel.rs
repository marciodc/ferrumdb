use crate::app::FerrumDbApp;
use ferrumdb_core::{ColumnInfo, ForeignKeyInfo};
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Icon;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::scroll::{ScrollableElement as _, ScrollbarAxis};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::{HashMap, HashSet};

/// Entity node displayed in the ER Diagram view.
#[derive(Debug, Clone)]
pub struct ErdTableNode {
    pub name: String,
    pub columns: Vec<ColumnInfo>,
    pub foreign_keys: Vec<ForeignKeyInfo>,
}

/// Filters ERD nodes to the focused table and its direct FK neighbors.
pub fn filter_erd_neighbors(nodes: &[ErdTableNode], focus_table: &str) -> Vec<ErdTableNode> {
    let mut related: HashSet<&str> = HashSet::new();
    related.insert(focus_table);
    for node in nodes {
        if node.name == focus_table {
            for fk in &node.foreign_keys {
                related.insert(fk.referenced_table.as_str());
            }
        } else if node
            .foreign_keys
            .iter()
            .any(|fk| fk.referenced_table == focus_table)
        {
            related.insert(node.name.as_str());
        }
    }
    nodes
        .iter()
        .filter(|n| related.contains(n.name.as_str()))
        .cloned()
        .collect()
}

#[derive(Clone)]
struct ErdEdgeGeom {
    points: Vec<(f32, f32)>,
    fk_port: (f32, f32),
    pk_port: (f32, f32),
    highlighted: bool,
}

fn ordered_columns(node: &ErdTableNode) -> (Vec<&ColumnInfo>, Vec<&ColumnInfo>) {
    let mut pks = Vec::new();
    let mut others = Vec::new();
    for col in &node.columns {
        if col.is_primary_key {
            pks.push(col);
        } else {
            others.push(col);
        }
    }
    (pks, others)
}

fn estimate_card_size(node: &ErdTableNode, scale: f32) -> (f32, f32) {
    let max_chars = node
        .columns
        .iter()
        .map(|c| c.name.chars().count())
        .chain(std::iter::once(node.name.chars().count()))
        .max()
        .unwrap_or(10);
    let w = ((max_chars as f32 * 6.8 + 46.0).clamp(156.0, 236.0)) * scale;
    let hdr_h = 24.0 * scale;
    let row_h = 18.0 * scale;
    let (pks, others) = ordered_columns(node);
    let div_h = if !pks.is_empty() && !others.is_empty() {
        3.0 * scale
    } else {
        0.0
    };
    let h = hdr_h + (pks.len() + others.len()) as f32 * row_h + div_h + 6.0 * scale;
    (w, h)
}

/// Computes a DBeaver-style layered graph layout for ERD cards.
fn compute_erd_layout<'a>(
    nodes: &'a [ErdTableNode],
    focus_table: Option<&str>,
    scale: f32,
) -> HashMap<&'a str, (f32, f32)> {
    let mut positions = HashMap::new();
    if nodes.is_empty() {
        return positions;
    }

    let sizes: HashMap<&str, (f32, f32)> = nodes
        .iter()
        .map(|n| (n.name.as_str(), estimate_card_size(n, scale)))
        .collect();

    let col_gap = 88.0 * scale;
    let row_gap = 34.0 * scale;
    let pad_x = 28.0 * scale;
    let pad_y = 24.0 * scale;

    if let Some(focus) = focus_table.filter(|f| nodes.iter().any(|n| n.name == *f)) {
        let focus_node = nodes.iter().find(|n| n.name == focus).unwrap();
        let parent_names: HashSet<&str> = focus_node
            .foreign_keys
            .iter()
            .map(|fk| fk.referenced_table.as_str())
            .filter(|t| *t != focus)
            .collect();

        let mut left_nodes: Vec<&ErdTableNode> = Vec::new();
        let mut right_nodes: Vec<&ErdTableNode> = Vec::new();
        for n in nodes {
            if n.name == focus {
                continue;
            }
            if parent_names.contains(n.name.as_str()) {
                right_nodes.push(n);
            } else {
                left_nodes.push(n);
            }
        }

        let left_cols = if left_nodes.len() > 6 { 2 } else { 1 };
        let mut columns: Vec<Vec<&ErdTableNode>> = vec![Vec::new(); left_cols + 2];
        let mut col_heights = vec![0.0f32; left_cols + 2];

        for n in left_nodes {
            let mut best = 0usize;
            for c in 1..left_cols {
                if col_heights[c] < col_heights[best] {
                    best = c;
                }
            }
            let (_, h) = sizes[n.name.as_str()];
            columns[best].push(n);
            col_heights[best] += h + row_gap;
        }
        columns[left_cols].push(focus_node);
        let focus_h = sizes[focus].1;
        col_heights[left_cols] = focus_h + row_gap;
        for n in right_nodes {
            let (_, h) = sizes[n.name.as_str()];
            columns[left_cols + 1].push(n);
            col_heights[left_cols + 1] += h + row_gap;
        }

        let max_col_h = col_heights.iter().copied().fold(0.0f32, f32::max);
        let mut cur_x = pad_x;
        for (c_idx, col) in columns.iter().enumerate() {
            if col.is_empty() {
                continue;
            }
            let col_w = col
                .iter()
                .map(|n| sizes[n.name.as_str()].0)
                .fold(0.0f32, f32::max);
            let total_h = col_heights[c_idx].max(row_gap) - row_gap;
            let mut cur_y = pad_y + ((max_col_h - total_h) * 0.45).max(0.0);
            for n in col {
                let (w, h) = sizes[n.name.as_str()];
                let x_offset = (col_w - w) * 0.5;
                positions.insert(n.name.as_str(), (cur_x + x_offset, cur_y));
                cur_y += h + row_gap;
            }
            cur_x += col_w + col_gap;
        }
        return positions;
    }

    // Full-schema layered layout: sort by connectivity degree and balance across columns.
    let mut in_deg: HashMap<&str, usize> = HashMap::new();
    let mut out_deg: HashMap<&str, usize> = HashMap::new();
    for n in nodes {
        out_deg.insert(n.name.as_str(), n.foreign_keys.len());
        for fk in &n.foreign_keys {
            *in_deg.entry(fk.referenced_table.as_str()).or_insert(0) += 1;
        }
    }
    let mut sorted: Vec<&ErdTableNode> = nodes.iter().collect();
    sorted.sort_by(|a, b| {
        let da = in_deg.get(a.name.as_str()).copied().unwrap_or(0)
            + out_deg.get(a.name.as_str()).copied().unwrap_or(0);
        let db = in_deg.get(b.name.as_str()).copied().unwrap_or(0)
            + out_deg.get(b.name.as_str()).copied().unwrap_or(0);
        db.cmp(&da).then_with(|| a.name.cmp(&b.name))
    });

    let num_cols = match nodes.len() {
        0..=2 => nodes.len().max(1),
        3..=6 => 3,
        _ => 4,
    };
    let mut col_items: Vec<Vec<&ErdTableNode>> = vec![Vec::new(); num_cols];
    let mut col_heights = vec![0.0f32; num_cols];

    for n in sorted {
        let mut best = 0usize;
        for c in 1..num_cols {
            if col_heights[c] < col_heights[best] {
                best = c;
            }
        }
        let (_, h) = sizes[n.name.as_str()];
        col_items[best].push(n);
        col_heights[best] += h + row_gap;
    }

    let mut cur_x = pad_x;
    for col in &col_items {
        if col.is_empty() {
            continue;
        }
        let col_w = col
            .iter()
            .map(|n| sizes[n.name.as_str()].0)
            .fold(0.0f32, f32::max);
        let mut cur_y = pad_y;
        for n in col {
            let (w, h) = sizes[n.name.as_str()];
            positions.insert(n.name.as_str(), (cur_x + (col_w - w) * 0.5, cur_y));
            cur_y += h + row_gap;
        }
        cur_x += col_w + col_gap;
    }

    positions
}

fn dbeaver_col_icon(col: &ColumnInfo, is_fk: bool, scale: f32) -> AnyElement {
    let blue = rgb(0x2563eb);
    let icon_sz = px((11.5 * scale).max(9.0));
    if col.is_primary_key || is_fk {
        return Icon::new(IconName::KeyRound)
            .size(icon_sz)
            .text_color(blue)
            .into_any_element();
    }
    let ty = col.type_name.to_lowercase();
    if ty.contains("bool") {
        Icon::new(IconName::Check)
            .size(icon_sz)
            .text_color(blue)
            .into_any_element()
    } else if ty.contains("date") || ty.contains("time") {
        Icon::new(IconName::Clock)
            .size(icon_sz)
            .text_color(blue)
            .into_any_element()
    } else if ty.contains("int")
        || ty.contains("num")
        || ty.contains("dec")
        || ty.contains("float")
        || ty.contains("double")
        || ty.contains("real")
        || ty.contains("serial")
    {
        div()
            .w(px(16.0 * scale))
            .text_color(blue)
            .font_semibold()
            .text_size(px((9.0 * scale).max(7.5)))
            .child("123")
            .into_any_element()
    } else if ty.contains("bytea") || ty.contains("blob") || ty.contains("binary") {
        div()
            .w(px(16.0 * scale))
            .text_color(blue)
            .font_semibold()
            .text_size(px((9.0 * scale).max(7.5)))
            .child("01")
            .into_any_element()
    } else if ty.contains("json") {
        Icon::new(IconName::Braces)
            .size(icon_sz)
            .text_color(blue)
            .into_any_element()
    } else {
        div()
            .w(px(16.0 * scale))
            .text_color(blue)
            .font_semibold()
            .text_size(px((9.0 * scale).max(7.5)))
            .child("A-Z")
            .into_any_element()
    }
}

fn draw_dashed_polyline(
    window: &mut Window,
    points: &[(f32, f32)],
    origin: Point<Pixels>,
    color: Hsla,
    width: f32,
) {
    let dash = 5.0f32;
    let gap = 4.0f32;
    for seg in points.windows(2) {
        let (x0, y0) = seg[0];
        let (x1, y1) = seg[1];
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 0.5 {
            continue;
        }
        let ux = dx / len;
        let uy = dy / len;
        let mut t = 0.0f32;
        while t < len {
            let t_end = (t + dash).min(len);
            let mut builder = PathBuilder::stroke(px(width));
            builder.move_to(point(
                origin.x + px(x0 + ux * t),
                origin.y + px(y0 + uy * t),
            ));
            builder.line_to(point(
                origin.x + px(x0 + ux * t_end),
                origin.y + px(y0 + uy * t_end),
            ));
            if let Ok(path) = builder.build() {
                window.paint_path(path, color);
            }
            t += dash + gap;
        }
    }
}

/// Renders an Entity-Relationship Diagram (ERD) overview of tables and their
/// foreign-key relationships in DBeaver style, supporting zoom, column/relation
/// highlighting, and drag-to-move.
#[allow(clippy::too_many_arguments)]
pub fn render_erd_panel(
    all_nodes: &[ErdTableNode],
    erd_focus_table: Option<&str>,
    selected_table_name: Option<&str>,
    zoom_pct: u16,
    erd_positions: &HashMap<String, (f32, f32)>,
    erd_selected_col: Option<(&str, &str)>,
    erd_fk_source: Option<(&str, &str)>,
    erd_prefs: (bool, bool, bool),
    scroll_handle: &ScrollHandle,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let (erd_show_types, erd_show_grid, erd_orthogonal_lines) = erd_prefs;
    let focused_nodes;
    let nodes: &[ErdTableNode] = if let Some(focus) = erd_focus_table {
        focused_nodes = filter_erd_neighbors(all_nodes, focus);
        &focused_nodes
    } else {
        all_nodes
    };
    let theme = cx.theme();
    let locale = crate::app::current_locale(cx);
    let is_dark = theme.is_dark();
    let muted = theme.muted_foreground;
    let canvas_bg: Rgba = if is_dark {
        theme.background.into()
    } else {
        rgb(0xffffff)
    };
    let card_bg: Rgba = if is_dark {
        theme.background.into()
    } else {
        rgb(0xffffff)
    };
    let scale = zoom_pct as f32 / 100.0;

    if nodes.is_empty() {
        return div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_sm()
            .text_color(muted)
            .child(ferrumdb_core::t(locale, "erd.empty"))
            .into_any_element();
    }

    let auto_layout = compute_erd_layout(nodes, erd_focus_table, scale);
    let mut max_x = 720.0f32;
    let mut max_y = 420.0f32;
    let mut node_rects: HashMap<&str, (f32, f32, f32, f32)> = HashMap::new();
    let mut col_y_map: HashMap<(&str, &str), f32> = HashMap::new();

    // Determine which (table, col) pairs are highlighted by the current selection.
    let mut highlighted_cols: HashSet<(&str, &str)> = HashSet::new();
    if let Some((sel_tbl, sel_col)) = erd_selected_col {
        highlighted_cols.insert((sel_tbl, sel_col));
        for node in nodes {
            for fk in &node.foreign_keys {
                let fk_col = fk.columns.first().map(String::as_str).unwrap_or("");
                let pk_col = fk
                    .referenced_columns
                    .first()
                    .map(String::as_str)
                    .unwrap_or("id");
                if (node.name == sel_tbl && fk_col == sel_col)
                    || (fk.referenced_table == sel_tbl && pk_col == sel_col)
                {
                    highlighted_cols.insert((node.name.as_str(), fk_col));
                    highlighted_cols.insert((fk.referenced_table.as_str(), pk_col));
                }
            }
        }
    }

    let mut relation_count = 0usize;
    let hdr_h = 24.0 * scale;
    let row_h = 18.0 * scale;
    let border_blue = rgb(0x0284c7);
    let highlight_green = rgb(0x8fd175);

    let cards: Vec<_> = nodes
        .iter()
        .enumerate()
        .map(|(n_idx, node)| {
            let (card_w, card_h) = estimate_card_size(node, scale);
            let default_pos = auto_layout
                .get(node.name.as_str())
                .copied()
                .unwrap_or((24.0, 24.0));
            let (pos_x, pos_y) = erd_positions
                .get(&node.name)
                .copied()
                .unwrap_or(default_pos);
            max_x = max_x.max(pos_x + card_w + 64.0);
            max_y = max_y.max(pos_y + card_h + 64.0);
            node_rects.insert(node.name.as_str(), (pos_x, pos_y, card_w, card_h));

            let fk_cols: HashSet<&str> = node
                .foreign_keys
                .iter()
                .flat_map(|fk| fk.columns.iter().map(String::as_str))
                .collect();

            let (pks, others) = ordered_columns(node);
            let has_divider = !pks.is_empty() && !others.is_empty();

            let mut cur_col_y = pos_y + hdr_h + 2.0 * scale;
            let mut col_rows: Vec<AnyElement> = Vec::with_capacity(pks.len() + others.len() + 1);
            let ordered_groups: [(&[&ColumnInfo], bool, usize); 2] = [
                (&pks, true, 0),
                (&others, false, pks.len()),
            ];
            for (g_idx, (cols, is_pk, base_idx)) in ordered_groups.into_iter().enumerate() {
                if g_idx == 1 && has_divider {
                    cur_col_y += 3.0 * scale;
                    col_rows.push(
                        div()
                            .w_full()
                            .h(px(1.0))
                            .my(px(1.0 * scale))
                            .bg(border_blue)
                            .into_any_element(),
                    );
                }
                for (idx, col) in cols.iter().enumerate() {
                    let col_mid_y = cur_col_y + row_h * 0.5;
                    cur_col_y += row_h;
                    col_y_map.insert((node.name.as_str(), col.name.as_str()), col_mid_y);

                    let is_fk = fk_cols.contains(col.name.as_str());
                    let is_hl = highlighted_cols.contains(&(node.name.as_str(), col.name.as_str()));
                    let tbl_c = node.name.clone();
                    let col_c = col.name.clone();

                    col_rows.push(
                        div()
                            .id(("erd-col", n_idx * 256 + base_idx + idx))
                            .h(px(row_h))
                            .px_1p5()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_size(px((11.5 * scale).max(9.5)))
                            .when(is_hl, |el| el.bg(highlight_green).text_color(rgb(0x111827)))
                            .when(is_pk, |el| el.font_semibold())
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let next = (tbl_c.clone(), col_c.clone());
                                if this.erd_selected_col.as_ref() == Some(&next) {
                                    this.erd_selected_col = None;
                                } else {
                                    this.erd_selected_col = Some(next);
                                }
                                cx.notify();
                            }))
                            .child(dbeaver_col_icon(col, is_fk, scale))
                            .child(div().flex_1().truncate().child(col.name.clone()))
                            .when(erd_show_types, |el| {
                                el.child(
                                    div()
                                        .flex_shrink_0()
                                        .text_color(muted)
                                        .text_size(px((10.0 * scale).max(8.5)))
                                        .child(col.type_name.clone()),
                                )
                            })
                            .into_any_element(),
                    );
                }
            }

            let is_focused_card = erd_focus_table == Some(node.name.as_str())
                || selected_table_name == Some(node.name.as_str());
            let hdr_bg = if is_focused_card {
                rgb(0xf26b3a)
            } else {
                rgb(0x000000)
            };
            let hdr_fg = if is_focused_card {
                rgb(0x111827)
            } else {
                rgb(0xffffff)
            };
            let tbl_open = node.name.clone();
            let tbl_drag = node.name.clone();

            div()
                .absolute()
                .left(px(pos_x))
                .top(px(pos_y))
                .w(px(card_w))
                .rounded_none()
                .border_1()
                .border_color(border_blue)
                .bg(card_bg)
                .overflow_hidden()
                .child(
                    div()
                        .id(("erd-card-hdr", n_idx))
                        .h(px(hdr_h))
                        .px_2()
                        .bg(hdr_bg)
                        .text_color(hdr_fg)
                        .border_b_1()
                        .border_color(border_blue)
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap_1()
                        .text_size(px((11.5 * scale).max(9.5)))
                        .font_semibold()
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, ev: &MouseDownEvent, _, _| {
                                let mx = f32::from(ev.position.x);
                                let my = f32::from(ev.position.y);
                                this.erd_drag = Some((tbl_drag.clone(), mx, my, pos_x, pos_y));
                            }),
                        )
                        .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                            if ev.click_count() >= 2 {
                                let q = format!(
                                    "SELECT * FROM \"{}\" LIMIT 100;",
                                    tbl_open.replace('"', "\"\"")
                                );
                                this.open_table_preview(tbl_open.clone(), q, window, cx);
                            }
                        }))
                        .child(
                            Icon::new(IconName::Table)
                                .size(px((12.0 * scale).max(9.0)))
                                .text_color(if is_focused_card {
                                    rgb(0x4b5563)
                                } else {
                                    rgb(0x60a5fa)
                                }),
                        )
                        .child(div().truncate().child(node.name.clone())),
                )
                .child(div().py(px(2.0 * scale)).children(col_rows))
        })
        .collect();

    // Build polyline edge geometries for canvas rendering.
    let mut edges: Vec<ErdEdgeGeom> = Vec::new();
    for node in nodes {
        let Some(&(sx, sy, sw, sh)) = node_rects.get(node.name.as_str()) else {
            continue;
        };
        for fk in &node.foreign_keys {
            relation_count += 1;
            let Some(&(dx, dy, dw, dh)) = node_rects.get(fk.referenced_table.as_str()) else {
                continue;
            };
            let fk_col = fk.columns.first().map(String::as_str).unwrap_or("");
            let pk_col = fk
                .referenced_columns
                .first()
                .map(String::as_str)
                .unwrap_or("id");
            let src_y = col_y_map
                .get(&(node.name.as_str(), fk_col))
                .copied()
                .unwrap_or(sy + (sh * 0.5).min(48.0 * scale));
            let dst_y = col_y_map
                .get(&(fk.referenced_table.as_str(), pk_col))
                .copied()
                .unwrap_or(dy + (dh * 0.5).min(48.0 * scale));

            let highlighted = erd_selected_col.is_some_and(|(st, sc)| {
                (st == node.name && sc == fk_col)
                    || (st == fk.referenced_table && sc == pk_col)
            });

            if node.name == fk.referenced_table {
                let loop_x = sx + sw + 22.0 * scale;
                let stub_x = sx + sw + 10.0 * scale;
                edges.push(ErdEdgeGeom {
                    points: vec![
                        (sx + sw, src_y),
                        (stub_x, src_y),
                        (loop_x, (src_y + dst_y) * 0.5),
                        (stub_x, dst_y),
                        (sx + sw, dst_y),
                    ],
                    fk_port: (sx + sw, src_y),
                    pk_port: (sx + sw, dst_y),
                    highlighted,
                });
                continue;
            }

            let stub = 16.0 * scale;
            let (src_x, src_stub_x, dst_x, dst_stub_x) = if dx >= sx + sw - 4.0 {
                (sx + sw, sx + sw + stub, dx, dx - stub)
            } else if sx >= dx + dw - 4.0 {
                (sx, sx - stub, dx + dw, dx + dw + stub)
            } else {
                // Vertically stacked in same column: route out the right side cleanly
                let right_lane = (sx + sw).max(dx + dw) + stub;
                (sx + sw, right_lane, dx + dw, right_lane)
            };

            let points = if erd_orthogonal_lines {
                let mid_x = (src_stub_x + dst_stub_x) * 0.5;
                vec![
                    (src_x, src_y),
                    (mid_x, src_y),
                    (mid_x, dst_y),
                    (dst_x, dst_y),
                ]
            } else {
                vec![
                    (src_x, src_y),
                    (src_stub_x, src_y),
                    (dst_stub_x, dst_y),
                    (dst_x, dst_y),
                ]
            };

            edges.push(ErdEdgeGeom {
                points,
                fk_port: (src_x, src_y),
                pk_port: (dst_x, dst_y),
                highlighted,
            });
        }
    }

    let line_blue: Hsla = rgb(0x5b9bd5).into();
    let line_green: Hsla = rgb(0x65a30d).into();
    let dot_dark: Hsla = rgb(0x4b5563).into();
    let white_fill: Hsla = card_bg.into();

    let grid_line_color: Hsla = muted.opacity(0.22);
    let grid_step = (24.0 * scale).max(12.0);
    let connector_canvas = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let origin = bounds.origin;
            if erd_show_grid {
                let w = f32::from(bounds.size.width);
                let h = f32::from(bounds.size.height);
                let mut gx = grid_step;
                while gx < w {
                    let mut b = PathBuilder::stroke(px(1.0));
                    b.move_to(point(origin.x + px(gx), origin.y));
                    b.line_to(point(origin.x + px(gx), origin.y + px(h)));
                    if let Ok(path) = b.build() {
                        window.paint_path(path, grid_line_color);
                    }
                    gx += grid_step;
                }
                let mut gy = grid_step;
                while gy < h {
                    let mut b = PathBuilder::stroke(px(1.0));
                    b.move_to(point(origin.x, origin.y + px(gy)));
                    b.line_to(point(origin.x + px(w), origin.y + px(gy)));
                    if let Ok(path) = b.build() {
                        window.paint_path(path, grid_line_color);
                    }
                    gy += grid_step;
                }
            }
            for edge in &edges {
                if edge.highlighted {
                    draw_dashed_polyline(window, &edge.points, origin, line_green, 1.8);
                } else {
                    let mut builder = PathBuilder::stroke(px(1.0));
                    if let Some(&(x0, y0)) = edge.points.first() {
                        builder.move_to(point(origin.x + px(x0), origin.y + px(y0)));
                        for &(px_i, py_i) in &edge.points[1..] {
                            builder.line_to(point(origin.x + px(px_i), origin.y + px(py_i)));
                        }
                        if let Ok(path) = builder.build() {
                            window.paint_path(path, line_blue);
                        }
                    }
                }

                // Hollow diamond ◇ at PK (parent) end
                let (px_x, px_y) = edge.pk_port;
                let r = 4.0f32;
                let mut d_fill = PathBuilder::fill();
                d_fill.move_to(point(origin.x + px(px_x), origin.y + px(px_y - r)));
                d_fill.line_to(point(origin.x + px(px_x + r), origin.y + px(px_y)));
                d_fill.line_to(point(origin.x + px(px_x), origin.y + px(px_y + r)));
                d_fill.line_to(point(origin.x + px(px_x - r), origin.y + px(px_y)));
                d_fill.close();
                if let Ok(path) = d_fill.build() {
                    window.paint_path(path, white_fill);
                }
                let mut d_stroke = PathBuilder::stroke(px(1.0));
                d_stroke.move_to(point(origin.x + px(px_x), origin.y + px(px_y - r)));
                d_stroke.line_to(point(origin.x + px(px_x + r), origin.y + px(px_y)));
                d_stroke.line_to(point(origin.x + px(px_x), origin.y + px(px_y + r)));
                d_stroke.line_to(point(origin.x + px(px_x - r), origin.y + px(px_y)));
                d_stroke.close();
                if let Ok(path) = d_stroke.build() {
                    window.paint_path(path, if edge.highlighted { line_green } else { line_blue });
                }

                // Filled dark dot ● at FK (child) end
                let (fx_x, fx_y) = edge.fk_port;
                let dr = 3.2f32;
                let mut c_fill = PathBuilder::fill();
                c_fill.move_to(point(origin.x + px(fx_x), origin.y + px(fx_y - dr)));
                c_fill.line_to(point(origin.x + px(fx_x + dr * 0.7), origin.y + px(fx_y - dr * 0.7)));
                c_fill.line_to(point(origin.x + px(fx_x + dr), origin.y + px(fx_y)));
                c_fill.line_to(point(origin.x + px(fx_x + dr * 0.7), origin.y + px(fx_y + dr * 0.7)));
                c_fill.line_to(point(origin.x + px(fx_x), origin.y + px(fx_y + dr)));
                c_fill.line_to(point(origin.x + px(fx_x - dr * 0.7), origin.y + px(fx_y + dr * 0.7)));
                c_fill.line_to(point(origin.x + px(fx_x - dr), origin.y + px(fx_y)));
                c_fill.line_to(point(origin.x + px(fx_x - dr * 0.7), origin.y + px(fx_y - dr * 0.7)));
                c_fill.close();
                if let Ok(path) = c_fill.build() {
                    window.paint_path(path, dot_dark);
                }
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full();

    div()
        .size_full()
        .relative()
        .bg(canvas_bg)
        .overflow_hidden()
        .child(
            div()
                .id("erd-scroll")
                .size_full()
                .track_scroll(scroll_handle)
                .overflow_scroll()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex_shrink_0()
                        .px_3()
                        .py_1()
                        .border_b_1()
                        .border_color(theme.border)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(muted)
                                .child(ferrumdb_core::tf(
                                    crate::app::current_locale(cx),
                                    "erd.banner",
                                    &[
                                        ("entities", &nodes.len().to_string()),
                                        ("relations", &relation_count.to_string()),
                                    ],
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    Button::new("erd-zoom-out")
                                        .ghost()
                                        .small()
                                        .label("-")
                                        .tooltip(ferrumdb_core::t(locale, "erd.zoom_out"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.erd_zoom_pct =
                                                this.erd_zoom_pct.saturating_sub(20).max(60);
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("erd-zoom-reset")
                                        .ghost()
                                        .small()
                                        .label(format!("{zoom_pct}%"))
                                        .tooltip(ferrumdb_core::t(locale, "erd.zoom_reset"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.erd_zoom_pct = 100;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("erd-zoom-in")
                                        .ghost()
                                        .small()
                                        .label("+")
                                        .tooltip(ferrumdb_core::t(locale, "erd.zoom_in"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.erd_zoom_pct = (this.erd_zoom_pct + 20).min(160);
                                            cx.notify();
                                        })),
                                )
                                .when(
                                    erd_focus_table.is_some() || selected_table_name.is_some(),
                                    |el| {
                                        let is_focused = erd_focus_table.is_some();
                                        let label = if let Some(f) = erd_focus_table {
                                            ferrumdb_core::tf(locale, "erd.focus_current", &[("name", f)])
                                        } else if let Some(sel) = selected_table_name {
                                            ferrumdb_core::tf(locale, "erd.focus_target", &[("name", sel)])
                                        } else {
                                            ferrumdb_core::t(locale, "erd.focus_table").to_string()
                                        };
                                        let target = selected_table_name.map(str::to_string);
                                        el.child(
                                            Button::new("erd-toggle-focus")
                                                .ghost()
                                                .small()
                                                .label(label)
                                                .tooltip(ferrumdb_core::t(locale, "erd.focus_toggle_tooltip"))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if is_focused {
                                                        this.erd_focus_table = None;
                                                    } else {
                                                        this.erd_focus_table = target.clone();
                                                    }
                                                    cx.notify();
                                                })),
                                        )
                                    },
                                )
                                .when_some(erd_selected_col, |el, (st, sc)| {
                                    let el = el.child(
                                        Button::new("erd-mark-fk-src")
                                            .ghost()
                                            .small()
                                            .label(ferrumdb_core::tf(locale, "erd.fk_source", &[("table", st), ("column", sc)]))
                                            .tooltip(ferrumdb_core::t(locale, "erd.fk_source_tooltip"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.mark_erd_fk_source(cx);
                                            })),
                                    );
                                    if let Some((ft, fc)) = erd_fk_source {
                                        el.child(
                                            Button::new("erd-create-fk")
                                                .ghost()
                                                .small()
                                                .icon(IconName::Plus)
                                                .label(ferrumdb_core::tf(
                                                    locale,
                                                    "erd.fk_create",
                                                    &[("from_table", ft), ("from_col", fc), ("to_table", st), ("to_col", sc)],
                                                ))
                                                .tooltip(ferrumdb_core::t(locale, "erd.fk_create_tooltip"))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.create_erd_fk_relation(cx);
                                                })),
                                        )
                                    } else {
                                        el
                                    }
                                })
                                .child(
                                    Button::new("erd-reset-layout")
                                        .ghost()
                                        .small()
                                        .label(ferrumdb_core::t(locale, "erd.arrange"))
                                        .tooltip(ferrumdb_core::t(locale, "erd.arrange_tooltip"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.erd_positions.clear();
                                            this.erd_drag = None;
                                            this.erd_selected_col = None;
                                            this.persist_workspace(cx);
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    Button::new("export-erd-svg")
                                        .icon(IconName::FileText)
                                        .label(ferrumdb_core::t(locale, "erd.export_svg"))
                                        .tooltip(ferrumdb_core::t(locale, "erd.export_svg_tooltip"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.export_erd_svg(window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("export-schema-ddl")
                                        .icon(IconName::Code)
                                        .label(ferrumdb_core::t(locale, "erd.export_ddl"))
                                        .tooltip(ferrumdb_core::t(locale, "erd.export_ddl_tooltip"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.open_full_schema_ddl(window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("copy-erd-mermaid")
                                        .icon(IconName::Copy)
                                        .label(ferrumdb_core::t(locale, "erd.copy_mermaid"))
                                        .tooltip(ferrumdb_core::t(locale, "erd.copy_mermaid_tooltip"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.copy_erd_mermaid(cx);
                                        })),
                                ),
                        ),
                )
                .child(
                    div()
                        .id("erd-canvas")
                        .flex_shrink_0()
                        .relative()
                        .w(px(max_x))
                        .h(px(max_y))
                        .bg(canvas_bg)
                        .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                            if let Some((name, sx, sy, ox, oy)) = &this.erd_drag {
                                let nx = (*ox + (f32::from(ev.position.x) - *sx)).max(0.0);
                                let ny = (*oy + (f32::from(ev.position.y) - *sy)).max(0.0);
                                this.erd_positions.insert(name.clone(), (nx, ny));
                                cx.notify();
                            }
                        }))
                        .on_mouse_up(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                if this.erd_drag.take().is_some() {
                                    this.persist_workspace(cx);
                                }
                            }),
                        )
                        .on_mouse_up_out(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                if this.erd_drag.take().is_some() {
                                    this.persist_workspace(cx);
                                }
                            }),
                        )
                        .child(connector_canvas)
                        .children(cards),
                ),
        )
        .scrollbar(scroll_handle, ScrollbarAxis::Both)
        .into_any_element()
}
