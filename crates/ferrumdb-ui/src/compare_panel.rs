use crate::app::FerrumDbApp;
use ferrumdb_core::{
    ColumnDiff, ConnectionId, DataDiffReport, DiffSqlStep, RowDiffKind, SchemaInfo, TableDiff,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Renders the Schema Compare tab showing baseline vs current schema differences.
#[allow(clippy::too_many_arguments)]
pub fn render_compare_panel(
    baseline_label: Option<&str>,
    target_label: Option<&str>,
    diffs: &[TableDiff],
    steps: &[DiffSqlStep],
    data_diff_report: Option<&DataDiffReport>,
    data_diff_sync_sql: &[String],
    selected_table_name: Option<&str>,
    other_connections: &[(ConnectionId, String)],
    active_schema: Option<&str>,
    schemas: &[SchemaInfo],
    scroll_handle: &ScrollHandle,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let locale = crate::app::current_locale(cx);
    let border_color = theme.border;
    let muted = theme.muted_foreground;
    let sidebar_bg = theme.sidebar;

    let conn_buttons: Vec<_> = other_connections
        .iter()
        .take(3)
        .enumerate()
        .map(|(idx, (cid, name))| {
            let target_id = *cid;
            Button::new(("cmp-conn", idx))
                .icon(IconName::Database)
                .label(format!("vs {name}"))
                .tooltip(ferrumdb_core::tf(locale, "cmp.vs_conn_tooltip", &[("name", name)]))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.compare_against_connection(target_id, cx);
                }))
        })
        .collect();

    let local_schema_buttons: Vec<_> = schemas
        .iter()
        .filter(|s| active_schema != Some(s.name.as_str()))
        .take(4)
        .enumerate()
        .map(|(idx, sch)| {
            let sch_name = sch.name.clone();
            Button::new(("cmp-local-schema", idx))
                .icon(IconName::Folder)
                .label(format!("vs schema {}", sch.name))
                .tooltip(ferrumdb_core::tf(locale, "cmp.vs_schema_tooltip", &[("name", &sch.name)]))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.compare_against_local_schema(sch_name.clone(), cx);
                }))
        })
        .collect();

    let data_diff_buttons: Vec<_> = if let Some(tbl) = selected_table_name.map(str::to_string) {
        other_connections
            .iter()
            .take(2)
            .enumerate()
            .map(|(idx, (cid, name))| {
                let target_id = *cid;
                let tname = tbl.clone();
                Button::new(("cmp-data-conn", idx))
                    .icon(IconName::Table)
                    .label(format!("Dados {tbl} vs {name}"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.compare_table_data_against_connection(tname.clone(), target_id, cx);
                    }))
            })
            .collect()
    } else {
        Vec::new()
    };

    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .px_2()
        .py_1()
        .border_b_1()
        .border_color(border_color)
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Button::new("capture-baseline")
                        .icon(IconName::Camera)
                        .label(ferrumdb_core::t(locale, "cmp.capture_baseline"))
                        .tooltip(ferrumdb_core::t(locale, "cmp.capture_baseline_tooltip"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.capture_compare_baseline(cx);
                        })),
                )
                .child(
                    Button::new("run-compare")
                        .icon(IconName::RefreshCw)
                        .label(ferrumdb_core::t(locale, "cmp.run"))
                        .tooltip(ferrumdb_core::t(locale, "cmp.run_tooltip"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.run_compare_against_baseline(cx);
                        })),
                )
                .child(
                    Button::new("copy-compare")
                        .icon(IconName::Copy)
                        .tooltip(ferrumdb_core::t(locale, "cmp.copy_tooltip"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.copy_compare_summary(cx);
                        })),
                )
                .child(
                    Button::new("gen-diff-sql")
                        .icon(IconName::Code)
                        .label(ferrumdb_core::t(locale, "cmp.gen_sql"))
                        .tooltip(ferrumdb_core::t(locale, "cmp.gen_sql_tooltip"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_compare_diff_sql(window, cx);
                        })),
                )
                .when(!steps.is_empty(), |h| {
                    h.child(
                        Button::new("apply-diff-steps")
                            .primary()
                            .xsmall()
                            .label(ferrumdb_core::t(locale, "cmp.apply_steps"))
                            .tooltip(ferrumdb_core::t(locale, "cmp.apply_steps_tooltip"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.apply_selected_compare_steps(cx);
                            })),
                    )
                })
                .children(conn_buttons)
                .children(data_diff_buttons)
                .children(local_schema_buttons),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_xs()
                .text_color(muted)
                .child(format!(
                    "Baseline: {}  |  Atual: {}",
                    baseline_label.unwrap_or_else(|| ferrumdb_core::t(locale, "cmp.not_captured")),
                    target_label.unwrap_or("-")
                )),
        );

    let data_diff_section = data_diff_report.map(|report| {
        let sync_count = data_diff_sync_sql.len();
        let entry_rows: Vec<_> = report
            .entries
            .iter()
            .take(100)
            .enumerate()
            .map(|(ei, entry)| {
                let (tag, color, detail) = match &entry.kind {
                    RowDiffKind::Added => (
                        "+ INSERT",
                        rgb(0x16a34a),
                        "Linha ausente no destino".to_string(),
                    ),
                    RowDiffKind::Removed => (
                        "- DELETE",
                        rgb(0xdc2626),
                        "Linha extra apenas no destino".to_string(),
                    ),
                    RowDiffKind::Modified { changed_columns } => {
                        let changes = changed_columns
                            .iter()
                            .take(4)
                            .map(|(col, new_v, old_v)| {
                                format!(
                                    "{col}: {} → {}",
                                    old_v.display_string(),
                                    new_v.display_string()
                                )
                            })
                            .collect::<Vec<_>>()
                            .join(" | ");
                        ("~ UPDATE", rgb(0xd97706), changes)
                    }
                };
                div()
                    .id(("data-diff-entry", ei))
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .border_1()
                    .border_color(border_color)
                    .bg(sidebar_bg)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().font_semibold().text_color(color).child(tag))
                            .child(
                                div()
                                    .font_semibold()
                                    .child(format!("{}={}", report.key_column, entry.key)),
                            ),
                    )
                    .child(div().text_color(muted).truncate().child(detail))
            })
            .collect();

        div()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(border_color)
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(div().text_xs().font_semibold().child(format!(
                        "Data Diff '{}' (chave: {}) — +{} / ~{} / -{} / ={} iguais",
                        report.table_name,
                        report.key_column,
                        report.added,
                        report.modified,
                        report.removed,
                        report.unchanged
                    )))
                    .when(sync_count > 0, |el| {
                        el.child(
                            Button::new("open-data-diff-sync")
                                .xsmall()
                                .primary()
                                .icon(IconName::Code)
                                .label(format!("Abrir Script Sync ({sync_count})"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_data_diff_sync_sql(window, cx);
                                })),
                        )
                    }),
            )
            .children(entry_rows)
    });

    let body = if data_diff_section.is_none() && baseline_label.is_none() {
        div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .p_4()
            .text_sm()
            .text_color(muted)
            .child(ferrumdb_core::t(locale, "cmp.empty_hint"))
            .into_any_element()
    } else if data_diff_section.is_none() && diffs.is_empty() {
        div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .p_4()
            .text_sm()
            .text_color(muted)
            .child(ferrumdb_core::t(locale, "cmp.no_diffs"))
            .into_any_element()
    } else {
        let items: Vec<_> = diffs
            .iter()
            .map(|diff| match diff {
                TableDiff::Added(name) => div()
                    .px_3()
                    .py_2()
                    .rounded_sm()
                    .border_1()
                    .border_color(border_color)
                    .bg(sidebar_bg)
                    .text_xs()
                    .child(format!("+ Tabela adicionada: {name}"))
                    .into_any_element(),
                TableDiff::Removed(name) => div()
                    .px_3()
                    .py_2()
                    .rounded_sm()
                    .border_1()
                    .border_color(border_color)
                    .bg(sidebar_bg)
                    .text_xs()
                    .child(format!("- Tabela removida: {name}"))
                    .into_any_element(),
                TableDiff::Modified {
                    table,
                    column_diffs,
                    index_diffs,
                    fk_diffs,
                    comment_changed,
                } => {
                    let mut col_rows: Vec<_> = column_diffs
                        .iter()
                        .map(|cd| {
                            let line = match cd {
                                ColumnDiff::Added(col) => format!("  + coluna adicionada: {col}"),
                                ColumnDiff::Removed(col) => format!("  - coluna removida: {col}"),
                                ColumnDiff::Modified {
                                    column,
                                    left_type,
                                    right_type,
                                    left_nullable,
                                    right_nullable,
                                    left_default,
                                    right_default,
                                    left_pk,
                                    right_pk,
                                    ..
                                } => format!(
                                    "  ~ {column}: {left_type} (null={left_nullable}, pk={left_pk}, def={left_default:?}) -> {right_type} (null={right_nullable}, pk={right_pk}, def={right_default:?})"
                                ),
                            };
                            div().text_xs().text_color(muted).child(line)
                        })
                        .collect();
                    let cmp_locale = crate::app::current_locale(cx);
                    for idxd in index_diffs {
                        col_rows.push(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(ferrumdb_core::tf(
                                    cmp_locale,
                                    "compare.diff_index",
                                    &[("diff", &format!("{idxd:?}"))],
                                )),
                        );
                    }
                    for fkd in fk_diffs {
                        col_rows.push(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(ferrumdb_core::tf(
                                    cmp_locale,
                                    "compare.diff_fk",
                                    &[("diff", &format!("{fkd:?}"))],
                                )),
                        );
                    }
                    if let Some((l_c, r_c)) = comment_changed {
                        col_rows.push(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(ferrumdb_core::tf(
                                    cmp_locale,
                                    "compare.diff_comment",
                                    &[
                                        ("left", &format!("{l_c:?}")),
                                        ("right", &format!("{r_c:?}")),
                                    ],
                                )),
                        );
                    }
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .px_3()
                        .py_2()
                        .rounded_sm()
                        .border_1()
                        .border_color(border_color)
                        .bg(sidebar_bg)
                        .child(div().text_xs().child(format!("~ Tabela modificada: {table}")))
                        .children(col_rows)
                        .into_any_element()
                }
            })
            .collect();

        let step_items: Vec<_> = steps
            .iter()
            .enumerate()
            .map(|(idx, step)| {
                let toggle = Button::new(("cmp-step-sel", idx))
                    .xsmall()
                    .label(if step.selected { "✓" } else { "—" });
                let toggle = if step.selected {
                    toggle.primary()
                } else {
                    toggle.outline()
                }
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.toggle_compare_step(idx, cx);
                }));
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px_3()
                    .py_2()
                    .rounded_sm()
                    .border_1()
                    .border_color(if step.destructive {
                        theme.warning
                    } else {
                        border_color
                    })
                    .bg(sidebar_bg)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(toggle)
                            .child(div().text_xs().font_semibold().child(step.label.clone()))
                            .when(step.destructive, |row| {
                                row.child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.warning)
                                        .child("[DESTRUTIVO]"),
                                )
                            }),
                    )
                    .child(
                        div()
                            .font_family("monospace")
                            .text_xs()
                            .text_color(muted)
                            .child(step.sql.clone()),
                    )
            })
            .collect();

        crate::results_panel::scroll_both(
            "compare-scroll",
            scroll_handle,
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .children(data_diff_section)
                .children(items)
                .when(!step_items.is_empty(), |col| {
                    col.child(
                        div()
                            .pt_2()
                            .text_xs()
                            .font_semibold()
                            .child(ferrumdb_core::t(locale, "cmp.migration_plan")),
                    )
                    .children(step_items)
                }),
        )
        .into_any_element()
    };

    div()
        .flex()
        .flex_col()
        .size_full()
        .child(header)
        .child(body)
}
