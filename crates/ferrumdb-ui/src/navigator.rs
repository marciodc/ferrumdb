use crate::app::FerrumDbApp;
use ferrumdb_core::{ColumnInfo, TableInfo};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashMap;

/// Renders the left-hand Database Navigator sidebar with expandable table columns.
pub fn render_navigator(
    tables: &[TableInfo],
    expanded_columns: &HashMap<String, Vec<ColumnInfo>>,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let bg_sidebar = theme.sidebar;
    let hover_bg = theme.accent;

    let table_items = tables.iter().enumerate().map(|(idx, tbl)| {
        let table_name = tbl.name.clone();
        let toggle_name = table_name.clone();
        let query_for_table = format!("SELECT * FROM \"{table_name}\" LIMIT 100;");
        let cols = expanded_columns.get(&table_name).cloned();
        let is_expanded = cols.is_some();

        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .hover(move |s| s.bg(hover_bg))
                    .child(
                        div()
                            .id(("nav-toggle", idx))
                            .w_4()
                            .text_xs()
                            .text_color(muted)
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toggle_table_columns(&toggle_name, cx);
                            }))
                            .child(if is_expanded { "▾" } else { "▸" }),
                    )
                    .child(
                        div()
                            .id(("nav-table", idx))
                            .flex_1()
                            .text_sm()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_table_preview(query_for_table.clone(), window, cx);
                            }))
                            .child(table_name),
                    ),
            )
            .when_some(cols, |parent, column_list| {
                parent.child(
                    div()
                        .flex()
                        .flex_col()
                        .pl_6()
                        .children(column_list.into_iter().map(|col| {
                            let pk_badge = if col.is_primary_key { " [PK]" } else { "" };
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .pr_2()
                                .py_0p5()
                                .text_xs()
                                .text_color(muted)
                                .child(format!("{}{}", col.name, pk_badge))
                                .child(col.type_name)
                        })),
                )
            })
    });

    div()
        .flex()
        .flex_col()
        .size_full()
        .bg(bg_sidebar)
        .p_2()
        .gap_1()
        .child(
            div()
                .text_xs()
                .text_color(muted)
                .px_2()
                .py_1()
                .child("DATABASE NAVIGATOR"),
        )
        .child(
            div()
                .text_sm()
                .px_2()
                .py_1()
                .child("FerrumDB Demo (main)"),
        )
        .children(table_items)
}
