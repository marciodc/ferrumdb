use crate::alter_column_modal::render_alter_column_modal;
use crate::connection_dialog::{
    ConnectionErrorInfo, ConnectionFormState, render_connection_error_modal,
    render_connection_modal, render_password_prompt_modal, render_project_modal,
};
use crate::create_table_modal::{CreateColumnDraft, render_create_table_modal};
use crate::dashboard_panel::DashboardMetrics;
use crate::editor_panel::render_editor_panel;
use crate::erd_panel::ErdTableNode;
use crate::export_modal::{ExportModalState, render_export_modal};
use crate::import_modal::{ImportModalState, render_import_modal};
use crate::transfer_modal::{TransferModalState, render_transfer_modal};
use crate::navigator::render_navigator;
use crate::param_dialog::render_param_dialog;
use crate::preferences_modal::{PreferencesState, render_grid_config_modal, render_preferences_modal};
use crate::quick_search::render_quick_search_modal;
use crate::result_table::QueryResultDelegate;
use crate::results_panel::render_results_panel;
use crate::snippets_panel::render_snippets_panel;
use crate::sql_completion::{CompletionCatalog, SqlCompletionProvider};
use crate::structure_modals::{StructureModalState, render_structure_modal};
use crate::structure_panel::{StructureFormState, StructureSection, TableStructure};
use crate::tabs::{QueryTab, render_tabs_bar};
use crate::toolbar::{render_menubar, render_toolbar};
use crate::value_modal::{ValueModalViewMode, render_value_modal};
use ferrumdb_core::{
    ColumnInfo, ConnectionConfig, ConnectionId, ConnectionStore, DisconnectedSession,
    DriverRegistry, ProjectBookmark, QueryHistory, ResultSet, SchemaInfo, Session, SnippetStore,
    SqlSnippet, TableDiff, TableInfo, TableSchemaSnapshot, WorkspaceStore,
};
use ferrumdb_drivers::register_builtin_drivers;
use gpui_kit::component::input::{EditorState, InputState};
use gpui_kit::component::table::{TableEvent, TableState};
use gpui_kit::component::{
    ActiveTheme as _, ResizableState, TitleBar, h_resizable, resizable_panel, v_resizable,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, RwLock};
