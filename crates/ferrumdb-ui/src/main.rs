mod result_table;

use ferrumdb_core::{
    ConnectionConfig, DriverKind, DriverRegistry, ResultSet, Session, TableInfo, export_csv,
};
use ferrumdb_drivers::register_builtin_drivers;
use ferrumdb_sql::{StatementKind, parse_script};
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::component::table::{DataTable, TableState};
use gpui_kit::component::{
    ActiveTheme as _, Root, h_resizable, resizable_panel, v_resizable,
};
use gpui_kit::*;
use result_table::QueryResultDelegate;
use std::sync::Arc;
use tokio::runtime::Runtime;

const INITIAL_SQL: &str = "SELECT u.id, u.name, u.email, COUNT(o.id) AS total_orders\n\
FROM users u\n\
LEFT JOIN orders o ON o.user_id = u.id\n\
GROUP BY u.id, u.name, u.email\n\
ORDER BY u.id;";

struct FerrumDbApp {
    rt: Arc<Runtime>,
    session: Arc<dyn Session>,
    tables: Vec<TableInfo>,
    sql_editor: Entity<EditorState>,
    result_table: Entity<TableState<QueryResultDelegate>>,
    status_message: String,
    last_csv_preview: Option<String>,
}

impl FerrumDbApp {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let rt = Arc::new(Runtime::new().expect("tokio runtime"));
        let mut registry = DriverRegistry::new();
        register_builtin_drivers(&mut registry);

        let (session, tables, initial_result, status_message) = rt.block_on(async {
            let ds = registry
                .connect(ConnectionConfig::sqlite_in_memory("FerrumDB Demo"))
                .await
                .expect("connect sqlite demo");
            let session = ds.open_session().await.expect("open session");

            // Seed demo schema so the workbench is immediately interactive.
            let _ = session
                .execute(
                    "CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT NOT NULL, email TEXT)",
                )
                .await;
            let _ = session
                .execute(
                    "CREATE TABLE orders (id INTEGER PRIMARY KEY, user_id INTEGER NOT NULL, amount REAL NOT NULL)",
                )
                .await;
            let _ = session
                .execute(
                    "INSERT INTO users (id, name, email) VALUES (1, 'Ada Lovelace', 'ada@ferrumdb.dev'), (2, 'Grace Hopper', 'grace@ferrumdb.dev'), (3, 'Linus Torvalds', NULL)",
                )
                .await;
            let _ = session
                .execute(
                    "INSERT INTO orders (id, user_id, amount) VALUES (10, 1, 149.90), (11, 1, 89.50), (12, 2, 299.00)",
                )
                .await;

            let tables = session.list_tables(None).await.unwrap_or_default();
            let initial_result = session
                .query(INITIAL_SQL, Some(500))
                .await
                .unwrap_or_else(|_| ResultSet::default());
            let status = format!(
                "Conectado (SQLite :memory:) • {} linhas em {} ms",
                initial_result.row_count(),
                initial_result.stats.elapsed_ms
            );
            (session, tables, initial_result, status)
        });

        let sql_editor =
            cx.new(|cx| EditorState::new(window, cx).default_value(INITIAL_SQL));
        let result_table = cx.new(|cx| {
            TableState::new(QueryResultDelegate::new(initial_result), window, cx)
                .cell_selectable(true)
                .row_selectable(true)
        });

        Self {
            rt,
            session,
            tables,
            sql_editor,
            result_table,
            status_message,
            last_csv_preview: None,
        }
    }

    fn run_sql(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let sql = self.sql_editor.read(cx).value().to_string();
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
                StatementKind::Query => match self.rt.block_on(self.session.query(&stmt.sql, Some(1000))) {
                    Ok(rs) => {
                        total_ms += rs.stats.elapsed_ms;
                        last_result = Some(rs);
                    }
                    Err(err) => {
                        self.status_message = format!("Erro na consulta: {err}");
                        cx.notify();
                        return;
                    }
                },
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
            self.status_message =
                format!("{total_affected} linhas afetadas em {total_ms} ms");
        }

        self.refresh_tables();
        cx.notify();
    }

    fn refresh_tables(&mut self) {
        if let Ok(tables) = self.rt.block_on(self.session.list_tables(None)) {
            self.tables = tables;
        }
    }

    fn export_current_csv(&mut self, cx: &mut Context<Self>) {
        let csv = self
            .result_table
            .read(cx)
            .delegate()
            .result()
            .clone();
        let csv_text = export_csv(&csv);
        let bytes = csv_text.len();
        self.last_csv_preview = Some(csv_text);
        self.status_message = format!("CSV gerado em memória ({bytes} bytes)");
        cx.notify();
    }
}

impl Render for FerrumDbApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let border_color = theme.border;
        let muted = theme.muted_foreground;
        let bg_sidebar = theme.sidebar;

        let table_items = self.tables.iter().enumerate().map(|(idx, tbl)| {
            let table_name = tbl.name.clone();
            let query_for_table = format!("SELECT * FROM \"{table_name}\" LIMIT 100;");
            div()
                .id(("nav-table", idx))
                .px_2()
                .py_1()
                .rounded_sm()
                .cursor_pointer()
                .hover(|s| s.bg(theme.accent))
                .on_click(cx.listener(move |this, _, window, cx| {
                    let q = query_for_table.clone();
                    this.sql_editor.update(cx, |editor, cx| {
                        editor.set_value(q, window, cx);
                    });
                    this.run_sql(window, cx);
                }))
                .child(format!("  {table_name}"))
        });

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(border_color)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child("FerrumDB")
                            .child(div().text_sm().text_color(muted).child("SQLite :memory:")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("run-sql")
                                    .label("Executar SQL")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.run_sql(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("refresh-schema")
                                    .label("Atualizar Schema")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.refresh_tables();
                                        this.status_message = format!(
                                            "Schema atualizado ({} tabelas)",
                                            this.tables.len()
                                        );
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("export-csv")
                                    .label("Exportar CSV")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.export_current_csv(cx);
                                    })),
                            ),
                    ),
            )
            .child(
                div().flex_1().overflow_hidden().child(
                    h_resizable("main-split")
                        .child(
                            resizable_panel()
                                .size(px(240.))
                                .size_range(px(160.)..px(420.))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .size_full()
                                        .bg(bg_sidebar)
                                        .p_2()
                                        .gap_1()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(muted)
                                                .px_2()
                                                .py_1()
                                                .child("DATABASE NAVIGATOR"),
                                        )
                                        .child(
                                            div()
                                                .text_sm()
                                                .px_2()
                                                .py_1()
                                                .child("FerrumDB Demo (main)"),
                                        )
                                        .children(table_items),
                                ),
                        )
                        .child(
                            resizable_panel().child(
                                v_resizable("editor-results-split")
                                    .child(
                                        resizable_panel()
                                            .size(px(220.))
                                            .size_range(px(120.)..px(600.))
                                            .child(
                                                div()
                                                    .size_full()
                                                    .p_2()
                                                    .child(Editor::new(&self.sql_editor)),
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

fn main() {
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);

        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            let app = cx.new(|cx| FerrumDbApp::new(window, cx));
            cx.new(|cx| Root::new(app, window, cx))
        })
        .expect("failed to open FerrumDB window");
    });
}
