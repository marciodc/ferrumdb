use crate::app::FerrumDbApp;
use ferrumdb_core::{ColumnInfo, ForeignKeyInfo};
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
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

/// Renders an Entity-Relationship Diagram (ERD) overview of tables and their
/// foreign-key relationships in the active schema, supporting zoom and drag-to-move.
pub fn render_erd_panel(
    all_nodes: &[ErdTableNode],
    erd_focus_table: Option<&str>,
    selected_table_name: Option<&str>,
    zoom_pct: u16,
    erd_positions: &HashMap<String, (f32, f32)>,
    scroll_handle: &ScrollHandle,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let focused_nodes;
    let nodes: &[ErdTableNode] = if let Some(focus) = erd_focus_table {
        focused_nodes = filter_erd_neighbors(all_nodes, focus);
        &focused_nodes
    } else {
        all_nodes
    };
    let theme = cx.theme();
    let border_color = theme.border;
    let muted = theme.muted_foreground;
    let bg = theme.background;
    let scale = zoom_pct as f32 / 100.0;
    let card_width = 240.0 * scale;

    if nodes.is_empty() {
        return div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_sm()
            .text_color(muted)
            .child("Nenhuma tabela encontrada no schema atual.")
            .into_any_element();
    }

    let mut relations = Vec::new();
    for node in nodes {
        for fk in &node.foreign_keys {
            relations.push(format!(
                "{}.({}) ──▶ {}.({})",
                node.name,
                fk.columns.join(", "),
                fk.referenced_table,
                fk.referenced_columns.join(", ")
            ));
        }
    }

    let cols_per_row = 3usize;
    let mut col_y = vec![8.0f32; cols_per_row];
    let mut max_x = 640.0f32;
    let mut max_y = 360.0f32;
    let mut node_rects: HashMap<&str, (f32, f32, f32, f32)> = HashMap::new();

    let cards: Vec<_> = nodes
        .iter()
        .enumerate()
        .map(|(n_idx, node)| {
            let col_idx = n_idx % cols_per_row;
            let est_h = (38.0 + (node.columns.len() as f32) * 20.0 + 12.0) * scale;
            let default_x = col_idx as f32 * (card_width + 36.0 * scale) + 8.0;
            let default_y = col_y[col_idx];
            col_y[col_idx] += est_h + 24.0 * scale;
            let (pos_x, pos_y) = erd_positions
                .get(&node.name)
                .copied()
                .unwrap_or((default_x, default_y));
            max_x = max_x.max(pos_x + card_width + 32.0);
            max_y = max_y.max(pos_y + est_h + 32.0);
            node_rects.insert(node.name.as_str(), (pos_x, pos_y, card_width, est_h));

            let fk_cols: Vec<&str> = node
                .foreign_keys
                .iter()
                .flat_map(|fk| fk.columns.iter().map(String::as_str))
                .collect();

            let col_items: Vec<_> = node
                .columns
                .iter()
                .map(|col| {
                    let is_fk = fk_cols.contains(&col.name.as_str());
                    let (badge, badge_color) = if col.is_primary_key {
                        ("PK", rgb(0xca8a04))
                    } else if is_fk {
                        ("FK", rgb(0x7c3aed))
                    } else {
                        crate::structure_panel::column_type_badge(col)
                    };
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .px_2()
                        .py_0p5()
                        .text_xs()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    div()
                                        .text_color(badge_color)
                                        .font_semibold()
                                        .child(badge),
                                )
                                .child(col.name.clone()),
                        )
                        .child(div().text_color(muted).child(col.type_name.clone()))
                })
                .collect();

            let is_focused_card = erd_focus_table == Some(node.name.as_str())
                || selected_table_name == Some(node.name.as_str());
            let hdr_bg = if is_focused_card {
                rgb(0xea580c)
            } else {
                rgb(0x1e293b)
            };
            let card_border = if is_focused_card {
                rgb(0xea580c)
            } else {
                rgb(0x0284c7)
            };
            let tbl_open = node.name.clone();
            let tbl_drag = node.name.clone();
            div()
                .absolute()
                .left(px(pos_x))
                .top(px(pos_y))
                .w(px(card_width))
                .rounded_md()
                .border_1()
                .border_color(card_border)
                .bg(bg)
                .shadow_sm()
                .overflow_hidden()
                .child(
                    div()
                        .id(("erd-card-hdr", n_idx))
                        .px_3()
                        .py_1p5()
                        .bg(hdr_bg)
                        .text_color(rgb(0xffffff))
                        .border_b_1()
                        .border_color(card_border)
                        .text_sm()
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
                        .child(node.name.clone()),
                )
                .child(div().py_1().children(col_items))
        })
        .collect();

    let line_color = rgba(0x64748b66);
    let dot_color = rgba(0x3b82f6aa);
    let mut connector_lines: Vec<AnyElement> = Vec::new();
    for node in nodes {
        let Some(&(sx, sy, sw, sh)) = node_rects.get(node.name.as_str()) else {
            continue;
        };
        for fk in &node.foreign_keys {
            let Some(&(dx, dy, dw, dh)) = node_rects.get(fk.referenced_table.as_str()) else {
                continue;
            };
            if node.name == fk.referenced_table {
                continue;
            }
            let src_y = sy + (sh * 0.5).min(48.0 * scale);
            let dst_y = dy + (dh * 0.5).min(48.0 * scale);
            let (src_x, dst_x) = if dx >= sx + sw {
                (sx + sw, dx)
            } else if sx >= dx + dw {
                (sx, dx + dw)
            } else {
                (sx + sw, dx + dw)
            };
            let mid_x = if (src_x - dst_x).abs() < 12.0 {
                src_x.max(dst_x) + 18.0
            } else {
                (src_x + dst_x) * 0.5
            };
            let h1_x = src_x.min(mid_x);
            let h1_w = (src_x - mid_x).abs().max(1.5);
            let v_y = src_y.min(dst_y);
            let v_h = (src_y - dst_y).abs().max(1.5);
            let h2_x = mid_x.min(dst_x);
            let h2_w = (mid_x - dst_x).abs().max(1.5);

            connector_lines.push(
                div()
                    .absolute()
                    .left(px(h1_x))
                    .top(px(src_y))
                    .w(px(h1_w))
                    .h(px(1.5))
                    .bg(line_color)
                    .into_any_element(),
            );
            connector_lines.push(
                div()
                    .absolute()
                    .left(px(mid_x))
                    .top(px(v_y))
                    .w(px(1.5))
                    .h(px(v_h))
                    .bg(line_color)
                    .into_any_element(),
            );
            connector_lines.push(
                div()
                    .absolute()
                    .left(px(h2_x))
                    .top(px(dst_y))
                    .w(px(h2_w))
                    .h(px(1.5))
                    .bg(line_color)
                    .into_any_element(),
            );
            connector_lines.push(
                div()
                    .absolute()
                    .left(px(dst_x - 3.0))
                    .top(px(dst_y - 3.0))
                    .w(px(6.0))
                    .h(px(6.0))
                    .rounded_full()
                    .bg(dot_color)
                    .into_any_element(),
            );
        }
    }

    div()
        .size_full()
        .relative()
        .overflow_hidden()
        .child(
            div()
                .id("erd-scroll")
                .size_full()
                .track_scroll(scroll_handle)
                .overflow_scroll()
                .flex()
                .flex_col()
                .gap_4()
                .p_3()
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(muted)
                        .child(format!(
                            "ENTIDADES ({})  •  RELACIONAMENTOS ({})  •  Arraste o cabeçalho para mover; duplo clique abre",
                            nodes.len(),
                            relations.len()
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
                                .tooltip("Diminuir zoom")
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
                                .tooltip("Redefinir zoom para 100%")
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
                                .tooltip("Aumentar zoom")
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
                                    format!("Foco: {f}")
                                } else if let Some(sel) = selected_table_name {
                                    format!("Focar: {sel}")
                                } else {
                                    "Focar Tabela".to_string()
                                };
                                let target = selected_table_name.map(str::to_string);
                                el.child(
                                    Button::new("erd-toggle-focus")
                                        .ghost()
                                        .small()
                                        .label(label)
                                        .tooltip("Alternar entre tabela focada (+ vizinhas FK) e schema inteiro")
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
                        .child(
                            Button::new("erd-reset-layout")
                                .ghost()
                                .small()
                                .label("Organizar")
                                .tooltip("Restaurar posições automáticas")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.erd_positions.clear();
                                    this.erd_drag = None;
                                    this.persist_workspace(cx);
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("export-erd-svg")
                                .icon(IconName::FileText)
                                .label("Exportar SVG")
                                .tooltip("Salvar diagrama ER em arquivo SVG")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.export_erd_svg(window, cx);
                                })),
                        )
                        .child(
                            Button::new("export-schema-ddl")
                                .icon(IconName::Code)
                                .label("Exportar DDL")
                                .tooltip("Gerar script DDL completo do schema em nova aba")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_full_schema_ddl(window, cx);
                                })),
                        )
                        .child(
                            Button::new("copy-erd-mermaid")
                                .icon(IconName::Copy)
                                .label("Copiar Mermaid")
                                .tooltip("Copiar diagrama ER em sintaxe Mermaid")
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
                .children(connector_lines)
                .children(cards),
        )
        .child(
            div()
                .flex_shrink_0()
                .rounded_md()
                .border_1()
                .border_color(border_color)
                .p_2()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(muted)
                        .child(format!("RELACIONAMENTOS ({})", relations.len())),
                )
                .children(if relations.is_empty() {
                    vec![
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child("Nenhuma chave estrangeira definida neste schema.")
                            .into_any_element(),
                    ]
                } else {
                    relations
                        .into_iter()
                        .map(|rel| div().text_xs().child(rel).into_any_element())
                        .collect()
                }),
        ),
        )
        .scrollbar(scroll_handle, ScrollbarAxis::Both)
        .into_any_element()
}
