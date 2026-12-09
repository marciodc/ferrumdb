use crate::app::{BottomViewMode, DataDisplayMode, FerrumDbApp, QueryExecutionStats};
use crate::compare_panel::render_compare_panel;
use crate::dashboard_panel::{DashboardMetrics, render_dashboard_panel};
use crate::erd_panel::{ErdTableNode, render_erd_panel};
use crate::result_table::QueryResultDelegate;
use crate::structure_panel::{
    StructureFormState, StructureSection, TableStructure, render_structure_panel,
};
use ferrumdb_core::{ConnectionId, ResultSet, SchemaInfo, TableDiff};
use gpui_kit::assets::IconName;
use gpui_kit::base::{Disableable as _, Selectable as _};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _, DropdownButton};
use gpui_kit::component::input::{Editor, EditorState, Input, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::table::{DataTable, TableState};
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::component::{h_resizable, resizable_panel};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Renders the bottom workbench pane (`Dados` | `Estrutura` | `Diagrama ER`)
/// with contextual Data Editor filter, limit, and export controls.
#[allow(clippy::too_many_arguments)]
pub fn render_results_panel(
    bottom_view: BottomViewMode,
    show_mode_tabs: bool,
    data_display_mode: DataDisplayMode,
    analyze_group_col: usize,
    analyze_metric_col: Option<usize>,
    value_panel_open: bool,
    value_panel_width: f32,
    value_panel_split_state: &Entity<gpui_kit::component::ResizableState>,
    value_panel_format: &str,
    value_panel_wrap: bool,
    value_panel_editor: &Entity<EditorState>,
    record_view_row: usize,
    result_table: &Entity<TableState<QueryResultDelegate>>,
    query_result_sets: &[(String, ResultSet)],
    active_result_tab: usize,
    sql_output_log: &[String],
    error_log_lines: &[String],
    data_search_query: &str,
    data_search_scanned: usize,
    data_search_hits: &[crate::app::DataSearchHit],
    explain_nodes: &[ferrumdb_core::ExplainPlanNode],
    history: &ferrumdb_core::QueryHistory,
    history_filter: &Entity<InputState>,
    history_filter_text: &str,
    history_status_filter: ferrumdb_core::QueryStatusFilter,
    history_slow_only: bool,
    sql_stats: Option<&QueryExecutionStats>,
    tx_log: &[String],
    tx_pending_count: usize,
    result_filter: &Entity<InputState>,
    filter_history: &[String],
    filter_history_open: bool,
    pending_changes: usize,
    max_rows: usize,
    max_rows_input: &Entity<InputState>,
    _grid_offset: usize,
    grid_total_rows: Option<u64>,
    grid_order_by: Option<&(String, bool)>,
    active_schema: Option<&str>,
    selected_structure: Option<&TableStructure>,
    structure_section: StructureSection,
    structure_form: &StructureFormState,
    erd_nodes: &[ErdTableNode],
    erd_focus_table: Option<&str>,
    selected_table_name: Option<&str>,
    erd_zoom_pct: u16,
    erd_positions: &std::collections::HashMap<String, (f32, f32)>,
    erd_selected_col: Option<(&str, &str)>,
    erd_fk_source: Option<(&str, &str)>,
    erd_prefs: (bool, bool, bool),
    erd_scroll_handle: &ScrollHandle,
    structure_scroll_handle: &ScrollHandle,
    aux_scroll_handle: &ScrollHandle,
    dashboard_metrics: Option<&DashboardMetrics>,
    dashboard_widget_results: &[(String, String, Result<ResultSet, String>)],
    dashboard_refresh_secs: u64,
    dashboard_widget_title_input: &Entity<InputState>,
    dashboard_widget_sql_input: &Entity<InputState>,
    compare_baseline_label: Option<&str>,
    compare_target_label: Option<&str>,
    compare_diffs: &[TableDiff],
    compare_steps: &[ferrumdb_core::DiffSqlStep],
    data_diff_report: Option<&ferrumdb_core::DataDiffReport>,
    data_diff_sync_sql: &[String],
    compare_other_connections: &[(ConnectionId, String)],
    schemas: &[SchemaInfo],
    active_sessions: &ResultSet,
    sessions_show_locks: bool,
    selected_session_row: Option<usize>,
    supports_sessions: bool,
    is_read_only: bool,
    active_driver: Option<ferrumdb_core::DriverKind>,
    active_ssh_tunnels: &[(String, String)],
    saved_tasks: &[ferrumdb_core::SavedTask],
    task_logs: &[ferrumdb_core::TaskRunLog],
    selected_task_id: Option<ferrumdb_core::Uuid>,
    task_running: bool,
    task_progress_label: Option<&str>,
    task_name_input: &Entity<InputState>,
    alter_col_name: &Entity<InputState>,
    alter_col_type: &Entity<InputState>,
    toolbar_visibility: crate::preferences_modal::GridToolbarVisibility,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let border_color = theme.border;
    let bg = theme.background;
    let sidebar_bg = theme.sidebar;
    let hover_bg = theme.accent;
    let fg = theme.foreground;
    let muted = theme.muted_foreground;
    let ring_color = theme.ring;
    let primary = theme.primary;
    let mono_font = theme.mono_font_family.clone();
    let is_redis_drv = matches!(active_driver, Some(ferrumdb_core::DriverKind::Redis));
    let is_mongo_drv = matches!(active_driver, Some(ferrumdb_core::DriverKind::MongoDb));
    let selected_tbl_owned = selected_table_name.map(str::to_string);
    let tv = toolbar_visibility;
    let locale = crate::app::current_locale(cx);

    let mut visible_tabs: Vec<(&'static str, BottomViewMode)> = vec![
        (ferrumdb_core::t(locale, "results.tab.properties"), BottomViewMode::Structure),
        (ferrumdb_core::t(locale, "results.tab.data"), BottomViewMode::Data),
        (ferrumdb_core::t(locale, "results.tab.diagram"), BottomViewMode::Erd),
    ];
    if bottom_view == BottomViewMode::Output || !sql_output_log.is_empty() {
        visible_tabs.insert(2, (ferrumdb_core::t(locale, "editor.btm.output"), BottomViewMode::Output));
    }
    if bottom_view == BottomViewMode::Stats || sql_stats.is_some() {
        let pos = visible_tabs
            .iter()
            .position(|(_, m)| *m == BottomViewMode::Output)
            .map(|i| i + 1)
            .unwrap_or(2);
        visible_tabs.insert(pos, (ferrumdb_core::t(locale, "results.tab.stats"), BottomViewMode::Stats));
    }
    if bottom_view == BottomViewMode::TxLog || !tx_log.is_empty() {
        visible_tabs.push((ferrumdb_core::t(locale, "results.tab.tx"), BottomViewMode::TxLog));
    }
    for (label, mode) in [
        ("Dashboard", BottomViewMode::Dashboard),
        ("Log", BottomViewMode::ErrorLog),
        (ferrumdb_core::t(locale, "results.tab.exec_log"), BottomViewMode::ExecutionLog),
        (ferrumdb_core::t(locale, "results.tab.search"), BottomViewMode::SearchResults),
        ("Explain Plan", BottomViewMode::Explain),
        (ferrumdb_core::t(locale, "results.tab.compare"), BottomViewMode::Compare),
        (ferrumdb_core::t(locale, "sessions.title"), BottomViewMode::Sessions),
    ] {
        if bottom_view == mode {
            visible_tabs.push((label, mode));
        }
    }
    visible_tabs.push((ferrumdb_core::t(locale, "tasks.title"), BottomViewMode::Tasks));

    let mode_tabs: Vec<_> = visible_tabs
        .into_iter()
        .enumerate()
        .map(|(idx, (label, mode))| {
            let active = bottom_view == mode;
            let tab_icon = match mode {
                BottomViewMode::Structure => IconName::Table,
                BottomViewMode::Data => IconName::List,
                BottomViewMode::Erd | BottomViewMode::Compare => IconName::GitBranch,
                BottomViewMode::Output | BottomViewMode::Stats => IconName::Terminal,
                BottomViewMode::ErrorLog => IconName::ShieldAlert,
                BottomViewMode::ExecutionLog => IconName::Clock,
                BottomViewMode::SearchResults => IconName::Search,
                BottomViewMode::Explain => IconName::Zap,
                BottomViewMode::TxLog => IconName::FileText,
                BottomViewMode::Dashboard => IconName::Sparkles,
                BottomViewMode::Sessions => IconName::Database,
                BottomViewMode::Tasks => IconName::Clock,
            };
            div()
                .id(("bottom-mode", idx))
                .relative()
                .flex()
                .items_center()
                .gap_1p5()
                .px_3()
                .py_1()
                .text_xs()
                .border_r_1()
                .border_color(border_color)
                .cursor_pointer()
                .bg(if active { bg } else { sidebar_bg })
                .when(active, |el| {
                    el.font_semibold().text_color(fg).child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .h(px(2.))
                            .bg(rgb(0x2563eb)),
                    )
                })
                .when(!active, |el| el.text_color(muted))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_bottom_view(mode, cx);
                }))
                .child(
                    gpui_kit::component::Icon::new(tab_icon)
                        .size_3p5()
                        .text_color(if active { rgb(0x2563eb).into() } else { muted }),
                )
                .child(label)
        })
        .collect();

    let limit_app = cx.entity().clone();
    let limit_selector = div()
        .flex()
        .items_center()
        .gap_0p5()
        .child(div().w(px(64.)).child(Input::new(max_rows_input)))
        .child(
            Button::new("row-limit-menu")
                .ghost()
                .icon(IconName::ChevronDown)
                .tooltip("Escolher limite de linhas")
                .dropdown_menu(move |menu, _, _| {
                    let mut m = menu;
                    for limit in [100usize, 200, 500, 1000, 5000] {
                        let app_ref = limit_app.clone();
                        m = m.item(
                            PopupMenuItem::new(format!("{limit} linhas"))
                                .checked(max_rows == limit)
                                .on_click(move |_, window, cx| {
                                    app_ref.update(cx, |app, cx| {
                                        app.set_max_rows_with_input(limit, window, cx);
                                    });
                                }),
                        );
                    }
                    m
                }),
        );

    let active_table = selected_structure.map(|s| s.table_name.as_str());
    let selected_cell = {
        let tbl = result_table.read(cx);
        tbl.selected_cell()
            .and_then(|(r, c)| tbl.delegate().real_col_ix(c).map(|real_c| (r, real_c)))
    };
    let (total_rows, shown_rows, row_offset, sel_summary_badge) = {
        let table_read = result_table.read(cx).delegate();
        (
            table_read.total_rows(),
            table_read.result().row_count(),
            table_read.row_offset(),
            table_read
                .selection_summary()
                .and_then(|s| s.format_badge()),
        )
    };
    let rows_badge = match grid_total_rows {
        Some(total) if shown_rows > 0 => {
            let start = row_offset + 1;
            let end = row_offset + shown_rows;
            format!("{start} - {end} de {total}")
        }
        Some(total) => format!("0 de {total}"),
        None if shown_rows == total_rows => format!("{total_rows} linha(s)"),
        None => format!("{shown_rows} / {total_rows} linha(s)"),
    };

    let structure_view = if bottom_view == BottomViewMode::Structure {
        Some(render_structure_panel(
            selected_structure,
            structure_section,
            structure_form,
            alter_col_name,
            alter_col_type,
            structure_scroll_handle,
            cx,
        ))
    } else {
        None
    };

    let is_nosql_drv = is_redis_drv || is_mongo_drv;
    let where_prefix = match active_table {
        Some(tbl) => match active_schema {
            Some(s) if s != "main" => format!(
                "{s}.{tbl} — {}",
                if is_nosql_drv { "Filtro" } else { "WHERE" }
            ),
            _ => format!(
                "{tbl} — {}",
                if is_nosql_drv { "Filtro" } else { "WHERE" }
            ),
        },
        None => if is_nosql_drv {
            "Filtro:".to_string()
        } else {
            "Filtro WHERE:".to_string()
        },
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
        .when(!is_nosql_drv, |el| {
            el.child(
                div()
                    .id("show-grid-sql-btn")
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_1p5()
                    .py_0p5()
                    .rounded_sm()
                    .text_xs()
                    .font_semibold()
                    .text_color(rgb(0x16a34a))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover_bg))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.show_current_grid_sql(window, cx);
                    }))
                    .child(
                        gpui_kit::component::Icon::new(IconName::Table)
                            .size_3p5()
                            .text_color(rgb(0x0284c7)),
                    )
                    .child("Mostrar SQL"),
            )
            .child(div().w(px(1.)).h(px(14.)).bg(border_color))
        })
        .when(active_table.is_some(), |el| {
            el.child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .font_family("monospace")
                    .child(where_prefix),
            )
        })
        .child(
            div()
                .flex_1()
                .min_w(px(180.))
                .child(Input::new(result_filter)),
        )
        .child(
            Button::new("apply-result-filter")
                .icon(IconName::Play)
                .tooltip("Executar filtro SQL / Pesquisa (Enter)")
                .on_click(cx.listener(|this, _, window, cx| {
                    this.apply_grid_filter(window, cx);
                })),
        )
        .when(!filter_history.is_empty(), |el| {
            el.child(
                Button::new("toggle-filter-history")
                    .ghost()
                    .small()
                    .icon(IconName::ChevronDown)
                    .tooltip(ferrumdb_core::t(locale, "results.filter_history_tooltip"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.filter_history_open = !this.filter_history_open;
                        cx.notify();
                    })),
            )
        })
        .child(
            Button::new("clear-result-filter")
                .icon(IconName::X)
                .tooltip(ferrumdb_core::t(locale, "results.clear_filter_tooltip"))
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

    let v_sep = || div().w(px(1.)).h(px(20.)).bg(border_color).mx_1();
    let export_app = cx.entity().clone();

    let filter_history_list = if filter_history_open && !filter_history.is_empty() {
        Some(
            div()
                .flex()
                .flex_col()
                .px_2()
                .py_1()
                .bg(sidebar_bg)
                .border_b_1()
                .border_color(border_color)
                .gap_0p5()
                .children(filter_history.iter().enumerate().map(|(fi, expr)| {
                    let expr_apply = expr.clone();
                    div()
                        .id(("filter-hist-item", fi))
                        .px_2()
                        .py_0p5()
                        .rounded_sm()
                        .text_xs()
                        .font_family(mono_font.clone())
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let val = expr_apply.clone();
                            this.result_filter.update(cx, |input, cx| {
                                input.set_value(val, window, cx);
                            });
                            this.filter_history_open = false;
                            this.apply_grid_filter(window, cx);
                        }))
                        .child(expr.clone())
                })),
        )
    } else {
        None
    };

    let colored_icon = |name: IconName, color: Hsla| {
        gpui_kit::component::Icon::new(name).text_color(color)
    };
    let footer_icon = |name: IconName, color: u32, enabled: bool| {
        let c: Hsla = if enabled {
            rgb(color).into()
        } else {
            muted.opacity(0.45)
        };
        colored_icon(name, c)
    };

    let data_toolbar = div()
        .min_h(px(38.))
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .px_2()
        .py_1()
        .bg(sidebar_bg)
        .border_t_1()
        .border_color(border_color)
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    Button::new("refresh-grid-data")
                        .ghost()
                        .icon(footer_icon(IconName::RefreshCw, 0x0284c7, true))
                        .label("Refresh")
                        .tooltip("Atualizar dados da tabela")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_grid_data(cx);
                        })),
                )
                .when(tv.apply_changes || tv.reject_changes, |el| {
                    el.child(v_sep())
                        .when(tv.apply_changes, |el| {
                            el.child(
                                Button::new("save-grid-changes")
                                    .ghost()
                                    .icon(footer_icon(IconName::Check, 0x059669, pending_changes > 0))
                                    .label(if pending_changes > 0 {
                                        format!("Salvar ({pending_changes})")
                                    } else {
                                        "Salvar".to_string()
                                    })
                                    .disabled(pending_changes == 0)
                                    .tooltip(ferrumdb_core::t(locale, "results.commit_grid_tooltip"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.commit_grid_changes(window, cx);
                                    })),
                            )
                        })
                        .when(tv.reject_changes, |el| {
                            el.child(
                                Button::new("cancel-grid-changes")
                                    .ghost()
                                    .icon(footer_icon(IconName::X, 0xdc2626, pending_changes > 0))
                                    .label(ferrumdb_core::t(locale, "common.cancel"))
                                    .disabled(pending_changes == 0)
                                    .tooltip(ferrumdb_core::t(locale, "results.reject_grid_tooltip"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.discard_grid_changes(cx);
                                    })),
                            )
                        })
                        .child(
                            Button::new("preview-grid-sql")
                                .ghost()
                                .icon(footer_icon(IconName::Code, 0x7c3aed, pending_changes > 0))
                                .disabled(pending_changes == 0)
                                .tooltip(ferrumdb_core::t(locale, "results.preview_sql_tooltip"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.preview_pending_grid_sql(window, cx);
                                })),
                        )
                })
                .when(tv.undo || tv.redo, |el| {
                    el.child(v_sep())
                        .when(tv.undo, |el| {
                            el.child(
                                Button::new("undo-grid-edit")
                                    .ghost()
                                    .icon(footer_icon(IconName::Undo, 0xd97706, true))
                                    .tooltip(ferrumdb_core::t(locale, "results.undo_grid_tooltip"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.undo_grid_edit(cx);
                                    })),
                            )
                        })
                        .when(tv.redo, |el| {
                            el.child(
                                Button::new("redo-grid-edit")
                                    .ghost()
                                    .icon(footer_icon(IconName::Redo, 0xd97706, true))
                                    .tooltip(ferrumdb_core::t(locale, "results.redo_grid_tooltip"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.redo_grid_edit(cx);
                                    })),
                            )
                        })
                })
                .when(tv.edit_cell || tv.add_row || tv.dup_row || tv.del_row, |el| {
                    el.child(v_sep())
                        .when(tv.edit_cell, |el| {
                            el.child(
                                Button::new("edit-grid-cell")
                                    .ghost()
                                    .icon(footer_icon(IconName::Pencil, 0xd97706, true))
                                    .tooltip(ferrumdb_core::t(locale, "results.edit_cell_tooltip"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.start_inline_cell_edit(window, cx);
                                    })),
                            )
                        })
                        .when(tv.add_row, |el| {
                            el.child(
                                Button::new("add-grid-row")
                                    .ghost()
                                    .icon(footer_icon(IconName::Plus, 0x059669, true))
                                    .tooltip(ferrumdb_core::t(locale, "results.add_row_tooltip"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.add_grid_row(window, cx);
                                    })),
                            )
                        })
                        .when(tv.dup_row, |el| {
                            el.child(
                                Button::new("dup-grid-row")
                                    .ghost()
                                    .icon(footer_icon(IconName::Copy, 0x0284c7, true))
                                    .tooltip("Duplicar linha selecionada no grid")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.duplicate_selected_grid_row(window, cx);
                                    })),
                            )
                        })
                        .when(tv.del_row, |el| {
                            el.child(
                                Button::new("del-grid-row")
                                    .ghost()
                                    .icon(footer_icon(IconName::Trash, 0xdc2626, true))
                                    .tooltip("Excluir linha selecionada no grid")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.delete_selected_grid_row(cx);
                                    })),
                            )
                        })
                })
                .when(tv.first_row || tv.prev_row || tv.next_row || tv.last_row || tv.fetch_next_page || tv.fetch_all, |el| {
                    el.child(v_sep())
                        .when(tv.first_row, |el| {
                            el.child(
                                Button::new("row-first")
                                    .ghost()
                                    .icon(footer_icon(IconName::ChevronsLeft, 0x0891b2, shown_rows > 0))
                                    .disabled(shown_rows == 0)
                                    .tooltip("Primeira linha")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.grid_row_first(cx);
                                    })),
                            )
                        })
                        .when(tv.prev_row, |el| {
                            el.child(
                                Button::new("row-prev")
                                    .ghost()
                                    .icon(footer_icon(IconName::ChevronLeft, 0x0891b2, shown_rows > 0))
                                    .disabled(shown_rows == 0)
                                    .tooltip("Linha anterior")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.grid_row_step(-1, cx);
                                    })),
                            )
                        })
                        .when(tv.next_row, |el| {
                            el.child(
                                Button::new("row-next")
                                    .ghost()
                                    .icon(footer_icon(IconName::ChevronRight, 0x0891b2, shown_rows > 0))
                                    .disabled(shown_rows == 0)
                                    .tooltip(ferrumdb_core::t(locale, "menu.nav.next_row"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.grid_row_step(1, cx);
                                    })),
                            )
                        })
                        .when(tv.last_row, |el| {
                            el.child(
                                Button::new("row-last")
                                    .ghost()
                                    .icon(footer_icon(IconName::ChevronsRight, 0x0891b2, shown_rows > 0))
                                    .disabled(shown_rows == 0)
                                    .tooltip(ferrumdb_core::t(locale, "menu.nav.last_row"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.grid_row_last(cx);
                                    })),
                            )
                        })
                        .when(tv.fetch_next_page, |el| {
                            el.child(
                                Button::new("fetch-next-page")
                                    .ghost()
                                    .icon(footer_icon(IconName::ArrowDown, 0x2563eb, active_table.is_some()))
                                    .disabled(active_table.is_none())
                                    .tooltip(ferrumdb_core::t(locale, "menu.nav.next_page"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.grid_next_page(cx);
                                    })),
                            )
                        })
                        .when(tv.fetch_all, |el| {
                            el.child(
                                Button::new("fetch-all-rows")
                                    .ghost()
                                    .icon(footer_icon(IconName::Maximize2, 0x7c3aed, active_table.is_some()))
                                    .disabled(active_table.is_none())
                                    .tooltip(ferrumdb_core::t(locale, "menu.nav.fetch_all"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.grid_fetch_all(window, cx);
                                    })),
                            )
                        })
                })
                .when(tv.goto_row || tv.goto_col || tv.zoom_out || tv.zoom_in, |el| {
                    el.child(v_sep())
                        .when(tv.goto_row, |el| {
                            el.child(
                                Button::new("goto-row-btn")
                                    .ghost()
                                    .label(ferrumdb_core::t(locale, "results.goto_row_label"))
                                    .tooltip(ferrumdb_core::t(locale, "results.goto_row_tooltip"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_goto_grid_modal(false, window, cx);
                                    })),
                            )
                        })
                        .when(tv.goto_col, |el| {
                            el.child(
                                Button::new("goto-col-btn")
                                    .ghost()
                                    .label(ferrumdb_core::t(locale, "results.goto_col_label"))
                                    .tooltip(ferrumdb_core::t(locale, "results.goto_col_tooltip"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_goto_grid_modal(true, window, cx);
                                    })),
                            )
                        })
                        .when(tv.zoom_out, |el| {
                            el.child(
                                Button::new("grid-zoom-out")
                                    .ghost()
                                    .label("A-")
                                    .tooltip(ferrumdb_core::t(locale, "grid.zoom_out"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.grid_zoom_out(cx);
                                    })),
                            )
                        })
                        .when(tv.zoom_in, |el| {
                            el.child(
                                Button::new("grid-zoom-in")
                                    .ghost()
                                    .label("A+")
                                    .tooltip(ferrumdb_core::t(locale, "grid.zoom_in"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.grid_zoom_in(cx);
                                    })),
                            )
                        })
                })
                .when(tv.export_data, |el| {
                    el.child(v_sep()).child(
                        DropdownButton::new("export-data-dropdown")
                            .ghost()
                            .button(
                                Button::new("export-data-btn")
                                    .ghost()
                                    .icon(footer_icon(IconName::Download, 0x0891b2, true))
                                    .label(ferrumdb_core::t(locale, "grid.export_data"))
                                    .tooltip(ferrumdb_core::t(locale, "results.export_wizard_tooltip"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.open_export_modal(
                                            ferrumdb_core::ExportFormat::Csv,
                                            cx,
                                        );
                                    })),
                            )
                            .dropdown_menu(move |menu, _, _| {
                                add_export_menu_items(menu, export_app.clone())
                            }),
                    )
                })
                .child(v_sep())
                .child(
                    Button::new("grid-configure-btn")
                        .ghost()
                        .icon(footer_icon(IconName::Settings, 0x64748b, true))
                        .tooltip(ferrumdb_core::t(locale, "results.configure_tooltip"))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_grid_config_modal(window, cx);
                        })),
                )
                .when(tv.limit_selector, |el| el.child(limit_selector))
                .child(v_sep())
                .child(div().text_sm().text_color(muted).child(rows_badge))
                .when(is_redis_drv, |el| {
                    let key_del = selected_tbl_owned.clone();
                    el.child(v_sep())
                        .child(
                            Button::new("redis-new-key")
                                .ghost()
                                .icon(footer_icon(IconName::Plus, 0x059669, true))
                                .label("Nova Chave")
                                .tooltip("Abrir comando SET para criar chave Redis")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.new_sql_tab_with_content(
                                        "Redis: SET".to_string(),
                                        "SET \"minha_chave\" \"valor\"\n-- EXPIRE \"minha_chave\" 3600".to_string(),
                                        window,
                                        cx,
                                    );
                                })),
                        )
                        .when_some(key_del, |el, kname| {
                            el.child(
                                Button::new("redis-del-key")
                                    .ghost()
                                    .icon(footer_icon(IconName::Trash, 0xdc2626, true))
                                    .label("DEL")
                                    .tooltip("Excluir chave Redis selecionada")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.drop_table(&kname, cx);
                                    })),
                            )
                        })
                })
                .when(is_mongo_drv, |el| {
                    let coll_count = selected_tbl_owned.clone();
                    let coll_ins = selected_tbl_owned.clone();
                    el.child(v_sep())
                        .when_some(coll_count, |el, cname| {
                            el.child(
                                Button::new("mongo-count-docs")
                                    .ghost()
                                    .icon(footer_icon(IconName::Hash, 0x0284c7, true))
                                    .label("Contar Docs")
                                    .tooltip("Contar documentos na coleção selecionada")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        let q = format!("db.{cname}.countDocuments({{}})");
                                        this.new_sql_tab_with_content(
                                            format!("Mongo: {cname}"),
                                            q,
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                        })
                        .child(
                            Button::new("mongo-insert-doc")
                                .ghost()
                                .icon(footer_icon(IconName::Plus, 0x059669, true))
                                .label("Inserir Doc")
                                .tooltip("Abrir modelo insertOne para MongoDB")
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    let cname = coll_ins.as_deref().unwrap_or("colecao");
                                    let q = format!("db.{cname}.insertOne({{\"campo\": \"valor\"}})");
                                    this.new_sql_tab_with_content(
                                        format!("Mongo: {cname}"),
                                        q,
                                        window,
                                        cx,
                                    );
                                })),
                        )
                })
                .when_some(sel_summary_badge, |el, badge| {
                    el.child(v_sep()).child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(primary)
                            .child(badge),
                    )
                })
                .when_some(grid_order_by.cloned(), |el, (col, asc)| {
                    let badge = format!("{} {col}", if asc { "▲" } else { "▼" });
                    el.child(v_sep()).child(
                        Button::new("grid-sort-badge")
                            .ghost()
                            .label(badge)
                            .tooltip(ferrumdb_core::t(locale, "results.sort_cycle_tooltip"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.cycle_or_clear_grid_order_by(cx);
                            })),
                    )
                }),
        );

    let table_entity = result_table.clone();
    let mode_rail = div()
        .flex()
        .flex_col()
        .gap_1()
        .p_1()
        .bg(sidebar_bg)
        .border_r_1()
        .border_color(border_color)
        .child(
            Button::new("mode-grid")
                .ghost()
                .small()
                .icon(IconName::Table)
                .tooltip(ferrumdb_core::t(locale, "results.mode.grid"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.data_display_mode = DataDisplayMode::Grid;
                    cx.notify();
                })),
        )
        .child(
            Button::new("mode-record")
                .ghost()
                .small()
                .icon(IconName::List)
                .tooltip(ferrumdb_core::t(locale, "results.mode.record"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.data_display_mode = DataDisplayMode::Record;
                    cx.notify();
                })),
        )
        .child(
            Button::new("mode-text")
                .ghost()
                .small()
                .icon(IconName::FileText)
                .tooltip(ferrumdb_core::t(locale, "results.mode.text"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.data_display_mode = DataDisplayMode::Text;
                    cx.notify();
                })),
        )
        .child(
            Button::new("mode-analyze")
                .ghost()
                .small()
                .icon(IconName::Sparkles)
                .tooltip(ferrumdb_core::t(locale, "results.mode.analyze"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.data_display_mode = DataDisplayMode::Analyze;
                    cx.notify();
                })),
        );

    let data_surface = match data_display_mode {
        DataDisplayMode::Grid => {
            let zebra = table_entity.read(cx).delegate().zebra_stripes();
            div()
                .id("results-grid-surface")
                .flex_1()
                .min_w_0()
                .min_h_0()
                .overflow_hidden()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if this.result_table.read(cx).delegate().is_all_selected() {
                            this.result_table.update(cx, |tbl, cx| {
                                tbl.delegate_mut().set_all_selected(false);
                                cx.notify();
                            });
                        }
                    }),
                )
                .child(
                    DataTable::new(&table_entity)
                        .stripe(zebra)
                        .bordered(false)
                        .scrollbar_visible(true, true),
                )
                .into_any_element()
        }
        DataDisplayMode::Record => {
            let active_row = selected_cell
                .map(|(r, _)| r)
                .unwrap_or(record_view_row)
                .min(shown_rows.saturating_sub(1));
            let (record_cols, row_vals) = {
                let rs = result_table.read(cx).delegate().result();
                (rs.columns.clone(), rs.rows.get(active_row).cloned())
            };
            div()
                .flex()
                .flex_col()
                .flex_1()
                .overflow_hidden()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .bg(sidebar_bg)
                        .border_b_1()
                        .border_color(border_color)
                        .child(
                            Button::new("rec-prev")
                                .ghost()
                                .small()
                                .icon(IconName::ChevronLeft)
                                .disabled(active_row == 0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.record_view_row = active_row.saturating_sub(1);
                                    cx.notify();
                                })),
                        )
                        .child(div().text_xs().font_semibold().child(if shown_rows == 0 {
                            "Sem registros".to_string()
                        } else {
                            format!("Registro {} de {shown_rows}", active_row + 1)
                        }))
                        .child(
                            Button::new("rec-next")
                                .ghost()
                                .small()
                                .icon(IconName::ChevronRight)
                                .disabled(active_row + 1 >= shown_rows)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.record_view_row = active_row + 1;
                                    cx.notify();
                                })),
                        ),
                )
                .child(scroll_both(
                    "record-view-scroll",
                    aux_scroll_handle,
                    div().p_2().flex().flex_col().children(
                        record_cols.iter().enumerate().map(|(i, col)| {
                            let val_opt = row_vals.as_ref().and_then(|r| r.get(i));
                            let is_bool_col = col.data_type == ferrumdb_core::DataType::Boolean;
                            let is_null = val_opt.is_some_and(|v| v.is_null());
                            let value_el: AnyElement = match val_opt {
                                Some(ferrumdb_core::DbValue::Bool(b)) => {
                                    crate::result_table::render_bool_checkbox(
                                        Some(*b),
                                        border_color,
                                        bg,
                                        sidebar_bg,
                                        muted,
                                    )
                                }
                                Some(ferrumdb_core::DbValue::Null) if is_bool_col => {
                                    crate::result_table::render_bool_checkbox(
                                        None,
                                        border_color,
                                        bg,
                                        sidebar_bg,
                                        muted,
                                    )
                                }
                                _ => div()
                                    .font_family("monospace")
                                    .font_family(mono_font.clone())
                                    .when(is_null, |el| el.text_color(muted))
                                    .child(val_opt.map(|v| v.display_string()).unwrap_or_default())
                                    .into_any_element(),
                            };
                            div()
                                .flex()
                                .items_center()
                                .border_b_1()
                                .border_color(border_color)
                                .py_1()
                                .px_2()
                                .text_xs()
                                .whitespace_nowrap()
                                .child(
                                    div()
                                        .w(px(220.))
                                        .flex_shrink_0()
                                        .font_semibold()
                                        .truncate()
                                        .child(col.name.clone()),
                                )
                                .child(div().flex_1().child(value_el))
                        }),
                    ),
                ))
                .into_any_element()
        }
        DataDisplayMode::Text => {
            let ascii = {
                let rs = result_table.read(cx).delegate().result();
                ferrumdb_core::export_ascii_table(rs)
            };
            scroll_both(
                "text-view-scroll",
                aux_scroll_handle,
                div()
                    .p_2()
                    .font_family("monospace")
                    .font_family(mono_font.clone())
                    .text_xs()
                    .whitespace_nowrap()
                    .child(ascii),
            )
            .into_any_element()
        }
        DataDisplayMode::Analyze => {
            let (cols, g_idx, m_idx, groups, total_rows) = {
                let rs = result_table.read(cx).delegate().result();
                let cols = rs.columns.clone();
                let rows = &rs.rows;
                let g_idx = if cols.is_empty() {
                    0
                } else {
                    analyze_group_col.min(cols.len() - 1)
                };
                let m_idx = analyze_metric_col.filter(|&i| i < cols.len());
                let mut groups: std::collections::BTreeMap<String, (usize, usize, f64, f64, f64)> =
                    std::collections::BTreeMap::new();
                for row in rows {
                    let key = row
                        .get(g_idx)
                        .map(|v| v.display_string())
                        .unwrap_or_else(|| "NULL".to_string());
                    let entry =
                        groups
                            .entry(key)
                            .or_insert((0, 0, 0.0, f64::INFINITY, f64::NEG_INFINITY));
                    entry.0 += 1;
                    if let Some(mi) = m_idx
                        && let Some(val) = row.get(mi)
                    {
                        let num_opt = match val {
                            ferrumdb_core::DbValue::Int(i) => Some(*i as f64),
                            ferrumdb_core::DbValue::Float(f) => Some(*f),
                            ferrumdb_core::DbValue::Decimal(s) | ferrumdb_core::DbValue::Text(s) => {
                                s.trim().parse::<f64>().ok()
                            }
                            _ => None,
                        };
                        if let Some(n) = num_opt {
                            entry.1 += 1;
                            entry.2 += n;
                            if n < entry.3 {
                                entry.3 = n;
                            }
                            if n > entry.4 {
                                entry.4 = n;
                            }
                        }
                    }
                }
                (cols, g_idx, m_idx, groups, rows.len().max(1))
            };
            let mut ranked: Vec<(String, usize, usize, f64, f64, f64)> = groups
                .into_iter()
                .map(|(k, (c, nc, sum, min, max))| (k, c, nc, sum, min, max))
                .collect();
            ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let total_groups = ranked.len();
            let top_groups: Vec<_> = ranked.into_iter().take(40).collect();
            let max_count = top_groups.iter().map(|g| g.1).max().unwrap_or(1).max(1);

            div()
                .flex()
                .flex_col()
                .flex_1()
                .overflow_hidden()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .bg(sidebar_bg)
                        .border_b_1()
                        .border_color(border_color)
                        .child(div().text_xs().font_semibold().child("Agrupar por:"))
                        .children(cols.iter().enumerate().take(8).map(|(i, col)| {
                            let active = i == g_idx;
                            Button::new(("analyze-grp", i))
                                .ghost()
                                .small()
                                .selected(active)
                                .label(col.name.clone())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.analyze_group_col = i;
                                    cx.notify();
                                }))
                        }))
                        .child(div().text_xs().font_semibold().ml_2().child(
                            ferrumdb_core::t(locale, "results.metric_label"),
                        ))
                        .child(
                            Button::new("analyze-metric-count")
                                .ghost()
                                .small()
                                .selected(m_idx.is_none())
                                .label("Contagem")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.analyze_metric_col = None;
                                    cx.notify();
                                })),
                        )
                        .children(cols.iter().enumerate().take(8).map(|(i, col)| {
                            let active = m_idx == Some(i);
                            Button::new(("analyze-met", i))
                                .ghost()
                                .small()
                                .selected(active)
                                .label(col.name.clone())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.analyze_metric_col = Some(i);
                                    cx.notify();
                                }))
                        })),
                )
                .child(scroll_both(
                    "analyze-view-scroll",
                    aux_scroll_handle,
                    div()
                        .p_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .pb_1()
                                .child(format!(
                                    "{} linha(s) • {} grupo(s) distinto(s)",
                                    shown_rows,
                                    total_groups
                                )),
                        )
                        .children(top_groups.into_iter().enumerate().map(
                            |(idx, (key, count, num_count, sum, min, max))| {
                                let ratio = (count as f32) / (max_count as f32);
                                let bar_w = px((ratio * 180.0).max(6.0));
                                let pct = (count as f64) * 100.0 / (total_rows as f64);
                                let stats_text = if m_idx.is_some() && num_count > 0 {
                                    let avg = sum / (num_count as f64);
                                    format!(
                                        "{count} ({pct:.1}%) • SUM={sum:.2} • AVG={avg:.2} • MIN={min:.2} • MAX={max:.2}"
                                    )
                                } else {
                                    format!("{count} ({pct:.1}%)")
                                };
                                let key_filter = key.clone();
                                div()
                                    .id(("analyze-row", idx))
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .px_2()
                                    .py_1()
                                    .rounded_sm()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(hover_bg))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        let val = key_filter.clone();
                                        this.result_filter.update(cx, |inp, cx| {
                                            inp.set_value(val, window, cx);
                                        });
                                        this.data_display_mode = DataDisplayMode::Grid;
                                        cx.notify();
                                    }))
                                    .text_xs()
                                    .child(
                                        div()
                                            .w_48()
                                            .font_family(mono_font.clone())
                                            .truncate()
                                            .child(key),
                                    )
                                    .child(div().h_3().w(bar_w).rounded_sm().bg(primary))
                                    .child(div().text_color(muted).child(stats_text))
                            },
                        )),
                ))
                .into_any_element()
        }
    };

    let multi_result_bar = if query_result_sets.len() > 1 {
        Some(
            div()
                .flex()
                .items_center()
                .gap_1()
                .px_2()
                .py_0p5()
                .bg(sidebar_bg)
                .border_b_1()
                .border_color(border_color)
                .children(
                    query_result_sets
                        .iter()
                        .enumerate()
                        .map(|(idx, (title, rs))| {
                            let active = idx == active_result_tab;
                            div()
                                .id(("result-set-tab", idx))
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .text_xs()
                                .cursor_pointer()
                                .border_1()
                                .border_color(if active { ring_color } else { border_color })
                                .bg(if active { bg } else { sidebar_bg })
                                .when(active, |el| el.font_semibold())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.select_result_tab(idx, cx);
                                }))
                                .child(format!("{title} ({})", rs.row_count()))
                        }),
                ),
        )
    } else {
        None
    };

    let value_panel = if value_panel_open {
        let cell_info = selected_cell.and_then(|(row_ix, col_ix)| {
            let rs = result_table.read(cx).delegate().result();
            let _col = rs.columns.get(col_ix)?;
            let val = rs.rows.get(row_ix)?.get(col_ix)?;
            let raw = val.display_string();
            let is_json = matches!(val, ferrumdb_core::DbValue::Json(_))
                || (raw.trim_start().starts_with('{') || raw.trim_start().starts_with('['));
            let eff_fmt = if value_panel_format == "Auto" {
                if is_json { "JSON" } else { "Text" }
            } else {
                value_panel_format
            };
            let formatted = match eff_fmt {
                "JSON" => serde_json::from_str::<serde_json::Value>(raw.trim())
                    .ok()
                    .and_then(|v| serde_json::to_string_pretty(&v).ok())
                    .unwrap_or_else(|| raw.clone()),
                "Binary" => raw
                    .as_bytes()
                    .iter()
                    .map(|b| format!("{b:02X}"))
                    .collect::<Vec<_>>()
                    .join(" "),
                _ => raw,
            };
            Some((formatted, val.is_null(), eff_fmt))
        });
        let format_label = match &cell_info {
            Some((_, true, _)) if value_panel_format == "Auto" => "NULL",
            Some((_, _, fmt)) => fmt,
            None => value_panel_format,
        };
        let val_fmt_app = cx.entity().clone();
        let cur_fmt = value_panel_format.to_string();
        Some(
            div()
                .size_full()
                .flex()
                .flex_col()
                .bg(bg)
                .border_l_1()
                .border_color(border_color)
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .bg(sidebar_bg)
                        .border_b_1()
                        .border_color(border_color)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    gpui_kit::component::Icon::new(IconName::FileText)
                                        .size_3p5()
                                        .text_color(rgb(0x0284c7)),
                                )
                                .child(div().text_xs().font_semibold().child(ferrumdb_core::t(locale, "results.value.title"))),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_0p5()
                                .when(cell_info.is_some(), |el| {
                                    el.child(
                                        Button::new("value-panel-expand-btn")
                                            .ghost()
                                            .small()
                                            .icon(IconName::Maximize2)
                                            .tooltip(ferrumdb_core::t(locale, "results.value.expand_tip"))
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.open_selected_value_modal(window, cx);
                                            })),
                                    )
                                })
                                .child(
                                    Button::new("value-panel-close-btn")
                                        .ghost()
                                        .small()
                                        .icon(IconName::X)
                                        .tooltip(ferrumdb_core::t(locale, "results.value.close_tip"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.value_panel_open = false;
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .bg(sidebar_bg)
                        .border_b_1()
                        .border_color(border_color)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    Button::new("val-format-menu")
                                        .ghost()
                                        .small()
                                        .icon(IconName::FileText)
                                        .label(format!("{format_label} ▾"))
                                        .tooltip(ferrumdb_core::t(locale, "results.display_fmt_tooltip"))
                                        .dropdown_menu(move |menu, _, cx| {
                                            let l = crate::app::current_locale(cx);
                                            let mut m = menu;
                                            for fmt in
                                                ["Auto", "Binary", "HTML", "JSON", "Text", "XML"]
                                            {
                                                let app_ref = val_fmt_app.clone();
                                                m = m.item(
                                                    PopupMenuItem::new(fmt)
                                                        .checked(cur_fmt == fmt)
                                                        .on_click(move |_, _, cx| {
                                                            app_ref.update(cx, |app, cx| {
                                                                app.value_panel_format = fmt;
                                                                cx.notify();
                                                            });
                                                        }),
                                                );
                                            }
                                            let app_wrap = val_fmt_app.clone();
                                            m.separator().item(
                                                PopupMenuItem::new(ferrumdb_core::t(l, "results.word_wrap"))
                                                    .checked(value_panel_wrap)
                                                    .on_click(move |_, _, cx| {
                                                        app_wrap.update(cx, |app, cx| {
                                                            app.value_panel_wrap =
                                                                !app.value_panel_wrap;
                                                            cx.notify();
                                                        });
                                                    }),
                                            )
                                        }),
                                )
                                .when(cell_info.is_some(), |el| {
                                    el.child(
                                        Button::new("val-panel-save")
                                            .ghost()
                                            .small()
                                            .icon(IconName::Save)
                                            .label(ferrumdb_core::t(locale, "common.save"))
                                            .tooltip(ferrumdb_core::t(locale, "results.apply_cell_tooltip"))
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.save_value_panel(window, cx);
                                            })),
                                    )
                                }),
                        ),
                )
                .child(match cell_info {
                    Some((_, _, _)) => div()
                        .flex_1()
                        .size_full()
                        .overflow_hidden()
                        .p_1()
                        .child(
                            div()
                                .size_full()
                                .child(Editor::new(value_panel_editor).h(relative(1.))),
                        )
                        .into_any_element(),
                    None => div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_center()
                        .p_3()
                        .text_xs()
                        .text_color(muted)
                        .child(ferrumdb_core::t(locale, "results.value.empty"))
                        .into_any_element(),
                }),
        )
    } else {
        None
    };

    let right_panel_rail = div()
        .flex()
        .flex_col()
        .items_center()
        .gap_1()
        .p_1()
        .bg(sidebar_bg)
        .border_l_1()
        .border_color(border_color)
        .child(
            Button::new("toggle-value-panel")
                .ghost()
                .small()
                .selected(value_panel_open)
                .icon(IconName::FileText)
                .tooltip("Valor")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.value_panel_open = !this.value_panel_open;
                    cx.notify();
                })),
        );

    let output_lines: Vec<String> = sql_output_log.to_vec();
    let body = match bottom_view {
        BottomViewMode::Data => div()
            .flex()
            .flex_col()
            .flex_1()
            .overflow_hidden()
            .when_some(multi_result_bar, |el, bar| el.child(bar))
            .child(search_bar)
            .when_some(filter_history_list, |el, list| el.child(list))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .overflow_hidden()
                    .child(mode_rail)
                    .child(match value_panel {
                        Some(panel) => {
                            let app_for_resize = cx.entity().downgrade();
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .child(
                                    h_resizable("data-value-split")
                                        .with_state(value_panel_split_state)
                                        .on_resize(move |state, _window, cx| {
                                            if let Some(&width_px) = state.read(cx).sizes().get(1) {
                                                let width: f32 = width_px.into();
                                                let _ = app_for_resize.update(cx, |this, cx| {
                                                    this.value_panel_width =
                                                        width.clamp(220.0, 900.0);
                                                    this.persist_workspace(cx);
                                                });
                                            }
                                        })
                                        .child(resizable_panel().child(data_surface))
                                        .child(
                                            resizable_panel()
                                                .size(px(value_panel_width))
                                                .size_range(px(220.)..px(900.))
                                                .flex_none()
                                                .child(panel),
                                        ),
                                )
                                .into_any_element()
                        }
                        None => data_surface,
                    })
                    .child(right_panel_rail),
            )
            .child(data_toolbar)
            .into_any_element(),
        BottomViewMode::Output => scroll_both(
            "sql-output-scroll",
            aux_scroll_handle,
            div()
                .p_2()
                .font_family("monospace")
                .text_xs()
                .flex()
                .flex_col()
                .gap_1()
                .when(output_lines.is_empty(), |el| {
                    el.child(
                        div()
                            .text_color(muted)
                            .child(ferrumdb_core::t(locale, "results.output.empty")),
                    )
                })
                .children(output_lines.into_iter().map(|line| {
                    let is_err = line.starts_with("[ERRO]") || line.starts_with("[BLOQUEADO]");
                    div()
                        .whitespace_nowrap()
                        .when(is_err, |el| el.text_color(rgb(0xdc2626)))
                        .child(line)
                })),
        )
        .into_any_element(),
        BottomViewMode::ErrorLog => {
            let log_lines = error_log_lines.to_vec();
            div()
                .flex()
                .flex_col()
                .size_full()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_3()
                        .py_1p5()
                        .border_b_1()
                        .border_color(border_color)
                        .child(div().text_xs().font_semibold().child(ferrumdb_core::t(locale, "results.error_log.title")))
                        .child(
                            Button::new("refresh-error-log")
                                .ghost()
                                .xsmall()
                                .icon(IconName::RefreshCw)
                                .label(ferrumdb_core::t(locale, "common.refresh"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.refresh_error_log_lines();
                                    cx.notify();
                                })),
                        ),
                )
                .child(scroll_both(
                    "error-log-scroll",
                    aux_scroll_handle,
                    div()
                        .p_2()
                        .font_family("monospace")
                        .text_xs()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .when(log_lines.is_empty(), |el| {
                            el.child(
                                div()
                                    .text_color(muted)
                                    .child(ferrumdb_core::t(locale, "results.error_log.empty")),
                            )
                        })
                        .children(log_lines.into_iter().map(|line| {
                            let is_err = line.starts_with("[SQL]")
                                || line.starts_with("[TAREFA]")
                                || line.trim_start().starts_with('✗');
                            div()
                                .whitespace_nowrap()
                                .when(is_err, |el| el.text_color(rgb(0xdc2626)))
                                .child(line)
                        })),
                ))
                .into_any_element()
        }
        BottomViewMode::ExecutionLog => crate::history_panel::render_history_panel(
            history,
            history_filter,
            history_filter_text,
            history_status_filter,
            history_slow_only,
            cx,
        )
        .into_any_element(),
        BottomViewMode::Explain => {
            let max_cost = explain_nodes
                .iter()
                .map(ferrumdb_core::ExplainPlanNode::max_cost)
                .fold(0.0_f64, f64::max)
                .max(1.0);
            let total_nodes: usize = explain_nodes
                .iter()
                .map(ferrumdb_core::ExplainPlanNode::count_nodes)
                .sum();
            let total_bottlenecks: usize = explain_nodes
                .iter()
                .map(ferrumdb_core::ExplainPlanNode::count_bottlenecks)
                .sum();
            let tree_items: Vec<_> = explain_nodes
                .iter()
                .enumerate()
                .map(|(ni, node)| {
                    render_explain_tree_node(
                        node,
                        0,
                        ni,
                        max_cost,
                        (border_color, sidebar_bg, fg, muted),
                    )
                })
                .collect();
            div()
                .flex()
                .flex_col()
                .size_full()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_3()
                        .py_1p5()
                        .border_b_1()
                        .border_color(border_color)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .child(format!("Explain Plan — {total_nodes} nó(s)")),
                                )
                                .when(total_bottlenecks > 0, |el| {
                                    el.child(
                                        div()
                                            .px_2()
                                            .py_0p5()
                                            .rounded_sm()
                                            .bg(rgba(0xef444422))
                                            .text_color(rgb(0xdc2626))
                                            .text_xs()
                                            .font_semibold()
                                            .child(format!("{total_bottlenecks} gargalo(s)")),
                                    )
                                }),
                        )
                        .child(
                            Button::new("explain-show-table")
                                .xsmall()
                                .ghost()
                                .icon(IconName::Table)
                                .label("Ver Tabela")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.bottom_view = BottomViewMode::Data;
                                    cx.notify();
                                })),
                        ),
                )
                .child(scroll_both(
                    "explain-plan-tree-scroll",
                    aux_scroll_handle,
                    div()
                        .p_3()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .when(tree_items.is_empty(), |el| {
                            el.child(
                                div()
                                    .text_sm()
                                    .text_color(muted)
                                    .child("Execute Explain Plan (Ctrl+Shift+E) em uma consulta SELECT para visualizar a árvore."),
                            )
                        })
                        .children(tree_items),
                ))
                .into_any_element()
        }
        BottomViewMode::SearchResults => {
            let query_owned = data_search_query.to_string();
            let hits = data_search_hits.to_vec();
            let hits_count = hits.len();
            div()
                .flex()
                .flex_col()
                .size_full()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_3()
                        .py_1p5()
                        .border_b_1()
                        .border_color(border_color)
                        .child(div().text_xs().font_semibold().child(format!(
                            "Resultados da pesquisa por \"{query_owned}\" — {hits_count} tabela(s) ({data_search_scanned} verificadas)"
                        ))),
                )
                .child(scroll_both(
                    "data-search-results-scroll",
                    aux_scroll_handle,
                    div()
                        .p_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .when(hits.is_empty(), |el| {
                            el.child(
                                div()
                                    .p_2()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(ferrumdb_core::t(locale, "results.no_matches")),
                            )
                        })
                        .children(hits.into_iter().enumerate().map(|(idx, hit)| {
                            let tbl = hit.table_name.clone();
                            let where_expr = hit.where_clause.clone();
                            div()
                                .id(("data-search-hit", idx))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .px_3()
                                .py_1p5()
                                .rounded_sm()
                                .border_1()
                                .border_color(border_color.opacity(0.5))
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover_bg))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_search_hit_table(
                                        tbl.clone(),
                                        where_expr.clone(),
                                        window,
                                        cx,
                                    );
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(gpui_kit::component::Icon::new(IconName::Table).size_3p5())
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .child(hit.table_name),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(muted)
                                                .child(hit.preview),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(muted)
                                        .child(format!("{} linha(s)", hit.match_count)),
                                )
                        })),
                ))
                .into_any_element()
        }
        BottomViewMode::TxLog => {
            let tx_lines = tx_log.to_vec();
            div()
                .flex()
                .flex_col()
                .size_full()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_3()
                        .py_1p5()
                        .border_b_1()
                        .border_color(border_color)
                        .child(div().text_xs().font_semibold().child(ferrumdb_core::tf(
                            locale,
                            "results.tx_log_header",
                            &[("count", &tx_pending_count.to_string())],
                        )))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    Button::new("txlog-commit")
                                        .outline()
                                        .xsmall()
                                        .label("Commit")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.commit_transaction(cx);
                                        })),
                                )
                                .child(
                                    Button::new("txlog-rollback")
                                        .outline()
                                        .xsmall()
                                        .label("Rollback")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.rollback_transaction(cx);
                                        })),
                                )
                                .child(
                                    Button::new("txlog-clear")
                                        .ghost()
                                        .xsmall()
                                        .label(ferrumdb_core::t(locale, "common.clear"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.tx_log.clear();
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
                .child(scroll_both(
                    "tx-log-scroll",
                    aux_scroll_handle,
                    div()
                        .p_2()
                        .font_family("monospace")
                        .text_xs()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .when(tx_lines.is_empty(), |el| {
                            el.child(
                                div()
                                    .text_color(muted)
                                    .child(ferrumdb_core::t(locale, "results.tx_log.empty")),
                            )
                        })
                        .children(tx_lines.into_iter().map(|line| {
                            let color = if line.contains("ERRO") {
                                Some(rgb(0xdc2626))
                            } else if line.contains("PENDENTE") {
                                Some(rgb(0xd97706))
                            } else if line.contains("COMMIT") {
                                Some(rgb(0x16a34a))
                            } else {
                                None
                            };
                            div()
                                .whitespace_nowrap()
                                .when_some(color, |el, c| el.text_color(c))
                                .child(line)
                        })),
                ))
                .into_any_element()
        }
        BottomViewMode::Stats => {
            let rows: Vec<(&'static str, String)> = match sql_stats {
                Some(st) => vec![
                    (ferrumdb_core::t(locale, "conn.title_short"), st.conn_name.clone()),
                    (ferrumdb_core::t(locale, "results.stats.status"), st.status.clone()),
                    (ferrumdb_core::t(locale, "results.stats.result_sets"), st.result_sets.to_string()),
                    (ferrumdb_core::t(locale, "results.stats.rows_returned"), st.rows_returned.to_string()),
                    (ferrumdb_core::t(locale, "results.stats.rows_affected"), st.rows_affected.to_string()),
                    (ferrumdb_core::t(locale, "results.stats.total_time"), format!("{} ms", st.elapsed_ms)),
                ],
                None => Vec::new(),
            };
            scroll_both(
                "sql-stats-scroll",
                aux_scroll_handle,
                div()
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .when(rows.is_empty(), |el| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(ferrumdb_core::t(locale, "results.stats.empty")),
                        )
                    })
                    .children(rows.into_iter().map(|(k, v)| {
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .py_1()
                            .border_b_1()
                            .border_color(border_color)
                            .text_xs()
                            .child(div().w(px(160.)).font_semibold().text_color(muted).child(k))
                            .child(div().flex_1().child(v))
                    })),
            )
            .into_any_element()
        }
        BottomViewMode::Structure => div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .when_some(structure_view, |el, view| el.child(view))
            .into_any_element(),
        BottomViewMode::Erd => div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .child(render_erd_panel(
                erd_nodes,
                erd_focus_table,
                selected_table_name,
                erd_zoom_pct,
                erd_positions,
                erd_selected_col,
                erd_fk_source,
                erd_prefs,
                erd_scroll_handle,
                cx,
            ))
            .into_any_element(),
        BottomViewMode::Dashboard => div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .child(render_dashboard_panel(
                dashboard_metrics,
                dashboard_widget_results,
                dashboard_refresh_secs,
                dashboard_widget_title_input,
                dashboard_widget_sql_input,
                aux_scroll_handle,
                cx,
            ))
            .into_any_element(),
        BottomViewMode::Compare => div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .child(render_compare_panel(
                compare_baseline_label,
                compare_target_label,
                compare_diffs,
                compare_steps,
                data_diff_report,
                data_diff_sync_sql,
                selected_table_name,
                compare_other_connections,
                active_schema,
                schemas,
                aux_scroll_handle,
                cx,
            ))
            .into_any_element(),
        BottomViewMode::Sessions => {
            let cols: Vec<String> = active_sessions
                .columns
                .iter()
                .map(|c| c.name.clone())
                .collect();
            let rows = active_sessions.rows.clone();
            let can_admin = supports_sessions && !is_read_only;
            let selected_details: Option<Vec<(String, String)>> = selected_session_row
                .and_then(|idx| rows.get(idx))
                .map(|row| {
                    cols.iter()
                        .enumerate()
                        .map(|(i, col)| {
                            let val = row.get(i).map(|v| v.display_string()).unwrap_or_default();
                            (col.clone(), val)
                        })
                        .collect()
                });
            div()
                .flex()
                .flex_col()
                .flex_1()
                .overflow_hidden()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_2()
                        .py_1()
                        .bg(sidebar_bg)
                        .border_b_1()
                        .border_color(border_color)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .child(if sessions_show_locks {
                                            ferrumdb_core::tf(
                                                locale,
                                                "results.sessions.locks_count",
                                                &[("count", &rows.len().to_string())],
                                            )
                                        } else {
                                            ferrumdb_core::tf(
                                                locale,
                                                "results.sessions.active_count",
                                                &[("count", &rows.len().to_string())],
                                            )
                                        }),
                                )
                                .child(
                                    Button::new("sessions-tab-active")
                                        .ghost()
                                        .small()
                                        .label(ferrumdb_core::t(locale, "sessions.title"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.set_sessions_mode(false, cx);
                                        })),
                                )
                                .child(
                                    Button::new("sessions-tab-locks")
                                        .ghost()
                                        .small()
                                        .label("Locks")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.set_sessions_mode(true, cx);
                                        })),
                                )
                                .when(!can_admin, |el| {
                                    el.child(
                                        div()
                                            .text_xs()
                                            .text_color(muted)
                                            .child(if !supports_sessions {
                                                ferrumdb_core::t(locale, "results.sessions.no_admin")
                                            } else {
                                                ferrumdb_core::t(locale, "results.sessions.read_only_hint")
                                            }),
                                    )
                                }),
                        )
                        .child(
                            Button::new("refresh-sessions")
                                .ghost()
                                .small()
                                .icon(IconName::RefreshCw)
                                .label(ferrumdb_core::t(locale, "common.refresh"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.refresh_sessions(cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .bg(sidebar_bg)
                        .border_b_1()
                        .border_color(border_color)
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .child(
                            div()
                                .font_semibold()
                                .child(ferrumdb_core::tf(
                                    locale,
                                    "results.sessions.ssh_tunnels",
                                    &[("count", &active_ssh_tunnels.len().to_string())],
                                )),
                        )
                        .when(active_ssh_tunnels.is_empty(), |el| {
                            el.child(div().text_color(muted).child(ferrumdb_core::t(locale, "results.ssh.empty")))
                        })
                        .children(active_ssh_tunnels.iter().map(|(cname, target)| {
                            div()
                                .px_1p5()
                                .py_0p5()
                                .rounded_sm()
                                .border_1()
                                .border_color(border_color)
                                .font_family(mono_font.clone())
                                .child(format!("{cname} ({target})"))
                        })),
                )
                .child(scroll_both(
                    "sessions-scroll",
                    aux_scroll_handle,
                    div()
                        .p_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .when(rows.is_empty(), |el| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(ferrumdb_core::t(locale, "results.sessions.empty")),
                            )
                        })
                        .when(!cols.is_empty(), |el| {
                            el.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .px_2()
                                    .py_1()
                                    .border_b_1()
                                    .border_color(border_color)
                                    .text_xs()
                                    .font_semibold()
                                    .children(cols.iter().take(6).map(|c| {
                                        div().flex_1().truncate().child(c.clone())
                                    }))
                                    .child(div().w(px(140.)).child(
                                        ferrumdb_core::t(locale, "results.sessions.actions_col"),
                                    )),
                            )
                        })
                        .children(rows.into_iter().enumerate().map(|(r_idx, row)| {
                            let pid = row
                                .first()
                                .map(|v| v.display_string())
                                .unwrap_or_default();
                            let pid_valid = pid.trim().parse::<i64>().is_ok();
                            let pid_cancel = pid.clone();
                            let pid_kill = pid.clone();
                            let is_selected = selected_session_row == Some(r_idx);
                            div()
                                .id(("session-row", r_idx))
                                .flex()
                                .items_center()
                                .gap_2()
                                .px_2()
                                .py_1()
                                .border_b_1()
                                .border_color(border_color)
                                .when(is_selected, |el| el.bg(hover_bg))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.select_session_row(r_idx, cx);
                                }))
                                .text_xs()
                                .children(row.into_iter().take(6).map(|v| {
                                    div()
                                        .flex_1()
                                        .font_family(mono_font.clone())
                                        .truncate()
                                        .child(v.display_string())
                                }))
                                .child(
                                    div()
                                        .w(px(140.))
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            Button::new(("cancel-session", r_idx))
                                                .ghost()
                                                .small()
                                                .label(ferrumdb_core::t(locale, "common.cancel"))
                                                .tooltip(ferrumdb_core::t(locale, "results.sessions.cancel_tooltip"))
                                                .disabled(!can_admin || !pid_valid)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.cancel_db_session(pid_cancel.clone(), cx);
                                                })),
                                        )
                                        .child(
                                            Button::new(("kill-session", r_idx))
                                                .ghost()
                                                .small()
                                                .icon(IconName::X)
                                                .label(ferrumdb_core::t(locale, "results.sessions.kill_label"))
                                                .tooltip(ferrumdb_core::t(locale, "results.sessions.kill_tooltip"))
                                                .disabled(!can_admin || !pid_valid)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.terminate_db_session(pid_kill.clone(), cx);
                                                })),
                                        ),
                                )
                        })),
                ))
                .when_some(selected_details, |el, details| {
                    el.child(
                        div()
                            .px_3()
                            .py_2()
                            .bg(sidebar_bg)
                            .border_t_1()
                            .border_color(border_color)
                            .flex()
                            .flex_wrap()
                            .gap_3()
                            .text_xs()
                            .children(details.into_iter().map(|(k, v)| {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(div().font_semibold().child(format!("{k}:")))
                                    .child(div().font_family(mono_font.clone()).child(v))
                            })),
                    )
                })
                .into_any_element()
        }
        BottomViewMode::Tasks => crate::tasks_panel::render_tasks_panel(
            saved_tasks,
            task_logs,
            selected_task_id,
            task_running,
            task_progress_label,
            task_name_input,
            aux_scroll_handle,
            cx,
        )
        .into_any_element(),
    };

    div()
        .flex()
        .flex_col()
        .size_full()
        .when(show_mode_tabs, |el| {
            el.child(
                div()
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(border_color)
                    .bg(sidebar_bg)
                    .child(div().flex().items_center().children(mode_tabs)),
            )
        })
        .child(body)
}

