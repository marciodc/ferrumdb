use crate::connection_dialog::{ConnectionFormState, render_connection_modal};
use crate::demo::{INITIAL_SQL, setup_demo_session};
use crate::erd_panel::{ErdTableNode, render_erd_panel};
use crate::history_panel::render_history_panel;
use crate::navigator::render_navigator;
use crate::result_table::QueryResultDelegate;
use crate::structure_panel::{TableStructure, render_structure_panel};
use crate::tabs::{QueryTab, render_tabs_bar};
use crate::toolbar::render_toolbar;
use crate::value_inspector::render_value_inspector;
use ferrumdb_core::{
    ColumnInfo, ConnectionConfig, ConnectionId, ConnectionStore, DriverKind, DriverRegistry,
    QueryHistory, QueryHistoryEntry, ResultSet, SchemaInfo, Session, TableInfo, export_csv,
    export_json, export_sql_inserts,
};
use ferrumdb_drivers::register_builtin_drivers;
use ferrumdb_sql::{StatementKind, format_sql, generate_table_ddl, parse_script};
use gpui_kit::component::input::{Editor, EditorState, InputState};
use gpui_kit::component::table::{DataTable, TableState};
use gpui_kit::component::{ActiveTheme as _, TitleBar, h_resizable, resizable_panel, v_resizable};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::runtime::Runtime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BottomViewMode {
    Data,
    Structure,
    Erd,
}

pub struct FerrumDbApp {
    rt: Arc<Runtime>,
    registry: DriverRegistry,
    store: ConnectionStore,
    connections: Vec<ConnectionConfig>,
    active_connection_id: ConnectionId,
    session: Arc<dyn Session>,
    schemas: Vec<SchemaInfo>,
    active_schema: Option<String>,
    tables: Vec<TableInfo>,
    table_filter: Entity<InputState>,
    expanded_columns: HashMap<String, Vec<ColumnInfo>>,
    tabs: Vec<QueryTab>,
    active_tab: usize,
    next_tab_number: usize,
    result_table: Entity<TableState<QueryResultDelegate>>,
    bottom_view: BottomViewMode,
    selected_structure: Option<TableStructure>,
    erd_nodes: Vec<ErdTableNode>,
    connection_form: ConnectionFormState,
    history: QueryHistory,
    history_open: bool,
    status_message: String,
}

