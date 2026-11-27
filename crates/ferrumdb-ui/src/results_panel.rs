use crate::app::{BottomViewMode, FerrumDbApp};
use crate::compare_panel::render_compare_panel;
use crate::dashboard_panel::{DashboardMetrics, render_dashboard_panel};
use crate::erd_panel::{ErdTableNode, render_erd_panel};
use crate::result_table::QueryResultDelegate;
use crate::structure_panel::{StructureSection, TableStructure, render_structure_panel};
use crate::value_inspector::render_value_inspector;
use ferrumdb_core::{ConnectionId, TableDiff};
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::table::{DataTable, TableState};
use gpui_kit::base::Disableable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Renders the bottom workbench pane (`Dados` | `Estrutura` | `Diagrama ER`)
/// with contextual Data Editor filter, limit, and export controls.
#[allow(clippy::too_many_arguments)]
pub fn render_results_panel(
    bottom_view: BottomViewMode,
    result_table: &Entity<TableState<QueryResultDelegate>>,
    result_filter: &Entity<InputState>,
    pending_changes: usize,
    max_rows: usize,
    active_schema: Option<&str>,
    selected_structure: Option<&TableStructure>,
    structure_section: StructureSection,
    erd_nodes: &[ErdTableNode],
    dashboard_metrics: Option<&DashboardMetrics>,
    compare_baseline_label: Option<&str>,
    compare_target_label: Option<&str>,
    compare_diffs: &[TableDiff],
    compare_other_connections: &[(ConnectionId, String)],
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let border_color = theme.border;
    let bg = theme.background;
    let sidebar_bg = theme.sidebar;
    let muted = theme.muted_foreground;
    let accent_fg = theme.accent_foreground;

    let mode_tabs: Vec<_> = [
        ("Propriedades", BottomViewMode::Structure),
        ("Dados", BottomViewMode::Data),
        ("Diagrama", BottomViewMode::Erd),
        ("Dashboard", BottomViewMode::Dashboard),
        ("Comparar", BottomViewMode::Compare),
    ]
    .into_iter()
    .enumerate()
    .map(|(idx, (label, mode))| {
        let active = bottom_view == mode;
        div()
            .id(("bottom-mode", idx))
            .px_3()
            .py_1()
            .text_xs()
            .border_r_1()
            .border_color(border_color)
            .cursor_pointer()
            .bg(if active { bg } else { sidebar_bg })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_bottom_view(mode, cx);
            }))
            .child(label)
    })
    .collect();

    let limit_buttons: Vec<_> = [100usize, 500, 1000, 5000]
        .into_iter()
        .map(|limit| {
            let active = max_rows == limit;
            div()
                .id(("row-limit", limit))
                .px_1p5()
                .py_0p5()
                .rounded_sm()
                .text_xs()
                .cursor_pointer()
                .border_1()
                .border_color(border_color)
                .bg(if active { bg } else { sidebar_bg })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_max_rows(limit, cx);
                }))
                .child(limit.to_string())
        })
        .collect();

    let limit_selector = div()
        .flex()
        .items_center()
        .gap_1()
        .child(div().text_xs().text_color(muted).child("Limite:"))
        .children(limit_buttons);

    let active_table = selected_structure.map(|s| s.table_name.as_str());
    let selected_cell = result_table.read(cx).selected_cell();
    let table_read = result_table.read(cx).delegate();
    let result_snapshot = table_read.result().clone();
    let total_rows = table_read.total_rows();
    let shown_rows = result_snapshot.row_count();
    let rows_badge = if shown_rows == total_rows {
        format!("{total_rows} linhas")
    } else {
        format!("{shown_rows} / {total_rows} linhas")
    };
    let value_inspector = if bottom_view == BottomViewMode::Data {
        render_value_inspector(&result_snapshot, selected_cell, active_table, cx)
    } else {
        None
    };

    let structure_view = if bottom_view == BottomViewMode::Structure {
        Some(render_structure_panel(selected_structure, structure_section, cx))
    } else {
        None
    };

    let where_prefix = match active_table {
        Some(tbl) => match active_schema {
            Some(s) if s != "main" => format!("SELECT * FROM {s}.{tbl} WHERE"),
            _ => format!("SELECT * FROM {tbl} WHERE"),
        },
        None => "Pesquisar / Filtrar:".to_string(),
    };

    let search_bar = div()
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .py_1()
        .bg(sidebar_bg)
        .border_b_1()
        .border_color(border_color)
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .text_xs()
                .text_color(accent_fg)
                .child(gpui_kit::component::Icon::new(IconName::Table).size_3p5())
                .child(div().font_family("monospace").child(where_prefix)),
        )
        .child(div().flex_1().min_w(px(180.)).child(Input::new(result_filter)))
        .child(
            Button::new("apply-result-filter")
                .icon(IconName::Play)
                .tooltip("Executar filtro SQL / Pesquisa (Enter)")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.apply_grid_filter(window, cx);
                })),
        )
        .child(
            Button::new("clear-result-filter")
                .icon(IconName::X)
                .tooltip("Limpar filtro")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.clear_grid_filter(window, cx);
                })),
        )
        .child(
            Button::new("top-refresh-grid")
                .icon(IconName::RefreshCw)
                .tooltip("Atualizar dados")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.refresh_grid_data(cx);
                })),
        );

    let data_toolbar = div()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .px_2()
        .py_1()
        .border_t_1()
        .border_color(border_color)
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(limit_selector)
                .child(div().text_xs().text_color(muted).child(rows_badge)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    Button::new("refresh-grid-data")
                        .icon(IconName::RefreshCw)
                        .label("Atualizar")
                        .tooltip("Atualizar dados da tabela")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_grid_data(cx);
                        })),
                )
                .child(
                    Button::new("save-grid-changes")
                        .icon(IconName::Save)
                        .label(if pending_changes > 0 {
                            format!("Save ({pending_changes})")
                        } else {
                            "Save".to_string()
                        })
                        .disabled(pending_changes == 0)
                        .tooltip("Gravar alterações do grid no banco")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.commit_grid_changes(window, cx);
                        })),
                )
                .child(
                    Button::new("cancel-grid-changes")
                        .icon(IconName::Undo2)
                        .label("Revert")
                        .disabled(pending_changes == 0)
                        .tooltip("Reverter alterações pendentes do grid")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.discard_grid_changes(cx);
                        })),
                )
                .child(
                    Button::new("edit-grid-cell")
                        .icon(IconName::Pencil)
                        .tooltip("Editar célula selecionada no grid (Duplo clique ou F2)")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.start_inline_cell_edit(window, cx);
                        })),
                )
                .child(
                    Button::new("add-grid-row")
                        .icon(IconName::Plus)
                        .tooltip("Incluir nova linha no grid")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.add_grid_row(window, cx);
                        })),
                )
                .child(
                    Button::new("del-grid-row")
                        .icon(IconName::Trash)
                        .tooltip("Excluir linha selecionada no grid")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.delete_selected_grid_row(cx);
                        })),
                )
                .child(
                    Button::new("export-csv")
                        .icon(IconName::FileSpreadsheet)
                        .tooltip("Copiar CSV")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.export_current_csv(cx);
                        })),
                )
                .child(
                    Button::new("save-csv")
                        .icon(IconName::Download)
                        .tooltip("Salvar CSV em Downloads")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.save_current_csv(cx);
                        })),
                )
                .child(
                    Button::new("export-json")
                        .icon(IconName::Braces)
                        .tooltip("Copiar JSON")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.export_current_json(cx);
                        })),
                )
                .child(
                    Button::new("save-json")
                        .icon(IconName::Save)
                        .tooltip("Salvar JSON em Downloads")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.save_current_json(cx);
                        })),
                )
                .child(
                    Button::new("export-sql")
                        .icon(IconName::Code)
                        .tooltip("Copiar como SQL INSERTs")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.export_current_sql(cx);
                        })),
                )
                .child(
                    Button::new("export-markdown")
                        .icon(IconName::FileText)
                        .tooltip("Copiar como tabela Markdown")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.export_current_markdown(cx);
                        })),
                )
                .child(
                    Button::new("export-ascii-table")
                        .icon(IconName::Table)
                        .tooltip("Copiar como tabela ASCII")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.export_current_ascii_table(cx);
                        })),
                )
                .child(
                    Button::new("save-markdown")
                        .icon(IconName::Download)
                        .label("MD")
                        .tooltip("Salvar Markdown em Downloads")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.save_current_markdown(cx);
                        })),
                ),
        );

    let table_entity = result_table.clone();
    let body = match bottom_view {
        BottomViewMode::Data => div()
            .flex()
            .flex_col()
            .flex_1()
            .overflow_hidden()
            .child(search_bar)
            .child(
                div()
                    .id("results-grid-surface")
                    .flex_1()
                    .p_1()
                    .child(DataTable::new(&table_entity).stripe(true).bordered(true))
                    .context_menu({
                        let app_entity = cx.entity().clone();
                        move |menu, _window, _cx| {
                            let e1 = app_entity.clone();
                            let e2 = app_entity.clone();
                            let e3 = app_entity.clone();
                            let e4 = app_entity.clone();
                            let e5 = app_entity.clone();
                            let e6 = app_entity.clone();
                            let e7 = app_entity.clone();
                            let e8 = app_entity.clone();
                            menu.item(
                                PopupMenuItem::new("Copiar como CSV (Ctrl+Shift+C)")
                                    .icon(IconName::FileSpreadsheet)
                                    .on_click(move |_, _, cx| {
                                        e1.update(cx, |app, cx| app.export_current_csv(cx));
                                    }),
                            )
                            .item(
                                PopupMenuItem::new("Copiar como JSON")
                                    .icon(IconName::Braces)
                                    .on_click(move |_, _, cx| {
                                        e2.update(cx, |app, cx| app.export_current_json(cx));
                                    }),
                            )
                            .item(
                                PopupMenuItem::new("Copiar como Markdown")
                                    .icon(IconName::FileText)
                                    .on_click(move |_, _, cx| {
                                        e3.update(cx, |app, cx| app.export_current_markdown(cx));
                                    }),
                            )
                            .item(
                                PopupMenuItem::new("Copiar como Tabela ASCII")
                                    .icon(IconName::Table)
                                    .on_click(move |_, _, cx| {
                                        e4.update(cx, |app, cx| {
                                            app.export_current_ascii_table(cx);
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new("Copiar como SQL INSERTs")
                                    .icon(IconName::Code)
                                    .on_click(move |_, _, cx| {
                                        e5.update(cx, |app, cx| app.export_current_sql(cx));
                                    }),
                            )
                            .separator()
                            .item(
                                PopupMenuItem::new("Salvar CSV em Downloads")
                                    .icon(IconName::Download)
                                    .on_click(move |_, _, cx| {
                                        e6.update(cx, |app, cx| app.save_current_csv(cx));
                                    }),
                            )
                            .item(
                                PopupMenuItem::new("Salvar JSON em Downloads")
                                    .icon(IconName::Save)
                                    .on_click(move |_, _, cx| {
                                        e7.update(cx, |app, cx| app.save_current_json(cx));
                                    }),
                            )
                            .item(
                                PopupMenuItem::new("Salvar Markdown em Downloads")
                                    .icon(IconName::Download)
                                    .on_click(move |_, _, cx| {
                                        e8.update(cx, |app, cx| app.save_current_markdown(cx));
                                    }),
                            )
                        }
                    }),
            )
            .child(data_toolbar)
            .when_some(value_inspector, |el, inspector| el.child(inspector))
            .into_any_element(),
        BottomViewMode::Structure => div()
            .flex_1()
            .overflow_hidden()
            .when_some(structure_view, |el, view| el.child(view))
            .into_any_element(),
        BottomViewMode::Erd => div()
            .flex_1()
            .overflow_hidden()
            .child(render_erd_panel(erd_nodes, cx))
            .into_any_element(),
        BottomViewMode::Dashboard => div()
            .flex_1()
            .overflow_hidden()
            .child(render_dashboard_panel(dashboard_metrics, cx))
            .into_any_element(),
        BottomViewMode::Compare => div()
            .flex_1()
            .overflow_hidden()
            .child(render_compare_panel(
                compare_baseline_label,
                compare_target_label,
                compare_diffs,
                compare_other_connections,
                cx,
            ))
            .into_any_element(),
    };

    div()
        .flex()
        .flex_col()
        .size_full()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(border_color)
                .bg(sidebar_bg)
                .child(div().flex().items_center().children(mode_tabs))
                .child(
                    div().pr_2().child(
                        Button::new("toggle-sql-editor")
                            .icon(IconName::Code)
                            .label("Mostrar SQL")
                            .tooltip("Mostrar ou ocultar o editor SQL")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_sql_editor(cx);
                            })),
                    ),
                ),
        )
        .child(body)
}