pub(crate) fn add_export_menu_items(menu: PopupMenu, app_entity: Entity<FerrumDbApp>) -> PopupMenu {
    let e0 = app_entity.clone();
    let e1 = app_entity.clone();
    let e2 = app_entity.clone();
    let e3 = app_entity.clone();
    let e4 = app_entity.clone();
    let e5 = app_entity.clone();
    let e6 = app_entity.clone();
    let e7 = app_entity.clone();
    let e8 = app_entity;
    menu.item(
        PopupMenuItem::new("Exportar para arquivo (Configurar)...")
            .icon(IconName::Download)
            .on_click(move |_, _, cx| {
                e0.update(cx, |app, cx| {
                    app.open_export_modal(ferrumdb_core::ExportFormat::Csv, cx);
                });
            }),
    )
    .separator()
    .item(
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
                e4.update(cx, |app, cx| app.export_current_ascii_table(cx));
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
        PopupMenuItem::new("Exportar CSV...")
            .icon(IconName::Download)
            .on_click(move |_, _, cx| {
                e6.update(cx, |app, cx| app.save_current_csv(cx));
            }),
    )
    .item(
        PopupMenuItem::new("Exportar JSON...")
            .icon(IconName::Save)
            .on_click(move |_, _, cx| {
                e7.update(cx, |app, cx| app.save_current_json(cx));
            }),
    )
    .item(
        PopupMenuItem::new("Exportar Markdown...")
            .icon(IconName::Download)
            .on_click(move |_, _, cx| {
                e8.update(cx, |app, cx| app.save_current_markdown(cx));
            }),
    )
}