use tokio::runtime::Runtime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BottomViewMode {
    Data,
    Output,
    ErrorLog,
    ExecutionLog,
    SearchResults,
    Explain,
    Stats,
    TxLog,
    Structure,
    Erd,
    Dashboard,
    Compare,
    Sessions,
    Tasks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditorSidePanel {
    #[default]
    None,
    Outline,
    Variables,
}

#[derive(Debug, Clone)]
pub struct DataSearchHit {
    pub table_name: String,
    pub match_count: usize,
    pub preview: String,
    pub where_clause: String,
}

#[derive(Debug, Clone)]
pub struct QueryExecutionStats {
    pub conn_name: String,
    pub result_sets: usize,
    pub rows_returned: usize,
    pub rows_affected: u64,
    pub elapsed_ms: u64,
    pub status: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SqlOpenMode {
    OpenScript,
    #[default]
    RecentScript,
    NewScript,
    Console,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SidebarTab {
    #[default]
    Connections,
    Projects,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DataDisplayMode {
    #[default]
    Grid,
    Record,
    Text,
    Analyze,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateAvailableInfo {
    pub latest_version: String,
    pub download_url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NavObjectKind {
    Indexes,
    Sequences,
    Functions,
    Triggers,
    Types,
    Roles,
}

/// Cached navigator tree data for a connected database so multiple connections
/// can remain expanded simultaneously in the DBeaver-style tree.
#[derive(Clone, Default)]
pub struct ConnectionNavCache {
    pub schemas: Vec<SchemaInfo>,
    pub active_schema: Option<String>,
    pub tables: Vec<TableInfo>,
    pub nav_objects: HashMap<NavObjectKind, Vec<String>>,
}

pub struct FerrumDbApp {
    pub(crate) rt: Arc<Runtime>,
    pub(crate) registry: DriverRegistry,
    pub(crate) store: ConnectionStore,
    pub(crate) workspace_store: WorkspaceStore,
    pub(crate) connections: Vec<ConnectionConfig>,
    pub(crate) active_connection_id: ConnectionId,
    pub(crate) session: Arc<dyn Session>,
    pub(crate) schemas: Vec<SchemaInfo>,
    pub(crate) active_schema: Option<String>,
    pub(crate) tables: Vec<TableInfo>,
    pub(crate) completion_catalog: Arc<RwLock<CompletionCatalog>>,
    pub(crate) table_filter: Entity<InputState>,
    pub(crate) result_filter: Entity<InputState>,
    pub(crate) filter_history: Vec<String>,
    pub(crate) filter_history_open: bool,
    pub(crate) grid_sql_filter_active: bool,
    pub(crate) cell_edit_input: Entity<InputState>,
    pub(crate) pending_grid_sql: Vec<String>,
    pub(crate) pending_new_row: Option<usize>,
    pub(crate) grid_confirm_modal: Option<crate::actions_schema::GridConfirmModalState>,
    pub(crate) action_confirm_modal: Option<crate::actions_query::ActionConfirmModalState>,
    pub(crate) grid_error_modal: Option<String>,
    pub(crate) about_modal_open: bool,
    pub(crate) update_modal: Option<UpdateAvailableInfo>,
    pub(crate) update_dont_remind: bool,
    pub(crate) dismissed_update_version: Option<String>,
    pub(crate) shortcuts_modal_open: bool,
    pub(crate) expanded_columns: HashMap<String, Vec<ColumnInfo>>,
    pub(crate) expanded_table_meta:
        HashMap<String, (Vec<ferrumdb_core::IndexInfo>, Vec<ferrumdb_core::ForeignKeyInfo>)>,
    pub(crate) tabs: Vec<QueryTab>,
    pub(crate) pending_restore_tables: Vec<ferrumdb_core::SavedTableTab>,
    pub(crate) closed_tabs_history: Vec<(String, String, Option<String>)>,
    pub(crate) active_tab: usize,
    pub(crate) next_tab_number: usize,
    pub(crate) result_table: Entity<TableState<QueryResultDelegate>>,
    pub(crate) query_result_sets: Vec<(String, ResultSet)>,
    pub(crate) active_result_tab: usize,
    pub(crate) sql_output_log: Vec<String>,
    pub(crate) error_log_lines: Vec<String>,
    pub(crate) data_search_query: String,
    pub(crate) data_search_scanned: usize,
    pub(crate) data_search_hits: Vec<DataSearchHit>,
    pub(crate) explain_nodes: Vec<ferrumdb_core::ExplainPlanNode>,
    pub(crate) sql_stats: Option<QueryExecutionStats>,
    pub(crate) max_rows: usize,
    pub(crate) max_rows_input: Entity<InputState>,
    pub(crate) grid_offset: usize,
    pub(crate) grid_total_rows: Option<u64>,
    pub(crate) grid_order_by: Option<(String, bool)>,
    pub(crate) bottom_view: BottomViewMode,
    pub(crate) data_display_mode: DataDisplayMode,
    pub(crate) analyze_group_col: usize,
    pub(crate) analyze_metric_col: Option<usize>,
    pub(crate) value_panel_open: bool,
    pub(crate) value_panel_width: f32,
    pub(crate) value_panel_format: &'static str,
    pub(crate) value_panel_wrap: bool,
    pub(crate) value_panel_editor: Entity<EditorState>,
    pub(crate) value_panel_synced: Option<(usize, usize, &'static str)>,
    pub(crate) record_view_row: usize,
    pub(crate) selected_structure: Option<TableStructure>,
    pub(crate) structure_section: StructureSection,
    pub(crate) structure_form: StructureFormState,
    pub(crate) structure_modal: StructureModalState,
    pub(crate) erd_nodes: Vec<ErdTableNode>,
    pub(crate) erd_focus_table: Option<String>,
    pub(crate) erd_zoom_pct: u16,
    pub(crate) erd_positions: HashMap<String, (f32, f32)>,
    pub(crate) project_erd_diagrams: HashMap<String, HashMap<String, (f32, f32)>>,
    pub(crate) erd_drag: Option<(String, f32, f32, f32, f32)>,
    pub(crate) erd_selected_col: Option<(String, String)>,
    pub(crate) erd_fk_source: Option<(String, String)>,
    pub(crate) dashboard_metrics: Option<DashboardMetrics>,
    pub(crate) dashboard_widgets: Vec<ferrumdb_core::DashboardWidgetConfig>,
    pub(crate) dashboard_widget_results: Vec<(String, String, Result<ResultSet, String>)>,
    pub(crate) dashboard_refresh_secs: u64,
    pub(crate) dashboard_widget_title_input: Entity<InputState>,
    pub(crate) dashboard_widget_sql_input: Entity<InputState>,
    pub(crate) layout_preset: ferrumdb_core::WorkbenchLayoutPreset,
    pub(crate) compare_baseline: Option<(String, Vec<TableSchemaSnapshot>)>,
    pub(crate) compare_diffs: Vec<TableDiff>,
    pub(crate) compare_steps: Vec<ferrumdb_core::DiffSqlStep>,
    pub(crate) data_diff_report: Option<ferrumdb_core::DataDiffReport>,
    pub(crate) data_diff_sync_sql: Vec<String>,
    pub(crate) compare_target_label: Option<String>,
    pub(crate) active_sessions: ResultSet,
    pub(crate) sessions_show_locks: bool,
    pub(crate) selected_session_row: Option<usize>,
    pub(crate) task_store: ferrumdb_core::TaskStore,
    pub(crate) saved_tasks: Vec<ferrumdb_core::SavedTask>,
    pub(crate) task_logs: Vec<ferrumdb_core::TaskRunLog>,
    pub(crate) selected_task_id: Option<ferrumdb_core::Uuid>,
    pub(crate) task_running: bool,
    pub(crate) task_progress_label: Option<String>,
    pub(crate) task_cancel_flag: Arc<std::sync::atomic::AtomicBool>,
    pub(crate) task_name_input: Entity<InputState>,
    pub(crate) connection_form: ConnectionFormState,
    pub(crate) history: QueryHistory,
    pub(crate) history_path: PathBuf,
    pub(crate) history_filter: Entity<InputState>,
    pub(crate) history_status_filter: ferrumdb_core::QueryStatusFilter,
    pub(crate) history_slow_only: bool,
    pub(crate) history_open: bool,
    pub(crate) snippet_store: SnippetStore,
    pub(crate) snippets: Vec<SqlSnippet>,
    pub(crate) snippets_filter: Entity<InputState>,
    pub(crate) snippets_open: bool,
    pub(crate) sql_editor_open: bool,
    pub(crate) sql_results_visible: bool,
    pub(crate) main_sidebar_width: f32,
    pub(crate) left_drawer_height: f32,
    pub(crate) sql_editor_height: f32,
    pub(crate) main_split_state: Entity<ResizableState>,
    pub(crate) left_drawer_split_state: Entity<ResizableState>,
    pub(crate) editor_results_split_state: Entity<ResizableState>,
    pub(crate) value_panel_split_state: Entity<ResizableState>,
    pub(crate) last_viewport_size: Option<Size<Pixels>>,
    pub(crate) default_sql_command: SqlOpenMode,
    pub(crate) sidebar_tab: SidebarTab,
    pub(crate) nav_tables_expanded: bool,
    pub(crate) nav_views_expanded: bool,
    pub(crate) nav_objects: HashMap<NavObjectKind, Vec<String>>,
    pub(crate) nav_expanded: HashSet<NavObjectKind>,
    pub(crate) nav_expanded_connections: HashSet<ConnectionId>,
    pub(crate) nav_tree_collapsed: HashSet<String>,
    pub(crate) nav_selected_key: Option<String>,
    pub(crate) last_nav_click: Option<(String, std::time::Instant)>,
    pub(crate) nav_scroll_handle: ScrollHandle,
    pub(crate) projects_scroll_handle: ScrollHandle,
    pub(crate) erd_scroll_handle: ScrollHandle,
    pub(crate) structure_scroll_handle: ScrollHandle,
    pub(crate) aux_scroll_handle: ScrollHandle,
    pub(crate) connected_connections: HashSet<ConnectionId>,
    pub(crate) connecting_connections: HashSet<ConnectionId>,
    pub(crate) ssh_tunnels: HashMap<ConnectionId, crate::actions_connection::SshTunnelGuard>,
    pub(crate) nav_cache: HashMap<ConnectionId, ConnectionNavCache>,
    pub(crate) db_nav_cache: HashMap<(ConnectionId, String), ConnectionNavCache>,
    pub(crate) closed_databases: HashSet<(ConnectionId, String)>,
    pub(crate) available_databases: HashMap<ConnectionId, Vec<String>>,
    pub(crate) projects: Vec<String>,
    pub(crate) active_project: String,
    pub(crate) projects_expanded: HashSet<String>,
    pub(crate) project_modal_open: bool,
    pub(crate) connection_error_modal: Option<ConnectionErrorInfo>,
    pub(crate) project_rename_target: Option<String>,
    pub(crate) project_name_input: Entity<InputState>,
    pub(crate) project_modal_error: Option<String>,
    pub(crate) password_prompt_target: Option<(ConnectionId, String)>,
    pub(crate) password_prompt_input: Entity<InputState>,
    pub(crate) sql_find_open: bool,
    pub(crate) sql_find_replace_open: bool,
    pub(crate) sql_find_input: Entity<InputState>,
    pub(crate) sql_replace_input: Entity<InputState>,
    pub(crate) sql_find_match_index: usize,
    pub(crate) quick_search_open: bool,
    pub(crate) quick_search_input: Entity<InputState>,
    pub(crate) value_modal_open: bool,
    pub(crate) value_modal_title: String,
    pub(crate) value_modal_cell: Option<(usize, usize)>,
    pub(crate) value_modal_editor: Entity<EditorState>,
    pub(crate) value_modal_view_mode: ValueModalViewMode,
    pub(crate) value_modal_raw_text: String,
    pub(crate) param_modal_open: bool,
    pub(crate) param_pending_sql: String,
    pub(crate) param_inputs: Vec<(String, Entity<InputState>)>,
    pub(crate) param_last_values: HashMap<String, String>,
    pub(crate) query_running: bool,
    pub(crate) background_loading_label: Option<String>,
    pub(crate) query_cancel_tx: Option<tokio::sync::oneshot::Sender<()>>,
    pub(crate) active_query_cursor:
        Option<Arc<tokio::sync::Mutex<Box<dyn ferrumdb_core::QueryCursor>>>>,
    pub(crate) create_table_open: bool,
    pub(crate) create_table_preview_open: bool,
    pub(crate) create_table_name: Entity<InputState>,
    pub(crate) create_table_cols: Vec<CreateColumnDraft>,
    pub(crate) create_table_type_dropdown: Option<usize>,
    pub(crate) alter_col_modal_open: bool,
    pub(crate) alter_col_original: Option<ferrumdb_core::ColumnInfo>,
    pub(crate) alter_col_nullable: bool,
    pub(crate) alter_col_type_dropdown_open: bool,
    pub(crate) alter_col_name_input: Entity<InputState>,
    pub(crate) alter_col_type_input: Entity<InputState>,
    pub(crate) alter_col_default_input: Entity<InputState>,
    pub(crate) export_modal: ExportModalState,
    pub(crate) import_modal: ImportModalState,
    pub(crate) transfer_modal: TransferModalState,
    pub(crate) stop_on_error: bool,
    pub(crate) editor_side_panel: EditorSidePanel,
    pub(crate) editor_var_inputs: Vec<(String, Entity<InputState>)>,
    pub(crate) tx_log: Vec<String>,
    pub(crate) tx_pending_count: usize,
    pub(crate) bookmarks: Vec<ProjectBookmark>,
    pub(crate) bookmarks_path: PathBuf,
    pub(crate) bookmark_rename_target: Option<u64>,
    pub(crate) bookmark_name_input: Entity<InputState>,
    pub(crate) nav_only_connected: bool,
    pub(crate) nav_link_editor: bool,
    pub(crate) table_rename_target: Option<String>,
    pub(crate) table_rename_input: Entity<InputState>,
    pub(crate) saved_grid_filters: HashMap<String, String>,
    pub(crate) grid_filters_path: PathBuf,
    pub(crate) goto_grid_modal_open: bool,
    pub(crate) goto_grid_is_column: bool,
    pub(crate) goto_grid_input: Entity<InputState>,
    pub(crate) tab_rename_target: Option<usize>,
    pub(crate) tab_rename_input: Entity<InputState>,
    pub(crate) sql_word_wrap: bool,
    pub(crate) preferences: PreferencesState,
    pub(crate) status_message: String,
}

impl FerrumDbApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let rt = Arc::new(Runtime::new().expect("tokio runtime"));
        let mut registry = DriverRegistry::new();
        register_builtin_drivers(&mut registry);

        let store = ConnectionStore::new(default_connections_path());
        let workspace_store = WorkspaceStore::new(default_workspace_path());
        let history_path = default_history_path();
        let history = QueryHistory::load_from_path(&history_path, 200).unwrap_or_default();
        let snippet_store = SnippetStore::new(default_snippets_path());
        let snippets = snippet_store.load().unwrap_or_default();
        let connections = store.load().unwrap_or_default();
        let saved_ws = workspace_store.load().unwrap_or_default();

        let mut projects = vec!["General".to_string()];
        for p in &saved_ws.projects {
            let t = p.trim();
            if !t.is_empty() && !projects.iter().any(|existing| existing == t) {
                projects.push(t.to_string());
            }
        }
        for c in &connections {
            let p = c.project_name();
            if !projects.iter().any(|existing| existing == p) {
                projects.push(p.to_string());
            }
        }
        let active_project = saved_ws
            .active_project
            .as_deref()
            .filter(|p| projects.iter().any(|existing| existing == p))
            .unwrap_or("General")
            .to_string();

        let saved_last_connection_id = saved_ws.last_connection_id.as_deref().and_then(|raw| {
            connections
                .iter()
                .find(|c| c.id.0.to_string() == raw)
                .map(|c| c.id)
        });
        let first_connection_id = saved_last_connection_id.or_else(|| {
            connections
                .iter()
                .find(|c| c.project_name() == active_project)
                .or_else(|| connections.first())
                .map(|c| c.id)
        });
        let active_connection_id = first_connection_id.unwrap_or_default();

        let completion_catalog = Arc::new(RwLock::new(CompletionCatalog {
            enabled: true,
            schemas: Vec::new(),
            tables: Vec::new(),
            columns: Vec::new(),
        }));
        let dismissed_update_version = saved_ws.dismissed_update_version.clone();
        let saved_open_tables = saved_ws.open_tables.clone();
        let (tabs, active_tab, next_tab_number) = if saved_ws.tabs.is_empty() {
            (Vec::new(), 0, 1)
        } else {
            let loaded_tabs: Vec<QueryTab> = saved_ws
                .tabs
                .into_iter()
                .filter(|saved| {
                    let t = saved.sql.trim();
                    !t.is_empty()
                        && !(saved.title == "Query 1"
                            && t.starts_with("SELECT * FROM \"")
                            && t.ends_with(" LIMIT 100;")
                            && !t.contains('\n'))
                })
                .map(|saved| {
                    let catalog = completion_catalog.clone();
                    let editor = cx.new(|cx| {
                        let mut ed = EditorState::new(window, cx)
                            .language("sql")
                            .default_value(saved.sql);
                        ed.lsp_mut().completion_provider =
                            Some(Rc::new(SqlCompletionProvider::new(catalog)));
                        ed
                    });
                    QueryTab::script(saved.title, editor, saved.project)
                })
                .collect();
            let active = saved_ws.active_tab.min(loaded_tabs.len().saturating_sub(1));
            let next_num = loaded_tabs.len() + 1;
            (loaded_tabs, active, next_num)
        };

        let preferences = PreferencesState::new(100, window, cx);
        let init_locale = preferences.locale;
        let cell_edit_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ferrumdb_core::t(init_locale, "app.placeholder.cell_edit"))
        });
        let task_name_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ferrumdb_core::t(init_locale, "app.placeholder.task_name"))
        });
        let dashboard_widget_title_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ferrumdb_core::t(init_locale, "app.placeholder.widget_title"))
        });
        let dashboard_widget_sql_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("SELECT COUNT(*) FROM ..."));
        let task_store = ferrumdb_core::TaskStore::new(
            ferrumdb_core::default_config_dir().join("tasks.json"),
        );
        let saved_tasks = task_store.load().unwrap_or_default();
        let task_logs = task_store.load_logs().unwrap_or_default();
        let cell_edit_focus = cell_edit_input.read(cx).focus_handle(cx);
        cx.on_blur(&cell_edit_focus, window, |this, window, cx| {
            if this
                .result_table
                .read(cx)
                .delegate()
                .editing_cell()
                .is_some()
            {
                this.commit_inline_cell_edit(window, cx);
            }
        })
        .detach();

        let app_weak = cx.weak_entity();
        let result_table = cx.new(|cx| {
            TableState::new(
                QueryResultDelegate::new(ResultSet::default(), cell_edit_input.clone(), app_weak),
                window,
                cx,
            )
            .cell_selectable(true)
            .row_selectable(true)
            .row_header(false)
        });
        cx.subscribe(&result_table, |this, table, event: &TableEvent, cx| match event {
            TableEvent::SelectRow(row_ix) => {
                let should_load = {
                    let del = table.read(cx).delegate();
                    let len = del.result().rows.len();
                    let threshold = if len >= 20 { 5 } else { 1 };
                    !del.is_loading_more()
                        && del.has_more_pages()
                        && len > 0
                        && *row_ix + threshold >= len
                };
                table.update(cx, |tbl, cx| {
                    tbl.delegate_mut().set_active_selection(Some(*row_ix), None);
                    if should_load {
                        tbl.delegate_mut().set_loading_more(true);
                    }
                    cx.notify();
                });
                if should_load {
                    this.grid_next_page(cx);
                    table.update(cx, |tbl, _| tbl.delegate_mut().set_loading_more(false));
                }
            }
            TableEvent::SelectCell(row_ix, col_ix) => {
                let (real_col, should_load) = {
                    let del = table.read(cx).delegate();
                    let len = del.result().rows.len();
                    let threshold = if len >= 20 { 5 } else { 1 };
                    (
                        del.real_col_ix(*col_ix),
                        !del.is_loading_more()
                            && del.has_more_pages()
                            && len > 0
                            && *row_ix + threshold >= len,
                    )
                };
                table.update(cx, |tbl, cx| {
                    tbl.delegate_mut()
                        .set_active_selection(Some(*row_ix), real_col.map(|c| (*row_ix, c)));
                    if should_load {
                        tbl.delegate_mut().set_loading_more(true);
                    }
                    cx.notify();
                });
                if should_load {
                    this.grid_next_page(cx);
                    table.update(cx, |tbl, _| tbl.delegate_mut().set_loading_more(false));
                }
            }
            TableEvent::RightClickedCell(row_ix, col_ix) => {
                let real_col = table.read(cx).delegate().real_col_ix(*col_ix);
                table.update(cx, |tbl, cx| {
                    tbl.delegate_mut()
                        .set_active_selection(Some(*row_ix), real_col.map(|c| (*row_ix, c)));
                    cx.notify();
                });
            }
            TableEvent::RightClickedRow(Some(row_ix)) => {
                table.update(cx, |tbl, cx| {
                    tbl.delegate_mut().set_active_selection(Some(*row_ix), None);
                    cx.notify();
                });
            }
            _ => {}
        })
        .detach();

        let connection_form = ConnectionFormState::new(window, cx);
        let table_filter = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ferrumdb_core::t(init_locale, "app.placeholder.filter_tables"))
        });
        let result_filter = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ferrumdb_core::t(init_locale, "app.placeholder.result_filter"))
        });
        let history_filter = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ferrumdb_core::t(init_locale, "app.placeholder.history_filter"))
        });
        let snippets_filter = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ferrumdb_core::t(init_locale, "app.placeholder.snippets_filter"))
        });
        let max_rows_input = cx.new(|cx| {
            let mut input = InputState::new(window, cx).placeholder("100");
            input.set_value("100", window, cx);
            input
        });
        let quick_search_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ferrumdb_core::t(init_locale, "app.placeholder.quick_search"))
        });
        let project_name_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ferrumdb_core::t(init_locale, "app.placeholder.project_name"))
        });
        let password_prompt_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ferrumdb_core::t(init_locale, "app.placeholder.conn_password"))
                .masked(true)
        });
        let sql_find_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ferrumdb_core::t(init_locale, "app.placeholder.sql_find"))
        });
        let sql_replace_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ferrumdb_core::t(init_locale, "app.placeholder.sql_replace"))
        });
        let alter_col_name_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ferrumdb_core::t(init_locale, "app.placeholder.alter_col_name"))
        });
        let alter_col_type_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ferrumdb_core::t(init_locale, "app.placeholder.alter_col_type"))
        });
        let alter_col_default_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ferrumdb_core::t(init_locale, "app.placeholder.alter_col_default"))
        });
        let value_modal_editor = cx.new(|cx| EditorState::new(window, cx).language("plaintext"));
        let value_panel_editor = cx.new(|cx| EditorState::new(window, cx).language("plaintext"));
        let create_table_name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ferrumdb_core::t(init_locale, "app.placeholder.table_name"))
        });
        let max_rows_focus = max_rows_input.read(cx).focus_handle(cx);
        cx.on_blur(&max_rows_focus, window, |this, window, cx| {
            this.apply_max_rows_from_input(window, cx);
        })
        .detach();

        let export_modal = ExportModalState::new(window, cx);
        let import_modal = ImportModalState::new(window, cx);
        let transfer_modal = TransferModalState::new(window, cx);
        let bookmarks_path = default_bookmarks_path();
        let bookmarks: Vec<ProjectBookmark> = std::fs::read_to_string(&bookmarks_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let bookmark_name_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ferrumdb_core::t(init_locale, "app.placeholder.bookmark_name"))
        });
        let table_rename_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ferrumdb_core::t(init_locale, "app.placeholder.table_rename"))
        });
        let grid_filters_path = config_dir().join("grid_filters.json");
        let saved_grid_filters: HashMap<String, String> =
            std::fs::read_to_string(&grid_filters_path)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
        let goto_grid_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ferrumdb_core::t(init_locale, "app.placeholder.goto_grid"))
        });
        let tab_rename_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(ferrumdb_core::t(init_locale, "app.placeholder.tab_rename"))
        });
        let initial_stop_on_error = preferences.script_stop_on_error;
        let initial_autocomplete = preferences.sql_autocomplete;
        if let Ok(mut cat) = completion_catalog.write() {
            cat.enabled = initial_autocomplete;
        }
        let mut history = history;
        history.set_capacity(preferences.history_retention);
        let loaded_max_rows = preferences.loaded_max_rows(cx);
        let initial_zebra = preferences.grid_zebra_stripes;
        let initial_row_nums = preferences.grid_show_row_numbers;
        let initial_null_badge = preferences.grid_show_null_badge;
        let initial_null_label = preferences.format_null_label.clone();
        max_rows_input.update(cx, |input, cx| {
            input.set_value(loaded_max_rows.to_string(), window, cx);
        });
        result_table.update(cx, |tbl, _cx| {
            tbl.delegate_mut().set_zebra_stripes(initial_zebra);
            tbl.delegate_mut().set_grid_display_prefs(
                initial_row_nums,
                initial_null_badge,
                initial_null_label,
            );
        });
        let mut app = Self {
            rt,
            registry,
            store,
            workspace_store,
            connections,
            active_connection_id,
            session: Arc::new(DisconnectedSession),
            schemas: Vec::new(),
            active_schema: None,
            tables: Vec::new(),
            completion_catalog,
            table_filter,
            result_filter,
            filter_history: Vec::new(),
            filter_history_open: false,
            grid_sql_filter_active: false,
            cell_edit_input,
            pending_grid_sql: Vec::new(),
            pending_new_row: None,
            grid_confirm_modal: None,
            action_confirm_modal: None,
            grid_error_modal: None,
            about_modal_open: false,
            update_modal: None,
            update_dont_remind: false,
            dismissed_update_version,
            shortcuts_modal_open: false,
            expanded_columns: HashMap::new(),
            expanded_table_meta: HashMap::new(),
            tabs,
            closed_tabs_history: Vec::new(),
            active_tab,
            next_tab_number,
            result_table,
            query_result_sets: Vec::new(),
            active_result_tab: 0,
            sql_output_log: Vec::new(),
            error_log_lines: Vec::new(),
            data_search_query: String::new(),
            data_search_scanned: 0,
            data_search_hits: Vec::new(),
            explain_nodes: Vec::new(),
            sql_stats: None,
            max_rows: loaded_max_rows,
            max_rows_input,
            grid_offset: 0,
            grid_total_rows: None,
            grid_order_by: None,
            bottom_view: BottomViewMode::Data,
            data_display_mode: DataDisplayMode::Grid,
            analyze_group_col: 0,
            analyze_metric_col: None,
            value_panel_open: false,
            value_panel_width: saved_ws.value_panel_width.unwrap_or(340.0).clamp(220.0, 900.0),
            value_panel_format: "Auto",
            value_panel_wrap: true,
            value_panel_editor,
            value_panel_synced: None,
            record_view_row: 0,
            selected_structure: None,
            structure_section: StructureSection::Columns,
            structure_form: StructureFormState::new(window, cx),
            structure_modal: StructureModalState::new(window, cx),
            erd_nodes: Vec::new(),
            erd_focus_table: None,
            erd_zoom_pct: 100,
            erd_positions: saved_ws
                .project_erd_diagrams
                .get(&active_project)
                .cloned()
                .unwrap_or(saved_ws.erd_positions),
            project_erd_diagrams: saved_ws.project_erd_diagrams,
            erd_drag: None,
            erd_selected_col: None,
            erd_fk_source: None,
            dashboard_metrics: None,
            dashboard_widgets: saved_ws.dashboard_widgets,
            dashboard_widget_results: Vec::new(),
            dashboard_refresh_secs: saved_ws.dashboard_refresh_secs,
            dashboard_widget_title_input,
            dashboard_widget_sql_input,
            layout_preset: saved_ws.layout_preset,
            compare_baseline: None,
            compare_diffs: Vec::new(),
            compare_steps: Vec::new(),
            data_diff_report: None,
            data_diff_sync_sql: Vec::new(),
            compare_target_label: None,
            active_sessions: ResultSet::default(),
            sessions_show_locks: false,
            selected_session_row: None,
            task_store,
            saved_tasks,
            task_logs,
            selected_task_id: None,
            task_running: false,
            task_progress_label: None,
            task_cancel_flag: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            task_name_input,
            connection_form,
            history,
            history_path,
            history_filter,
            history_status_filter: ferrumdb_core::QueryStatusFilter::All,
            history_slow_only: false,
            history_open: false,
            snippet_store,
            snippets,
            snippets_filter,
            snippets_open: false,
            sql_editor_open: saved_ws.sql_editor_open.unwrap_or(false),
            sql_results_visible: saved_ws.sql_results_visible.unwrap_or(false),
            main_sidebar_width: saved_ws.main_sidebar_width.unwrap_or(260.0).clamp(180.0, 440.0),
            left_drawer_height: saved_ws.left_drawer_height.unwrap_or(190.0).clamp(120.0, 340.0),
            sql_editor_height: saved_ws.sql_editor_height.unwrap_or(390.0).clamp(200.0, 700.0),
            main_split_state: cx.new(|_| ResizableState::default()),
            left_drawer_split_state: cx.new(|_| ResizableState::default()),
            editor_results_split_state: cx.new(|_| ResizableState::default()),
            value_panel_split_state: cx.new(|_| ResizableState::default()),
            last_viewport_size: None,
            default_sql_command: SqlOpenMode::RecentScript,
            sidebar_tab: SidebarTab::Projects,
            nav_tables_expanded: false,
            nav_views_expanded: false,
            nav_objects: HashMap::new(),
            nav_expanded: HashSet::new(),
            nav_expanded_connections: HashSet::new(),
            nav_tree_collapsed: HashSet::new(),
            nav_selected_key: None,
            last_nav_click: None,
            nav_scroll_handle: ScrollHandle::default(),
            projects_scroll_handle: ScrollHandle::default(),
            erd_scroll_handle: ScrollHandle::default(),
            structure_scroll_handle: ScrollHandle::default(),
            aux_scroll_handle: ScrollHandle::default(),
            connected_connections: HashSet::new(),
            connecting_connections: HashSet::new(),
            ssh_tunnels: HashMap::new(),
            nav_cache: HashMap::new(),
            db_nav_cache: HashMap::new(),
            closed_databases: HashSet::new(),
            available_databases: HashMap::new(),
            projects_expanded: HashSet::new(),
            projects,
            active_project,
            project_modal_open: false,
            connection_error_modal: None,
            project_rename_target: None,
            project_name_input,
            project_modal_error: None,
            password_prompt_target: None,
            password_prompt_input,
            sql_find_open: false,
            sql_find_replace_open: false,
            sql_find_input,
            sql_replace_input,
            sql_find_match_index: 0,
            quick_search_open: false,
            quick_search_input,
            value_modal_open: false,
            value_modal_title: String::new(),
            value_modal_cell: None,
            value_modal_editor,
            value_modal_view_mode: ValueModalViewMode::Text,
            value_modal_raw_text: String::new(),
            param_modal_open: false,
            param_pending_sql: String::new(),
            param_inputs: Vec::new(),
            param_last_values: HashMap::new(),
            query_running: false,
            background_loading_label: None,
            query_cancel_tx: None,
            active_query_cursor: None,
            create_table_open: false,
            create_table_preview_open: false,
            create_table_name,
            create_table_cols: Vec::new(),
            create_table_type_dropdown: None,
            alter_col_modal_open: false,
            alter_col_original: None,
            alter_col_nullable: true,
            alter_col_type_dropdown_open: false,
            alter_col_name_input,
            alter_col_type_input,
            alter_col_default_input,
            export_modal,
            import_modal,
            transfer_modal,
            stop_on_error: initial_stop_on_error,
            editor_side_panel: EditorSidePanel::None,
            editor_var_inputs: Vec::new(),
            tx_log: Vec::new(),
            tx_pending_count: 0,
            bookmarks,
            bookmarks_path,
            bookmark_rename_target: None,
            bookmark_name_input,
            nav_only_connected: false,
            nav_link_editor: false,
            table_rename_target: None,
            table_rename_input,
            saved_grid_filters,
            grid_filters_path,
            goto_grid_modal_open: false,
            goto_grid_is_column: false,
            goto_grid_input,
            tab_rename_target: None,
            tab_rename_input,
            sql_word_wrap: true,
            preferences,
            pending_restore_tables: saved_open_tables,
            status_message: ferrumdb_core::t(init_locale, "app.status.no_active_conn").to_string(),
        };
        if let Some(conn_id) = first_connection_id {
            app.switch_connection(conn_id, window, cx);
        }
        if app.connected_connections.contains(&app.active_connection_id) {
            let cid = app.active_connection_id;
            app.restore_saved_tables(cid, cx);
        }
        for tab in &app.tabs {
            if let Some(ed) = &tab.editor {
                cx.observe(ed, |this, _, cx| {
                    this.persist_workspace(cx);
                })
                .detach();
            }
        }
        app.check_for_updates_on_startup(cx);
        app
    }

    pub(crate) fn is_nav_double_click(&mut self, key: &str, event: &ClickEvent) -> bool {
        if event.click_count() >= 2 {
            self.last_nav_click = None;
            return true;
        }
        let now = std::time::Instant::now();
        if let Some((prev_key, prev_at)) = &self.last_nav_click
            && prev_key == key
            && now.duration_since(*prev_at).as_millis() <= 450
        {
            self.last_nav_click = None;
            return true;
        }
        self.last_nav_click = Some((key.to_string(), now));
        false
    }
}

