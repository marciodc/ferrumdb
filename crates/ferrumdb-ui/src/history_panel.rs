use crate::app::FerrumDbApp;
use ferrumdb_core::{QueryHistory, QueryHistoryFilter, QueryStatusFilter};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::*;

/// Renders the collapsible SQL execution Query Manager panel with status & duration filters.
pub fn render_history_panel(
    history: &QueryHistory,
    history_filter: &Entity<InputState>,
    filter_text: &str,
    status_filter: QueryStatusFilter,
    slow_only: bool,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let locale = cx.entity().read(cx).preferences.locale;
    let muted = theme.muted_foreground;
    let bg = theme.background;
    let hover_bg = theme.accent;

    let filter = QueryHistoryFilter {
        text: filter_text.to_string(),
        connection: None,
        status: status_filter,
        min_elapsed_ms: if slow_only { Some(100) } else { None },
    };
    let filtered = history.filter(&filter);

    let items: Vec<_> = filtered
        .into_iter()
        .enumerate()
        .map(|(idx, entry)| {
            let sql_to_load = entry.sql.clone();
            let preview: String = entry
                .sql
                .lines()
                .next()
                .unwrap_or("")
                .chars()
                .take(120)
                .collect();
            let status_badge = if entry.success {
                format!("{} • {}ms • {}L", entry.connection_name, entry.elapsed_ms, entry.rows_count)
            } else {
                format!("{} • ERRO", entry.connection_name)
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

    let status_btn = |id: &'static str, label: &'static str, target: QueryStatusFilter| {
        let active = status_filter == target;
        let btn = Button::new(id).xsmall().label(label);
        if active { btn.primary() } else { btn.outline() }.on_click(cx.listener(
            move |this, _, _, cx| {
                this.history_status_filter = target;
                cx.notify();
            },
        ))
    };

    div()
        .flex()
        .flex_col()
        .size_full()
        .bg(bg)
        .p_3()
        .gap_2()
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
                        .child(ferrumdb_core::tf(locale, "history.header", &[("count", &history.entries().len().to_string())])),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(status_btn("qm-all", ferrumdb_core::t(locale, "history.filter.all"), QueryStatusFilter::All))
                        .child(status_btn("qm-ok", ferrumdb_core::t(locale, "common.ok"), QueryStatusFilter::SuccessOnly))
                        .child(status_btn("qm-err", ferrumdb_core::t(locale, "history.filter.errors"), QueryStatusFilter::ErrorsOnly))
                        .child({
                            let btn = Button::new("qm-slow").xsmall().label("≥100ms");
                            if slow_only { btn.primary() } else { btn.outline() }.on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.history_slow_only = !this.history_slow_only;
                                    cx.notify();
                                }),
                            )
                        })
                        .child(div().w(px(160.)).child(Input::new(history_filter).xsmall()))
                        .child(
                            Button::new("clear-history")
                                .xsmall()
                                .label(ferrumdb_core::t(locale, "history.clear"))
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