pub(crate) fn add_grid_row_menu_items(
    menu: PopupMenu,
    app_entity: Entity<FerrumDbApp>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let e_copy_cell = app_entity.clone();
    let e_copy_adv = app_entity.clone();
    let e_flt = app_entity.clone();
    let e_sort = app_entity.clone();
    let e_nav = app_entity.clone();
    let e_edit = app_entity.clone();
    let e_panels = app_entity.clone();
    let e_view = app_entity.clone();
    let e_open_with = app_entity.clone();
    let e_export = app_entity.clone();
    let e_refresh = app_entity.clone();

    let is_nosql_menu = app_entity
        .read(cx)
        .active_connection()
        .is_some_and(|c| c.driver.is_nosql());
    let l = crate::app::current_locale(cx);
    menu.item(
        PopupMenuItem::new(ferrumdb_core::t(l, "results.ctx.copy_cell"))
            .icon(IconName::Copy)
            .on_click(move |_, _, cx| {
                e_copy_cell.update(cx, |app, cx| app.copy_selected_grid_cell(cx));
            }),
    )
    .submenu(ferrumdb_core::t(l, "results.ctx.copy_advanced"), window, cx, move |sub, _, cx| {
        let sl = crate::app::current_locale(cx);
        let e_row = e_copy_adv.clone();
        let e_sel = e_copy_adv.clone();
        let e1 = e_copy_adv.clone();
        let e2 = e_copy_adv.clone();
        let e3 = e_copy_adv.clone();
        let e4 = e_copy_adv.clone();
        let e5 = e_copy_adv.clone();
        let e6 = e_copy_adv.clone();
        let e7 = e_copy_adv.clone();
        let e8 = e_copy_adv.clone();
        sub.item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "grid.copy_row"))
                .icon(IconName::Copy)
                .on_click(move |_, _, cx| {
                    e_row.update(cx, |app, cx| app.copy_selected_grid_row(cx));
                }),
        )
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "grid.select_all"))
                .icon(IconName::Check)
                .on_click(move |_, _, cx| {
                    e_sel.update(cx, |app, cx| app.toggle_select_all_grid(cx));
                }),
        )
        .separator()
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "grid.copy_csv_shortcut"))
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
                    e4.update(cx, |app, cx| app.export_current_ascii_table(cx));
                }),
        )
        .when(!is_nosql_menu, |sub| {
            sub.item(
                PopupMenuItem::new("Copiar como SQL INSERTs")
                    .icon(IconName::Code)
                    .on_click(move |_, _, cx| {
                        e5.update(cx, |app, cx| app.export_current_sql(cx));
                    }),
            )
        })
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
    })
    .separator()
    .submenu("Filtrar", window, cx, move |sub, _, _| {
        let e1 = e_flt.clone();
        let e2 = e_flt.clone();
        let e3 = e_flt.clone();
        let e4 = e_flt.clone();
        let e5 = e_flt.clone();
        sub.item(
            PopupMenuItem::new("= este Valor")
                .icon(IconName::ListFilter)
                .on_click(move |_, window, cx| {
                    e1.update(cx, |app, cx| app.filter_by_selected_grid_cell(window, cx));
                }),
        )
        .item(
            PopupMenuItem::new("<> este Valor")
                .icon(IconName::ListFilter)
                .on_click(move |_, window, cx| {
                    e2.update(cx, |app, cx| {
                        app.filter_selected_grid_cell_not_eq(window, cx);
                    });
                }),
        )
        .item(
            PopupMenuItem::new("IS NULL")
                .icon(IconName::ListFilter)
                .on_click(move |_, window, cx| {
                    e3.update(cx, |app, cx| {
                        app.filter_selected_grid_col_null(true, window, cx);
                    });
                }),
        )
        .item(
            PopupMenuItem::new("IS NOT NULL")
                .icon(IconName::ListFilter)
                .on_click(move |_, window, cx| {
                    e4.update(cx, |app, cx| {
                        app.filter_selected_grid_col_null(false, window, cx);
                    });
                }),
        )
        .separator()
        .item(
            PopupMenuItem::new("Limpar Filtro")
                .icon(IconName::X)
                .on_click(move |_, window, cx| {
                    e5.update(cx, |app, cx| app.clear_grid_filter(window, cx));
                }),
        )
    })
    .submenu("Ordenar", window, cx, move |sub, _, _| {
        let e1 = e_sort.clone();
        let e2 = e_sort.clone();
        let e3 = e_sort.clone();
        sub.item(
            PopupMenuItem::new("Ordenar Crescente (ASC)")
                .icon(IconName::ArrowUp)
                .on_click(move |_, _, cx| {
                    e1.update(cx, |app, cx| app.sort_selected_grid_col(Some(true), cx));
                }),
        )
        .item(
            PopupMenuItem::new("Ordenar Decrescente (DESC)")
                .icon(IconName::ArrowDown)
                .on_click(move |_, _, cx| {
                    e2.update(cx, |app, cx| app.sort_selected_grid_col(Some(false), cx));
                }),
        )
        .item(
            PopupMenuItem::new(ferrumdb_core::t(l, "grid.sort_clear"))
                .icon(IconName::X)
                .on_click(move |_, _, cx| {
                    e3.update(cx, |app, cx| app.sort_selected_grid_col(None, cx));
                }),
        )
    })
    .submenu(ferrumdb_core::t(l, "grid.navigate"), window, cx, move |sub, _, cx| {
        let sl = crate::app::current_locale(cx);
        let e1 = e_nav.clone();
        let e2 = e_nav.clone();
        let e3 = e_nav.clone();
        let e4 = e_nav.clone();
        let e5 = e_nav.clone();
        let e6 = e_nav.clone();
        let e7 = e_nav.clone();
        let e8 = e_nav.clone();
        let e9 = e_nav.clone();
        sub.item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "menu.nav.first_row"))
                .icon(IconName::ChevronsLeft)
                .on_click(move |_, _, cx| {
                    e1.update(cx, |app, cx| app.grid_row_first(cx));
                }),
        )
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "menu.nav.prev_row"))
                .icon(IconName::ChevronLeft)
                .on_click(move |_, _, cx| {
                    e2.update(cx, |app, cx| app.grid_row_step(-1, cx));
                }),
        )
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "menu.nav.next_row"))
                .icon(IconName::ChevronRight)
                .on_click(move |_, _, cx| {
                    e3.update(cx, |app, cx| app.grid_row_step(1, cx));
                }),
        )
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "menu.nav.last_row"))
                .icon(IconName::ChevronsRight)
                .on_click(move |_, _, cx| {
                    e4.update(cx, |app, cx| app.grid_row_last(cx));
                }),
        )
        .separator()
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "menu.nav.fetch_all")).on_click(move |_, window, cx| {
                e5.update(cx, |app, cx| app.grid_fetch_all(window, cx));
            }),
        )
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "results.ctx.goto_row")).on_click(move |_, window, cx| {
                e6.update(cx, |app, cx| app.open_goto_grid_modal(false, window, cx));
            }),
        )
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "results.ctx.goto_col")).on_click(move |_, window, cx| {
                e7.update(cx, |app, cx| app.open_goto_grid_modal(true, window, cx));
            }),
        )
        .separator()
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "results.ctx.goto_fk"))
                .icon(IconName::ExternalLink)
                .on_click(move |_, window, cx| {
                    e8.update(cx, |app, cx| app.navigate_to_fk_referenced_record(window, cx));
                }),
        )
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "results.ctx.group_count"))
                .icon(IconName::Hash)
                .on_click(move |_, window, cx| {
                    e9.update(cx, |app, cx| app.group_by_selected_grid_column(window, cx));
                }),
        )
    })
    .when(!is_nosql_menu, |m| {
        m.separator()
            .submenu(ferrumdb_core::t(l, "grid.edit_menu"), window, cx, move |sub, _, cx| {
        let sl = crate::app::current_locale(cx);
        let e1 = e_edit.clone();
        let e2 = e_edit.clone();
        let e3 = e_edit.clone();
        let e4 = e_edit.clone();
        let e5 = e_edit.clone();
        let e6 = e_edit.clone();
        let e7 = e_edit.clone();
        let e8 = e_edit.clone();
        let e9 = e_edit.clone();
        let e10 = e_edit.clone();
        let e11 = e_edit.clone();
        sub.item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "grid.edit_value"))
                .icon(IconName::Pencil)
                .on_click(move |_, window, cx| {
                    e1.update(cx, |app, cx| app.start_inline_cell_edit(window, cx));
                }),
        )
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "grid.set_cell_null"))
                .icon(IconName::X)
                .on_click(move |_, _, cx| {
                    e2.update(cx, |app, cx| app.set_selected_cell_null(cx));
                }),
        )
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "results.ctx.set_default")).on_click(move |_, _, cx| {
                e3.update(cx, |app, cx| app.set_selected_cell_default(cx));
            }),
        )
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "results.ctx.reset_cell"))
                .icon(IconName::Undo2)
                .on_click(move |_, _, cx| {
                    e4.update(cx, |app, cx| app.reset_selected_cell_changes(cx));
                }),
        )
        .separator()
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "results.ctx.copy_above")).on_click(move |_, _, cx| {
                e5.update(cx, |app, cx| app.copy_cell_from_adjacent(-1, cx));
            }),
        )
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "results.ctx.copy_below")).on_click(move |_, _, cx| {
                e6.update(cx, |app, cx| app.copy_cell_from_adjacent(1, cx));
            }),
        )
        .item(PopupMenuItem::new(ferrumdb_core::t(sl, "results.ctx.gen_uuid")).on_click(move |_, _, cx| {
            e7.update(cx, |app, cx| app.generate_uuid_for_selected_cell(cx));
        }))
        .separator()
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "grid.dup_row"))
                .icon(IconName::Plus)
                .on_click(move |_, window, cx| {
                    e8.update(cx, |app, cx| app.duplicate_selected_grid_row(window, cx));
                }),
        )
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "grid.del_row"))
                .icon(IconName::Trash)
                .on_click(move |_, _, cx| {
                    e9.update(cx, |app, cx| app.delete_selected_grid_row(cx));
                }),
        )
        .separator()
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "results.ctx.commit_changes"))
                .icon(IconName::Check)
                .on_click(move |_, window, cx| {
                    e10.update(cx, |app, cx| {
                        app.commit_grid_changes_and_commit_tx(window, cx)
                    });
                }),
        )
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "results.ctx.gen_changes_sql"))
                .icon(IconName::Code)
                .on_click(move |_, window, cx| {
                    e11.update(cx, |app, cx| app.preview_pending_grid_sql(window, cx));
                }),
        )
    })
    })
    .submenu(ferrumdb_core::t(l, "grid.panels"), window, cx, move |sub, _, cx| {
        let sl = crate::app::current_locale(cx);
        let e1 = e_panels.clone();
        let e2 = e_panels.clone();
        let e3 = e_panels.clone();
        let e4 = e_panels.clone();
        sub.item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "results.ctx.value_panel"))
                .icon(IconName::FileText)
                .on_click(move |_, _, cx| {
                    e1.update(cx, |app, cx| {
                        app.value_panel_open = !app.value_panel_open;
                        cx.notify();
                    });
                }),
        )
        .separator()
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "results.ctx.mode_grid"))
                .icon(IconName::Table)
                .on_click(move |_, _, cx| {
                    e2.update(cx, |app, cx| {
                        app.data_display_mode = DataDisplayMode::Grid;
                        cx.notify();
                    });
                }),
        )
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "results.ctx.mode_record"))
                .icon(IconName::List)
                .on_click(move |_, _, cx| {
                    e3.update(cx, |app, cx| {
                        app.data_display_mode = DataDisplayMode::Record;
                        cx.notify();
                    });
                }),
        )
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "results.ctx.mode_text"))
                .icon(IconName::FileText)
                .on_click(move |_, _, cx| {
                    e4.update(cx, |app, cx| {
                        app.data_display_mode = DataDisplayMode::Text;
                        cx.notify();
                    });
                }),
        )
    })
    .submenu(ferrumdb_core::t(l, "results.ctx.open_with"), window, cx, move |sub, _, cx| {
        let sl = crate::app::current_locale(cx);
        let formats: [(&'static str, &'static str); 6] = [
            (ferrumdb_core::t(sl, "results.ctx.view_auto"), "Auto"),
            (ferrumdb_core::t(sl, "results.ctx.view_json"), "JSON"),
            (ferrumdb_core::t(sl, "results.ctx.view_xml"), "XML"),
            (ferrumdb_core::t(sl, "results.ctx.view_html"), "HTML"),
            (ferrumdb_core::t(sl, "results.ctx.view_text"), "Text"),
            (ferrumdb_core::t(sl, "results.ctx.view_binary"), "Binary"),
        ];
        let mut m = sub;
        for (label, fmt) in formats {
            let e = e_open_with.clone();
            m = m.item(PopupMenuItem::new(label).on_click(move |_, window, cx| {
                e.update(cx, |app, cx| app.open_selected_cell_with_format(fmt, window, cx));
            }));
        }
        let e_tab = e_open_with.clone();
        m.separator().item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "toolbar.new_tab"))
                .icon(IconName::ExternalLink)
                .on_click(move |_, window, cx| {
                    e_tab.update(cx, |app, cx| app.open_selected_cell_in_new_sql_tab(window, cx));
                }),
        )
    })
    .submenu(ferrumdb_core::t(l, "results.ctx.view_format"), window, cx, move |sub, _, cx| {
        let sl = crate::app::current_locale(cx);
        let e1 = e_view.clone();
        let e2 = e_view.clone();
        let e3 = e_view.clone();
        sub.item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "results.ctx.font_inc")).on_click(move |_, _, cx| {
                e1.update(cx, |app, cx| app.grid_zoom_in(cx));
            }),
        )
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "results.ctx.font_dec")).on_click(move |_, _, cx| {
                e2.update(cx, |app, cx| app.grid_zoom_out(cx));
            }),
        )
        .separator()
        .item(
            PopupMenuItem::new(ferrumdb_core::t(sl, "results.ctx.toggle_type_colors")).on_click(move |_, _, cx| {
                e3.update(cx, |app, cx| app.toggle_grid_colorize_data_types(cx));
            }),
        )
    })
    .separator()
    .item(
        PopupMenuItem::new(ferrumdb_core::t(l, "grid.export_data"))
            .icon(IconName::Download)
            .on_click(move |_, _, cx| {
                e_export.update(cx, |app, cx| {
                    app.open_export_modal(ferrumdb_core::ExportFormat::Csv, cx);
                });
            }),
    )
    .separator()
    .item(
        PopupMenuItem::new("Refresh (F5)")
            .icon(IconName::RefreshCw)
            .on_click(move |_, _, cx| {
                e_refresh.update(cx, |app, cx| app.refresh_grid_data(cx));
            }),
    )
}

