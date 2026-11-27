use crate::demo::{INITIAL_SQL, setup_demo_session};
use crate::navigator::render_navigator;
use crate::result_table::QueryResultDelegate;
use crate::tabs::{QueryTab, render_tabs_bar};
use crate::toolbar::render_toolbar;
use ferrumdb_core::{
    ColumnInfo, DriverKind, ResultSet, Session, TableInfo, export_csv, export_json,
};
use ferrumdb_sql::{StatementKind, parse_script};
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::component::table::{DataTable, TableState};
use gpui_kit::component::{ActiveTheme as _, h_resizable, resizable_panel, v_resizable};
use gpui_kit::*;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::runtime::Runtime;

pub struct FerrumDbApp {
    rt: Arc<Runtime>,
    session: Arc<dyn Session>,
    tables: Vec<TableInfo>,
    expanded_columns: HashMap<String, Vec<ColumnInfo>>,
    tabs: Vec<QueryTab>,
    active_tab: usize,
    next_tab_number: usize,
    result_table: Entity<TableState<QueryResultDelegate>>,
    status_message: String,
}

impl FerrumDbApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let rt = Arc::new(Runtime::new().expect("tokio runtime"));
        let demo = setup_demo_session(&rt);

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

        Self {
            rt,
            session: demo.session,
            tables: demo.tables,
            expanded_columns: HashMap::new(),
            tabs,
            active_tab: 0,
            next_tab_number: 2,
            result_table,
            status_message: demo.status_message,
        }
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

        match self.rt.block_on(self.session.list_columns(None, table_name)) {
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
        if let Some(tab) = self.tabs.get(self.active_tab) {
            tab.editor.update(cx, |editor, cx| {
                editor.set_value(query, window, cx);
            });
            self.run_sql(window, cx);
        }
    }

    pub fn run_sql(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(active) = self.tabs.get(self.active_tab) else {
            return;
        };
        let sql = active.editor.read(cx).value().to_string();
        let parsed = match parse_script(&sql, &DriverKind::Sqlite) {
            Ok(stmts) if !stmts.is_empty() => stmts,
            Ok(_) => {
                self.status_message = "Nenhum comando SQL encontrado.".to_string();
                cx.notify();
                return;
            }
            Err(err) => {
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
                        self.status_message = format!("Erro ao executar: {err}");
                        cx.notify();
                        return;
                    }
                },
            }
        }

        if let Some(rs) = last_result {
            let rows = rs.row_count();
            self.result_table.update(cx, |table, cx| {
                table.delegate_mut().set_result(rs);
                table.refresh(cx);
            });
            self.status_message = format!("{rows} linhas retornadas em {total_ms} ms");
        } else {
            self.status_message = format!("{total_affected} linhas afetadas em {total_ms} ms");
        }

        self.refresh_tables();
        cx.notify();
    }

    pub fn refresh_schema_action(&mut self, cx: &mut Context<Self>) {
        self.refresh_tables();
        self.expanded_columns.clear();
        self.status_message = format!("Schema atualizado ({} tabelas)", self.tables.len());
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

    fn refresh_tables(&mut self) {
        if let Ok(tables) = self.rt.block_on(self.session.list_tables(None)) {
            self.tables = tables;
        }
    }
}

impl Render for FerrumDbApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let border_color = theme.border;
        let muted = theme.muted_foreground;
        let bg = theme.background;
        let fg = theme.foreground;

        let toolbar = render_toolbar(cx);
        let navigator = render_navigator(&self.tables, &self.expanded_columns, cx);
        let tabs_bar = render_tabs_bar(&self.tabs, self.active_tab, cx);
        let active_editor = self.tabs[self.active_tab].editor.clone();

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(bg)
            .text_color(fg)
            .child(toolbar)
            .child(
                div().flex_1().overflow_hidden().child(
                    h_resizable("main-split")
                        .child(
                            resizable_panel()
                                .size(px(240.))
                                .size_range(px(160.)..px(420.))
                                .child(navigator),
                        )
                        .child(
                            resizable_panel().child(
                                v_resizable("editor-results-split")
                                    .child(
                                        resizable_panel()
                                            .size(px(240.))
                                            .size_range(px(120.)..px(600.))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .size_full()
                                                    .child(tabs_bar)
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .p_2()
                                                            .child(Editor::new(&active_editor)),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        resizable_panel().child(
                                            div().size_full().p_2().child(
                                                DataTable::new(&self.result_table)
                                                    .stripe(true)
                                                    .bordered(true),
                                            ),
                                        ),
                                    ),
                            ),
                        ),
                ),
            )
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
    }
}
