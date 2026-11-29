use crate::app::FerrumDbApp;
use ferrumdb_core::{ColumnInfo, ForeignKeyInfo};
use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

/// Entity node displayed in the ER Diagram view.
#[derive(Debug, Clone)]
pub struct ErdTableNode {
    pub name: String,
    pub columns: Vec<ColumnInfo>,
    pub foreign_keys: Vec<ForeignKeyInfo>,
}

/// Renders an Entity-Relationship Diagram (ERD) overview of tables and their
/// foreign-key relationships in the active schema.
pub fn render_erd_panel(
    nodes: &[ErdTableNode],
    zoom_pct: u16,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let border_color = theme.border;
    let muted = theme.muted_foreground;
    let bg_card = theme.sidebar;
    let bg = theme.background;
    let hover_bg = theme.accent;
    let card_width = 240.0 * (zoom_pct as f32 / 100.0);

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

    let cards: Vec<_> = nodes
        .iter()
        .enumerate()
        .map(|(n_idx, node)| {
            let fk_cols: Vec<&str> = node
                .foreign_keys
                .iter()
                .flat_map(|fk| fk.columns.iter().map(String::as_str))
                .collect();

            let col_items: Vec<_> = node
                .columns
                .iter()
                .map(|col| {
                    let badge = match (col.is_primary_key, fk_cols.contains(&col.name.as_str())) {
                        (true, true) => "PK,FK ",
                        (true, false) => "PK ",
                        (false, true) => "FK ",
                        (false, false) => "",
                    };
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .px_2()
                        .py_0p5()
                        .text_xs()
                        .child(format!("{badge}{}", col.name))
                        .child(div().text_color(muted).child(col.type_name.clone()))
                })
                .collect();

            let tbl_open = node.name.clone();
            div()
                .w(px(card_width))
                .rounded_md()
                .border_1()
                .border_color(border_color)
                .bg(bg)
                .shadow_sm()
                .overflow_hidden()
                .child(
                    div()
                        .id(("erd-card-hdr", n_idx))
                        .px_3()
                        .py_1p5()
                        .bg(bg_card)
                        .border_b_1()
                        .border_color(border_color)
                        .text_sm()
                        .font_semibold()
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let q = format!("SELECT * FROM \"{}\" LIMIT 100;", tbl_open.replace('"', "\"\""));
                            this.open_table_preview(tbl_open.clone(), q, window, cx);
                        }))
                        .child(node.name.clone()),
                )
                .child(div().py_1().children(col_items))
        })
        .collect();

    div()
        .id("erd-scroll")
        .size_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap_4()
        .p_3()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .text_color(muted)
                        .child(format!("ENTIDADES ({})  •  RELACIONAMENTOS ({})", nodes.len(), relations.len())),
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
                                    this.erd_zoom_pct = this.erd_zoom_pct.saturating_sub(20).max(60);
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
                .flex()
                .flex_wrap()
                .gap_4()
                .children(cards),
        )
        .child(
            div()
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
                    vec![div()
                        .text_xs()
                        .text_color(muted)
                        .child("Nenhuma chave estrangeira definida neste schema.")
                        .into_any_element()]
                } else {
                    relations
                        .into_iter()
                        .map(|rel| div().text_xs().child(rel).into_any_element())
                        .collect()
                }),
        )
        .into_any_element()
}
