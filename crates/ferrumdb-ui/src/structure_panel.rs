use crate::app::FerrumDbApp;
use ferrumdb_core::{ColumnInfo, ForeignKeyInfo, IndexInfo};
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::StyledExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::*;

/// Full metadata snapshot for the selected table's Structure tab.
#[derive(Debug, Clone)]
pub struct TableStructure {
    pub table_name: String,
    pub columns: Vec<ColumnInfo>,
    pub indexes: Vec<IndexInfo>,
    pub foreign_keys: Vec<ForeignKeyInfo>,
    pub ddl: String,
}

/// Renders the Table Structure inspector (Columns, Indexes, Foreign Keys).
pub fn render_structure_panel(
    structure: Option<&TableStructure>,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let border_color = theme.border;
    let muted = theme.muted_foreground;
    let bg_card = theme.sidebar;

    let Some(info) = structure else {
        return div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_sm()
            .text_color(muted)
            .child("Selecione uma tabela no Navigator para inspecionar colunas, índices e chaves estrangeiras.")
            .into_any_element();
    };

    let column_rows: Vec<_> = info
        .columns
        .iter()
        .map(|col| {
            let pk = if col.is_primary_key { "PK" } else { "" };
            let nullable = if col.nullable { "NULL" } else { "NOT NULL" };
            let default_str = col.default_value.as_deref().unwrap_or("-");

            div()
                .flex()
                .items_center()
                .gap_3()
                .px_2()
                .py_1()
                .border_b_1()
                .border_color(border_color)
                .text_xs()
                .child(div().w_8().text_color(muted).child(col.ordinal_position.to_string()))
                .child(div().w_40().font_semibold().child(col.name.clone()))
                .child(div().w_32().child(col.type_name.clone()))
                .child(div().w_20().text_color(muted).child(nullable))
                .child(div().w_12().font_semibold().child(pk))
                .child(div().flex_1().text_color(muted).child(default_str.to_string()))
        })
        .collect();

    let index_rows: Vec<_> = info
        .indexes
        .iter()
        .map(|idx| {
            let kind = if idx.unique { "UNIQUE" } else { "INDEX" };
            div()
                .flex()
                .items_center()
                .gap_3()
                .px_2()
                .py_1()
                .border_b_1()
                .border_color(border_color)
                .text_xs()
                .child(div().w_48().font_semibold().child(idx.name.clone()))
                .child(div().w_20().text_color(muted).child(kind))
                .child(div().flex_1().child(idx.columns.join(", ")))
        })
        .collect();

    let fk_rows: Vec<_> = info
        .foreign_keys
        .iter()
        .map(|fk| {
            let mapping = format!(
                "({}) → {} ({})",
                fk.columns.join(", "),
                fk.referenced_table,
                fk.referenced_columns.join(", ")
            );
            div()
                .flex()
                .items_center()
                .gap_3()
                .px_2()
                .py_1()
                .border_b_1()
                .border_color(border_color)
                .text_xs()
                .child(div().w_48().font_semibold().child(fk.name.clone()))
                .child(div().flex_1().child(mapping))
        })
        .collect();

    div()
        .id("structure-scroll")
        .size_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap_4()
        .p_3()
        .child(
            div()
                .text_sm()
                .font_semibold()
                .child(format!("Estrutura: {}", info.table_name)),
        )
        .child(
            div()
                .rounded_md()
                .border_1()
                .border_color(border_color)
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .bg(bg_card)
                        .border_b_1()
                        .border_color(border_color)
                        .text_xs()
                        .font_semibold()
                        .child(format!("Colunas ({})", info.columns.len())),
                )
                .children(column_rows),
        )
        .child(
            div()
                .rounded_md()
                .border_1()
                .border_color(border_color)
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .bg(bg_card)
                        .border_b_1()
                        .border_color(border_color)
                        .text_xs()
                        .font_semibold()
                        .child(format!("Índices ({})", info.indexes.len())),
                )
                .children(index_rows),
        )
        .child(
            div()
                .rounded_md()
                .border_1()
                .border_color(border_color)
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .bg(bg_card)
                        .border_b_1()
                        .border_color(border_color)
                        .text_xs()
                        .font_semibold()
                        .child(format!("Chaves Estrangeiras ({})", info.foreign_keys.len())),
                )
                .children(fk_rows),
        )
        .child(
            div()
                .rounded_md()
                .border_1()
                .border_color(border_color)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_2()
                        .py_1()
                        .bg(bg_card)
                        .border_b_1()
                        .border_color(border_color)
                        .child(div().text_xs().font_semibold().child("DDL"))
                        .child({
                            let ddl_copy = info.ddl.clone();
                            let tbl_sel = info.table_name.clone();
                            let cols_sel = info.columns.clone();
                            let tbl_ins = info.table_name.clone();
                            let cols_ins = info.columns.clone();
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    Button::new("gen-select-sql")
                                        .icon(IconName::Play)
                                        .label("SELECT")
                                        .tooltip("Abrir template SELECT em nova aba")
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.open_select_template_for_table(
                                                &tbl_sel,
                                                &cols_sel,
                                                window,
                                                cx,
                                            );
                                        })),
                                )
                                .child(
                                    Button::new("gen-insert-sql")
                                        .icon(IconName::Plus)
                                        .label("INSERT")
                                        .tooltip("Abrir template INSERT em nova aba")
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.open_insert_template_for_table(
                                                &tbl_ins,
                                                &cols_ins,
                                                window,
                                                cx,
                                            );
                                        })),
                                )
                                .child(
                                    Button::new("copy-table-ddl")
                                        .icon(IconName::Copy)
                                        .label("Copiar DDL")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.copy_text_to_clipboard(
                                                ddl_copy.clone(),
                                                "DDL copiado para a área de transferência",
                                                cx,
                                            );
                                        })),
                                )
                        }),
                )
                .child(div().p_2().text_xs().child(info.ddl.clone())),
        )
        .into_any_element()
}
