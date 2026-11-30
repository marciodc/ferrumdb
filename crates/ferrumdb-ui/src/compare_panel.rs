use crate::app::FerrumDbApp;
use ferrumdb_core::{ColumnDiff, ConnectionId, SchemaInfo, TableDiff};
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::Button;
use gpui_kit::*;

/// Renders the Schema Compare tab showing baseline vs current schema differences.
#[allow(clippy::too_many_arguments)]
pub fn render_compare_panel(
    baseline_label: Option<&str>,
    target_label: Option<&str>,
    diffs: &[TableDiff],
    other_connections: &[(ConnectionId, String)],
    active_schema: Option<&str>,
    schemas: &[SchemaInfo],
    scroll_handle: &ScrollHandle,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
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
                .tooltip(format!("Comparar schema de '{name}' contra a conexão ativa"))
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
                .tooltip(format!("Comparar schema '{}' com o schema ativo", sch.name))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.compare_against_local_schema(sch_name.clone(), cx);
                }))
        })
        .collect();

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
                        .label("Capturar Baseline")
                        .tooltip("Salvar snapshot do schema atual como baseline")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.capture_compare_baseline(cx);
                        })),
                )
                .child(
                    Button::new("run-compare")
                        .icon(IconName::RefreshCw)
                        .label("Comparar")
                        .tooltip("Comparar schema atual contra o baseline salvo")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.run_compare_against_baseline(cx);
                        })),
                )
                .child(
                    Button::new("copy-compare")
                        .icon(IconName::Copy)
                        .tooltip("Copiar relatório de diferenças")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.copy_compare_summary(cx);
                        })),
                )
                .child(
                    Button::new("gen-diff-sql")
                        .icon(IconName::Code)
                        .label("Gerar SQL Diff")
                        .tooltip("Abrir script SQL de migração em nova aba")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_compare_diff_sql(window, cx);
                        })),
                )
                .children(conn_buttons)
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
                    baseline_label.unwrap_or("não capturado"),
                    target_label.unwrap_or("-")
                )),
        );

    let body = if baseline_label.is_none() {
        div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .p_4()
            .text_sm()
            .text_color(muted)
            .child("Clique em \"Capturar Baseline\", faça alterações de DDL ou troque de conexão e clique em \"Comparar\".")
            .into_any_element()
    } else if diffs.is_empty() {
        div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .p_4()
            .text_sm()
            .text_color(muted)
            .child("Nenhuma diferença estrutural encontrada entre o baseline e o schema atual.")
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
                } => {
                    let col_rows: Vec<_> = column_diffs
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
                                } => format!(
                                    "  ~ {column}: {left_type} (null={left_nullable}) -> {right_type} (null={right_nullable})"
                                ),
                            };
                            div().text_xs().text_color(muted).child(line)
                        })
                        .collect();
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

        crate::results_panel::scroll_both(
            "compare-scroll",
            scroll_handle,
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .children(items),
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
