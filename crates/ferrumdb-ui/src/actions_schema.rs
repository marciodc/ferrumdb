use crate::app::{BottomViewMode, FerrumDbApp};
use crate::dashboard_panel::DashboardMetrics;
use crate::erd_panel::ErdTableNode;
use crate::structure_panel::TableStructure;
use ferrumdb_core::DriverKind;
use ferrumdb_sql::generate_table_ddl;
use gpui_kit::*;

impl FerrumDbApp {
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
        if let Some(table_name) = query.split('"').nth(1).map(ToString::to_string) {
            self.load_table_structure(&table_name);
        }
        self.load_sql_into_active_tab(query, window, cx);
        self.run_sql(window, cx);
    }

    pub fn set_bottom_view(&mut self, mode: BottomViewMode, cx: &mut Context<Self>) {
        self.bottom_view = mode;
        if mode == BottomViewMode::Erd {
            self.load_erd_diagram();
        } else if mode == BottomViewMode::Dashboard {
            self.load_dashboard_metrics();
        }
        cx.notify();
    }

    pub fn inspect_table_structure(&mut self, table_name: &str, cx: &mut Context<Self>) {
        self.load_table_structure(table_name);
        self.bottom_view = BottomViewMode::Structure;
        self.status_message = format!("Estrutura de '{table_name}' carregada.");
        cx.notify();
    }

    pub fn refresh_schema_action(&mut self, cx: &mut Context<Self>) {
        self.refresh_tables();
        self.expanded_columns.clear();
        self.status_message = format!("Schema atualizado ({} tabelas)", self.tables.len());
        cx.notify();
    }

    pub(crate) fn refresh_tables(&mut self) {
        let schema = self.active_schema.as_deref();
        if let Ok(tables) = self.rt.block_on(self.session.list_tables(schema)) {
            self.tables = tables;
            self.sync_completion_catalog();
        }
    }

    pub(crate) fn sync_completion_catalog(&self) {
        let schema = self.active_schema.as_deref();
        let table_names: Vec<String> = self.tables.iter().map(|t| t.name.clone()).collect();
        let mut columns = Vec::new();
        for tbl in &table_names {
            if let Ok(cols) = self.rt.block_on(self.session.list_columns(schema, tbl)) {
                for c in cols {
                    columns.push((tbl.clone(), c.name, c.type_name));
                }
            }
        }
        if let Ok(mut shared) = self.completion_catalog.write() {
            shared.tables = table_names;
            shared.columns = columns;
        }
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

    pub(crate) fn load_erd_diagram(&mut self) {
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

    pub(crate) fn load_dashboard_metrics(&mut self) {
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        let driver_name = driver.display_name().to_string();

        let version_sql = match driver {
            DriverKind::Sqlite => "SELECT sqlite_version()",
            DriverKind::PostgreSql | DriverKind::MySql | DriverKind::MariaDb => "SELECT version()",
            _ => "SELECT 'N/A'",
        };
        let server_version = self
            .rt
            .block_on(self.session.query(version_sql, Some(1)))
            .ok()
            .and_then(|rs| rs.rows.first().and_then(|r| r.first()).cloned())
            .map(|v| v.display_string())
            .unwrap_or_else(|| "Desconhecida".to_string());

        let schema = self.active_schema.as_deref();
        let total_tables = self.tables.iter().filter(|t| !t.is_view).count();
        let total_views = self.tables.iter().filter(|t| t.is_view).count();
        let mut total_columns = 0usize;
        let mut total_indexes = 0usize;
        let mut total_fks = 0usize;
        let mut table_column_counts = Vec::with_capacity(self.tables.len());

        for tbl in &self.tables {
            let cols = self
                .rt
                .block_on(self.session.list_columns(schema, &tbl.name))
                .unwrap_or_default();
            let idxs = self
                .rt
                .block_on(self.session.list_indexes(schema, &tbl.name))
                .unwrap_or_default();
            let fks = self
                .rt
                .block_on(self.session.list_foreign_keys(schema, &tbl.name))
                .unwrap_or_default();

            total_columns += cols.len();
            total_indexes += idxs.len();
            total_fks += fks.len();
            table_column_counts.push((tbl.name.clone(), cols.len()));
        }
        table_column_counts.sort_by(|a, b| b.1.cmp(&a.1));

        let queries_run = self.history.entries().len();
        let successes = self.history.entries().iter().filter(|e| e.success).count();
        let success_rate_pct = if queries_run == 0 {
            100
        } else {
            (successes * 100) / queries_run
        };
        let total_ms: u64 = self.history.entries().iter().map(|e| e.elapsed_ms).sum();
        let avg_elapsed_ms = if queries_run == 0 {
            0
        } else {
            total_ms / (queries_run as u64)
        };

        self.dashboard_metrics = Some(DashboardMetrics {
            driver_name,
            server_version,
            total_tables,
            total_views,
            total_columns,
            total_indexes,
            total_fks,
            table_column_counts,
            queries_run,
            success_rate_pct,
            avg_elapsed_ms,
        });
    }
}
