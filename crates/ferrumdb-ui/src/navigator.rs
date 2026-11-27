use crate::app::FerrumDbApp;
use ferrumdb_core::{ColumnInfo, ConnectionConfig, ConnectionId, SchemaInfo, TableInfo};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashMap;

/// Renders the left-hand Database Navigator sidebar with saved connections,
/// schema selector, and expandable table columns.
pub fn render_navigator(
    connections: &[ConnectionConfig],
    active_connection: ConnectionId,
    schemas: &[SchemaInfo],
    active_schema: Option<&str>,
    tables: &[TableInfo],
    table_filter: &Entity<InputState>,
    filter_text: &str,
    expanded_columns: &HashMap<String, Vec<ColumnInfo>>,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let bg_sidebar = theme.sidebar;
    let hover_bg = theme.accent;
    let active_bg = theme.accent;
    let border_color = theme.border;

    let connection_items: Vec<_> = connections
        .iter()
        .enumerate()
        .map(|(idx, conn)| {
            let is_active = conn.id == active_connection;
            let conn_id = conn.id;
            let is_demo =
                conn.name == "FerrumDB Demo" && conn.file_path.as_deref() == Some(":memory:");
            let label = format!("{} ({})", conn.name, conn.driver.display_name());

            div()
                .id(("nav-conn", idx))
                .flex()
                .items_center()
                .justify_between()
                .gap_1()
                .px_2()
                .py_1()
                .rounded_sm()
                .text_sm()
                .cursor_pointer()
                .when(is_active, |el| el.bg(active_bg))
                .hover(move |s| s.bg(hover_bg))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.switch_connection(conn_id, window, cx);
                }))
                .child(div().flex_1().truncate().child(label))
                .when(!is_demo, |el| {
                    el.child(
                        div()
                            .id(("del-conn", idx))
                            .text_xs()
                            .text_color(muted)
                            .px_1()
                            .rounded_sm()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.delete_connection(conn_id, window, cx);
                            }))
                            .child("×"),
                    )
                })
        })
        .collect();

    let schema_items: Vec<_> = schemas
        .iter()
        .enumerate()
        .map(|(idx, sch)| {
            let name = sch.name.clone();
            let select_name = name.clone();
            let is_active = active_schema == Some(name.as_str());
            div()
                .id(("nav-schema", idx))
                .px_2()
                .py_0p5()
                .rounded_sm()
                .text_xs()
                .cursor_pointer()
                .when(is_active, |el| el.bg(active_bg))
                .hover(move |s| s.bg(hover_bg))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.select_schema(select_name.clone(), cx);
                }))
                .child(name)
        })
        .collect();

    let filter_lower = filter_text.trim().to_lowercase();
    let table_items: Vec<_> = tables
        .iter()
        .enumerate()
        .filter(|(_, tbl)| {
            filter_lower.is_empty() || tbl.name.to_lowercase().contains(&filter_lower)
        })
        .map(|(idx, tbl)| {
            let table_name = tbl.name.clone();
            let toggle_name = table_name.clone();
            let query_for_table = match active_schema {
                Some(s) if s != "main" => {
                    format!("SELECT * FROM \"{s}\".\"{table_name}\" LIMIT 100;")
                }
                _ => format!("SELECT * FROM \"{table_name}\" LIMIT 100;"),
            };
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
                                .child(if tbl.is_view {
                                    format!("{table_name} [V]")
                                } else {
                                    table_name
                                }),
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
        })
        .collect();

    div()
        .flex()
        .flex_col()
        .size_full()
        .bg(bg_sidebar)
        .p_2()
        .gap_1()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px_2()
                .py_1()
                .child(div().text_xs().text_color(muted).child("CONEXÕES"))
                .child(
                    div()
                        .id("toggle-new-conn")
                        .text_xs()
                        .text_color(muted)
                        .px_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_connection_form(cx);
                        }))
                        .child("+ Nova"),
                ),
        )
        .children(connection_items)
        .when(schemas.len() > 1, |el| {
            el.child(
                div()
                    .mt_2()
                    .pt_2()
                    .border_t_1()
                    .border_color(border_color)
                    .text_xs()
                    .text_color(muted)
                    .px_2()
                    .py_1()
                    .child("SCHEMAS"),
            )
            .child(div().flex().flex_wrap().gap_1().px_1().children(schema_items))
        })
        .child(
            div()
                .mt_2()
                .pt_2()
                .border_t_1()
                .border_color(border_color)
                .text_xs()
                .text_color(muted)
                .px_2()
                .py_1()
                .child("TABELAS"),
        )
        .child(div().px_1().pb_1().child(Input::new(table_filter)))
        .children(table_items)
}