/// Wraps `inner` in a flex-constrained container with both vertical and horizontal scrollbars.
pub(crate) fn scroll_both(id: impl Into<ElementId>, handle: &ScrollHandle, inner: Div) -> Div {
    use gpui_kit::component::scroll::{ScrollableElement as _, ScrollbarAxis};
    div()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .relative()
        .overflow_hidden()
        .child(
            div()
                .id(id)
                .size_full()
                .track_scroll(handle)
                .overflow_scroll()
                .child(inner.min_w_full().flex_shrink_0()),
        )
        .scrollbar(handle, ScrollbarAxis::Both)
}

pub fn render_goto_grid_modal(
    is_column: bool,
    input: &Entity<InputState>,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let bg = theme.background;
    let border_color = theme.border;
    let l = crate::app::current_locale(cx);
    let title = if is_column {
        ferrumdb_core::t(l, "results.goto_modal.col_title")
    } else {
        ferrumdb_core::t(l, "results.goto_modal.row_title")
    };
    div()
        .id("goto-grid-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x00000066))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_goto_grid_modal(cx);
        }))
        .child(
            div()
                .id("goto-grid-card")
                .w(px(340.))
                .bg(bg)
                .border_1()
                .border_color(border_color)
                .rounded_md()
                .shadow_lg()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(div().text_sm().font_semibold().child(title))
                .child(Input::new(input).small())
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("goto-grid-cancel")
                                .outline()
                                .small()
                                .label("Cancelar")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_goto_grid_modal(cx);
                                })),
                        )
                        .child(
                            Button::new("goto-grid-ok")
                                .primary()
                                .small()
                                .label("Ir")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.submit_goto_grid_modal(cx);
                                })),
                        ),
                ),
        )
}

