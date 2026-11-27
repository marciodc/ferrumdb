use crate::connection_dialog::{ConnectionFormState, render_connection_modal};
use crate::demo::{INITIAL_SQL, setup_demo_session};
use crate::erd_panel::{ErdTableNode, render_erd_panel};
use crate::history_panel::render_history_panel;
use crate::navigator::render_navigator;
use crate::result_table::QueryResultDelegate;
use crate::sql_completion::{CompletionCatalog, SqlCompletionProvider};
use crate::structure_panel::{TableStructure, render_structure_panel};
use crate::tabs::{QueryTab, render_tabs_bar};
use crate::toolbar::render_toolbar;
use crate::value_inspector::render_value_inspector;
use ferrumdb_core::{
    ColumnInfo, ConnectionConfig, ConnectionId, ConnectionStore, DriverRegistry, QueryHistory,
    SchemaInfo, Session, TableInfo, WorkspaceStore,
};
use ferrumdb_drivers::register_builtin_drivers;
use gpui_kit::component::input::{Editor, EditorState, Input, InputState};
use gpui_kit::component::table::{DataTable, TableState};
use gpui_kit::component::{ActiveTheme as _, TitleBar, h_resizable, resizable_panel, v_resizable};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, RwLock};
use tokio::runtime::Runtime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BottomViewMode {
    Data,
    Structure,
    Erd,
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
    pub(crate) expanded_columns: HashMap<String, Vec<ColumnInfo>>,
    pub(crate) tabs: Vec<QueryTab>,
    pub(crate) active_tab: usize,
    pub(crate) next_tab_number: usize,
    pub(crate) result_table: Entity<TableState<QueryResultDelegate>>,
    pub(crate) max_rows: usize,
    pub(crate) bottom_view: BottomViewMode,
    pub(crate) selected_structure: Option<TableStructure>,
    pub(crate) erd_nodes: Vec<ErdTableNode>,
    pub(crate) connection_form: ConnectionFormState,
    pub(crate) history: QueryHistory,
    pub(crate) history_path: PathBuf,
    pub(crate) history_open: bool,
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
        let mut connections = store.load().unwrap_or_default();

        let demo = setup_demo_session(&rt);
        let demo_cfg = ConnectionConfig::sqlite_in_memory("FerrumDB Demo");
        let active_connection_id = demo_cfg.id;
        if connections.is_empty() {
            connections.push(demo_cfg);
        } else {
            connections.insert(0, demo_cfg);
        }

        let completion_catalog = Arc::new(RwLock::new(CompletionCatalog {
            tables: demo.tables.iter().map(|t| t.name.clone()).collect(),
            columns: Vec::new(),
        }));

        let saved_ws = workspace_store.load().unwrap_or_default();
        let (tabs, active_tab, next_tab_number) = if saved_ws.tabs.is_empty() {
            let initial_editor = cx.new(|cx| {
                let mut ed = EditorState::new(window, cx).default_value(INITIAL_SQL);
                ed.lsp_mut().completion_provider =
                    Some(Rc::new(SqlCompletionProvider::new(completion_catalog.clone())));
                ed
            });
            (
                vec![QueryTab {
                    title: "Query 1".to_string(),
                    editor: initial_editor,
                }],
                0,
                2,
            )
        } else {
            let loaded_tabs: Vec<QueryTab> = saved_ws
                .tabs
                .into_iter()
                .map(|saved| {
                    let catalog = completion_catalog.clone();
                    let editor = cx.new(|cx| {
                        let mut ed = EditorState::new(window, cx).default_value(saved.sql);
                        ed.lsp_mut().completion_provider =
                            Some(Rc::new(SqlCompletionProvider::new(catalog)));
                        ed
                    });
                    QueryTab {
                        title: saved.title,
                        editor,
                    }
                })
                .collect();
            let active = saved_ws.active_tab.min(loaded_tabs.len().saturating_sub(1));
            let next_num = loaded_tabs.len() + 1;
            (loaded_tabs, active, next_num)
        };

        let result_table = cx.new(|cx| {
            TableState::new(QueryResultDelegate::new(demo.initial_result), window, cx)
                .cell_selectable(true)
                .row_selectable(true)
        });

        let connection_form = ConnectionFormState::new(window, cx);
        let table_filter =
            cx.new(|cx| InputState::new(window, cx).placeholder("Filtrar tabelas..."));
        let result_filter =
            cx.new(|cx| InputState::new(window, cx).placeholder("Filtrar resultados..."));

        let app = Self {
            rt,
            registry,
            store,
            workspace_store,
            connections,
            active_connection_id,
            session: demo.session,
            schemas: vec![SchemaInfo {
                name: "main".to_string(),
                catalog: None,
            }],
            active_schema: Some("main".to_string()),
            tables: demo.tables,
            completion_catalog,
            table_filter,
            result_filter,
            expanded_columns: HashMap::new(),
            tabs,
            active_tab,
            next_tab_number,
            result_table,
            max_rows: 1000,
            bottom_view: BottomViewMode::Data,
            selected_structure: None,
            erd_nodes: Vec::new(),
            connection_form,
            history,
            history_path,
            history_open: false,
            status_message: demo.status_message,
        };
        app.sync_completion_catalog();
        app
    }
}