pub(crate) struct ActiveUiLocale(pub ferrumdb_core::UiLocale);

impl Global for ActiveUiLocale {}

pub(crate) fn current_locale(cx: &App) -> ferrumdb_core::UiLocale {
    cx.try_global::<ActiveUiLocale>()
        .map(|g| g.0)
        .unwrap_or_default()
}

impl Render for FerrumDbApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        cx.set_global(ActiveUiLocale(self.preferences.locale));
        let vp = window.viewport_size();
        if self.last_viewport_size != Some(vp) {
            self.last_viewport_size = Some(vp);
            let app_entity = cx.entity().downgrade();
            let main_state = self.main_split_state.clone();
            let drawer_state = self.left_drawer_split_state.clone();
            let editor_state = self.editor_results_split_state.clone();
            let value_state = self.value_panel_split_state.clone();
            let main_w = self.main_sidebar_width;
            let drawer_h = self.left_drawer_height;
            let editor_h = self.sql_editor_height;
            let value_w = self.value_panel_width;
            window.defer(cx, move |window, cx| {
                main_state.update(cx, |s, cx| s.resize_panel(0, px(main_w), window, cx));
                drawer_state.update(cx, |s, cx| s.resize_panel(1, px(drawer_h), window, cx));
                editor_state.update(cx, |s, cx| s.resize_panel(0, px(editor_h), window, cx));
                value_state.update(cx, |s, cx| s.resize_panel(1, px(value_w), window, cx));
                let _ = app_entity.update(cx, |_, cx| cx.notify());
            });
        }
        if self.value_panel_open {
            self.sync_value_panel_editor(window, cx);
        }
        let theme = cx.theme();
        let border_color = theme.border;
        let muted = theme.muted_foreground;
        let bg = theme.background;
        let fg = theme.foreground;
        let sidebar_bg = theme.sidebar;

        let active_conn = self.active_connection();
        let active_conn_id = active_conn.map(|c| c.id);
        let active_conn_connected =
            active_conn_id.is_some_and(|id| self.connected_connections.contains(&id));
        let active_ro = active_conn.is_some_and(|c| c.read_only);
        let active_prod = active_conn.is_some_and(|c| {
            c.is_production || c.connection_type == ferrumdb_core::ConnectionType::Prod
        });
        let active_auto_tx = active_conn.is_some_and(|c| c.auto_begin_transaction);
        let conn_short_label = active_conn
            .map(|c| c.name.clone())
            .unwrap_or_else(|| {
                ferrumdb_core::t(self.preferences.locale, "app.no_connection").to_string()
            });
        let schema_label = match (
            self.active_schema.as_deref(),
            active_conn.and_then(|c| c.database.as_deref()),
        ) {
            (Some(s), Some(db)) if !s.is_empty() && !db.is_empty() => format!("{s}@{db}"),
            (Some(s), _) if !s.is_empty() => s.to_string(),
            (_, Some(db)) if !db.is_empty() => db.to_string(),
            _ => "Schema".to_string(),
        };

        let filter_text = self.table_filter.read(cx).value().to_string();
        let toolbar = render_toolbar(
            &conn_short_label,
            &schema_label,
            active_conn_id,
            active_conn_connected,
            active_ro,
            active_prod,
            active_auto_tx,
            self.sql_editor_open,
            self.default_sql_command,
            self.history_open,
            self.snippets_open,
            cx,
        );
        let script_titles: Vec<(usize, String, String)> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, t)| t.is_script())
            .map(|(i, t)| (i, t.title.clone(), t.project_name().to_string()))
            .collect();
        let navigator = render_navigator(
            self.sidebar_tab,
            self.nav_tables_expanded,
            self.nav_views_expanded,
            &self.nav_objects,
            &self.nav_expanded,
            &self.nav_expanded_connections,
            &self.nav_tree_collapsed,
            self.nav_selected_key.as_deref(),
            &self.nav_scroll_handle,
            &self.projects_scroll_handle,
            &self.connected_connections,
            &self.connecting_connections,
            &self.nav_cache,
            &self.db_nav_cache,
            &self.closed_databases,
            &self.available_databases,
            &self.projects,
            &self.active_project,
            &self.projects_expanded,
            &self.snippets,
            &self.bookmarks,
            &script_titles,
            &self.connections,
            self.active_connection_id,
            &self.schemas,
            self.active_schema.as_deref(),
            &self.tables,
            &self.table_filter,
            &filter_text,
            &self.expanded_columns,
            &self.expanded_table_meta,
            self.nav_only_connected,
            self.nav_link_editor,
            self.preferences.nav_show_table_sizes,
            self.preferences.nav_sort_alphabetical,
            cx,
        );
        let active_tab_is_script = self.tabs.get(self.active_tab).is_some_and(|t| t.is_script());
        let active_editor = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.clone())
            .or_else(|| self.tabs.iter().find_map(|t| t.editor.clone()));
        let editor_pane = active_editor.map(|ed| {
            let find_query = self.sql_find_input.read(cx).value().to_string();
            let find_matches = if self.sql_find_open && !find_query.is_empty() {
                let text = ed.read(cx).value().to_string();
                let q_lower = find_query.to_lowercase();
                text.to_lowercase().match_indices(&q_lower).count()
            } else {
                0
            };
            let active_conn_type = self
                .active_connection()
                .map(|c| c.connection_type)
                .unwrap_or(ferrumdb_core::ConnectionType::Dev);
            render_editor_panel(
                &ed,
                active_auto_tx,
                active_ro,
                active_prod,
                active_conn_type,
                self.query_running,
                self.stop_on_error,
                self.editor_side_panel,
                &self.editor_var_inputs,
                self.sql_find_open,
                self.sql_find_replace_open,
                &self.sql_find_input,
                &self.sql_replace_input,
                find_matches,
                self.sql_find_match_index,
                (
                    self.preferences.tb_sql_show_output,
                    self.preferences.tb_sql_show_log,
                    self.preferences.tb_sql_show_vars,
                    self.preferences.tb_sql_show_structure,
                ),
                cx,
            )
        });

        let result_filter_text = self.result_filter.read(cx).value().to_string();
        if !self.grid_sql_filter_active
            && !crate::actions_schema::looks_like_sql_where(&result_filter_text)
            && self.result_table.read(cx).delegate().filter_query() != result_filter_text
        {
            self.result_table.update(cx, |table, _cx| {
                table.delegate_mut().set_filter(&result_filter_text);
            });
        }
        let (sessions_supports_view, sessions_read_only) = self
            .active_connection()
            .map(|c| (c.driver.capabilities().supports_sessions_view, c.read_only))
            .unwrap_or((false, false));
        let active_ssh_tunnels: Vec<(String, String)> = self
            .ssh_tunnels
            .keys()
            .filter_map(|cid| {
                self.connections.iter().find(|c| c.id == *cid).and_then(|c| {
                    c.ssh_tunnel.as_ref().map(|ssh| {
                        (
                            c.name.clone(),
                            format!("{}@{}:{}", ssh.username, ssh.host, ssh.port),
                        )
                    })
                })
            })
            .collect();
        let other_connections: Vec<(ConnectionId, String)> = self
            .connections
            .iter()
            .filter(|c| c.id != self.active_connection_id)
            .map(|c| (c.id, c.name.clone()))
            .collect();
        let show_results_mode_tabs = !matches!(
            self.tabs.get(self.active_tab).map(|t| &t.kind),
            Some(crate::tabs::TabKind::View { .. })
        );
        let results_pane = render_results_panel(
            self.bottom_view,
            show_results_mode_tabs,
            self.data_display_mode,
            self.analyze_group_col,
            self.analyze_metric_col,
            self.value_panel_open,
            self.value_panel_width,
            &self.value_panel_split_state,
            self.value_panel_format,
            self.value_panel_wrap,
            &self.value_panel_editor,
            self.record_view_row,
            &self.result_table,
            &self.query_result_sets,
            self.active_result_tab,
            &self.sql_output_log,
            &self.error_log_lines,
            &self.data_search_query,
            self.data_search_scanned,
            &self.data_search_hits,
            &self.explain_nodes,
            &self.history,
            &self.history_filter,
            self.history_filter.read(cx).value().as_ref(),
            self.history_status_filter,
            self.history_slow_only,
            self.sql_stats.as_ref(),
            &self.tx_log,
            self.tx_pending_count,
            &self.result_filter,
            &self.filter_history,
            self.filter_history_open,
            self.pending_grid_sql.len() + usize::from(self.pending_new_row.is_some()),
            self.max_rows,
            &self.max_rows_input,
            self.grid_offset,
            self.grid_total_rows,
            self.grid_order_by.as_ref(),
            self.active_schema.as_deref(),
            self.selected_structure.as_ref(),
            self.structure_section,
            &self.structure_form,
            &self.erd_nodes,
            self.erd_focus_table.as_deref(),
            self.selected_structure.as_ref().map(|s| s.table_name.as_str()),
            self.erd_zoom_pct,
            &self.erd_positions,
            self.erd_selected_col
                .as_ref()
                .map(|(t, c)| (t.as_str(), c.as_str())),
            self.erd_fk_source
                .as_ref()
                .map(|(t, c)| (t.as_str(), c.as_str())),
            (
                self.preferences.erd_show_types,
                self.preferences.erd_show_grid,
                self.preferences.erd_orthogonal_lines,
            ),
            &self.erd_scroll_handle,
            &self.structure_scroll_handle,
            &self.aux_scroll_handle,
            self.dashboard_metrics.as_ref(),
            &self.dashboard_widget_results,
            self.dashboard_refresh_secs,
            &self.dashboard_widget_title_input,
            &self.dashboard_widget_sql_input,
            self.compare_baseline
                .as_ref()
                .map(|(label, _)| label.as_str()),
            self.compare_target_label.as_deref(),
            &self.compare_diffs,
            &self.compare_steps,
            self.data_diff_report.as_ref(),
            &self.data_diff_sync_sql,
            &other_connections,
            &self.schemas,
            &self.active_sessions,
            self.sessions_show_locks,
            self.selected_session_row,
            sessions_supports_view,
            sessions_read_only,
            self.active_connection().map(|c| c.driver.clone()),
            &active_ssh_tunnels,
            &self.saved_tasks,
            &self.task_logs,
            self.selected_task_id,
            self.task_running,
            self.task_progress_label.as_deref(),
            &self.task_name_input,
            &self.alter_col_name_input,
            &self.alter_col_type_input,
            self.preferences.grid_toolbar_visibility(),
            cx,
        );

        let snippets_filter_text = self.snippets_filter.read(cx).value().to_string();
        let snippets_panel = if self.snippets_open {
            Some(render_snippets_panel(
                &self.snippets,
                &self.snippets_filter,
                &snippets_filter_text,
                cx,
            ))
        } else {
            None
        };
        let connection_error_modal = self
            .connection_error_modal
            .as_ref()
            .map(|info| render_connection_error_modal(info, cx));
        let connection_modal = if self.connection_form.visible {
            Some(render_connection_modal(
                &self.connection_form,
                &self.projects,
                &self.preferences.network_profiles,
                cx,
            ))
        } else {
            None
        };
        let project_modal = if self.project_modal_open {
            Some(render_project_modal(
                &self.project_name_input,
                self.project_modal_error.as_deref(),
                self.project_rename_target.as_deref(),
                cx,
            ))
        } else {
            None
        };
        let password_prompt_modal =
            if let Some((_, conn_name)) = self.password_prompt_target.as_ref() {
                Some(render_password_prompt_modal(
                    conn_name,
                    &self.password_prompt_input,
                    cx,
                ))
            } else {
                None
            };
        let quick_search_query = self.quick_search_input.read(cx).value().to_string();
        let value_modal = if self.value_modal_open {
            Some(render_value_modal(
                &self.value_modal_title,
                &self.value_modal_editor,
                self.value_modal_view_mode,
                self.selected_structure.is_some() && !active_ro,
                cx,
            ))
        } else {
            None
        };
        let param_modal = if self.param_modal_open {
            Some(render_param_dialog(&self.param_inputs, cx))
        } else {
            None
        };
        let create_table_modal = if self.create_table_open {
            let driver = self
                .active_connection()
                .map(|c| c.driver.clone())
                .unwrap_or(ferrumdb_core::DriverKind::Sqlite);
            let preview_sql = if self.create_table_preview_open {
                Some(
                    self.build_create_table_ddl(cx)
                        .map(|(_, sql)| sql)
                        .unwrap_or_else(|e| format!("-- {e}")),
                )
            } else {
                None
            };
            Some(render_create_table_modal(
                &driver,
                &self.create_table_name,
                &self.create_table_cols,
                self.create_table_type_dropdown,
                preview_sql.as_deref(),
                cx,
            ))
        } else {
            None
        };
        let bookmark_rename_modal = if self.bookmark_rename_target.is_some() {
            Some(crate::navigator::render_bookmark_rename_modal(
                &self.bookmark_name_input,
                cx,
            ))
        } else {
            None
        };
        let table_rename_modal = if self.table_rename_target.is_some() {
            Some(crate::navigator::render_table_rename_modal(
                &self.table_rename_input,
                cx,
            ))
        } else {
            None
        };
        let goto_grid_modal = if self.goto_grid_modal_open {
            Some(crate::results_panel::render_goto_grid_modal(
                self.goto_grid_is_column,
                &self.goto_grid_input,
                cx,
            ))
        } else {
            None
        };
        let tab_rename_modal = if self.tab_rename_target.is_some() {
            Some(crate::tabs::render_tab_rename_modal(
                &self.tab_rename_input,
                cx,
            ))
        } else {
            None
        };
        let prefs_modal = if self.preferences.open {
            Some(render_preferences_modal(&self.preferences, cx))
        } else {
            None
        };
        let grid_config_modal = if self.preferences.grid_modal_open {
            Some(render_grid_config_modal(&self.preferences, cx))
        } else {
            None
        };
        let active_driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(ferrumdb_core::DriverKind::Sqlite);
        let structure_modal_el = render_structure_modal(
            &self.structure_modal,
            self.selected_structure.as_ref(),
            self.active_schema.as_deref(),
            &active_driver,
            &self.tables,
            cx,
        );
        let alter_col_modal = if self.alter_col_modal_open {
            let tbl = self
                .selected_structure
                .as_ref()
                .map(|s| s.table_name.as_str())
                .unwrap_or("tabela");
            let driver = self
                .active_connection()
                .map(|c| c.driver.clone())
                .unwrap_or(ferrumdb_core::DriverKind::Sqlite);
            Some(render_alter_column_modal(
                self.alter_col_original.is_some(),
                tbl,
                &driver,
                &self.alter_col_name_input,
                &self.alter_col_type_input,
                &self.alter_col_default_input,
                self.alter_col_nullable,
                self.alter_col_type_dropdown_open,
                cx,
            ))
        } else {
            None
        };
        let quick_search_modal = if self.quick_search_open {
            Some(render_quick_search_modal(
                &self.quick_search_input,
                &quick_search_query,
                self.active_schema.as_deref(),
                &self.tables,
                &self.nav_objects,
                &self.connections,
                &self.snippets,
                cx,
            ))
        } else {
            None
        };

        let export_modal_el = if self.export_modal.open {
            let res = self.result_table.read(cx).delegate().result();
            Some(render_export_modal(
                &self.export_modal,
                res.rows.len(),
                res.columns.len(),
                cx,
            ))
        } else {
            None
        };
        let import_modal_el = if self.import_modal.open {
            Some(render_import_modal(&self.import_modal, cx))
        } else {
            None
        };
        let transfer_modal_el = if self.transfer_modal.open {
            let conn_choices: Vec<_> = self
                .connections
                .iter()
                .map(|c| {
                    (
                        c.id,
                        c.name.clone(),
                        c.driver.display_name().to_string(),
                    )
                })
                .collect();
            Some(render_transfer_modal(&self.transfer_modal, &conn_choices, cx))
        } else {
            None
        };
        let grid_confirm_modal_el = self
            .grid_confirm_modal
            .as_ref()
            .map(|st| crate::actions_schema::render_grid_confirm_modal(st, cx));
        let action_confirm_modal_el = self
            .action_confirm_modal
            .as_ref()
            .map(|st| crate::actions_query::render_action_confirm_modal(st, cx));
        let grid_error_modal_el = self
            .grid_error_modal
            .as_deref()
            .map(|err| crate::actions_schema::render_grid_error_modal(err, cx));
        let about_modal_el = self
            .about_modal_open
            .then(|| crate::actions_connection::render_about_modal(cx));
        let update_modal_el = self
            .update_modal
            .as_ref()
            .map(|info| crate::actions_connection::render_update_modal(info, cx));
        let shortcuts_modal_el = self.shortcuts_modal_open.then(|| {
            let loc = self.preferences.locale;
            let custom_rows: Vec<(&'static str, String)> = self
                .preferences
                .shortcut_inputs
                .iter()
                .map(|(key, fallback, inp)| {
                    let lbl = match key.as_str() {
                        "execute_sql" => ferrumdb_core::t(loc, "pref.sc.execute_sql"),
                        "execute_script" => ferrumdb_core::t(loc, "pref.sc.execute_script"),
                        "format_sql" => ferrumdb_core::t(loc, "pref.sc.format_sql"),
                        "quick_search" => ferrumdb_core::t(loc, "pref.sc.quick_search"),
                        "history" => ferrumdb_core::t(loc, "pref.sc.history"),
                        "snippets" => ferrumdb_core::t(loc, "pref.sc.snippets"),
                        _ => *fallback,
                    };
                    (lbl, inp.read(cx).value().to_string())
                })
                .collect();
            crate::actions_connection::render_shortcuts_modal(custom_rows, cx)
        });

        let left_drawer = snippets_panel.map(IntoElement::into_any_element);
        let left_sidebar = if let Some(drawer) = left_drawer {
            let app_for_drawer_resize = cx.entity().downgrade();
            v_resizable("left-sidebar-split")
                .with_state(&self.left_drawer_split_state)
                .on_resize(move |state, _window, cx| {
                    if let Some(&height_px) = state.read(cx).sizes().get(1) {
                        let height: f32 = height_px.into();
                        let _ = app_for_drawer_resize.update(cx, |this, cx| {
                            this.left_drawer_height = height.clamp(120.0, 340.0);
                            this.persist_workspace(cx);
                        });
                    }
                })
                .child(resizable_panel().child(navigator))
                .child(
                    resizable_panel()
                        .size(px(self.left_drawer_height))
                        .size_range(px(120.)..px(340.))
                        .flex_none()
                        .child(drawer),
                )
                .into_any_element()
        } else {
            navigator.into_any_element()
        };

        let tabs_bar = render_tabs_bar(&self.tabs, self.active_tab, cx);
        let show_tabs_bar = !self.tabs.is_empty();
        let right_workbench_body = if self.tabs.is_empty()
            && self.bottom_view == BottomViewMode::Data
            && self.selected_structure.is_none()
        {
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .size_full()
                .gap_2()
                .text_color(muted)
                .child(
                    div()
                        .text_sm()
                        .child("Selecione uma tabela no navegador ou abra um Editor SQL"),
                )
                .into_any_element()
        } else if active_tab_is_script && self.sql_editor_open {
            if let Some(ep) = editor_pane {
                if self.sql_results_visible {
                    let app_for_editor_resize = cx.entity().downgrade();
                    v_resizable("editor-results-split")
                        .with_state(&self.editor_results_split_state)
                        .on_resize(move |state, _window, cx| {
                            if let Some(&height_px) = state.read(cx).sizes().first() {
                                let height: f32 = height_px.into();
                                let _ = app_for_editor_resize.update(cx, |this, cx| {
                                    this.sql_editor_height = height.clamp(200.0, 700.0);
                                    this.persist_workspace(cx);
                                });
                            }
                        })
                        .child(
                            resizable_panel()
                                .size(px(self.sql_editor_height))
                                .size_range(px(200.)..px(700.))
                                .flex_none()
                                .child(ep),
                        )
                        .child(resizable_panel().child(results_pane))
                        .into_any_element()
                } else {
                    ep.into_any_element()
                }
            } else {
                results_pane.into_any_element()
            }
        } else {
            results_pane.into_any_element()
        };
        let right_workbench = div()
            .flex()
            .flex_col()
            .size_full()
            .when(show_tabs_bar, |el| el.child(tabs_bar))
            .child(
                div()
                    .flex_1()
                    .overflow_hidden()
                    .when(active_prod, |el| {
                        el.border_1().border_color(rgba(0xdc2626aa))
                    })
                    .child(right_workbench_body),
            );

        let breadcrumb = {
            let conn = active_conn.map(|c| c.name.as_str()).unwrap_or("General");
            let sch = self.active_schema.as_deref().unwrap_or("-");
            match self
                .selected_structure
                .as_ref()
                .map(|s| s.table_name.as_str())
            {
                Some(tbl) => format!("{conn}  ›  {sch}  ›  {tbl}"),
                None => format!("{conn}  ›  {sch}"),
            }
        };

        let font_family = cx.theme().font_family.clone();
        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .font_family(font_family)
            .bg(bg)
            .text_color(fg)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.action_confirm_modal.is_some() && event.keystroke.key == "escape" {
                    this.cancel_action_modal(cx);
                    return;
                }
                if this.about_modal_open && event.keystroke.key == "escape" {
                    this.about_modal_open = false;
                    cx.notify();
                    return;
                }
                if this.update_modal.is_some() && event.keystroke.key == "escape" {
                    this.dismiss_update_modal(cx);
                    return;
                }
                if this.shortcuts_modal_open && event.keystroke.key == "escape" {
                    this.shortcuts_modal_open = false;
                    cx.notify();
                    return;
                }
                if this.bookmark_rename_target.is_some() && event.keystroke.key == "escape" {
                    this.close_bookmark_rename(cx);
                    return;
                }
                if this.connection_error_modal.is_some() && event.keystroke.key == "escape" {
                    this.connection_error_modal = None;
                    cx.notify();
                    return;
                }
                if this.preferences.open && event.keystroke.key == "escape" {
                    this.close_preferences_modal(cx);
                    return;
                }
                if this.tab_rename_target.is_some() && event.keystroke.key == "escape" {
                    this.close_rename_tab(cx);
                    return;
                }
                if this.goto_grid_modal_open && event.keystroke.key == "escape" {
                    this.close_goto_grid_modal(cx);
                    return;
                }
                if this.table_rename_target.is_some() && event.keystroke.key == "escape" {
                    this.close_rename_table(cx);
                    return;
                }
                if event.keystroke.modifiers.control
                    && event.keystroke.modifiers.shift
                    && event.keystroke.key.eq_ignore_ascii_case("a")
                {
                    let cid = this.active_connection_id;
                    this.set_default_connection(cid, window, cx);
                    return;
                }
                if this.export_modal.open && event.keystroke.key == "escape" {
                    this.close_export_modal(cx);
                    return;
                }
                if this.import_modal.open && event.keystroke.key == "escape" {
                    this.close_import_modal(cx);
                    return;
                }
                if this.create_table_open && event.keystroke.key == "escape" {
                    this.close_create_table_modal(cx);
                    return;
                }
                if this.param_modal_open {
                    if event.keystroke.key == "escape" {
                        this.close_param_modal(cx);
                        return;
                    }
                    if event.keystroke.key == "enter" {
                        this.submit_param_modal(cx);
                        return;
                    }
                }
                if this.preferences.grid_modal_open && event.keystroke.key == "escape" {
                    this.close_grid_config_modal(cx);
                    return;
                }
                if this.value_modal_open && event.keystroke.key == "escape" {
                    this.close_value_modal(cx);
                    return;
                }
                if this.sql_find_open && event.keystroke.key == "escape" {
                    this.close_sql_find(cx);
                    return;
                }
                if this.quick_search_open && event.keystroke.key == "escape" {
                    this.close_quick_search(cx);
                    return;
                }
                if this.quick_search_open && event.keystroke.key == "enter" {
                    let needle = this.quick_search_input.read(cx).value().trim().to_string();
                    this.close_quick_search(cx);
                    if !needle.is_empty() {
                        this.search_data_across_tables(needle, window, cx);
                    }
                    return;
                }
                if this.connection_form.visible && event.keystroke.key == "escape" {
                    this.close_connection_form(cx);
                    return;
                }
                if this.action_confirm_modal.is_some() && event.keystroke.key == "escape" {
                    this.cancel_action_modal(cx);
                    return;
                }
                if this.about_modal_open && event.keystroke.key == "escape" {
                    this.about_modal_open = false;
                    cx.notify();
                    return;
                }
                if this.update_modal.is_some() && event.keystroke.key == "escape" {
                    this.dismiss_update_modal(cx);
                    return;
                }
                if this.shortcuts_modal_open && event.keystroke.key == "escape" {
                    this.shortcuts_modal_open = false;
                    cx.notify();
                    return;
                }
                if this.bookmark_rename_target.is_some() && event.keystroke.key == "escape" {
                    this.close_bookmark_rename(cx);
                    return;
                }
                if this.connection_error_modal.is_some() && event.keystroke.key == "escape" {
                    this.connection_error_modal = None;
                    cx.notify();
                    return;
                }
                if this.preferences.open && event.keystroke.key == "escape" {
                    this.close_preferences_modal(cx);
                    return;
                }
                if this.tab_rename_target.is_some() && event.keystroke.key == "escape" {
                    this.close_rename_tab(cx);
                    return;
                }
                if this.goto_grid_modal_open && event.keystroke.key == "escape" {
                    this.close_goto_grid_modal(cx);
                    return;
                }
                if this.table_rename_target.is_some() && event.keystroke.key == "escape" {
                    this.close_rename_table(cx);
                    return;
                }
                if event.keystroke.modifiers.control
                    && event.keystroke.modifiers.shift
                    && event.keystroke.key.eq_ignore_ascii_case("a")
                {
                    let cid = this.active_connection_id;
                    this.set_default_connection(cid, window, cx);
                    return;
                }
                if this.export_modal.open && event.keystroke.key == "escape" {
                    this.close_export_modal(cx);
                    return;
                }
                if this.import_modal.open && event.keystroke.key == "escape" {
                    this.close_import_modal(cx);
                    return;
                }
                if this.create_table_open && event.keystroke.key == "escape" {
                    this.close_create_table_modal(cx);
                    return;
                }
                if this.structure_modal.kind.is_some() && event.keystroke.key == "escape" {
                    this.close_structure_modal(cx);
                    return;
                }
                if this.alter_col_modal_open {
                    if event.keystroke.key == "escape" {
                        if this.alter_col_type_dropdown_open {
                            this.alter_col_type_dropdown_open = false;
                            cx.notify();
                        } else {
                            this.close_alter_column_modal(cx);
                        }
                        return;
                    }
                    if event.keystroke.key == "enter" {
                        this.submit_alter_column_modal(cx);
                        return;
                    }
                }
                if this.project_modal_open {
                    if event.keystroke.key == "escape" {
                        this.close_project_modal(cx);
                        return;
                    }
                    if event.keystroke.key == "enter" {
                        this.create_project_from_modal(cx);
                        return;
                    }
                }
                let ctrl_or_cmd =
                    event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
                if this
                    .result_table
                    .read(cx)
                    .delegate()
                    .editing_cell()
                    .is_some()
                {
                    if !ctrl_or_cmd && event.keystroke.key == "enter" {
                        this.commit_inline_cell_edit(window, cx);
                        return;
                    }
                    if event.keystroke.key == "escape" {
                        this.cancel_inline_cell_edit(cx);
                        return;
                    }
                }
                if !ctrl_or_cmd
                    && event.keystroke.key == "enter"
                    && this
                        .result_filter
                        .read(cx)
                        .focus_handle(cx)
                        .is_focused(window)
                {
                    this.apply_grid_filter(window, cx);
                    return;
                }
                if !ctrl_or_cmd
                    && event.keystroke.key == "enter"
                    && this
                        .max_rows_input
                        .read(cx)
                        .focus_handle(cx)
                        .is_focused(window)
                {
                    this.apply_max_rows_from_input(window, cx);
                    return;
                }
                if !ctrl_or_cmd && event.keystroke.key == "f2" {
                    this.start_inline_cell_edit(window, cx);
                    return;
                }
                if !ctrl_or_cmd && event.keystroke.key == "f3" {
                    this.open_sql_script(window, cx);
                    return;
                }
                if !ctrl_or_cmd && !event.keystroke.modifiers.alt && event.keystroke.key == "f5" {
                    if this.result_table.read(cx).focus_handle(cx).is_focused(window)
                        || (this.selected_structure.is_some() && !this.sql_editor_open)
                    {
                        this.refresh_grid_data(cx);
                    } else {
                        this.refresh_schema_action(cx);
                    }
                    return;
                }
                if !ctrl_or_cmd
                    && !event.keystroke.modifiers.alt
                    && matches!(
                        event.keystroke.key.as_str(),
                        "up" | "down" | "left" | "right" | "pageup" | "pagedown" | "home" | "end"
                    )
                {
                    return;
                }
                let sc_match = |key: &str, default_spec: &str| {
                    let spec = this
                        .preferences
                        .shortcut_spec(key, cx)
                        .unwrap_or_else(|| default_spec.to_string());
                    crate::preferences_modal::keystroke_matches_shortcut(&event.keystroke, &spec)
                };
                if sc_match("execute_sql", "Ctrl+Enter") {
                    this.run_sql(window, cx);
                } else if sc_match("execute_script", "Alt+X") {
                    this.run_sql_script(window, cx);
                } else if sc_match("format_sql", "Ctrl+Shift+F") {
                    this.format_active_sql(window, cx);
                } else if sc_match("quick_search", "Ctrl+K") {
                    this.open_quick_search(window, cx);
                } else if sc_match("snippets", "Ctrl+B") {
                    this.toggle_snippets_panel(cx);
                } else if sc_match("history", "Ctrl+H") {
                    if this.tabs.get(this.active_tab).and_then(|t| t.editor.as_ref()).is_some()
                        && !event.keystroke.modifiers.shift
                    {
                        this.open_sql_find(true, window, cx);
                    } else {
                        this.toggle_history_panel(window, cx);
                    }
                } else if ctrl_or_cmd && event.keystroke.key == "]" {
                    this.new_sql_script(window, cx);
                } else if ctrl_or_cmd
                    && event.keystroke.key == "a"
                    && !event.keystroke.modifiers.shift
                    && this
                        .result_table
                        .read(cx)
                        .focus_handle(cx)
                        .is_focused(window)
                {
                    this.toggle_select_all_grid(cx);
                } else if ctrl_or_cmd && event.keystroke.key == "t" {
                    this.new_tab(window, cx);
                } else if ctrl_or_cmd && event.keystroke.key == "w" {
                    this.close_tab(this.active_tab, window, cx);
                } else if ctrl_or_cmd && event.keystroke.key == "d" {
                    this.duplicate_active_tab(window, cx);
                } else if ctrl_or_cmd && event.keystroke.key == "s" {
                    this.save_sql_file(window, cx);
                } else if ctrl_or_cmd && event.keystroke.key == "o" {
                    this.open_sql_file(window, cx);
                } else if ctrl_or_cmd && event.keystroke.key == "f" && !event.keystroke.modifiers.shift {
                    this.open_sql_find(false, window, cx);
                } else if ctrl_or_cmd && event.keystroke.modifiers.shift && event.keystroke.key.eq_ignore_ascii_case("h") {
                    this.toggle_history_panel(window, cx);
                } else if ctrl_or_cmd && event.keystroke.key == "/" {
                    this.toggle_comment_active_sql(window, cx);
                } else if ctrl_or_cmd && event.keystroke.modifiers.shift && event.keystroke.key.eq_ignore_ascii_case("u") {
                    this.toggle_case_active_sql(window, cx);
                } else if ctrl_or_cmd
                    && event.keystroke.modifiers.shift
                    && event.keystroke.key.eq_ignore_ascii_case("e")
                {
                    this.explain_active_sql(cx);
                } else if ctrl_or_cmd
                    && !event.keystroke.modifiers.shift
                    && event.keystroke.key.eq_ignore_ascii_case("c")
                    && this
                        .result_table
                        .read(cx)
                        .focus_handle(cx)
                        .is_focused(window)
                    && this
                        .result_table
                        .read(cx)
                        .delegate()
                        .editing_cell()
                        .is_none()
                {
                    this.copy_selected_grid_row(cx);
                } else if ctrl_or_cmd
                    && !event.keystroke.modifiers.shift
                    && event.keystroke.key.eq_ignore_ascii_case("z")
                    && this
                        .result_table
                        .read(cx)
                        .focus_handle(cx)
                        .is_focused(window)
                    && this
                        .result_table
                        .read(cx)
                        .delegate()
                        .editing_cell()
                        .is_none()
                {
                    this.undo_grid_edit(cx);
                } else if ctrl_or_cmd
                    && ((event.keystroke.modifiers.shift
                        && event.keystroke.key.eq_ignore_ascii_case("z"))
                        || (!event.keystroke.modifiers.shift
                            && event.keystroke.key.eq_ignore_ascii_case("y")))
                    && this
                        .result_table
                        .read(cx)
                        .focus_handle(cx)
                        .is_focused(window)
                    && this
                        .result_table
                        .read(cx)
                        .delegate()
                        .editing_cell()
                        .is_none()
                {
                    this.redo_grid_edit(cx);
                } else if ctrl_or_cmd
                    && event.keystroke.modifiers.shift
                    && event.keystroke.key.eq_ignore_ascii_case("c")
                {
                    this.export_current_csv(cx);
                }
            }))
            .child(TitleBar::new().child(div().text_sm().child("FerrumDB")))
            .child(render_menubar(cx))
            .child(toolbar)
            .child({
                let app_for_main_resize = cx.entity().downgrade();
                div().flex_1().overflow_hidden().child(
                    h_resizable("main-split")
                        .with_state(&self.main_split_state)
                        .on_resize(move |state, _window, cx| {
                            if let Some(&width_px) = state.read(cx).sizes().first() {
                                let width: f32 = width_px.into();
                                let _ = app_for_main_resize.update(cx, |this, cx| {
                                    this.main_sidebar_width = width.clamp(180.0, 440.0);
                                    this.persist_workspace(cx);
                                });
                            }
                        })
                        .child(
                            resizable_panel()
                                .size(px(self.main_sidebar_width))
                                .size_range(px(180.)..px(440.))
                                .flex_none()
                                .child(left_sidebar),
                        )
                        .child(resizable_panel().child(right_workbench)),
                )
            })
            .child({
                let driver_label = active_conn
                    .map(|c| c.driver.display_name().to_string())
                    .unwrap_or_else(|| "-".to_string());
                let tx_label = if active_auto_tx {
                    if self.tx_pending_count > 0 {
                        format!("TX Manual ({} pendente)", self.tx_pending_count)
                    } else {
                        "TX Manual".to_string()
                    }
                } else {
                    "Auto".to_string()
                };
                let cursor_label = if self.sql_editor_open && active_tab_is_script {
                    self.tabs
                        .get(self.active_tab)
                        .and_then(|tab| tab.editor.as_ref())
                        .map(|ed| {
                            let pos = ed.read(cx).cursor_position();
                            format!("{}:{}", pos.line + 1, pos.character + 1)
                        })
                } else {
                    None
                };
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .px_3()
                    .py_1()
                    .border_t_1()
                    .border_color(if active_prod {
                        rgb(0xdc2626).into()
                    } else if active_ro {
                        rgb(0x2563eb).into()
                    } else {
                        border_color
                    })
                    .bg(sidebar_bg)
                    .text_xs()
                    .text_color(muted)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .overflow_hidden()
                            .child(breadcrumb)
                            .child("|")
                            .child(div().truncate().child(self.status_message.clone())),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .when_some(self.background_loading_label.as_ref(), |el, label| {
                                el.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_color(rgb(0x2563eb))
                                                .child(format!("⟳ {label}")),
                                        )
                                        .child(
                                            div()
                                                .id("status-cancel-bg-btn")
                                                .px_1()
                                                .rounded_sm()
                                                .text_color(rgb(0xdc2626))
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgba(0xdc26261a)))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.cancel_running_task(cx);
                                                }))
                                                .child("Cancelar"),
                                        ),
                                )
                                .child("|")
                            })
                            .when(self.query_running, |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_color(rgb(0x2563eb))
                                                .child("Executando..."),
                                        )
                                        .child(
                                            div()
                                                .id("status-cancel-query-btn")
                                                .px_1()
                                                .rounded_sm()
                                                .text_color(rgb(0xdc2626))
                                                .cursor_pointer()
                                                .hover(|s| s.bg(rgba(0xdc26261a)))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.cancel_running_query(cx);
                                                }))
                                                .child("Cancelar"),
                                        ),
                                )
                                .child("|")
                            })
                            .when_some(cursor_label, |el, pos| el.child(pos).child("|"))
                            .child(
                                div()
                                    .id("status-tx-log-btn")
                                    .cursor_pointer()
                                    .when(self.tx_pending_count > 0, |el| {
                                        el.text_color(rgb(0xd97706))
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.bottom_view = BottomViewMode::TxLog;
                                        this.sql_results_visible = true;
                                        cx.notify();
                                    }))
                                    .child(tx_label),
                            )
                            .child("|")
                            .child(driver_label)
                            .child("|")
                            .child("UTF-8"),
                    )
            })
            .when_some(connection_modal, |el, modal| el.child(modal))
            .when_some(connection_error_modal, |el, modal| el.child(modal))
            .when_some(project_modal, |el, modal| el.child(modal))
            .when_some(password_prompt_modal, |el, modal| el.child(modal))
            .when_some(quick_search_modal, |el, modal| el.child(modal))
            .when_some(value_modal, |el, modal| el.child(modal))
            .when_some(param_modal, |el, modal| el.child(modal))
            .when_some(create_table_modal, |el, modal| el.child(modal))
            .when_some(alter_col_modal, |el, modal| el.child(modal))
            .when_some(structure_modal_el, |el, modal| el.child(modal))
            .when_some(export_modal_el, |el, modal| el.child(modal))
            .when_some(import_modal_el, |el, modal| el.child(modal))
            .when_some(transfer_modal_el, |el, modal| el.child(modal))
            .when_some(grid_confirm_modal_el, |el, modal| el.child(modal))
            .when_some(action_confirm_modal_el, |el, modal| el.child(modal))
            .when_some(grid_error_modal_el, |el, modal| el.child(modal))
            .when_some(about_modal_el, |el, modal| el.child(modal))
            .when_some(update_modal_el, |el, modal| el.child(modal))
            .when_some(shortcuts_modal_el, |el, modal| el.child(modal))
            .when_some(bookmark_rename_modal, |el, modal| el.child(modal))
            .when_some(table_rename_modal, |el, modal| el.child(modal))
            .when_some(goto_grid_modal, |el, modal| el.child(modal))
            .when_some(tab_rename_modal, |el, modal| el.child(modal))
            .when_some(prefs_modal, |el, modal| el.child(modal))
            .when_some(grid_config_modal, |el, modal| el.child(modal))
    }
}

fn default_connections_path() -> PathBuf {
    config_dir().join("connections.json")
}

fn default_workspace_path() -> PathBuf {
    config_dir().join("workspace.json")
}

fn default_history_path() -> PathBuf {
    config_dir().join("history.json")
}

fn default_bookmarks_path() -> PathBuf {
    config_dir().join("bookmarks.json")
}

fn default_snippets_path() -> PathBuf {
    config_dir().join("snippets.json")
}

fn config_dir() -> PathBuf {
    ferrumdb_core::default_config_dir()
}