fn render_explain_tree_node(
    node: &ferrumdb_core::ExplainPlanNode,
    depth: usize,
    idx: usize,
    max_cost: f64,
    colors: (Hsla, Hsla, Hsla, Hsla),
) -> AnyElement {
    let (border_color, sidebar_bg, fg, muted) = colors;
    let cost_pct = node
        .total_cost
        .map(|c| ((c / max_cost) * 100.0).clamp(4.0, 100.0) as f32)
        .unwrap_or(15.0);
    let accent = if node.is_bottleneck {
        rgb(0xdc2626)
    } else {
        rgb(0x2563eb)
    };
    let mut metrics = Vec::new();
    if let Some(c) = node.total_cost {
        metrics.push(format!("custo: {c:.1}"));
    }
    if let Some(t) = node.actual_time_ms {
        metrics.push(format!("{t:.2} ms"));
    }
    if let Some(r) = node.plan_rows {
        metrics.push(format!("linhas est.: {r}"));
    }
    if let Some(ar) = node.actual_rows {
        metrics.push(format!("linhas reais: {ar}"));
    }

    let child_els: Vec<_> = node
        .children
        .iter()
        .enumerate()
        .map(|(ci, ch)| {
            render_explain_tree_node(
                ch,
                depth + 1,
                idx * 100 + ci + 1,
                max_cost,
                colors,
            )
        })
        .collect();

    div()
        .id(("explain-node", idx))
        .pl(px((depth as f32) * 20.0))
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .p_2()
                .rounded_md()
                .border_1()
                .border_color(if node.is_bottleneck {
                    Hsla::from(rgb(0xef4444))
                } else {
                    border_color
                })
                .bg(if node.is_bottleneck {
                    Hsla::from(rgba(0xef444412))
                } else {
                    sidebar_bg
                })
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(if node.is_bottleneck {
                                            Hsla::from(rgb(0xdc2626))
                                        } else {
                                            fg
                                        })
                                        .child(node.operation.clone()),
                                )
                                .when_some(node.relation.clone(), |el, rel| {
                                    el.child(
                                        div()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded_xs()
                                            .bg(rgba(0x3b82f618))
                                            .text_color(rgb(0x2563eb))
                                            .text_xs()
                                            .child(rel),
                                    )
                                })
                                .when(node.is_bottleneck, |el| {
                                    el.child(
                                        div()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded_xs()
                                            .bg(rgba(0xef444424))
                                            .text_color(rgb(0xdc2626))
                                            .text_xs()
                                            .font_semibold()
                                            .child("Gargalo"),
                                    )
                                }),
                        )
                        .when(!metrics.is_empty(), |el| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(metrics.join("  •  ")),
                            )
                        }),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(4.))
                        .rounded_full()
                        .bg(border_color)
                        .child(
                            div()
                                .h_full()
                                .w(relative(cost_pct / 100.0))
                                .rounded_full()
                                .bg(accent),
                        ),
                )
                .when_some(node.filter.clone().or_else(|| node.extra.clone()), |el, detail| {
                    el.child(div().text_xs().text_color(muted).child(detail))
                }),
        )
        .children(child_els)
        .into_any_element()
}
