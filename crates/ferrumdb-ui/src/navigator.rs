use crate::app::FerrumDbApp;
use ferrumdb_core::TableInfo;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

/// Renders the left-hand Database Navigator sidebar.
pub fn render_navigator(
    tables: &[TableInfo],
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let bg_sidebar = theme.sidebar;
    let hover_bg = theme.accent;

    let table_items = tables.iter().enumerate().map(|(idx, tbl)| {
        let table_name = tbl.name.clone();
        let query_for_table = format!("SELECT * FROM \"{table_name}\" LIMIT 100;");
        div()
            .id(("nav-table", idx))
            .px_2()
            .py_1()
            .rounded_sm()
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open_table_preview(query_for_table.clone(), window, cx);
            }))
            .child(format!("  {table_name}"))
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
