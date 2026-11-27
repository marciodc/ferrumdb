use crate::app::{BottomViewMode, FerrumDbApp};
use crate::dashboard_panel::DashboardMetrics;
use crate::erd_panel::ErdTableNode;
use crate::structure_panel::{StructureSection, TableStructure};
use ferrumdb_core::{
    ColumnDiff, ColumnInfo, ConnectionId, DriverKind, TableDiff, TableSchemaSnapshot, diff_schemas,
    generate_diff_sql,
};
use ferrumdb_sql::{
    generate_erd_mermaid, generate_insert_template, generate_select_template, generate_table_ddl,
};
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
        table_name: String,
        query: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.load_table_structure(&table_name);
        self.load_sql_into_active_tab(query, window, cx);
        self.run_sql(window, cx);
    }

    pub fn set_structure_section(
        &mut self,
        section: StructureSection,
        cx: &mut Context<Self>,
    ) {
        self.structure_section = section;
        cx.notify();
    }

    pub fn refresh_active_table_structure(&mut self, cx: &mut Context<Self>) {
        if let Some(tbl) = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
        {
            self.load_table_structure(&tbl);
            self.status_message = format!("Propriedades de '{tbl}' atualizadas.");
            cx.notify();
        }
    }

    pub fn set_bottom_view(&mut self, mode: BottomViewMode, cx: &mut Context<Self>) {
        self.bottom_view = mode;
        if mode == BottomViewMode::Erd {
            self.load_erd_diagram();
        } else if mode == BottomViewMode::Dashboard {
            self.load_dashboard_metrics();
        } else if mode == BottomViewMode::Compare && self.compare_baseline.is_some() {
            self.refresh_compare_diffs();
        }
        cx.notify();
    }

    pub fn inspect_table_structure(&mut self, table_name: &str, cx: &mut Context<Self>) {
        self.load_table_structure(table_name);
        self.bottom_view = BottomViewMode::Structure;
        self.status_message = format!("Estrutura de '{table_name}' carregada.");
        cx.notify();
    }

    pub fn count_table_rows(&mut self, table_name: &str, cx: &mut Context<Self>) {
        let escaped = table_name.replace('"', "\"\"");
        let sql = match self.active_schema.as_deref() {
            Some(s) if s != "main" => {
                format!(
                    "SELECT COUNT(*) AS total FROM \"{}\".\"{escaped}\"",
                    s.replace('"', "\"\"")
                )
            }
            _ => format!("SELECT COUNT(*) AS total FROM \"{escaped}\""),
        };
        match self.rt.block_on(self.session.query(&sql, Some(1))) {
            Ok(rs) => {
                let count = rs
                    .rows
                    .first()
                    .and_then(|r| r.first())
                    .map(|v| v.display_string())
                    .unwrap_or_else(|| "0".to_string());
                self.status_message = format!("Tabela '{table_name}': {count} registro(s).");
            }
            Err(err) => {
                self.status_message = format!("Erro ao contar '{table_name}': {err}");
            }
        }
        cx.notify();
    }

    pub fn refresh_schema_action(&mut self, cx: &mut Context<Self>) {
        self.refresh_tables();
        self.expanded_columns.clear();
        self.status_message = format!("Schema atualizado ({} tabelas)", self.tables.len());
        cx.notify();
    }

    pub fn clear_table_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.table_filter.update(cx, |input, cx| {
            input.set_value(String::new(), window, cx);
        });
        self.status_message = "Filtro de tabelas limpo.".to_string();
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
        table_column_counts.sort_by_key(|a| std::cmp::Reverse(a.1));

        let queries_run = self.history.entries().len();
        let successes = self.history.entries().iter().filter(|e| e.success).count();
        let success_rate_pct = (successes * 100).checked_div(queries_run).unwrap_or(100);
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

    pub fn refresh_dashboard_action(&mut self, cx: &mut Context<Self>) {
        self.load_dashboard_metrics();
        self.status_message = "Métricas do Dashboard atualizadas.".to_string();
        cx.notify();
    }

    pub fn copy_dashboard_summary(&mut self, cx: &mut Context<Self>) {
        let Some(m) = &self.dashboard_metrics else {
            self.status_message = "Nenhuma métrica carregada para copiar.".to_string();
            cx.notify();
            return;
        };
        let summary = format!(
            "# FerrumDB Dashboard\n\
             - **Motor:** {} ({})\n\
             - **Tabelas / Views:** {} tabelas, {} views ({} colunas)\n\
             - **Índices / FKs:** {} índices, {} chaves estrangeiras\n\
             - **Sessão SQL:** {} queries ({}% sucesso, {} ms médio)\n",
            m.driver_name,
            m.server_version,
            m.total_tables,
            m.total_views,
            m.total_columns,
            m.total_indexes,
            m.total_fks,
            m.queries_run,
            m.success_rate_pct,
            m.avg_elapsed_ms
        );
        cx.write_to_clipboard(ClipboardItem::new_string(summary));
        self.status_message = "Resumo do Dashboard copiado para a área de transferência.".to_string();
        cx.notify();
    }

    fn current_compare_label(&self) -> String {
        let conn_name = self
            .active_connection()
            .map(|c| c.name.as_str())
            .unwrap_or("Conexão");
        match self.active_schema.as_deref() {
            Some(schema) => format!("{conn_name} ({schema})"),
            None => conn_name.to_string(),
        }
    }

    fn capture_current_schema_snapshots(&self) -> Vec<TableSchemaSnapshot> {
        let schema = self.active_schema.as_deref();
        self.tables
            .iter()
            .filter(|t| !t.is_view)
            .map(|tbl| {
                let columns = self
                    .rt
                    .block_on(self.session.list_columns(schema, &tbl.name))
                    .unwrap_or_default();
                TableSchemaSnapshot {
                    name: tbl.name.clone(),
                    columns,
                }
            })
            .collect()
    }

    fn refresh_compare_diffs(&mut self) {
        if let Some((_, base_snaps)) = &self.compare_baseline {
            let current_snaps = self.capture_current_schema_snapshots();
            self.compare_diffs = diff_schemas(base_snaps, &current_snaps);
            self.compare_target_label = Some(self.current_compare_label());
        }
    }

    pub fn capture_compare_baseline(&mut self, cx: &mut Context<Self>) {
        let label = self.current_compare_label();
        let snapshots = self.capture_current_schema_snapshots();
        let count = snapshots.len();
        self.compare_baseline = Some((label.clone(), snapshots));
        self.compare_target_label = Some(label.clone());
        self.compare_diffs.clear();
        self.status_message = format!("Baseline capturado: {label} ({count} tabelas).");
        cx.notify();
    }

    pub fn run_compare_against_baseline(&mut self, cx: &mut Context<Self>) {
        if self.compare_baseline.is_none() {
            self.status_message = "Capture um baseline primeiro para comparar.".to_string();
            cx.notify();
            return;
        }
        self.refresh_compare_diffs();
        let base_label = self
            .compare_baseline
            .as_ref()
            .map(|(l, _)| l.as_str())
            .unwrap_or("baseline");
        self.status_message = format!(
            "Comparação com '{base_label}': {} diferença(s).",
            self.compare_diffs.len()
        );
        cx.notify();
    }

    pub fn compare_against_connection(&mut self, conn_id: ConnectionId, cx: &mut Context<Self>) {
        let Some(cfg) = self.connections.iter().find(|c| c.id == conn_id).cloned() else {
            return;
        };
        let label = format!("{} ({})", cfg.name, cfg.driver.display_name());
        let res = self.rt.block_on(async {
            let ds = self.registry.connect(cfg).await?;
            let session = ds.open_session().await?;
            let tables = session.list_tables(None).await?;
            let mut snaps = Vec::new();
            for tbl in tables.into_iter().filter(|t| !t.is_view) {
                let columns = session.list_columns(None, &tbl.name).await?;
                snaps.push(TableSchemaSnapshot {
                    name: tbl.name,
                    columns,
                });
            }
            Ok::<_, ferrumdb_core::DbError>(snaps)
        });

        match res {
            Ok(snaps) => {
                self.compare_baseline = Some((label.clone(), snaps));
                self.refresh_compare_diffs();
                self.status_message = format!(
                    "Comparado '{label}' vs atual: {} diferença(s).",
                    self.compare_diffs.len()
                );
            }
            Err(err) => {
                self.status_message = format!("Erro ao conectar em '{label}' para diff: {err}");
            }
        }
        cx.notify();
    }

    pub fn copy_compare_summary(&mut self, cx: &mut Context<Self>) {
        let Some((base_label, _)) = &self.compare_baseline else {
            self.status_message = "Nenhum baseline capturado para copiar.".to_string();
            cx.notify();
            return;
        };

        let target_label = self.compare_target_label.as_deref().unwrap_or("-");
        let mut out = format!("Schema Diff: {base_label} -> {target_label}\n");
        if self.compare_diffs.is_empty() {
            out.push_str("Nenhuma diferença estrutural.\n");
        } else {
            for diff in &self.compare_diffs {
                match diff {
                    TableDiff::Added(name) => out.push_str(&format!("+ Tabela: {name}\n")),
                    TableDiff::Removed(name) => out.push_str(&format!("- Tabela: {name}\n")),
                    TableDiff::Modified {
                        table,
                        column_diffs,
                    } => {
                        out.push_str(&format!("~ Tabela: {table}\n"));
                        for cd in column_diffs {
                            match cd {
                                ColumnDiff::Added(c) => out.push_str(&format!("  + {c}\n")),
                                ColumnDiff::Removed(c) => out.push_str(&format!("  - {c}\n")),
                                ColumnDiff::Modified {
                                    column,
                                    left_type,
                                    right_type,
                                    left_nullable,
                                    right_nullable,
                                } => out.push_str(&format!(
                                    "  ~ {column}: {left_type} (null={left_nullable}) -> {right_type} (null={right_nullable})\n"
                                )),
                            }
                        }
                    }
                }
            }
        }

        cx.write_to_clipboard(ClipboardItem::new_string(out));
        self.status_message = "Relatório de Schema Diff copiado.".to_string();
        cx.notify();
    }

    pub fn open_compare_diff_sql(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.compare_baseline.is_none() {
            self.status_message = "Capture um baseline primeiro para gerar o SQL Diff.".to_string();
            cx.notify();
            return;
        }
        self.refresh_compare_diffs();
        let right = self.capture_current_schema_snapshots();
        let sql = generate_diff_sql(&self.compare_diffs, &right);
        self.new_tab(window, cx);
        self.load_sql_into_active_tab(sql, window, cx);
        self.status_message =
            "Script SQL de migração (Schema Diff) aberto em nova aba.".to_string();
        cx.notify();
    }

    pub fn copy_erd_mermaid(&mut self, cx: &mut Context<Self>) {
        let data: Vec<_> = self
            .erd_nodes
            .iter()
            .map(|n| (n.name.clone(), n.columns.clone(), n.foreign_keys.clone()))
            .collect();
        let out = generate_erd_mermaid(&data);
        cx.write_to_clipboard(ClipboardItem::new_string(out));
        self.status_message =
            "Diagrama ER Mermaid copiado para a área de transferência.".to_string();
        cx.notify();
    }

    pub fn open_select_template_for_table(
        &mut self,
        table_name: &str,
        columns: &[ColumnInfo],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        let sql = generate_select_template(
            &driver,
            self.active_schema.as_deref(),
            table_name,
            columns,
            self.max_rows,
        );
        self.new_tab(window, cx);
        self.load_sql_into_active_tab(sql, window, cx);
        self.status_message = format!("Template SELECT gerado para '{table_name}'.");
        cx.notify();
    }

    pub fn open_insert_template_for_table(
        &mut self,
        table_name: &str,
        columns: &[ColumnInfo],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        let sql = generate_insert_template(
            &driver,
            self.active_schema.as_deref(),
            table_name,
            columns,
        );
        self.new_tab(window, cx);
        self.load_sql_into_active_tab(sql, window, cx);
        self.status_message = format!("Template INSERT gerado para '{table_name}'.");
        cx.notify();
    }

    pub fn open_table_sql_template_by_name(
        &mut self,
        table_name: &str,
        is_insert: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let schema = self.active_schema.as_deref();
        let cols = self
            .rt
            .block_on(self.session.list_columns(schema, table_name))
            .unwrap_or_default();
        if is_insert {
            self.open_insert_template_for_table(table_name, &cols, window, cx);
        } else {
            self.open_select_template_for_table(table_name, &cols, window, cx);
        }
    }

    pub fn open_full_schema_ddl(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        let schema = self.active_schema.as_deref();
        let mut script = String::from("-- FerrumDB Full Schema DDL Export\n\n");
        let mut count = 0usize;

        for tbl in &self.tables {
            if tbl.is_view {
                continue;
            }
            if let Ok((cols, idxs, fks)) = self.rt.block_on(async {
                let cols = self.session.list_columns(schema, &tbl.name).await?;
                let idxs = self.session.list_indexes(schema, &tbl.name).await?;
                let fks = self.session.list_foreign_keys(schema, &tbl.name).await?;
                Ok::<_, ferrumdb_core::DbError>((cols, idxs, fks))
            }) {
                let ddl = generate_table_ddl(&driver, schema, &tbl.name, &cols, &idxs, &fks);
                script.push_str(&ddl);
                script.push_str("\n\n");
                count += 1;
            }
        }

        self.new_tab(window, cx);
        self.load_sql_into_active_tab(script, window, cx);
        self.status_message = format!("DDL completo exportado ({count} tabelas) em nova aba.");
        cx.notify();
    }
}