impl FerrumDbApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let rt = Arc::new(Runtime::new().expect("tokio runtime"));
        let mut registry = DriverRegistry::new();
        register_builtin_drivers(&mut registry);

        let store = ConnectionStore::new(default_connections_path());
        let mut connections = store.load().unwrap_or_default();

        let demo = setup_demo_session(&rt);
        let demo_cfg = ConnectionConfig::sqlite_in_memory("FerrumDB Demo");
        let active_connection_id = demo_cfg.id;
        if connections.is_empty() {
            connections.push(demo_cfg);
        } else {
            connections.insert(0, demo_cfg);
        }

        let initial_editor = cx.new(|cx| EditorState::new(window, cx).default_value(INITIAL_SQL));
        let tabs = vec![QueryTab {
            title: "Query 1".to_string(),
            editor: initial_editor,
        }];

        let result_table = cx.new(|cx| {
            TableState::new(QueryResultDelegate::new(demo.initial_result), window, cx)
                .cell_selectable(true)
                .row_selectable(true)
        });

        let connection_form = ConnectionFormState::new(window, cx);
        let table_filter = cx.new(|cx| InputState::new(window, cx).placeholder("Filtrar tabelas..."));

        Self {
            rt,
            registry,
            store,
            connections,
            active_connection_id,
            session: demo.session,
            schemas: vec![SchemaInfo {
                name: "main".to_string(),
                catalog: None,
            }],
            active_schema: Some("main".to_string()),
            tables: demo.tables,
            table_filter,
            expanded_columns: HashMap::new(),
            tabs,
            active_tab: 0,
            next_tab_number: 2,
            result_table,
            bottom_view: BottomViewMode::Data,
            selected_structure: None,
            erd_nodes: Vec::new(),
            connection_form,
            history: QueryHistory::default(),
            history_open: false,
            status_message: demo.status_message,
        }
    }

    pub fn active_connection(&self) -> Option<&ConnectionConfig> {
        self.connections
            .iter()
            .find(|c| c.id == self.active_connection_id)
    }

    pub fn open_connection_form(&mut self, cx: &mut Context<Self>) {
        self.connection_form.visible = true;
        self.connection_form.test_status = None;
        cx.notify();
    }

    pub fn close_connection_form(&mut self, cx: &mut Context<Self>) {
        self.connection_form.visible = false;
        self.connection_form.test_status = None;
        cx.notify();
    }

    pub fn set_form_driver(&mut self, driver: DriverKind, cx: &mut Context<Self>) {
        self.connection_form.driver = driver;
        self.connection_form.test_status = None;
        cx.notify();
    }

    pub fn test_connection_from_form(&mut self, cx: &mut Context<Self>) {
        let Some(cfg) = self.build_config_from_form(false, cx) else {
            return;
        };

        let result = self.rt.block_on(async {
            let ds = self.registry.connect(cfg).await?;
            ds.test_connection().await
        });

        self.connection_form.test_status = Some(match result {
            Ok(()) => (true, "Conexão testada com sucesso!".to_string()),
            Err(err) => (false, format!("Falha ao testar: {err}")),
        });
        cx.notify();
    }

    pub fn create_connection_from_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cfg) = self.build_config_from_form(true, cx) else {
            return;
        };

        let id = cfg.id;
        self.connections.push(cfg);
        self.persist_connections();
        self.connection_form.visible = false;
        self.connection_form.test_status = None;
        self.switch_connection(id, window, cx);
    }

    fn build_config_from_form(
        &mut self,
        require_name: bool,
        cx: &Context<Self>,
    ) -> Option<ConnectionConfig> {
        let name = self.connection_form.name_input.read(cx).value().to_string();
        let trimmed_name = name.trim();
        if require_name && trimmed_name.is_empty() {
            self.connection_form.test_status =
                Some((false, "Informe um nome para a conexão.".to_string()));
            return None;
        }
        let effective_name = if trimmed_name.is_empty() {
            "Teste"
        } else {
            trimmed_name
        };

        let cfg = match self.connection_form.driver {
            DriverKind::PostgreSql | DriverKind::MySql | DriverKind::MariaDb => {
                let is_mysql = matches!(
                    self.connection_form.driver,
                    DriverKind::MySql | DriverKind::MariaDb
                );
                let host = self.connection_form.host_input.read(cx).value().to_string();
                let port_str = self.connection_form.port_input.read(cx).value().to_string();
                let database = self
                    .connection_form
                    .database_input
                    .read(cx)
                    .value()
                    .to_string();
                let user = self.connection_form.user_input.read(cx).value().to_string();
                let password = self
                    .connection_form
                    .password_input
                    .read(cx)
                    .value()
                    .to_string();

                let default_port = if is_mysql { 3306 } else { 5432 };
                let default_user = if is_mysql { "root" } else { "postgres" };
                let port = port_str.trim().parse::<u16>().unwrap_or(default_port);
                let host_val = if host.trim().is_empty() {
                    "localhost"
                } else {
                    host.trim()
                };
                let user_val = if user.trim().is_empty() {
                    default_user
                } else {
                    user.trim()
                };
                let pass_opt = if password.is_empty() {
                    None
                } else {
                    Some(password)
                };

                if is_mysql {
                    ConnectionConfig::mysql(
                        effective_name,
                        self.connection_form.driver.clone(),
                        host_val,
                        port,
                        database.trim(),
                        user_val,
                        pass_opt,
                    )
                } else {
                    ConnectionConfig::postgres(
                        effective_name,
                        host_val,
                        port,
                        database.trim(),
                        user_val,
                        pass_opt,
                    )
                }
            }
            _ => {
                let path = self.connection_form.path_input.read(cx).value().to_string();
                let trimmed_path = path.trim();
                if trimmed_path.is_empty() || trimmed_path == ":memory:" {
                    ConnectionConfig::sqlite_in_memory(effective_name)
                } else {
                    ConnectionConfig::sqlite_file(effective_name, trimmed_path)
                }
            }
        };

        Some(cfg)
    }

    pub fn switch_connection(
        &mut self,
        id: ConnectionId,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(cfg) = self.connections.iter().find(|c| c.id == id).cloned() else {
            return;
        };

        if cfg.name == "FerrumDB Demo" && cfg.file_path.as_deref() == Some(":memory:") {
            let demo = setup_demo_session(&self.rt);
            self.session = demo.session;
            self.schemas = vec![SchemaInfo {
                name: "main".to_string(),
                catalog: None,
            }];
            self.active_schema = Some("main".to_string());
            self.tables = demo.tables;
            self.active_connection_id = id;
            self.expanded_columns.clear();
            self.status_message = demo.status_message;
            cx.notify();
            return;
        }

        match self.rt.block_on(async {
            let ds = self.registry.connect(cfg.clone()).await?;
            let session = ds.open_session().await?;
            let schemas = session.list_schemas().await.unwrap_or_default();
            let default_schema = schemas.first().map(|s| s.name.clone());
            let tables = session.list_tables(default_schema.as_deref()).await?;
            Ok::<_, ferrumdb_core::DbError>((session, schemas, default_schema, tables))
        }) {
            Ok((session, schemas, default_schema, tables)) => {
                self.session = session;
                self.schemas = schemas;
                self.active_schema = default_schema;
                self.tables = tables;
                self.active_connection_id = id;
                self.expanded_columns.clear();
                self.status_message =
                    format!("Conectado a '{}' ({} tabelas)", cfg.name, self.tables.len());
            }
            Err(err) => {
                self.status_message = format!("Falha ao conectar em '{}': {err}", cfg.name);
            }
        }
        cx.notify();
    }

    pub fn delete_connection(
        &mut self,
        id: ConnectionId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.connections.retain(|c| c.id != id);
        self.persist_connections();
        if self.active_connection_id == id
            && let Some(first_id) = self.connections.first().map(|c| c.id)
        {
            self.switch_connection(first_id, window, cx);
            return;
        }
        cx.notify();
    }

    pub fn select_schema(&mut self, schema: String, cx: &mut Context<Self>) {
        self.active_schema = Some(schema);
        self.expanded_columns.clear();
        self.refresh_tables();
        self.status_message = format!(
            "Schema '{}' ({} tabelas)",
            self.active_schema.as_deref().unwrap_or(""),
            self.tables.len()
        );
        cx.notify();
    }

    pub fn select_tab(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.tabs.len() {
            self.active_tab = idx;
            cx.notify();
        }
    }

    pub fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = format!("Query {}", self.next_tab_number);
        self.next_tab_number += 1;
        let editor = cx.new(|cx| EditorState::new(window, cx));
        self.tabs.push(QueryTab { title, editor });
        self.active_tab = self.tabs.len() - 1;
        cx.notify();
    }

    pub fn close_tab(&mut self, idx: usize, cx: &mut Context<Self>) {
        if self.tabs.len() <= 1 || idx >= self.tabs.len() {
            return;
        }
        self.tabs.remove(idx);
        if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        }
        cx.notify();
    }

    pub fn toggle_table_columns(&mut self, table_name: &str, cx: &mut Context<Self>) {
        if self.expanded_columns.remove(table_name).is_some() {
            cx.notify();
            return;
        }

        let schema = self.active_schema.as_deref();
        match self
            .rt
            .block_on(self.session.list_columns(schema, table_name))
        {
            Ok(cols) => {
                self.expanded_columns.insert(table_name.to_string(), cols);
            }
            Err(err) => {
                self.status_message = format!("Erro ao listar colunas de {table_name}: {err}");
            }
        }
        cx.notify();
    }

    pub fn open_table_preview(
        &mut self,
        query: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Extract table name when opening from navigator so Structure tab stays in sync.
        if let Some(table_name) = query
            .split('"')
            .nth(1)
            .map(ToString::to_string)
        {
            self.load_table_structure(&table_name);
        }
        self.load_sql_into_active_tab(query, window, cx);
        self.run_sql(window, cx);
    }

    pub fn set_bottom_view(&mut self, mode: BottomViewMode, cx: &mut Context<Self>) {
        self.bottom_view = mode;
        if mode == BottomViewMode::Erd {
            self.load_erd_diagram();
        }
        cx.notify();
    }

    fn load_table_structure(&mut self, table_name: &str) {
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        let schema = self.active_schema.as_deref();
        if let Ok((columns, indexes, foreign_keys)) = self.rt.block_on(async {
            let cols = self.session.list_columns(schema, table_name).await?;
            let idxs = self.session.list_indexes(schema, table_name).await?;
            let fks = self.session.list_foreign_keys(schema, table_name).await?;
            Ok::<_, ferrumdb_core::DbError>((cols, idxs, fks))
        }) {
            let ddl = generate_table_ddl(
                &driver,
                schema,
                table_name,
                &columns,
                &indexes,
                &foreign_keys,
            );
            self.selected_structure = Some(TableStructure {
                table_name: table_name.to_string(),
                columns,
                indexes,
                foreign_keys,
                ddl,
            });
        }
    }

    fn load_erd_diagram(&mut self) {
        let schema = self.active_schema.as_deref();
        let table_names: Vec<String> = self.tables.iter().map(|t| t.name.clone()).collect();
        let mut nodes = Vec::with_capacity(table_names.len());
        for name in table_names {
            let cols = self
                .rt
                .block_on(self.session.list_columns(schema, &name))
                .unwrap_or_default();
            let fks = self
                .rt
                .block_on(self.session.list_foreign_keys(schema, &name))
                .unwrap_or_default();
            nodes.push(ErdTableNode {
                name,
                columns: cols,
                foreign_keys: fks,
            });
        }
        self.erd_nodes = nodes;
    }

    pub fn load_sql_into_active_tab(
        &mut self,
        sql: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(tab) = self.tabs.get(self.active_tab) {
            tab.editor.update(cx, |editor, cx| {
                editor.set_value(sql, window, cx);
            });
            cx.notify();
        }
    }

    pub fn run_sql(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(active) = self.tabs.get(self.active_tab) else {
            return;
        };
        let sql = active.editor.read(cx).value().to_string();
        let conn_name = self
            .active_connection()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Unknown".to_string());
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);

        let parsed = match parse_script(&sql, &driver) {
            Ok(stmts) if !stmts.is_empty() => stmts,
            Ok(_) => {
                self.status_message = "Nenhum comando SQL encontrado.".to_string();
                cx.notify();
                return;
            }
            Err(err) => {
                self.record_history(&conn_name, &sql, 0, 0, false, Some(err.to_string()));
                self.status_message = format!("Erro de sintaxe: {err}");
                cx.notify();
                return;
            }
        };

        let mut last_result: Option<ResultSet> = None;
        let mut total_affected = 0u64;
        let mut total_ms = 0u64;

        for stmt in &parsed {
            match stmt.kind {
                StatementKind::Query => {
                    match self.rt.block_on(self.session.query(&stmt.sql, Some(1000))) {
                        Ok(rs) => {
                            total_ms += rs.stats.elapsed_ms;
                            last_result = Some(rs);
                        }
                        Err(err) => {
                            self.record_history(
                                &conn_name,
                                &sql,
                                total_ms,
                                0,
                                false,
                                Some(err.to_string()),
                            );
                            self.status_message = format!("Erro na consulta: {err}");
                            cx.notify();
                            return;
                        }
                    }
                }
                _ => match self.rt.block_on(self.session.execute(&stmt.sql)) {
                    Ok(stats) => {
                        total_affected += stats.rows_affected;
                        total_ms += stats.elapsed_ms;
                    }
                    Err(err) => {
                        self.record_history(
                            &conn_name,
                            &sql,
                            total_ms,
                            0,
                            false,
                            Some(err.to_string()),
                        );
                        self.status_message = format!("Erro ao executar: {err}");
                        cx.notify();
                        return;
                    }
                },
            }
        }

        if let Some(rs) = last_result {
            let rows = rs.row_count();
            self.record_history(&conn_name, &sql, total_ms, rows, true, None);
            self.result_table.update(cx, |table, cx| {
                table.delegate_mut().set_result(rs);
                table.refresh(cx);
            });
            self.status_message = format!("{rows} linhas retornadas em {total_ms} ms");
        } else {
            self.record_history(
                &conn_name,
                &sql,
                total_ms,
                total_affected as usize,
                true,
                None,
            );
            self.status_message = format!("{total_affected} linhas afetadas em {total_ms} ms");
        }

        self.refresh_tables();
        cx.notify();
    }

    pub fn toggle_history_panel(&mut self, cx: &mut Context<Self>) {
        self.history_open = !self.history_open;
        cx.notify();
    }

    pub fn refresh_schema_action(&mut self, cx: &mut Context<Self>) {
        self.refresh_tables();
        self.expanded_columns.clear();
        self.status_message = format!("Schema atualizado ({} tabelas)", self.tables.len());
        cx.notify();
    }

    pub fn format_active_sql(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(active) = self.tabs.get(self.active_tab) else {
            return;
        };
        let raw = active.editor.read(cx).value().to_string();
        let formatted = format_sql(&raw);
        active.editor.update(cx, |editor, cx| {
            editor.set_value(formatted, window, cx);
        });
        self.status_message = "SQL formatado.".to_string();
        cx.notify();
    }

    pub fn copy_text_to_clipboard(&mut self, text: String, label: &str, cx: &mut Context<Self>) {
        let bytes = text.len();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.status_message = format!("{label} ({bytes} bytes)");
        cx.notify();
    }

    pub fn export_current_csv(&mut self, cx: &mut Context<Self>) {
        let result = self.result_table.read(cx).delegate().result().clone();
        let csv_text = export_csv(&result);
        let bytes = csv_text.len();
        cx.write_to_clipboard(ClipboardItem::new_string(csv_text));
        self.status_message = format!("CSV copiado para a área de transferência ({bytes} bytes)");
        cx.notify();
    }

    pub fn export_current_json(&mut self, cx: &mut Context<Self>) {
        let result = self.result_table.read(cx).delegate().result().clone();
        match export_json(&result) {
            Ok(json_text) => {
                let bytes = json_text.len();
                cx.write_to_clipboard(ClipboardItem::new_string(json_text));
                self.status_message =
                    format!("JSON copiado para a área de transferência ({bytes} bytes)");
            }
            Err(err) => {
                self.status_message = format!("Erro ao serializar JSON: {err}");
            }
        }
        cx.notify();
    }

    pub fn export_current_sql(&mut self, cx: &mut Context<Self>) {
        let result = self.result_table.read(cx).delegate().result().clone();
        let sql_text = export_sql_inserts("exported_table", &result);
        if sql_text.is_empty() {
            self.status_message = "Nenhum dado para exportar como SQL.".to_string();
        } else {
            let bytes = sql_text.len();
            cx.write_to_clipboard(ClipboardItem::new_string(sql_text));
            self.status_message =
                format!("INSERTs SQL copiados para a área de transferência ({bytes} bytes)");
        }
        cx.notify();
    }

    fn record_history(
        &mut self,
        connection_name: &str,
        sql: &str,
        elapsed_ms: u64,
        rows_count: usize,
        success: bool,
        error: Option<String>,
    ) {
        self.history.push(QueryHistoryEntry {
            connection_name: connection_name.to_string(),
            sql: sql.to_string(),
            elapsed_ms,
            rows_count,
            success,
            error,
        });
    }

    fn refresh_tables(&mut self) {
        let schema = self.active_schema.as_deref();
        if let Ok(tables) = self.rt.block_on(self.session.list_tables(schema)) {
            self.tables = tables;
        }
    }

    fn persist_connections(&self) {
        let to_save: Vec<ConnectionConfig> = self
            .connections
            .iter()
            .filter(|c| !(c.name == "FerrumDB Demo" && c.file_path.as_deref() == Some(":memory:")))
            .cloned()
            .collect();
        let _ = self.store.save(&to_save);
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
            .children([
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
            }));

        let selected_cell = self.result_table.read(cx).selected_cell();
        let result_snapshot = self.result_table.read(cx).delegate().result().clone();
        let value_inspector = if self.bottom_view == BottomViewMode::Data {
            render_value_inspector(&result_snapshot, selected_cell, cx)
        } else {
            None
        };

        let bottom_content = match self.bottom_view {
            BottomViewMode::Data => div()
                .flex()
                .flex_col()
                .flex_1()
                .overflow_hidden()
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
                .child(render_structure_panel(self.selected_structure.as_ref(), cx))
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
                let is_exec_chord = (event.keystroke.modifiers.control
                    || event.keystroke.modifiers.platform)
                    && event.keystroke.key == "enter";
                if is_exec_chord {
                    this.run_sql(window, cx);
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
    if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home)
            .join(".config")
            .join("ferrumdb")
            .join("connections.json")
    } else {
        PathBuf::from("ferrumdb_connections.json")
    }
}
