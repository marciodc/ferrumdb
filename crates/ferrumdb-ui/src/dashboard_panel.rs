use crate::app::FerrumDbApp;
use crate::navigator::format_table_size;
use ferrumdb_core::ResultSet;
use gpui_kit::assets::IconName;
use gpui_kit::base::Selectable as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Aggregated database, schema, and session telemetry for the Dashboard tab.
#[derive(Debug, Clone)]
pub struct DashboardMetrics {
    pub driver_name: String,
    pub server_version: String,
    pub total_tables: usize,
    pub total_views: usize,
    pub total_columns: usize,
    pub total_indexes: usize,
    pub total_fks: usize,
    pub table_column_counts: Vec<(String, usize)>,
    pub queries_run: usize,
    pub success_rate_pct: usize,
    pub avg_elapsed_ms: u64,
    pub active_sessions_count: usize,
    pub total_size_bytes: Option<u64>,
    pub top_table_sizes: Vec<(String, u64)>,
}

/// Renders the DBeaver-style Database Dashboard with KPI cards, configurable widgets, and table distribution.
#[allow(clippy::too_many_arguments)]
pub fn render_dashboard_panel(
    metrics: Option<&DashboardMetrics>,
    widget_results: &[(String, String, Result<ResultSet, String>)],
    refresh_secs: u64,
    widget_title_input: &Entity<InputState>,
    widget_sql_input: &Entity<InputState>,
    scroll_handle: &ScrollHandle,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let locale = crate::app::current_locale(cx);
    let border_color = theme.border;
    let muted = theme.muted_foreground;
    let bg_card = theme.sidebar;
    let accent = theme.primary;

    let Some(m) = metrics else {
        return div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_sm()
            .text_color(muted)
            .child(ferrumdb_core::t(locale, "dash.loading"))
            .into_any_element();
    };

    let max_cols = m
        .table_column_counts
        .iter()
        .map(|(_, c)| *c)
        .max()
        .unwrap_or(1)
        .max(1);

    let bar_rows: Vec<_> = m
        .table_column_counts
        .iter()
        .take(12)
        .map(|(name, col_count)| {
            let ratio = (*col_count as f32) / (max_cols as f32);
            let bar_w = px((ratio * 220.0).max(12.0));
            div()
                .flex()
                .items_center()
                .gap_3()
                .px_2()
                .py_1()
                .text_xs()
                .child(div().w_40().truncate().child(name.clone()))
                .child(div().h_3().w(bar_w).rounded_sm().bg(accent))
                .child(div().text_color(muted).child(ferrumdb_core::tf(locale, "dash.cols_count", &[("count", &col_count.to_string())])))
        })
        .collect();

    crate::results_panel::scroll_both(
        "dashboard-scroll",
        scroll_handle,
        div()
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
                        .child(ferrumdb_core::t(locale, "dash.title")),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            Button::new("refresh-dashboard")
                                .icon(IconName::RefreshCw)
                                .label(ferrumdb_core::t(locale, "common.refresh"))
                                .tooltip(ferrumdb_core::t(locale, "dash.refresh_tooltip"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.refresh_dashboard_action(cx);
                                })),
                        )
                        .child(
                            Button::new("copy-dashboard-summary")
                                .icon(IconName::Copy)
                                .label(ferrumdb_core::t(locale, "dash.copy_summary"))
                                .tooltip(ferrumdb_core::t(locale, "dash.copy_summary_tooltip"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.copy_dashboard_summary(cx);
                                })),
                        )
                        .children([(0u64, "Off"), (5, "5s"), (15, "15s"), (60, "60s")].into_iter().map(
                            |(secs, label)| {
                                Button::new(("dash-refresh", secs))
                                    .ghost()
                                    .small()
                                    .selected(refresh_secs == secs)
                                    .label(label)
                                    .tooltip(ferrumdb_core::t(locale, "dash.auto_refresh_tooltip"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_dashboard_refresh(secs, cx);
                                    }))
                            },
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .p_2()
                .rounded_md()
                .border_1()
                .border_color(border_color)
                .bg(bg_card)
                .child(div().text_xs().font_semibold().child(ferrumdb_core::t(locale, "dash.new_widget")))
                .child(div().w(px(160.)).child(Input::new(widget_title_input).small()))
                .child(div().flex_1().min_w(px(220.)).child(Input::new(widget_sql_input).small()))
                .child(
                    Button::new("add-dashboard-widget")
                        .ghost()
                        .small()
                        .icon(IconName::Plus)
                        .label(ferrumdb_core::t(locale, "dash.add_widget"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.add_dashboard_widget(window, cx);
                        })),
                ),
        )
        .when(!widget_results.is_empty(), |el| {
            el.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .children(widget_results.iter().enumerate().map(|(idx, (id, title, res))| {
                        let id_rm = id.clone();
                        let body_text = match res {
                            Ok(rs) if rs.rows.is_empty() => "(sem linhas)".to_string(),
                            Ok(rs) if rs.rows.len() == 1 && rs.columns.len() == 1 => {
                                rs.rows[0][0].display_string()
                            }
                            Ok(rs) => {
                                let lines: Vec<String> = rs
                                    .rows
                                    .iter()
                                    .take(5)
                                    .map(|r| {
                                        r.iter()
                                            .map(|v| v.display_string())
                                            .collect::<Vec<_>>()
                                            .join(" | ")
                                    })
                                    .collect();
                                lines.join("\n")
                            }
                            Err(e) => format!("Erro: {e}"),
                        };
                        div()
                            .min_w(px(220.))
                            .flex_1()
                            .p_3()
                            .rounded_md()
                            .border_1()
                            .border_color(border_color)
                            .bg(bg_card)
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_xs().text_color(muted).child(title.clone()))
                                    .child(
                                        Button::new(("rm-widget", idx))
                                            .ghost()
                                            .small()
                                            .icon(IconName::X)
                                            .tooltip(ferrumdb_core::t(locale, "dash.remove_widget_tooltip"))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.remove_dashboard_widget(id_rm.clone(), cx);
                                            })),
                                    ),
                            )
                            .child(div().text_sm().font_semibold().child(body_text))
                    })),
            )
        })
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_3()
                .child(kpi_card(
                    ferrumdb_core::t(locale, "dash.card.engine"),
                    m.driver_name.clone(),
                    m.server_version.clone(),
                    border_color,
                    bg_card,
                    muted,
                ))
                .child(kpi_card(
                    ferrumdb_core::t(locale, "dash.card.objects"),
                    format!("{} tabelas • {} views", m.total_tables, m.total_views),
                    format!("{} colunas no total", m.total_columns),
                    border_color,
                    bg_card,
                    muted,
                ))
                .child(kpi_card(
                    ferrumdb_core::t(locale, "dash.card.constraints"),
                    ferrumdb_core::tf(locale, "dash.indexes_count", &[("count", &m.total_indexes.to_string())]),
                    ferrumdb_core::tf(locale, "dash.fks_count", &[("count", &m.total_fks.to_string())]),
                    border_color,
                    bg_card,
                    muted,
                ))
                .child(kpi_card(
                    ferrumdb_core::t(locale, "dash.card.sql_session"),
                    ferrumdb_core::tf(locale, "dash.queries_count", &[("count", &m.queries_run.to_string())]),
                    ferrumdb_core::tf(
                        locale,
                        "dash.session_stats",
                        &[
                            ("pct", &m.success_rate_pct.to_string()),
                            ("ms", &m.avg_elapsed_ms.to_string()),
                        ],
                    ),
                    border_color,
                    bg_card,
                    muted,
                ))
                .child(kpi_card(
                    ferrumdb_core::t(locale, "dash.card.active_sessions"),
                    ferrumdb_core::tf(locale, "dash.sessions_count", &[("count", &m.active_sessions_count.to_string())]),
                    m.total_size_bytes
                        .map(|b| ferrumdb_core::tf(locale, "dash.total_size", &[("size", &format_table_size(b))]))
                        .unwrap_or_else(|| ferrumdb_core::t(locale, "dash.size_unavailable").to_string()),
                    border_color,
                    bg_card,
                    muted,
                )),
        )
        .when(!m.top_table_sizes.is_empty(), |el| {
            let max_bytes = m
                .top_table_sizes
                .iter()
                .map(|(_, b)| *b)
                .max()
                .unwrap_or(1)
                .max(1);
            let size_rows: Vec<_> = m
                .top_table_sizes
                .iter()
                .take(10)
                .map(|(name, bytes)| {
                    let ratio = (*bytes as f32) / (max_bytes as f32);
                    let bar_w = px((ratio * 220.0).max(12.0));
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_2()
                        .py_1()
                        .text_xs()
                        .child(div().w_40().truncate().child(name.clone()))
                        .child(div().h_3().w(bar_w).rounded_sm().bg(rgb(0x16a34a)))
                        .child(div().text_color(muted).child(format_table_size(*bytes)))
                })
                .collect();
            el.child(
                div()
                    .rounded_md()
                    .border_1()
                    .border_color(border_color)
                    .child(
                        div()
                            .px_3()
                            .py_1p5()
                            .bg(bg_card)
                            .border_b_1()
                            .border_color(border_color)
                            .text_xs()
                            .font_semibold()
                            .child(ferrumdb_core::t(locale, "dash.top_tables")),
                    )
                    .child(div().p_2().flex().flex_col().gap_1().children(size_rows)),
            )
        })
        .child(
            div()
                .rounded_md()
                .border_1()
                .border_color(border_color)
                .child(
                    div()
                        .px_3()
                        .py_1p5()
                        .bg(bg_card)
                        .border_b_1()
                        .border_color(border_color)
                        .text_xs()
                        .font_semibold()
                        .child(ferrumdb_core::t(locale, "dash.col_dist")),
                )
                .child(div().p_2().flex().flex_col().gap_1().children(bar_rows)),
        ),
    )
    .into_any_element()
}

fn kpi_card(
    title: &str,
    value: String,
    subtitle: String,
    border_color: Hsla,
    bg_card: Hsla,
    muted: Hsla,
) -> Div {
    div()
        .min_w(px(200.))
        .flex_1()
        .p_3()
        .rounded_md()
        .border_1()
        .border_color(border_color)
        .bg(bg_card)
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_xs().text_color(muted).child(title.to_string()))
        .child(div().text_sm().font_semibold().child(value))
        .child(div().text_xs().text_color(muted).child(subtitle))
}