impl Render for FerrumDbApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let border_color = theme.border;
        let muted = theme.muted_foreground;
        let bg = theme.background;
        let fg = theme.foreground;
        let sidebar_bg = theme.sidebar;

        let conn_label = self
            .active_connection()
            .map(|c| format!("{} ({})", c.name, c.driver.display_name()))
            .unwrap_or_else(|| "Sem conexão".to_string());

        let filter_text = self.table_filter.read(cx).value().to_string();
        let toolbar = render_toolbar(&conn_label, self.history_open, cx);
        let navigator = render_navigator(
            &self.connections,
            self.active_connection_id,
            &self.schemas,
            self.active_schema.as_deref(),
            &self.tables,
            &self.table_filter,
            &filter_text,
            &self.expanded_columns,
            cx,
        );
        let tabs_bar = render_tabs_bar(&self.tabs, self.active_tab, cx);
        let active_editor = self.tabs[self.active_tab].editor.clone();
        let history_panel = if self.history_open {
            Some(render_history_panel(&self.history, cx))
        } else {
            None
        };
        let connection_modal = if self.connection_form.visible {
            Some(render_connection_modal(&self.connection_form, cx))
        } else {
            None
        };

        let bottom_bar = div()
            .flex()
            .items_center()
            .border_b_1()
            .border_color(border_color)
            .bg(sidebar_bg)
            .children(
                [
                    ("Dados", BottomViewMode::Data),
                    ("Estrutura", BottomViewMode::Structure),
                    ("Diagrama ER", BottomViewMode::Erd),
                ]
                .into_iter()
                .enumerate()
                .map(|(idx, (label, mode))| {
                    let active = self.bottom_view == mode;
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
                }),
            );

        let result_filter_text = self.result_filter.read(cx).value().to_string();
        self.result_table.update(cx, |table, _cx| {
            table.delegate_mut().set_filter(&result_filter_text);
        });

        let active_table = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.as_str());
        let selected_cell = self.result_table.read(cx).selected_cell();
        let result_snapshot = self.result_table.read(cx).delegate().result().clone();
        let value_inspector = if self.bottom_view == BottomViewMode::Data {
            render_value_inspector(&result_snapshot, selected_cell, active_table, cx)
        } else {
            None
        };

        let structure_view = if self.bottom_view == BottomViewMode::Structure {
            Some(render_structure_panel(self.selected_structure.as_ref(), cx))
        } else {
            None
        };

        let limit_selector = div()
            .flex()
            .items_center()
            .gap_1()
            .child(div().text_xs().text_color(muted).child("Limite:"))
            .children([100usize, 500, 1000, 5000].into_iter().map(|limit| {
                let active = self.max_rows == limit;
                div()
                    .id(("row-limit", limit))
                    .px_2()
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
            }));

        let bottom_content = match self.bottom_view {
            BottomViewMode::Data => div()
                .flex()
                .flex_col()
                .flex_1()
                .overflow_hidden()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px_2()
                        .pt_2()
                        .child(div().w(px(280.)).child(Input::new(&self.result_filter)))
                        .child(limit_selector),
                )
                .child(
                    div().flex_1().p_2().child(
                        DataTable::new(&self.result_table)
                            .stripe(true)
                            .bordered(true),
                    ),
                )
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
                .child(render_erd_panel(&self.erd_nodes, cx))
                .into_any_element(),
        };

        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(bg)
            .text_color(fg)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.connection_form.visible && event.keystroke.key == "escape" {
                    this.close_connection_form(cx);
                    return;
                }
                let ctrl_or_cmd =
                    event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
                if ctrl_or_cmd && event.keystroke.key == "enter" {
                    this.run_sql(window, cx);
                } else if ctrl_or_cmd && event.keystroke.key == "t" {
                    this.new_tab(window, cx);
                } else if ctrl_or_cmd
                    && event.keystroke.modifiers.shift
                    && event.keystroke.key.eq_ignore_ascii_case("f")
                {
                    this.format_active_sql(window, cx);
                }
            }))
            .child(TitleBar::new().child(div().text_sm().child("FerrumDB")))
            .child(toolbar)
            .child(
                div().flex_1().overflow_hidden().child(
                    h_resizable("main-split")
                        .child(
                            resizable_panel()
                                .size(px(260.))
                                .size_range(px(180.)..px(440.))
                                .child(navigator),
                        )
                        .child(
                            resizable_panel().child(
                                v_resizable("editor-results-split")
                                    .child(
                                        resizable_panel()
                                            .size(px(280.))
                                            .size_range(px(140.)..px(640.))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .size_full()
                                                    .child(tabs_bar)
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .h_full()
                                                            .overflow_hidden()
                                                            .p_2()
                                                            .child(
                                                                Editor::new(&active_editor)
                                                                    .h(relative(1.)),
                                                            ),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        resizable_panel().child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .size_full()
                                                .child(bottom_bar)
                                                .child(bottom_content),
                                        ),
                                    ),
                            ),
                        ),
                ),
            )
            .when_some(history_panel, |el, panel| el.child(panel))
            .child(
                div()
                    .px_3()
                    .py_1()
                    .border_t_1()
                    .border_color(border_color)
                    .text_xs()
                    .text_color(muted)
                    .child(self.status_message.clone()),
            )
            .when_some(connection_modal, |el, modal| el.child(modal))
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

fn config_dir() -> PathBuf {
    if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home).join(".config").join("ferrumdb")
    } else {
        PathBuf::from(".")
    }
}
