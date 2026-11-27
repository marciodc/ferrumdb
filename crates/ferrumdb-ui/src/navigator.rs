use crate::app::FerrumDbApp;
use crate::connection_dialog::{ConnectionFormState, render_connection_form};
use ferrumdb_core::{ColumnInfo, ConnectionConfig, ConnectionId, TableInfo};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashMap;

/// Renders the left-hand Database Navigator sidebar with saved connections and
/// expandable table columns.
pub fn render_navigator(
    connections: &[ConnectionConfig],
    active_connection: ConnectionId,
    tables: &[TableInfo],
    expanded_columns: &HashMap<String, Vec<ColumnInfo>>,
    form: &ConnectionFormState,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let bg_sidebar = theme.sidebar;
    let hover_bg = theme.accent;
    let active_bg = theme.accent;
    let border_color = theme.border;

    let form_panel = if form.visible {
        Some(render_connection_form(form, cx))
    } else {
        None
    };

    let connection_items: Vec<_> = connections
        .iter()
        .enumerate()
        .map(|(idx, conn)| {
            let is_active = conn.id == active_connection;
            let conn_id = conn.id;
            let label = format!("{} ({})", conn.name, conn.driver.display_name());

            div()
                .id(("nav-conn", idx))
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
                .child(label)
        })
        .collect();

    let table_items: Vec<_> = tables
        .iter()
        .enumerate()
        .map(|(idx, tbl)| {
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
                            this.toggle_connection_form(cx);
                        }))
                        .child("+ Nova"),
                ),
        )
        .when_some(form_panel, |el, panel| el.child(panel))
        .children(connection_items)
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
        .children(table_items)
}
