use crate::app::FerrumDbApp;
use ferrumdb_core::QueryHistory;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::*;

/// Renders the collapsible SQL execution history panel.
pub fn render_history_panel(
    history: &QueryHistory,
    history_filter: &Entity<InputState>,
    filter_text: &str,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let border_color = theme.border;
    let muted = theme.muted_foreground;
    let bg_sidebar = theme.sidebar;
    let hover_bg = theme.accent;
    let filter_lower = filter_text.trim().to_lowercase();

    let items: Vec<_> = history
        .entries()
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            filter_lower.is_empty()
                || entry.sql.to_lowercase().contains(&filter_lower)
                || entry.connection_name.to_lowercase().contains(&filter_lower)
        })
        .map(|(idx, entry)| {
            let sql_to_load = entry.sql.clone();
            let preview: String = entry
                .sql
                .lines()
                .next()
                .unwrap_or("")
                .chars()
                .take(64)
                .collect();
            let status_badge = if entry.success {
                format!("{}ms • {}L", entry.elapsed_ms, entry.rows_count)
            } else {
                "ERRO".to_string()
            };

            div()
                .id(("history-item", idx))
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .px_2()
                .py_1()
                .rounded_sm()
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.load_sql_into_active_tab(sql_to_load.clone(), window, cx);
                }))
                .child(div().text_xs().child(preview))
                .child(div().text_xs().text_color(muted).child(status_badge))
        })
        .collect();

    div()
        .flex()
        .flex_col()
        .h_40()
        .border_t_1()
        .border_color(border_color)
        .bg(bg_sidebar)
        .p_2()
        .gap_1()
        .overflow_hidden()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(format!("HISTÓRICO ({})", history.entries().len())),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().w(px(200.)).child(Input::new(history_filter)))
                        .child(
                            Button::new("clear-history")
                                .label("Limpar")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.clear_history(cx);
                                })),
                        ),
                ),
        )
        .child(
            div()
                .id("history-scroll")
                .flex_1()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_0p5()
                .children(items),
        )
}
