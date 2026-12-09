use crate::app::{BottomViewMode, FerrumDbApp, NavObjectKind};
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
    pub fn toggle_nav_object_folder(
        &mut self,
        kind: crate::app::NavObjectKind,
        cx: &mut Context<Self>,
    ) {
        if self.nav_expanded.contains(&kind) {
            self.nav_expanded.remove(&kind);
            cx.notify();
            return;
        }
        self.nav_expanded.insert(kind);
        if !self.nav_objects.contains_key(&kind) {
            self.load_nav_object_folder(kind);
        }
        cx.notify();
    }

    pub(crate) fn load_nav_object_folder(&mut self, kind: crate::app::NavObjectKind) {
        use crate::app::NavObjectKind;
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(ferrumdb_core::DriverKind::Sqlite);
        let schema = self
            .active_schema
            .clone()
            .unwrap_or_else(|| "public".to_string())
            .replace('\'', "''");

        let sql_opt = match driver {
            ferrumdb_core::DriverKind::PostgreSql => Some(match kind {
                NavObjectKind::Indexes => format!(
                    "SELECT indexname FROM pg_indexes WHERE schemaname = '{schema}' ORDER BY indexname;"
                ),
                NavObjectKind::Sequences => format!(
                    "SELECT sequence_name FROM information_schema.sequences WHERE sequence_schema = '{schema}' ORDER BY sequence_name;"
                ),
                NavObjectKind::Functions => format!(
                    "SELECT routine_name FROM information_schema.routines WHERE routine_schema = '{schema}' ORDER BY routine_name;"
                ),
                NavObjectKind::Triggers => format!(
                    "SELECT trigger_name FROM information_schema.triggers WHERE trigger_schema = '{schema}' ORDER BY trigger_name;"
                ),
                NavObjectKind::Types => format!(
                    "SELECT t.typname FROM pg_type t JOIN pg_namespace n ON n.oid = t.typnamespace WHERE n.nspname = '{schema}' AND t.typtype IN ('e','c','d') ORDER BY t.typname;"
                ),
                NavObjectKind::Roles => {
                    "SELECT rolname FROM pg_roles ORDER BY rolname;".to_string()
                }
            }),
            ferrumdb_core::DriverKind::MySql | ferrumdb_core::DriverKind::MariaDb => match kind {
                NavObjectKind::Indexes => Some(
                    "SELECT DISTINCT index_name FROM information_schema.statistics WHERE table_schema = DATABASE() ORDER BY index_name;".to_string(),
                ),
                NavObjectKind::Sequences | NavObjectKind::Types => None,
                NavObjectKind::Functions => Some(
                    "SELECT routine_name FROM information_schema.routines WHERE routine_schema = DATABASE() ORDER BY routine_name;".to_string(),
                ),
                NavObjectKind::Triggers => Some(
                    "SELECT trigger_name FROM information_schema.triggers WHERE trigger_schema = DATABASE() ORDER BY trigger_name;".to_string(),
                ),
                NavObjectKind::Roles => Some(
                    "SELECT DISTINCT GRANTEE FROM information_schema.user_privileges ORDER BY GRANTEE;".to_string(),
                ),
            },
            ferrumdb_core::DriverKind::Sqlite => match kind {
                NavObjectKind::Indexes => Some(
                    "SELECT name FROM sqlite_master WHERE type = 'index' ORDER BY name;".to_string(),
                ),
                NavObjectKind::Triggers => Some(
                    "SELECT name FROM sqlite_master WHERE type = 'trigger' ORDER BY name;".to_string(),
                ),
                NavObjectKind::Sequences
                | NavObjectKind::Functions
                | NavObjectKind::Types
                | NavObjectKind::Roles => None,
            },
            _ => None,
        };

        let items = if let Some(sql) = sql_opt {
            match self.rt.block_on(self.session.query(&sql, Some(500))) {
                Ok(rs) => rs
                    .rows
                    .into_iter()
                    .filter_map(|r| r.into_iter().next().map(|v| v.display_string()))
                    .collect(),
                Err(_) => Vec::new(),
            }
        } else {
            Vec::new()
        };
        self.nav_objects.insert(kind, items);
    }

    pub fn select_schema(&mut self, schema: String, cx: &mut Context<Self>) {
        self.active_schema = Some(schema);
        self.expanded_columns.clear();
        self.expanded_table_meta.clear();
        self.nav_objects.clear();
        self.nav_expanded.clear();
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
            self.expanded_table_meta.remove(table_name);
            cx.notify();
            return;
        }

        let schema = self.active_schema.as_deref();
        match self.rt.block_on(async {
            let cols = self.session.list_columns(schema, table_name).await?;
            let idxs = self
                .session
                .list_indexes(schema, table_name)
                .await
                .unwrap_or_default();
            let fks = self
                .session
                .list_foreign_keys(schema, table_name)
                .await
                .unwrap_or_default();
            Ok::<_, ferrumdb_core::DbError>((cols, idxs, fks))
        }) {
            Ok((cols, idxs, fks)) => {
                self.expanded_columns.insert(table_name.to_string(), cols);
                self.expanded_table_meta
                    .insert(table_name.to_string(), (idxs, fks));
            }
            Err(err) => {
                self.status_message = format!("Erro ao listar colunas de {table_name}: {err}");
            }
        }
        cx.notify();
    }

    pub fn inspect_nav_object(
        &mut self,
        kind: NavObjectKind,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        let schema = self.active_schema.as_deref().unwrap_or("public");
        let safe_name = name.replace('\'', "''");
        let safe_schema = schema.replace('\'', "''");
        let sql_opt = match driver {
            DriverKind::PostgreSql => match kind {
                NavObjectKind::Indexes => Some(format!(
                    "SELECT indexdef FROM pg_indexes WHERE schemaname = '{safe_schema}' AND indexname = '{safe_name}';"
                )),
                NavObjectKind::Functions => Some(format!(
                    "SELECT pg_get_functiondef(p.oid) FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace WHERE n.nspname = '{safe_schema}' AND p.proname = '{safe_name}' LIMIT 1;"
                )),
                NavObjectKind::Sequences => Some(format!(
                    "SELECT * FROM pg_sequences WHERE schemaname = '{safe_schema}' AND sequencename = '{safe_name}';"
                )),
                NavObjectKind::Triggers => Some(format!(
                    "SELECT pg_get_triggerdef(t.oid) FROM pg_trigger t JOIN pg_class c ON c.oid = t.tgrelid JOIN pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = '{safe_schema}' AND t.tgname = '{safe_name}' LIMIT 1;"
                )),
                NavObjectKind::Types => Some(format!(
                    "SELECT t.typname, t.typtype, COALESCE(e.enumlabel, '') AS enum_label FROM pg_type t JOIN pg_namespace n ON n.oid = t.typnamespace LEFT JOIN pg_enum e ON e.enumtypid = t.oid WHERE n.nspname = '{safe_schema}' AND t.typname = '{safe_name}' ORDER BY e.enumsortorder;"
                )),
                NavObjectKind::Roles => Some(format!(
                    "SELECT rolname, rolsuper, rolcreaterole, rolcreatedb, rolcanlogin FROM pg_roles WHERE rolname = '{safe_name}';"
                )),
            },
            DriverKind::MySql | DriverKind::MariaDb => match kind {
                NavObjectKind::Indexes => Some(format!(
                    "SELECT table_name, index_name, column_name, non_unique FROM information_schema.statistics WHERE table_schema = DATABASE() AND index_name = '{safe_name}';"
                )),
                NavObjectKind::Functions => Some(format!(
                    "SELECT routine_definition FROM information_schema.routines WHERE routine_schema = DATABASE() AND routine_name = '{safe_name}';"
                )),
                NavObjectKind::Triggers => Some(format!(
                    "SELECT action_statement FROM information_schema.triggers WHERE trigger_schema = DATABASE() AND trigger_name = '{safe_name}';"
                )),
                NavObjectKind::Roles => Some(format!(
                    "SELECT GRANTEE, PRIVILEGE_TYPE, IS_GRANTABLE FROM information_schema.user_privileges WHERE GRANTEE = '{safe_name}';"
                )),
                NavObjectKind::Sequences | NavObjectKind::Types => None,
            },
            DriverKind::Sqlite => Some(format!(
                "SELECT sql FROM sqlite_master WHERE name = '{safe_name}';"
            )),
            _ => None,
        };

        let Some(query_sql) = sql_opt else {
            self.status_message = ferrumdb_core::tf(
                self.preferences.locale,
                "act_sch.inspect_unsupported",
                &[("name", &name)],
            );
            cx.notify();
            return;
        };
        let def_text = match self.rt.block_on(self.session.query(&query_sql, Some(20))) {
            Ok(rs) if !rs.rows.is_empty() => rs
                .rows
                .into_iter()
                .map(|r| {
                    r.into_iter()
                        .map(|v| v.display_string())
                        .collect::<Vec<_>>()
                        .join(" | ")
                })
                .collect::<Vec<_>>()
                .join("\n"),
            Ok(_) => ferrumdb_core::tf(
                self.preferences.locale,
                "act_sch.no_def_found",
                &[("name", &name)],
            ),
            Err(err) => format!("-- Erro ao inspecionar '{name}': {err}"),
        };
        self.new_tab(window, cx);
        self.load_sql_into_active_tab(format!("-- Objeto: {name}\n{def_text}"), window, cx);
        self.status_message = ferrumdb_core::tf(
            self.preferences.locale,
            "act_sch.def_opened",
            &[("name", &name)],
        );
        cx.notify();
    }

    #[allow(dead_code)]
    pub fn navigate_to_foreign_key(
        &mut self,
        to_table: String,
        to_column: String,
        sql_literal: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let where_expr = format!("\"{}\" = {sql_literal}", to_column.replace('"', "\"\""));
        let query = self.qualified_select_where_sql(&to_table, &where_expr);
        self.open_table_preview(to_table, query, window, cx);
        self.grid_sql_filter_active = true;
        self.result_filter.update(cx, |input, cx| {
            input.set_value(where_expr, window, cx);
        });
        cx.notify();
    }

    pub fn open_table_preview(
        &mut self,
        table_name: String,
        query: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.snapshot_active_tab(cx);
        if let Some(existing_idx) = self.tabs.iter().position(|t| {
            matches!(&t.kind, crate::tabs::TabKind::Table { table_name: n, .. } if n == &table_name)
        }) {
            self.select_tab(existing_idx, window, cx);
            return;
        }
        let mut tab = crate::tabs::QueryTab::table(table_name.clone(), query.clone());
        tab.connection_id = Some(self.active_connection_id);
        tab.schema_name = self.active_schema.clone();
        self.tabs.push(tab);
        self.active_tab = self.tabs.len() - 1;
        self.sql_editor_open = false;
        self.pending_grid_sql.clear();
        self.pending_new_row = None;
        self.grid_sql_filter_active = false;
        self.result_filter.update(cx, |input, cx| {
            input.set_value(String::new(), window, cx);
        });
        self.result_table.update(cx, |table, _cx| {
            table.delegate_mut().set_filter("");
        });
        self.grid_offset = 0;
        self.grid_order_by = None;
        let default_max_rows = self.preferences.loaded_max_rows(cx).max(1);
        self.max_rows = default_max_rows;
        self.max_rows_input.update(cx, |input, cx| {
            input.set_value(default_max_rows.to_string(), window, cx);
        });
        self.bottom_view = BottomViewMode::Data;
        self.load_table_preview_async(table_name, query, cx);
        self.persist_workspace(cx);
    }

    pub(crate) fn restore_saved_tables(
        &mut self,
        conn_id: ferrumdb_core::ConnectionId,
        cx: &mut Context<Self>,
    ) {
        if self.pending_restore_tables.is_empty() {
            return;
        }
        let conn_str = conn_id.0.to_string();
        let mut matching = Vec::new();
        let mut remaining = Vec::new();
        for tbl in std::mem::take(&mut self.pending_restore_tables) {
            let conn_matches = tbl
                .connection_id
                .as_deref()
                .is_none_or(|cid| cid == conn_str);
            if conn_matches && self.tables.iter().any(|t| t.name == tbl.table_name) {
                matching.push(tbl);
            } else {
                remaining.push(tbl);
            }
        }
        self.pending_restore_tables = remaining;
        if matching.is_empty() {
            return;
        }
        let mut last_table: Option<(String, String)> = None;
        for tbl in matching {
            let already_open = self.tabs.iter().any(|t| {
                matches!(&t.kind, crate::tabs::TabKind::Table { table_name: n, .. } if n == &tbl.table_name)
            });
            if already_open {
                continue;
            }
            let mut tab = crate::tabs::QueryTab::table(tbl.table_name.clone(), tbl.query.clone());
            tab.connection_id = Some(conn_id);
            tab.schema_name = tbl.schema_name.or_else(|| self.active_schema.clone());
            self.tabs.push(tab);
            last_table = Some((tbl.table_name, tbl.query));
        }
        if let Some((table_name, query)) = last_table {
            self.active_tab = self.tabs.len() - 1;
            self.sql_editor_open = false;
            self.pending_grid_sql.clear();
            self.pending_new_row = None;
            self.grid_sql_filter_active = false;
            self.result_table.update(cx, |table, _cx| {
                table.delegate_mut().set_filter("");
            });
            self.grid_offset = 0;
            self.grid_order_by = None;
            self.bottom_view = BottomViewMode::Data;
            self.load_table_preview_async(table_name, query, cx);
        }
    }

    pub(crate) fn load_table_preview_async(
        &mut self,
        table_name: String,
        query: String,
        cx: &mut Context<Self>,
    ) {
        if let Some(prev) = self.active_query_cursor.take() {
            self.rt.spawn(async move {
                let mut guard = prev.lock().await;
                let _ = guard.close().await;
            });
        }
        self.selected_structure = None;
        self.grid_total_rows = None;
        self.result_table.update(cx, |table, cx| {
            table.delegate_mut().set_result(ferrumdb_core::ResultSet::default());
            table.refresh(cx);
        });
        self.background_loading_label = Some(format!("Abrindo '{table_name}'..."));
        self.status_message = format!("Carregando '{table_name}'...");
        cx.notify();

        let session = self.session.clone();
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        let schema = self.active_schema.clone();
        let max_rows = self.max_rows;
        let auto_count = self.preferences.automatic_row_count;
        let qualified = self.qualified_table_ident(&table_name);
        let count_sql = if auto_count {
            Some(format!("SELECT COUNT(*) FROM {qualified};"))
        } else {
            None
        };
        let triggers_sql = Self::table_triggers_sql(&driver, schema.as_deref(), &table_name);
        let tbl = table_name.clone();

        let (tx, rx) = tokio::sync::oneshot::channel();
        self.rt.spawn(async move {
            let schema_ref = schema.as_deref();
            let (cols_res, idxs_res, fks_res, trig_res, count_res, data_res) = tokio::join!(
                session.list_columns(schema_ref, &tbl),
                session.list_indexes(schema_ref, &tbl),
                session.list_foreign_keys(schema_ref, &tbl),
                async {
                    match triggers_sql {
                        Some(sql) => session.query(&sql, Some(200)).await.ok(),
                        None => None,
                    }
                },
                async {
                    match count_sql {
                        Some(sql) => session.query(&sql, Some(1)).await.ok(),
                        None => None,
                    }
                },
                session.query(&query, Some(max_rows)),
            );

            let structure = match (cols_res, idxs_res, fks_res) {
                (Ok(columns), Ok(indexes), Ok(foreign_keys)) => {
                    let triggers = trig_res
                        .map(|rs| {
                            rs.rows
                                .into_iter()
                                .filter_map(|row| {
                                    let name =
                                        row.first().map(|v| v.display_string()).unwrap_or_default();
                                    let def =
                                        row.get(1).map(|v| v.display_string()).unwrap_or_default();
                                    if name.is_empty() {
                                        None
                                    } else {
                                        Some((name, def))
                                    }
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let ddl = generate_table_ddl(
                        &driver,
                        schema_ref,
                        &tbl,
                        &columns,
                        &indexes,
                        &foreign_keys,
                    );
                    Some(TableStructure {
                        table_name: tbl.clone(),
                        columns,
                        indexes,
                        foreign_keys,
                        triggers,
                        ddl,
                    })
                }
                _ => None,
            };

            let total_rows = count_res
                .and_then(|rs| rs.rows.first().and_then(|r| r.first()).cloned())
                .and_then(|v| match v {
                    ferrumdb_core::DbValue::Int(n) if n >= 0 => Some(n as u64),
                    _ => v.display_string().parse::<u64>().ok(),
                });

            let _ = tx.send((tbl, structure, total_rows, data_res));
        });

        cx.spawn(async move |this, cx| {
            if let Ok((tbl, structure, total_rows, data_res)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.background_loading_label = None;
                    let still_on_tab = app.tabs.get(app.active_tab).is_some_and(|t| {
                        matches!(&t.kind, crate::tabs::TabKind::Table { table_name: n, .. } if n == &tbl)
                    });
                    if still_on_tab {
                        app.selected_structure = structure;
                        app.grid_total_rows = total_rows;
                        match data_res {
                            Ok(rs) => {
                                let rows = rs.row_count();
                                let ms = rs.stats.elapsed_ms;
                                let has_more = rows >= app.max_rows
                                    && app
                                        .grid_total_rows
                                        .is_none_or(|t| (rows as u64) < t);
                                app.result_table.update(cx, |table, cx| {
                                    table.delegate_mut().set_row_offset(0);
                                    table.delegate_mut().set_result(rs);
                                    table.delegate_mut().set_has_more(has_more);
                                    table.refresh(cx);
                                });
                                app.status_message = format!("{rows} linhas de '{tbl}' em {ms} ms");
                            }
                            Err(err) => {
                                app.status_message = format!("Erro ao carregar dados: {err}");
                            }
                        }
                    } else if let Some(tab) = app.tabs.iter_mut().find(|t| {
                        matches!(&t.kind, crate::tabs::TabKind::Table { table_name: n, .. } if n == &tbl)
                    })
                        && let Ok(rs) = data_res
                    {
                        tab.table_state = Some(crate::tabs::TableTabSnapshot {
                            result: rs,
                            structure,
                            bottom_view: BottomViewMode::Data,
                            filter_text: String::new(),
                            filter_sql_active: false,
                            offset: 0,
                            order_by: None,
                        });
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn refresh_grid_total_rows(&mut self, table_name: &str, where_expr: Option<&str>) {
        if !self.preferences.automatic_row_count {
            self.grid_total_rows = None;
            return;
        }
        let qualified = self.qualified_table_ident(table_name);
        let count_sql = match where_expr.map(str::trim).filter(|s| !s.is_empty()) {
            Some(expr) => {
                let body = expr
                    .strip_prefix("WHERE ")
                    .or_else(|| expr.strip_prefix("where "))
                    .unwrap_or(expr);
                format!("SELECT COUNT(*) FROM {qualified} WHERE {body};")
            }
            None => format!("SELECT COUNT(*) FROM {qualified};"),
        };
        self.grid_total_rows = self
            .rt
            .block_on(self.session.query(&count_sql, Some(1)))
            .ok()
            .and_then(|rs| rs.rows.first().and_then(|r| r.first()).cloned())
            .and_then(|v| match v {
                ferrumdb_core::DbValue::Int(n) if n >= 0 => Some(n as u64),
                _ => v.display_string().parse::<u64>().ok(),
            });
    }

    fn build_grid_select_sql(&self, tbl: &str, cx: &Context<Self>) -> (String, Option<String>) {
        let filter_raw = self.result_filter.read(cx).value().trim().to_string();
        if self.grid_sql_filter_active && !filter_raw.is_empty() {
            (
                self.qualified_select_where_sql(tbl, &filter_raw),
                Some(filter_raw),
            )
        } else {
            (self.qualified_select_sql(tbl), None)
        }
    }

    pub fn refresh_grid_data(&mut self, cx: &mut Context<Self>) {
        let Some(tbl) = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
        else {
            self.status_message = "Nenhuma tabela selecionada para atualizar.".to_string();
            cx.notify();
            return;
        };
        if let Ok(parsed) = self.max_rows_input.read(cx).value().trim().parse::<usize>()
            && parsed >= 1
        {
            self.max_rows = parsed;
        }
        self.grid_offset = 0;
        let (query, where_opt) = self.build_grid_select_sql(&tbl, cx);
        self.refresh_grid_total_rows(&tbl, where_opt.as_deref());
        self.pending_grid_sql.clear();
        self.pending_new_row = None;
        self.run_internal_grid_query(&query, Some(&tbl), cx);
    }

    pub fn apply_grid_filter(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.result_filter.read(cx).value().trim().to_string();
        self.filter_history_open = false;
        if raw.is_empty() {
            self.grid_sql_filter_active = false;
            self.result_table.update(cx, |table, _cx| {
                table.delegate_mut().set_filter("");
            });
            if self.selected_structure.is_some() {
                self.refresh_grid_data(cx);
            } else {
                cx.notify();
            }
            return;
        }

        self.filter_history.retain(|f| f != &raw);
        self.filter_history.insert(0, raw.clone());
        self.filter_history.truncate(15);

        let is_nosql = self
            .active_connection()
            .is_some_and(|c| c.driver.is_nosql());

        if !is_nosql
            && let Some(tbl) = self
                .selected_structure
                .as_ref()
                .map(|s| s.table_name.clone())
            && looks_like_sql_where(&raw)
        {
            self.grid_offset = 0;
            let sql = self.qualified_select_where_sql(&tbl, &raw);
            self.grid_sql_filter_active = true;
            self.pending_grid_sql.clear();
            self.pending_new_row = None;
            self.result_table.update(cx, |table, _cx| {
                table.delegate_mut().set_filter("");
            });
            self.run_internal_grid_query(&sql, Some(&tbl), cx);
            return;
        }

        let filter_term = if is_nosql {
            normalize_nosql_filter(&raw)
        } else {
            raw.clone()
        };
        self.grid_sql_filter_active = false;
        self.result_table.update(cx, |table, _cx| {
            table.delegate_mut().set_filter(&filter_term);
        });
        self.status_message = format!("Filtro aplicado na grade: '{filter_term}'.");
        cx.notify();
    }

    pub fn clear_grid_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.result_filter.update(cx, |input, cx| {
            input.set_value(String::new(), window, cx);
        });
        self.result_table.update(cx, |table, _cx| {
            table.delegate_mut().set_filter("");
        });
        let was_sql_filter = self.grid_sql_filter_active;
        self.grid_sql_filter_active = false;
        self.result_filter.update(cx, |input, cx| {
            input.set_value(String::new(), window, cx);
        });
        self.result_table.update(cx, |table, _cx| {
            table.delegate_mut().set_filter("");
        });
        self.grid_offset = 0;
        if was_sql_filter && self.selected_structure.is_some() {
            self.refresh_grid_data(cx);
        } else {
            self.status_message = "Filtro da grade limpo.".to_string();
            cx.notify();
        }
    }

    fn qualified_select_where_sql(&self, table_name: &str, raw_where: &str) -> String {
        let qualified = self.qualified_table_ident(table_name);
        let trimmed = raw_where.trim();
        let clause = if trimmed.len() >= 6 && trimmed[..6].eq_ignore_ascii_case("where ") {
            trimmed[6..].trim()
        } else {
            trimmed
        };
        let order_clause = self
            .grid_order_by
            .as_ref()
            .map(|(col, asc)| {
                format!(
                    " ORDER BY \"{}\" {}",
                    col.replace('"', "\"\""),
                    if *asc { "ASC" } else { "DESC" }
                )
            })
            .unwrap_or_default();
        let base_from = if self.preferences.force_subselect_for_filters {
            format!("(SELECT * FROM {qualified}) AS _ferrum_sub")
        } else {
            qualified
        };
        let effective_max = self
            .active_connection()
            .and_then(|c| c.max_rows_override)
            .unwrap_or(self.max_rows);
        let limit_clause = if !self.preferences.max_rows_use_sql {
            String::new()
        } else if self.grid_offset > 0 {
            format!(" LIMIT {effective_max} OFFSET {}", self.grid_offset)
        } else {
            format!(" LIMIT {effective_max}")
        };
        format!("SELECT * FROM {base_from} WHERE {clause}{order_clause}{limit_clause};")
    }

    fn qualified_select_sql(&self, table_name: &str) -> String {
        let escaped = table_name.replace('"', "\"\"");
        let qualified = match self.active_schema.as_deref() {
            Some(s) if s != "main" => {
                format!("\"{}\".\"{escaped}\"", s.replace('"', "\"\""))
            }
            _ => format!("\"{escaped}\""),
        };
        let order_clause = self
            .grid_order_by
            .as_ref()
            .map(|(col, asc)| {
                format!(
                    " ORDER BY \"{}\" {}",
                    col.replace('"', "\"\""),
                    if *asc { "ASC" } else { "DESC" }
                )
            })
            .unwrap_or_default();
        let effective_max = self
            .active_connection()
            .and_then(|c| c.max_rows_override)
            .unwrap_or(self.max_rows);
        let limit_clause = if !self.preferences.max_rows_use_sql {
            String::new()
        } else if self.grid_offset > 0 {
            format!(" LIMIT {effective_max} OFFSET {}", self.grid_offset)
        } else {
            format!(" LIMIT {effective_max}")
        };
        format!("SELECT * FROM {qualified}{order_clause}{limit_clause};")
    }

    #[allow(dead_code)]
    pub fn set_grid_order_by(&mut self, col_name: String, asc: bool, cx: &mut Context<Self>) {
        if self.selected_structure.is_none() {
            return;
        }
        let next = if self.grid_order_by.as_ref() == Some(&(col_name.clone(), asc)) {
            None
        } else {
            Some((col_name, asc))
        };
        self.grid_order_by = next;
        self.grid_offset = 0;
        self.refresh_grid_data(cx);
    }

    pub fn cycle_or_clear_grid_order_by(&mut self, cx: &mut Context<Self>) {
        let Some((col, asc)) = self.grid_order_by.clone() else {
            return;
        };
        self.grid_order_by = if asc { Some((col, false)) } else { None };
        self.grid_offset = 0;
        self.refresh_grid_data(cx);
    }

    pub fn open_add_column_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_connection().is_some_and(|c| c.read_only) {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.ro_alter").to_string();
            cx.notify();
            return;
        }
        if self.selected_structure.is_none() {
            return;
        }
        self.alter_col_original = None;
        self.alter_col_nullable = true;
        self.alter_col_type_dropdown_open = false;
        self.alter_col_name_input
            .update(cx, |i, cx| i.set_value(String::new(), window, cx));
        self.alter_col_type_input
            .update(cx, |i, cx| i.set_value("TEXT".to_string(), window, cx));
        self.alter_col_default_input
            .update(cx, |i, cx| i.set_value(String::new(), window, cx));
        self.alter_col_modal_open = true;
        cx.notify();
    }

    pub fn open_edit_column_modal(
        &mut self,
        col: ferrumdb_core::ColumnInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active_connection().is_some_and(|c| c.read_only) {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.ro_alter").to_string();
            cx.notify();
            return;
        }
        self.alter_col_nullable = col.nullable;
        self.alter_col_name_input
            .update(cx, |i, cx| i.set_value(col.name.clone(), window, cx));
        self.alter_col_type_input
            .update(cx, |i, cx| i.set_value(col.type_name.clone(), window, cx));
        self.alter_col_default_input.update(cx, |i, cx| {
            i.set_value(col.default_value.clone().unwrap_or_default(), window, cx)
        });
        self.alter_col_original = Some(col);
        self.alter_col_type_dropdown_open = false;
        self.alter_col_modal_open = true;
        cx.notify();
    }

    pub fn close_alter_column_modal(&mut self, cx: &mut Context<Self>) {
        self.alter_col_modal_open = false;
        self.alter_col_original = None;
        self.alter_col_type_dropdown_open = false;
        cx.notify();
    }

    pub fn submit_alter_column_modal(&mut self, cx: &mut Context<Self>) {
        if self.active_connection().is_some_and(|c| c.read_only) {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.ro_alter").to_string();
            cx.notify();
            return;
        }
        let Some(table_name) = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
        else {
            return;
        };
        let new_name = self.alter_col_name_input.read(cx).value().trim().to_string();
        let new_type = self.alter_col_type_input.read(cx).value().trim().to_string();
        let new_default = self.alter_col_default_input.read(cx).value().trim().to_string();
        if new_name.is_empty() || new_type.is_empty() {
            self.status_message = "Informe nome e tipo da coluna.".to_string();
            cx.notify();
            return;
        }

        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(ferrumdb_core::DriverKind::Sqlite);
        let is_mysql = matches!(
            driver,
            ferrumdb_core::DriverKind::MySql | ferrumdb_core::DriverKind::MariaDb
        );
        let quote = |ident: &str| {
            if is_mysql {
                format!("`{}`", ident.replace('`', "``"))
            } else {
                format!("\"{}\"", ident.replace('"', "\"\""))
            }
        };
        let qualified = match self.active_schema.as_deref() {
            Some(s) if s != "main" => format!("{}.{}", quote(s), quote(&table_name)),
            _ => quote(&table_name),
        };

        let mut statements = Vec::new();
        if let Some(orig) = self.alter_col_original.clone() {
            if is_mysql {
                let null_clause = if self.alter_col_nullable {
                    "NULL"
                } else {
                    "NOT NULL"
                };
                let default_clause = if new_default.is_empty() {
                    String::new()
                } else {
                    format!(" DEFAULT {new_default}")
                };
                statements.push(format!(
                    "ALTER TABLE {qualified} CHANGE COLUMN {} {} {new_type} {null_clause}{default_clause};",
                    quote(&orig.name),
                    quote(&new_name)
                ));
            } else if matches!(driver, ferrumdb_core::DriverKind::Sqlite) {
                if new_name != orig.name {
                    statements.push(format!(
                        "ALTER TABLE {qualified} RENAME COLUMN {} TO {};",
                        quote(&orig.name),
                        quote(&new_name)
                    ));
                }
                if statements.is_empty()
                    && (!new_type.eq_ignore_ascii_case(&orig.type_name)
                        || self.alter_col_nullable != orig.nullable
                        || new_default != orig.default_value.as_deref().unwrap_or(""))
                {
                    self.status_message =
                        "SQLite suporta apenas renomear/adicionar/remover coluna via ALTER TABLE.".to_string();
                    cx.notify();
                    return;
                }
            } else {
                let mut cur_name = orig.name.clone();
                if new_name != orig.name {
                    statements.push(format!(
                        "ALTER TABLE {qualified} RENAME COLUMN {} TO {};",
                        quote(&orig.name),
                        quote(&new_name)
                    ));
                    cur_name = new_name.clone();
                }
                if !new_type.eq_ignore_ascii_case(&orig.type_name) {
                    statements.push(format!(
                        "ALTER TABLE {qualified} ALTER COLUMN {} TYPE {new_type};",
                        quote(&cur_name)
                    ));
                }
                if self.alter_col_nullable != orig.nullable {
                    let action = if self.alter_col_nullable {
                        "DROP NOT NULL"
                    } else {
                        "SET NOT NULL"
                    };
                    statements.push(format!(
                        "ALTER TABLE {qualified} ALTER COLUMN {} {action};",
                        quote(&cur_name)
                    ));
                }
                let orig_def = orig.default_value.as_deref().unwrap_or("");
                if new_default != orig_def {
                    if new_default.is_empty() {
                        statements.push(format!(
                            "ALTER TABLE {qualified} ALTER COLUMN {} DROP DEFAULT;",
                            quote(&cur_name)
                        ));
                    } else {
                        statements.push(format!(
                            "ALTER TABLE {qualified} ALTER COLUMN {} SET DEFAULT {new_default};",
                            quote(&cur_name)
                        ));
                    }
                }
            }
        } else {
            let null_clause = if self.alter_col_nullable {
                ""
            } else {
                " NOT NULL"
            };
            let default_clause = if new_default.is_empty() {
                String::new()
            } else {
                format!(" DEFAULT {new_default}")
            };
            statements.push(format!(
                "ALTER TABLE {qualified} ADD COLUMN {} {new_type}{null_clause}{default_clause};",
                quote(&new_name)
            ));
        }

        if statements.is_empty() {
            self.alter_col_modal_open = false;
            self.alter_col_original = None;
            cx.notify();
            return;
        }

        for sql in &statements {
            if let Err(err) = self.rt.block_on(self.session.execute(sql)) {
                self.status_message = format!("Erro ao alterar tabela: {err}");
                cx.notify();
                return;
            }
        }
        self.alter_col_modal_open = false;
        self.alter_col_original = None;
        self.load_table_structure(&table_name);
        self.status_message = format!("Tabela '{table_name}' alterada com sucesso.");
        cx.notify();
    }

    pub fn alter_table_drop_column(&mut self, col_name: String, cx: &mut Context<Self>) {
        if self.active_connection().is_some_and(|c| c.read_only) {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.ro_alter").to_string();
            cx.notify();
            return;
        }
        let Some(table_name) = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
        else {
            return;
        };
        let qualified = match self.active_schema.as_deref() {
            Some(s) if s != "main" => format!(
                "\"{}\".\"{}\"",
                s.replace('"', "\"\""),
                table_name.replace('"', "\"\"")
            ),
            _ => format!("\"{}\"", table_name.replace('"', "\"\"")),
        };
        let sql = format!(
            "ALTER TABLE {qualified} DROP COLUMN \"{}\";",
            col_name.replace('"', "\"\"")
        );
        match self.rt.block_on(self.session.execute(&sql)) {
            Ok(_) => {
                self.load_table_structure(&table_name);
                self.status_message = format!("Coluna '{col_name}' removida de '{table_name}'.");
            }
            Err(err) => {
                self.status_message = format!("Erro ao remover coluna: {err}");
            }
        }
        cx.notify();
    }

    fn selected_data_cell(&self, cx: &App) -> Option<(usize, usize)> {
        let tbl = self.result_table.read(cx);
        if let Some(cell) = tbl.delegate().active_cell() {
            return Some(cell);
        }
        let (r, c) = tbl.selected_cell()?;
        let real_c = tbl.delegate().real_col_ix(c)?;
        Some((r, real_c))
    }

    pub fn set_selected_cell_null(&mut self, cx: &mut Context<Self>) {
        let Some((row_ix, col_ix)) = self.selected_data_cell(cx) else {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.select_cell_null").to_string();
            cx.notify();
            return;
        };
        self.apply_cell_value(row_ix, col_ix, ferrumdb_core::DbValue::Null, cx);
    }

    pub fn analyze_by_selected_grid_column(&mut self, cx: &mut Context<Self>) {
        if let Some((_, col_ix)) = self.selected_data_cell(cx) {
            self.analyze_group_col = col_ix;
        }
        self.data_display_mode = crate::app::DataDisplayMode::Analyze;
        self.bottom_view = BottomViewMode::Data;
        cx.notify();
    }

    pub fn set_selected_cell_default(&mut self, cx: &mut Context<Self>) {
        let Some((row_ix, col_ix)) = self.selected_data_cell(cx) else {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.select_cell").to_string();
            cx.notify();
            return;
        };
        let col_name = self
            .result_table
            .read(cx)
            .delegate()
            .result()
            .columns
            .get(col_ix)
            .map(|c| c.name.clone())
            .unwrap_or_default();
        let def_raw = self
            .selected_structure
            .as_ref()
            .and_then(|s| s.columns.iter().find(|c| c.name == col_name))
            .and_then(|c| c.default_value.clone());
        let val = match def_raw {
            Some(d) => {
                let col_type = self
                    .result_table
                    .read(cx)
                    .delegate()
                    .result()
                    .columns
                    .get(col_ix)
                    .map(|c| c.data_type.clone());
                parse_cell_input_for_type(&d, col_type.as_ref())
            }
            None => ferrumdb_core::DbValue::Null,
        };
        self.apply_cell_value(row_ix, col_ix, val, cx);
    }

    pub fn reset_selected_cell_changes(&mut self, cx: &mut Context<Self>) {
        let Some((row_ix, col_ix)) = self.selected_data_cell(cx) else {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.select_cell").to_string();
            cx.notify();
            return;
        };
        let orig = self.result_table.update(cx, |table, cx| {
            let v = table.delegate_mut().reset_cell_to_original(row_ix, col_ix);
            table.refresh(cx);
            v
        });
        if let Some(orig_val) = orig {
            self.status_message = ferrumdb_core::tf(
                self.preferences.locale,
                "act_sch.cell_restored",
                &[("val", &orig_val.display_string())],
            );
        } else {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.cell_restore_err").to_string();
        }
        cx.notify();
    }

    pub fn copy_cell_from_adjacent(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some((row_ix, col_ix)) = self.selected_data_cell(cx) else {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.select_cell").to_string();
            cx.notify();
            return;
        };
        let src_ix = row_ix as isize + delta;
        let val = if src_ix >= 0 {
            self.result_table
                .read(cx)
                .delegate()
                .result()
                .rows
                .get(src_ix as usize)
                .and_then(|r| r.get(col_ix))
                .cloned()
        } else {
            None
        };
        let Some(val) = val else {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.no_adjacent_row").to_string();
            cx.notify();
            return;
        };
        self.apply_cell_value(row_ix, col_ix, val, cx);
    }

    pub fn generate_uuid_for_selected_cell(&mut self, cx: &mut Context<Self>) {
        let Some((row_ix, col_ix)) = self.selected_data_cell(cx) else {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.select_cell").to_string();
            cx.notify();
            return;
        };
        let id = ferrumdb_core::ConnectionId::new().0.to_string();
        self.apply_cell_value(row_ix, col_ix, ferrumdb_core::DbValue::Text(id), cx);
    }

    pub fn grid_row_first(&mut self, cx: &mut Context<Self>) {
        self.select_grid_row(0, cx);
    }

    pub fn grid_row_last(&mut self, cx: &mut Context<Self>) {
        let count = self.result_table.read(cx).delegate().result().rows.len();
        if count > 0 {
            self.select_grid_row(count - 1, cx);
        }
    }

    pub fn grid_row_step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count = self.result_table.read(cx).delegate().result().rows.len();
        if count == 0 {
            return;
        }
        let cur = {
            let tbl = self.result_table.read(cx);
            tbl.selected_row()
                .or_else(|| tbl.selected_cell().map(|(r, _)| r))
                .unwrap_or(0)
        };
        let next = (cur as isize + delta).clamp(0, (count - 1) as isize) as usize;
        self.select_grid_row(next, cx);
    }

    fn select_grid_row(&mut self, row_ix: usize, cx: &mut Context<Self>) {
        self.result_table.update(cx, |tbl, cx| {
            let prev_col = tbl.selected_cell().map(|(_, c)| c);
            tbl.set_selected_row(row_ix, cx);
            if let Some(col_ix) = prev_col {
                tbl.set_selected_cell(row_ix, col_ix, cx);
            }
        });
        self.record_view_row = row_ix;
        cx.notify();
    }

    pub fn grid_fetch_all(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let prev_max = self.max_rows;
        self.max_rows = 100_000;
        self.grid_offset = 0;
        self.refresh_grid_data(cx);
        self.max_rows = prev_max;
        self.status_message = "Recuperando todos os registros (limite 100.000)...".to_string();
        cx.notify();
    }

    pub fn grid_zoom_in(&mut self, cx: &mut Context<Self>) {
        let pct = self.result_table.update(cx, |tbl, cx| {
            let p = tbl.delegate_mut().zoom_in();
            tbl.refresh(cx);
            p
        });
        self.status_message = format!("Zoom do grid: {pct}%");
        cx.notify();
    }

    pub fn grid_zoom_out(&mut self, cx: &mut Context<Self>) {
        let pct = self.result_table.update(cx, |tbl, cx| {
            let p = tbl.delegate_mut().zoom_out();
            tbl.refresh(cx);
            p
        });
        self.status_message = format!("Zoom do grid: {pct}%");
        cx.notify();
    }

    pub fn toggle_grid_colorize_data_types(&mut self, cx: &mut Context<Self>) {
        let enabled = self.result_table.update(cx, |tbl, cx| {
            let next = !tbl.delegate().colorize_data_types();
            tbl.delegate_mut().set_colorize_data_types(next);
            tbl.refresh(cx);
            next
        });
        self.status_message = if enabled {
            ferrumdb_core::t(self.preferences.locale, "act_sch.type_colors_on").to_string()
        } else {
            ferrumdb_core::t(self.preferences.locale, "act_sch.type_colors_off").to_string()
        };
        cx.notify();
    }

    pub fn open_selected_cell_with_format(
        &mut self,
        fmt: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.value_panel_open = true;
        self.value_panel_format = fmt;
        self.value_panel_synced = None;
        self.sync_value_panel_editor(window, cx);
        self.status_message = ferrumdb_core::tf(
            self.preferences.locale,
            "act_sch.cell_opened_viewer",
            &[("fmt", fmt)],
        );
        cx.notify();
    }

    pub fn open_selected_cell_in_new_sql_tab(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((row_ix, col_ix)) = self.selected_data_cell(cx) else {
            return;
        };
        let content = self
            .result_table
            .read(cx)
            .delegate()
            .result()
            .rows
            .get(row_ix)
            .and_then(|r| r.get(col_ix))
            .map(|v| v.display_string())
            .unwrap_or_default();
        self.new_tab(window, cx);
        self.load_sql_into_active_tab(content, window, cx);
        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.cell_opened_tab").to_string();
        cx.notify();
    }

    pub fn navigate_to_fk_referenced_record(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((row_ix, col_ix)) = self.selected_data_cell(cx) else {
            return;
        };
        let (col_name, cell_val) = {
            let tbl = self.result_table.read(cx);
            let res = tbl.delegate().result();
            let col = res
                .columns
                .get(col_ix)
                .map(|c| c.name.clone())
                .unwrap_or_default();
            let val = res
                .rows
                .get(row_ix)
                .and_then(|r| r.get(col_ix))
                .cloned()
                .unwrap_or(ferrumdb_core::DbValue::Null);
            (col, val)
        };
        if cell_val.is_null() {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.cell_null_no_fk").to_string();
            cx.notify();
            return;
        }
        let fk_match = self.selected_structure.as_ref().and_then(|st| {
            st.foreign_keys.iter().find_map(|fk| {
                let pos = fk
                    .columns
                    .iter()
                    .position(|c| c.eq_ignore_ascii_case(&col_name))?;
                let ref_col = fk.referenced_columns.get(pos).or_else(|| fk.referenced_columns.first())?;
                Some((fk.referenced_table.clone(), ref_col.clone()))
            })
        });
        let Some((ref_table, ref_col)) = fk_match else {
            self.status_message = ferrumdb_core::tf(
                self.preferences.locale,
                "act_sch.col_no_fk",
                &[("col", &col_name)],
            );
            cx.notify();
            return;
        };
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        let where_clause = build_fk_filter_clause(&driver, &ref_col, &cell_val);
        let q_tbl = quote_ident(&driver, &ref_table);
        let base_sql = format!("SELECT * FROM {q_tbl} LIMIT {};", self.max_rows.max(1));
        self.open_table_preview(ref_table.clone(), base_sql, window, cx);
        self.result_filter.update(cx, |inp, cx| {
            inp.set_value(where_clause.clone(), window, cx);
        });
        self.grid_sql_filter_active = true;
        self.refresh_grid_data(cx);
        self.status_message = format!("Navegando para {ref_table} ({where_clause})...");
        cx.notify();
    }

    pub fn group_by_selected_grid_column(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((_, col_ix)) = self.selected_data_cell(cx) else {
            return;
        };
        let col_name = self
            .result_table
            .read(cx)
            .delegate()
            .result()
            .columns
            .get(col_ix)
            .map(|c| c.name.clone())
            .unwrap_or_default();
        if col_name.is_empty() {
            return;
        }
        let table_name = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
            .or_else(|| {
                self.tabs.get(self.active_tab).and_then(|t| match &t.kind {
                    crate::tabs::TabKind::Table { table_name, .. } => Some(table_name.clone()),
                    _ => None,
                })
            })
            .unwrap_or_else(|| "tabela".to_string());
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        let q_col = quote_ident(&driver, &col_name);
        let q_tbl = quote_ident(&driver, &table_name);
        let sql = format!(
            "SELECT {q_col}, COUNT(*) AS total FROM {q_tbl} GROUP BY {q_col} ORDER BY total DESC LIMIT 100;"
        );
        self.new_tab(window, cx);
        self.load_sql_into_active_tab(sql, window, cx);
        self.run_sql(window, cx);
    }

    pub fn open_goto_grid_modal(
        &mut self,
        is_column: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.goto_grid_is_column = is_column;
        self.goto_grid_modal_open = true;
        self.goto_grid_input.update(cx, |inp, cx| {
            inp.set_value(String::new(), window, cx);
        });
        cx.notify();
    }

    pub fn close_goto_grid_modal(&mut self, cx: &mut Context<Self>) {
        self.goto_grid_modal_open = false;
        cx.notify();
    }

    pub fn submit_goto_grid_modal(&mut self, cx: &mut Context<Self>) {
        let val = self.goto_grid_input.read(cx).value().trim().to_string();
        self.goto_grid_modal_open = false;
        if val.is_empty() {
            cx.notify();
            return;
        }
        if self.goto_grid_is_column {
            let real_ix = self
                .result_table
                .read(cx)
                .delegate()
                .result()
                .columns
                .iter()
                .position(|c| c.name.eq_ignore_ascii_case(&val))
                .or_else(|| {
                    val.parse::<usize>()
                        .ok()
                        .and_then(|n| n.checked_sub(1))
                });
            if let Some(ix) = real_ix {
                let row = self.result_table.read(cx).selected_row().unwrap_or(0);
                self.result_table.update(cx, |tbl, cx| {
                    if let Some(vis) = tbl.delegate().visible_col_ix_for_real(ix) {
                        tbl.set_selected_cell(row, vis, cx);
                    }
                });
                self.status_message = format!("Ir para coluna '{val}'.");
            } else {
                self.status_message = ferrumdb_core::tf(
                    self.preferences.locale,
                    "act_sch.col_not_found",
                    &[("col", &val)],
                );
            }
        } else if let Ok(row_1) = val.parse::<usize>()
            && row_1 >= 1
        {
            let max_r = self.result_table.read(cx).delegate().result().rows.len();
            if max_r > 0 {
                let target = (row_1 - 1).min(max_r - 1);
                self.select_grid_row(target, cx);
                self.status_message = format!("Linha {} selecionada.", target + 1);
            }
        }
        cx.notify();
    }

    pub fn save_grid_filter_preset(&mut self, cx: &mut Context<Self>) {
        let Some(tbl) = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
        else {
            self.status_message = "Nenhuma tabela selecionada para salvar filtro.".to_string();
            cx.notify();
            return;
        };
        let flt = self.result_filter.read(cx).value().trim().to_string();
        if flt.is_empty() {
            self.saved_grid_filters.remove(&tbl);
        } else {
            self.saved_grid_filters.insert(tbl.clone(), flt.clone());
        }
        if let Some(parent) = self.grid_filters_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.saved_grid_filters) {
            let _ = std::fs::write(&self.grid_filters_path, json);
        }
        self.status_message = ferrumdb_core::tf(
            self.preferences.locale,
            "act_sch.filter_saved",
            &[("table", &tbl)],
        );
        cx.notify();
    }

    pub fn reset_grid_filter_preset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tbl) = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
        {
            self.saved_grid_filters.remove(&tbl);
            if let Ok(json) = serde_json::to_string_pretty(&self.saved_grid_filters) {
                let _ = std::fs::write(&self.grid_filters_path, json);
            }
        }
        self.grid_order_by = None;
        self.result_filter.update(cx, |i, cx| {
            i.set_value(String::new(), window, cx);
        });
        self.apply_grid_filter(window, cx);
        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.filter_reset").to_string();
        cx.notify();
    }

    pub fn filter_by_selected_grid_cell(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((row_ix, col_ix)) = self.selected_data_cell(cx) else {
            return;
        };
        let Some((col_name, sql_lit)) = ({
            let rs = self.result_table.read(cx).delegate().result();
            rs.columns.get(col_ix).and_then(|c| {
                rs.rows
                    .get(row_ix)
                    .and_then(|r| r.get(col_ix))
                    .map(|v| (c.name.clone(), db_value_to_sql_literal(v)))
            })
        }) else {
            return;
        };
        self.filter_grid_by_cell_sql(col_name, sql_lit, window, cx);
    }

    pub fn copy_selected_grid_cell(&mut self, cx: &mut Context<Self>) {
        let Some((row_ix, col_ix)) = self.selected_data_cell(cx) else {
            return;
        };
        let val = self
            .result_table
            .read(cx)
            .delegate()
            .result()
            .rows
            .get(row_ix)
            .and_then(|r| r.get(col_ix))
            .map(|v| v.display_string())
            .unwrap_or_default();
        let msg = ferrumdb_core::t(self.preferences.locale, "act_sch.cell_copied");
        self.copy_text_to_clipboard(val, msg, cx);
    }

    pub fn toggle_select_all_grid(&mut self, cx: &mut Context<Self>) {
        let mut count = 0usize;
        let mut selected = false;
        self.result_table.update(cx, |table, cx| {
            table.delegate_mut().toggle_select_all();
            selected = table.delegate().is_all_selected();
            count = table.delegate().result().rows.len();
            table.refresh(cx);
        });
        self.status_message = if selected {
            format!("Todas as {count} linha(s) selecionadas.")
        } else {
            ferrumdb_core::t(self.preferences.locale, "act_sch.selection_cleared").to_string()
        };
        cx.notify();
    }

    pub fn copy_selected_grid_row(&mut self, cx: &mut Context<Self>) {
        let all_sel = self.result_table.read(cx).delegate().is_all_selected();
        if all_sel {
            let formatted = {
                let rows = &self.result_table.read(cx).delegate().result().rows;
                format_aligned_rows(rows)
            };
            self.copy_text_to_clipboard(formatted, "Todas as linhas copiadas (alinhadas)", cx);
            return;
        }
        let Some(row_ix) = self
            .selected_data_cell(cx)
            .map(|(r, _)| r)
            .or_else(|| self.result_table.read(cx).selected_row())
        else {
            return;
        };
        let row_str = self
            .result_table
            .read(cx)
            .delegate()
            .result()
            .rows
            .get(row_ix)
            .map(|r| format_aligned_rows(std::slice::from_ref(r)))
            .unwrap_or_default();
        self.copy_text_to_clipboard(row_str, "Linha copiada", cx);
    }

    pub fn filter_selected_grid_cell_not_eq(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((row_ix, col_ix)) = self.selected_data_cell(cx) else {
            return;
        };
        let Some((col_name, sql_lit)) = ({
            let rs = self.result_table.read(cx).delegate().result();
            rs.columns.get(col_ix).and_then(|c| {
                rs.rows
                    .get(row_ix)
                    .and_then(|r| r.get(col_ix))
                    .map(|v| (c.name.clone(), db_value_to_sql_literal(v)))
            })
        }) else {
            return;
        };
        let col_ident = format!("\"{}\"", col_name.replace('"', "\"\""));
        let expr = if sql_lit == "NULL" {
            format!("{col_ident} IS NOT NULL")
        } else {
            format!("{col_ident} <> {sql_lit}")
        };
        self.result_filter.update(cx, |input, cx| {
            input.set_value(expr, window, cx);
        });
        self.apply_grid_filter(window, cx);
    }

    pub fn filter_selected_grid_col_null(
        &mut self,
        is_null: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((_, col_ix)) = self.selected_data_cell(cx) else {
            return;
        };
        let Some(col_name) = self
            .result_table
            .read(cx)
            .delegate()
            .result()
            .columns
            .get(col_ix)
            .map(|c| c.name.clone())
        else {
            return;
        };
        let col_ident = format!("\"{}\"", col_name.replace('"', "\"\""));
        let expr = if is_null {
            format!("{col_ident} IS NULL")
        } else {
            format!("{col_ident} IS NOT NULL")
        };
        self.result_filter.update(cx, |input, cx| {
            input.set_value(expr, window, cx);
        });
        self.apply_grid_filter(window, cx);
    }

    pub fn sort_selected_grid_col(&mut self, asc: Option<bool>, cx: &mut Context<Self>) {
        let Some(order) = asc else {
            self.grid_order_by = None;
            self.refresh_grid_data(cx);
            return;
        };
        let Some((_, col_ix)) = self.selected_data_cell(cx) else {
            return;
        };
        let Some(col_name) = self
            .result_table
            .read(cx)
            .delegate()
            .result()
            .columns
            .get(col_ix)
            .map(|c| c.name.clone())
        else {
            return;
        };
        self.grid_order_by = Some((col_name, order));
        self.refresh_grid_data(cx);
    }

    pub fn show_current_grid_sql(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tbl) = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
        else {
            self.status_message = "Nenhuma tabela selecionada.".to_string();
            cx.notify();
            return;
        };
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        let q_tbl = quote_table_name(&driver, self.active_schema.as_deref(), &tbl);
        let filter = self.result_filter.read(cx).value().trim().to_string();
        let where_clause = if !filter.is_empty() && looks_like_sql_where(&filter) {
            format!(" WHERE {filter}")
        } else {
            String::new()
        };
        let order_clause = match &self.grid_order_by {
            Some((col, asc)) => format!(
                " ORDER BY {} {}",
                quote_ident(&driver, col),
                if *asc { "ASC" } else { "DESC" }
            ),
            None => String::new(),
        };
        let input_limit = self
            .max_rows_input
            .read(cx)
            .value()
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|&v| v > 0);
        let limit = input_limit
            .unwrap_or(self.max_rows)
            .clamp(1, 100_000);
        let sql = format!(
            "SELECT * FROM {q_tbl}{where_clause}{order_clause} LIMIT {limit} OFFSET {};",
            self.grid_offset
        );
        self.load_sql_into_active_tab(sql, window, cx);
    }

    pub fn filter_grid_by_cell_sql(
        &mut self,
        col_name: String,
        sql_literal: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_nosql = self
            .active_connection()
            .is_some_and(|c| c.driver.is_nosql());
        let expr = if is_nosql {
            if sql_literal == "NULL" {
                "[NULL]".to_string()
            } else {
                sql_literal.trim_matches('\'').replace("''", "'")
            }
        } else {
            let col_ident = format!("\"{}\"", col_name.replace('"', "\"\""));
            if sql_literal == "NULL" {
                format!("{col_ident} IS NULL")
            } else {
                format!("{col_ident} = {sql_literal}")
            }
        };
        self.result_filter.update(cx, |input, cx| {
            input.set_value(expr, window, cx);
        });
        self.apply_grid_filter(window, cx);
    }

    #[allow(dead_code)]
    pub fn open_selected_value_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((row_ix, col_ix)) = self.selected_data_cell(cx) else {
            return;
        };
        let (title, content) = {
            let rs = self.result_table.read(cx).delegate().result();
            let Some(col) = rs.columns.get(col_ix) else {
                return;
            };
            let Some(val) = rs.rows.get(row_ix).and_then(|r| r.get(col_ix)) else {
                return;
            };
            let text = match val {
                ferrumdb_core::DbValue::Json(v) => {
                    serde_json::to_string_pretty(v).unwrap_or_else(|_| v.to_string())
                }
                ferrumdb_core::DbValue::Bytes(bytes) => {
                    let mut lines = Vec::new();
                    for (offset, chunk) in bytes.chunks(16).enumerate() {
                        let hex: Vec<String> =
                            chunk.iter().map(|b| format!("{b:02x}")).collect();
                        lines.push(format!("{:04x}: {}", offset * 16, hex.join(" ")));
                    }
                    lines.join("\n")
                }
                ferrumdb_core::DbValue::Text(s) => {
                    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(s) {
                        serde_json::to_string_pretty(&parsed).unwrap_or_else(|_| s.clone())
                    } else {
                        s.clone()
                    }
                }
                _ => val.display_string(),
            };
            (format!("L{}, {} ({})", row_ix + 1, col.name, col.native_type), text)
        };
        self.value_modal_title = title;
        self.value_modal_cell = Some((row_ix, col_ix));
        self.value_modal_raw_text = content.clone();
        self.value_modal_view_mode = crate::value_modal::ValueModalViewMode::Text;
        self.value_modal_open = true;
        let init_lang = if content.trim_start().starts_with('{') || content.trim_start().starts_with('[') {
            "json"
        } else if content.trim_start().starts_with('<') {
            "html"
        } else {
            "plaintext"
        };
        self.value_modal_editor.update(cx, |ed, cx| {
            ed.set_highlighter(init_lang, cx);
            ed.set_value(content, window, cx);
        });
        cx.notify();
    }

    pub fn close_value_modal(&mut self, cx: &mut Context<Self>) {
        self.value_modal_open = false;
        self.value_modal_cell = None;
        cx.notify();
    }

    pub fn set_value_modal_view_mode(
        &mut self,
        mode: crate::value_modal::ValueModalViewMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.value_modal_view_mode == crate::value_modal::ValueModalViewMode::Text {
            self.value_modal_raw_text = self.value_modal_editor.read(cx).value().to_string();
        }
        self.value_modal_view_mode = mode;
        let display = match mode {
            crate::value_modal::ValueModalViewMode::Text => self.value_modal_raw_text.clone(),
            crate::value_modal::ValueModalViewMode::Json => {
                match serde_json::from_str::<serde_json::Value>(&self.value_modal_raw_text) {
                    Ok(v) => serde_json::to_string_pretty(&v)
                        .unwrap_or_else(|_| self.value_modal_raw_text.clone()),
                    Err(_) => {
                        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.invalid_json").to_string();
                        self.value_modal_raw_text.clone()
                    }
                }
            }
            crate::value_modal::ValueModalViewMode::JsonTree => {
                match crate::value_modal::format_json_tree(&self.value_modal_raw_text) {
                    Ok(tree) => tree,
                    Err(_) => {
                        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.invalid_json").to_string();
                        self.value_modal_raw_text.clone()
                    }
                }
            }
            crate::value_modal::ValueModalViewMode::Xml => {
                crate::value_modal::format_xml_pretty(&self.value_modal_raw_text)
            }
            crate::value_modal::ValueModalViewMode::Hex => {
                crate::value_modal::format_hex_dump(self.value_modal_raw_text.as_bytes())
            }
            crate::value_modal::ValueModalViewMode::DateTime => {
                let raw = self.value_modal_raw_text.trim();
                if let Some((date_part, time_part)) = raw.split_once(' ').or_else(|| raw.split_once('T')) {
                    format!("Valor bruto: {raw}\nData: {date_part}\nHora/TZ: {time_part}")
                } else {
                    format!("Valor bruto: {raw}")
                }
            }
        };
        let lang = match mode {
            crate::value_modal::ValueModalViewMode::Json => "json",
            crate::value_modal::ValueModalViewMode::Xml => "xml",
            crate::value_modal::ValueModalViewMode::Text
                if self.value_modal_raw_text.trim_start().starts_with('<') =>
            {
                "html"
            }
            _ => "plaintext",
        };
        self.value_modal_editor.update(cx, |ed, cx| {
            ed.set_highlighter(lang, cx);
            ed.set_value(display, window, cx);
        });
        cx.notify();
    }

    pub fn set_value_modal_null(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((row_ix, col_ix)) = self.value_modal_cell else {
            return;
        };
        self.result_table.update(cx, |table, cx| {
            table.delegate_mut().start_edit(row_ix, col_ix, window, cx);
        });
        self.set_selected_cell_null(cx);
        self.close_value_modal(cx);
    }

    pub fn load_value_modal_from_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Carregar valor de arquivo".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(path) = paths.into_iter().next()
            {
                let loaded = std::fs::read(&path).map(|bytes| match String::from_utf8(bytes) {
                    Ok(s) => s,
                    Err(e) => crate::value_modal::format_hex_dump(e.as_bytes()),
                });
                let _ = this.update_in(cx, |app, window, cx| {
                    match loaded {
                        Ok(text) => {
                            app.value_modal_raw_text = text.clone();
                            app.value_modal_view_mode =
                                crate::value_modal::ValueModalViewMode::Text;
                            app.value_modal_editor.update(cx, |ed, cx| {
                                ed.set_value(text, window, cx);
                            });
                            app.status_message =
                                format!("Arquivo carregado: {}", path.display());
                        }
                        Err(err) => {
                            app.status_message =
                                format!("Erro ao carregar arquivo: {err}");
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn save_value_modal_to_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = if self.value_modal_view_mode == crate::value_modal::ValueModalViewMode::Hex {
            self.value_modal_raw_text.clone()
        } else {
            self.value_modal_editor.read(cx).value().to_string()
        };
        let start_dir = std::env::var("HOME")
            .ok()
            .map(|h| std::path::PathBuf::from(h).join("Downloads"))
            .unwrap_or_else(std::env::temp_dir);
        let rx = cx.prompt_for_new_path(&start_dir, Some("valor.txt"));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(path))) = rx.await {
                let res = std::fs::write(&path, text);
                let _ = this.update(cx, |app, cx| {
                    app.status_message = match res {
                        Ok(()) => format!("Valor salvo em {}", path.display()),
                        Err(e) => format!("Erro ao salvar valor: {e}"),
                    };
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn format_value_modal_json(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = if self.value_modal_view_mode == crate::value_modal::ValueModalViewMode::Hex {
            self.value_modal_raw_text.clone()
        } else {
            self.value_modal_editor.read(cx).value().to_string()
        };
        match serde_json::from_str::<serde_json::Value>(&raw) {
            Ok(val) => {
                if let Ok(pretty) = serde_json::to_string_pretty(&val) {
                    self.value_modal_editor.update(cx, |ed, cx| {
                        ed.set_value(pretty, window, cx);
                    });
                    self.status_message = "JSON formatado.".to_string();
                }
            }
            Err(err) => {
                self.status_message = ferrumdb_core::tf(
                    self.preferences.locale,
                    "act_sch.invalid_json_err",
                    &[("err", &err.to_string())],
                );
            }
        }
        cx.notify();
    }

    pub fn copy_value_modal(&mut self, cx: &mut Context<Self>) {
        let content = self.value_modal_editor.read(cx).value().to_string();
        self.copy_text_to_clipboard(content, "Valor copiado", cx);
    }

    pub fn apply_value_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((row_ix, col_ix)) = self.value_modal_cell else {
            return;
        };
        let raw = if self.value_modal_view_mode == crate::value_modal::ValueModalViewMode::Hex {
            self.value_modal_raw_text.clone()
        } else {
            self.value_modal_editor.read(cx).value().to_string()
        };
        self.result_table.update(cx, |table, cx| {
            table.delegate_mut().start_edit(row_ix, col_ix, window, cx);
        });
        self.cell_edit_input.update(cx, |input, cx| {
            input.set_value(raw, window, cx);
        });
        self.commit_inline_cell_edit(window, cx);
        self.close_value_modal(cx);
    }

    pub(crate) fn sync_value_panel_editor(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((row_ix, col_ix)) = self.selected_data_cell(cx) else {
            self.value_panel_synced = None;
            return;
        };
        let key = (row_ix, col_ix, self.value_panel_format);
        if self.value_panel_synced == Some(key) {
            return;
        }
        let (text, lang) = {
            let rs = self.result_table.read(cx).delegate().result();
            let Some(val) = rs.rows.get(row_ix).and_then(|r| r.get(col_ix)) else {
                return;
            };
            let raw = val.display_string();
            let trimmed = raw.trim_start();
            let is_json = matches!(val, ferrumdb_core::DbValue::Json(_))
                || (trimmed.starts_with('{') || trimmed.starts_with('['));
            let is_markup = trimmed.starts_with('<') && trimmed.contains('>');
            let eff_fmt = if self.value_panel_format == "Auto" {
                if is_json {
                    "JSON"
                } else if is_markup {
                    "HTML"
                } else {
                    "Text"
                }
            } else {
                self.value_panel_format
            };
            let lang = match eff_fmt {
                "JSON" => "json",
                "HTML" => "html",
                "XML" => "xml",
                _ => "plaintext",
            };
            let formatted = match eff_fmt {
                "JSON" => serde_json::from_str::<serde_json::Value>(raw.trim())
                    .ok()
                    .and_then(|v| serde_json::to_string_pretty(&v).ok())
                    .unwrap_or(raw),
                "Binary" => raw
                    .as_bytes()
                    .iter()
                    .map(|b| format!("{b:02X}"))
                    .collect::<Vec<_>>()
                    .join(" "),
                _ => {
                    if val.is_null() {
                        String::new()
                    } else {
                        raw
                    }
                }
            };
            (formatted, lang)
        };
        self.value_panel_synced = Some(key);
        self.value_panel_editor.update(cx, |ed, cx| {
            ed.set_highlighter(lang, cx);
            ed.set_value(text, window, cx);
        });
    }

    pub fn save_value_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((row_ix, col_ix)) = self.selected_data_cell(cx) else {
            return;
        };
        let raw = self.value_panel_editor.read(cx).value().to_string();
        self.result_table.update(cx, |table, cx| {
            table.delegate_mut().start_edit(row_ix, col_ix, window, cx);
        });
        self.cell_edit_input.update(cx, |input, cx| {
            input.set_value(raw, window, cx);
        });
        self.commit_inline_cell_edit(window, cx);
        self.value_panel_synced = None;
        self.sync_value_panel_editor(window, cx);
    }

    pub fn grid_first_page(&mut self, cx: &mut Context<Self>) {
        if self.grid_offset > 0 {
            self.grid_offset = 0;
            self.refresh_grid_data(cx);
        }
    }

    pub fn grid_prev_page(&mut self, cx: &mut Context<Self>) {
        if self.grid_offset > 0 {
            self.grid_offset = self.grid_offset.saturating_sub(self.max_rows);
            self.refresh_grid_data(cx);
        }
    }

    pub fn grid_next_page(&mut self, cx: &mut Context<Self>) {
        if let Some(tbl) = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
        {
            self.grid_offset += self.max_rows;
            let (query, _) = self.build_grid_select_sql(&tbl, cx);
            match self.rt.block_on(self.session.query(&query, Some(self.max_rows))) {
                Ok(rs) if rs.rows.is_empty() => {
                    self.grid_offset = self.grid_offset.saturating_sub(self.max_rows);
                    self.result_table.update(cx, |table, _cx| {
                        table.delegate_mut().mark_no_more();
                    });
                    self.status_message = "Fim dos resultados.".to_string();
                }
                Ok(rs) => {
                    let added = rs.rows.len();
                    let ms = rs.stats.elapsed_ms;
                    let empty_cols = self
                        .result_table
                        .read(cx)
                        .delegate()
                        .result()
                        .columns
                        .is_empty();
                    let row_offset = self.grid_offset;
                    let has_more = added >= self.max_rows
                        && self
                            .grid_total_rows
                            .is_none_or(|t| ((self.grid_offset + added) as u64) < t);
                    self.result_table.update(cx, |table, cx| {
                        if empty_cols {
                            table.delegate_mut().set_row_offset(row_offset);
                            table.delegate_mut().set_result(rs);
                            table.delegate_mut().set_has_more(has_more);
                        } else {
                            table.delegate_mut().append_rows(rs.rows, has_more);
                        }
                        table.refresh(cx);
                        cx.notify();
                    });
                    self.status_message = format!("+{added} linha(s) carregada(s) em {ms} ms");
                }
                Err(err) => {
                    self.grid_offset = self.grid_offset.saturating_sub(self.max_rows);
                    self.status_message = format!("Erro: {err}");
                }
            }
            cx.notify();
            return;
        }
        let Some(cursor) = self.active_query_cursor.clone() else {
            return;
        };
        let page_size = self.max_rows.max(1);
        let started = std::time::Instant::now();
        let fetched = self.rt.block_on(async move {
            let mut guard = cursor.lock().await;
            let columns = guard.columns().to_vec();
            let rows = guard.fetch_next(page_size).await?;
            Ok::<_, ferrumdb_core::DbError>((columns, rows))
        });
        match fetched {
            Ok((_columns, rows)) if rows.is_empty() => {
                if let Some(c) = self.active_query_cursor.take() {
                    self.rt.spawn(async move {
                        let mut guard = c.lock().await;
                        let _ = guard.close().await;
                    });
                }
                self.result_table.update(cx, |table, _cx| {
                    table.delegate_mut().mark_no_more();
                });
                self.status_message = "Fim dos resultados do cursor.".to_string();
            }
            Ok((columns, rows)) => {
                let count = rows.len();
                let ms = started.elapsed().as_millis() as u64;
                self.grid_offset += count;
                let truncated = count >= page_size;
                let empty_cols = self
                    .result_table
                    .read(cx)
                    .delegate()
                    .result()
                    .columns
                    .is_empty();
                self.result_table.update(cx, |table, cx| {
                    if empty_cols {
                        table.delegate_mut().set_row_offset(0);
                        table.delegate_mut().set_result(ferrumdb_core::ResultSet {
                            columns,
                            rows,
                            stats: ferrumdb_core::ExecutionStats {
                                rows_affected: 0,
                                elapsed_ms: ms,
                            },
                            truncated,
                        });
                    } else {
                        table.delegate_mut().append_rows(rows, truncated);
                    }
                    table.refresh(cx);
                });
                self.status_message = format!("+{count} linha(s) via cursor em {ms} ms");
            }
            Err(err) => {
                self.status_message = ferrumdb_core::tf(
                    self.preferences.locale,
                    "act_sch.cursor_err",
                    &[("err", &err.to_string())],
                );
            }
        }
        cx.notify();
    }

    fn result_has_primary_key(&self, rs: &ferrumdb_core::ResultSet) -> bool {
        let Some(structure) = self.selected_structure.as_ref() else {
            return false;
        };
        let pk_names: Vec<&str> = structure
            .columns
            .iter()
            .filter(|c| c.is_primary_key)
            .map(|c| c.name.as_str())
            .collect();
        !pk_names.is_empty()
            && pk_names
                .iter()
                .all(|pk| rs.columns.iter().any(|c| c.name == *pk))
    }

    fn ensure_grid_editable(&mut self, cx: &mut Context<Self>) -> bool {
        if self
            .active_connection()
            .is_some_and(|c| c.read_only || c.block_dml)
        {
            self.status_message =
                ferrumdb_core::t(self.preferences.locale, "act_sch.edit_disabled").to_string();
            cx.notify();
            return false;
        }
        if self.selected_structure.is_none() {
            self.status_message =
                ferrumdb_core::t(self.preferences.locale, "act_sch.edit_nav_only").to_string();
            cx.notify();
            return false;
        }
        let has_pk = {
            let rs = self.result_table.read(cx).delegate().result();
            self.result_has_primary_key(rs)
        };
        if !has_pk
            && (self.preferences.disable_edit_if_key_missing
                || !self.preferences.use_all_columns_as_key)
        {
            self.status_message =
                ferrumdb_core::t(self.preferences.locale, "act_sch.edit_no_pk").to_string();
            cx.notify();
            return false;
        }
        true
    }

    fn build_row_where_clause(
        &self,
        rs: &ferrumdb_core::ResultSet,
        row: &[ferrumdb_core::DbValue],
    ) -> Option<String> {
        let pk_names: Vec<&str> = self
            .selected_structure
            .as_ref()
            .map(|s| {
                s.columns
                    .iter()
                    .filter(|c| c.is_primary_key)
                    .map(|c| c.name.as_str())
                    .collect()
            })
            .unwrap_or_default();

        if !pk_names.is_empty() {
            let mut pk_predicates = Vec::with_capacity(pk_names.len());
            for pk in &pk_names {
                let (idx, _) = rs.columns.iter().enumerate().find(|(_, c)| c.name == *pk)?;
                let val = row.get(idx)?;
                let col_ident = format!("\"{}\"", pk.replace('"', "\"\""));
                if *val == ferrumdb_core::DbValue::Null {
                    pk_predicates.push(format!("{col_ident} IS NULL"));
                } else {
                    pk_predicates.push(format!(
                        "{col_ident} = {}",
                        db_value_to_sql_literal(val)
                    ));
                }
            }
            if !pk_predicates.is_empty() {
                return Some(pk_predicates.join(" AND "));
            }
        }

        if !self.preferences.use_all_columns_as_key || self.preferences.disable_edit_if_key_missing {
            return None;
        }

        let mut all_predicates = Vec::new();
        for (c, val) in rs.columns.iter().zip(row.iter()) {
            let col_ident = format!("\"{}\"", c.name.replace('"', "\"\""));
            if *val == ferrumdb_core::DbValue::Null {
                all_predicates.push(format!("{col_ident} IS NULL"));
            } else {
                all_predicates.push(format!("{col_ident} = {}", db_value_to_sql_literal(val)));
            }
        }

        if all_predicates.is_empty() {
            None
        } else {
            Some(all_predicates.join(" AND "))
        }
    }

    pub(crate) fn qualified_table_ident(&self, table_name: &str) -> String {
        let escaped = table_name.replace('"', "\"\"");
        match self.active_schema.as_deref() {
            Some(s) if s != "main" => format!("\"{}\".\"{escaped}\"", s.replace('"', "\"\"")),
            _ => format!("\"{escaped}\""),
        }
    }

    pub(crate) fn run_internal_grid_query(
        &mut self,
        query: &str,
        table_label: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        if let Some(prev) = self.active_query_cursor.take() {
            self.rt.spawn(async move {
                let mut guard = prev.lock().await;
                let _ = guard.close().await;
            });
        }
        match self.rt.block_on(self.session.query(query, Some(self.max_rows))) {
            Ok(rs) => {
                let rows = rs.row_count();
                let ms = rs.stats.elapsed_ms;
                let row_offset = self.grid_offset;
                let has_more = rows >= self.max_rows
                    && self
                        .grid_total_rows
                        .is_none_or(|t| ((self.grid_offset + rows) as u64) < t);
                self.result_table.update(cx, |table, cx| {
                    table.delegate_mut().set_row_offset(row_offset);
                    table.delegate_mut().set_result(rs);
                    table.delegate_mut().set_has_more(has_more);
                    table.clear_selection(cx);
                    table.scroll_to_row(0, cx);
                    table.refresh(cx);
                });
                let target = table_label.unwrap_or("consulta");
                self.status_message = format!("{rows} linhas de '{target}' em {ms} ms");
            }
            Err(err) => {
                self.status_message = format!("Erro ao carregar dados: {err}");
            }
        }
        cx.notify();
    }

    pub fn add_grid_row(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_connection().is_some_and(|c| c.read_only) {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.ro_insert").to_string();
            cx.notify();
            return;
        }
        if self.selected_structure.is_none() {
            self.status_message = "Selecione uma tabela para incluir registros.".to_string();
            cx.notify();
            return;
        }
        if self.pending_new_row.is_some() {
            self.status_message = "Salve ou cancele a nova linha atual antes de incluir outra.".to_string();
            cx.notify();
            return;
        }
        let insert_after = self.preferences.insert_new_rows_after_current;
        let new_ix = self.result_table.update(cx, |table, cx| {
            let after = if insert_after {
                table.selected_row()
            } else {
                None
            };
            let ix = table.delegate_mut().insert_blank_row_after(after);
            table.delegate_mut().start_edit(ix, 0, window, cx);
            table.refresh(cx);
            ix
        });
        self.pending_new_row = Some(new_ix);
        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.row_added").to_string();
        cx.notify();
    }

    #[allow(dead_code)]
    pub fn undo_grid_edit(&mut self, cx: &mut Context<Self>) {
        let limit = self.preferences.edit_undo_level;
        let undone = self.result_table.update(cx, |table, cx| {
            table.delegate_mut().set_undo_limit(limit);
            let ok = table.delegate_mut().undo_last_edit();
            if ok {
                table.refresh(cx);
            }
            ok
        });
        if undone {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.undo_done").to_string();
            cx.notify();
        }
    }

    #[allow(dead_code)]
    pub fn redo_grid_edit(&mut self, cx: &mut Context<Self>) {
        let redone = self.result_table.update(cx, |table, cx| {
            let ok = table.delegate_mut().redo_last_edit();
            if ok {
                table.refresh(cx);
            }
            ok
        });
        if redone {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.redo_done").to_string();
            cx.notify();
        }
    }

    pub fn start_inline_cell_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ensure_grid_editable(cx) {
            return;
        }
        let Some((row_ix, col_ix)) = self.selected_data_cell(cx) else {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.select_cell_edit").to_string();
            cx.notify();
            return;
        };
        self.result_table.update(cx, |table, cx| {
            table.delegate_mut().start_edit(row_ix, col_ix, window, cx);
            table.refresh(cx);
        });
        cx.notify();
    }

    pub fn cancel_inline_cell_edit(&mut self, cx: &mut Context<Self>) {
        self.result_table.update(cx, |table, cx| {
            table.delegate_mut().cancel_edit();
            table.refresh(cx);
        });
        cx.notify();
    }

    pub fn apply_cell_value(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        new_val: ferrumdb_core::DbValue,
        cx: &mut Context<Self>,
    ) {
        if !self.ensure_grid_editable(cx) {
            return;
        }
        let Some(table_name) = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
        else {
            return;
        };

        let sql_opt = {
            let rs = self.result_table.read(cx).delegate().result();
            let Some(col) = rs.columns.get(col_ix) else {
                return;
            };
            let Some(row) = rs.rows.get(row_ix) else {
                return;
            };
            if row.get(col_ix).is_some_and(|old| *old == new_val) {
                return;
            }
            if self.pending_new_row == Some(row_ix) {
                None
            } else {
                let Some(where_clause) = self.build_row_where_clause(rs, row) else {
                    self.status_message =
                        ferrumdb_core::t(self.preferences.locale, "act_sch.row_id_update_err").to_string();
                    cx.notify();
                    return;
                };
                let qualified = self.qualified_table_ident(&table_name);
                Some(format!(
                    "UPDATE {qualified} SET \"{}\" = {} WHERE {where_clause};",
                    col.name.replace('"', "\"\""),
                    db_value_to_sql_literal(&new_val),
                ))
            }
        };

        self.result_table.update(cx, |table, cx| {
            table.delegate_mut().update_cell(row_ix, col_ix, new_val);
            table.delegate_mut().cancel_edit();
            table.refresh(cx);
        });
        if let Some(sql) = sql_opt {
            self.pending_grid_sql.push(sql);
        }
        self.status_message =
            ferrumdb_core::t(self.preferences.locale, "act_sch.grid_edit_applied").to_string();
        cx.notify();
    }

    pub fn commit_inline_cell_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_connection().is_some_and(|c| c.read_only) {
            self.cancel_inline_cell_edit(cx);
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.ro_edit").to_string();
            cx.notify();
            return;
        }
        let Some((row_ix, col_ix)) = self.result_table.read(cx).delegate().editing_cell() else {
            return;
        };
        let raw_input = self.cell_edit_input.read(cx).value().to_string();
        let col_type = self
            .result_table
            .read(cx)
            .delegate()
            .result()
            .columns
            .get(col_ix)
            .map(|c| c.data_type.clone());
        let new_val = parse_cell_input_for_type(&raw_input, col_type.as_ref());
        self.apply_cell_value(row_ix, col_ix, new_val, cx);
        self.cancel_inline_cell_edit(cx);
        self.cell_edit_input.update(cx, |input, cx| {
            input.set_value(String::new(), window, cx);
        });
    }

    pub fn delete_selected_grid_row(&mut self, cx: &mut Context<Self>) {
        if !self.ensure_grid_editable(cx) {
            return;
        }
        let Some((row_ix, _)) = self.selected_data_cell(cx) else {
            self.status_message = "Selecione uma linha no grid para excluir.".to_string();
            cx.notify();
            return;
        };
        if self.pending_new_row == Some(row_ix) {
            self.pending_new_row = None;
            self.result_table.update(cx, |table, cx| {
                table.delegate_mut().remove_row(row_ix);
                table.refresh(cx);
            });
            self.status_message = "Nova linha removida antes de salvar.".to_string();
            cx.notify();
            return;
        }
        let Some(table_name) = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
        else {
            return;
        };
        let delete_sql = {
            let rs = self.result_table.read(cx).delegate().result();
            let Some(row) = rs.rows.get(row_ix) else {
                return;
            };
            let Some(where_clause) = self.build_row_where_clause(rs, row) else {
                self.status_message =
                    ferrumdb_core::t(self.preferences.locale, "act_sch.row_id_delete_err").to_string();
                cx.notify();
                return;
            };
            let qualified = self.qualified_table_ident(&table_name);
            format!("DELETE FROM {qualified} WHERE {where_clause};")
        };
        self.pending_grid_sql.push(delete_sql);
        self.result_table.update(cx, |table, cx| {
            table.delegate_mut().remove_row(row_ix);
            table.refresh(cx);
        });
        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.delete_marked").to_string();
        cx.notify();
    }

    pub fn duplicate_selected_grid_row(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_connection().is_some_and(|c| c.read_only) {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.ro_dup").to_string();
            cx.notify();
            return;
        }
        if self.pending_new_row.is_some() {
            self.status_message =
                "Salve ou cancele a nova linha atual antes de duplicar outra.".to_string();
            cx.notify();
            return;
        }
        let Some((row_ix, _)) = self.selected_data_cell(cx) else {
            self.status_message = "Selecione uma linha no grid para duplicar.".to_string();
            cx.notify();
            return;
        };
        let (cloned_row, first_edit_col) = {
            let rs = self.result_table.read(cx).delegate().result();
            let Some(row) = rs.rows.get(row_ix) else {
                return;
            };
            let pk_names: Vec<&str> = self
                .selected_structure
                .as_ref()
                .map(|s| {
                    s.columns
                        .iter()
                        .filter(|c| c.is_primary_key)
                        .map(|c| c.name.as_str())
                        .collect()
                })
                .unwrap_or_default();
            let mut copy = row.clone();
            let mut first_non_pk = None;
            for (idx, col) in rs.columns.iter().enumerate() {
                if pk_names.contains(&col.name.as_str()) {
                    if let Some(cell) = copy.get_mut(idx) {
                        *cell = ferrumdb_core::DbValue::Null;
                    }
                } else if first_non_pk.is_none() {
                    first_non_pk = Some(idx);
                }
            }
            (copy, first_non_pk.unwrap_or(0))
        };

        let new_ix = self.result_table.update(cx, |table, cx| {
            let ix = table.delegate_mut().insert_cloned_row(cloned_row);
            table.delegate_mut().start_edit(ix, first_edit_col, window, cx);
            table.refresh(cx);
            ix
        });
        self.pending_new_row = Some(new_ix);
        self.status_message = "Linha duplicada no grid. Edite e clique em Salvar.".to_string();
        cx.notify();
    }

    fn collect_pending_grid_statements(&self, cx: &App) -> Vec<String> {
        let mut stmts = self.pending_grid_sql.clone();
        if let Some(new_row_ix) = self.pending_new_row
            && let Some(table_name) = self
                .selected_structure
                .as_ref()
                .map(|s| s.table_name.clone())
        {
            let rs = self.result_table.read(cx).delegate().result();
            if let Some(row) = rs.rows.get(new_row_ix) {
                let mut cols = Vec::new();
                let mut vals = Vec::new();
                for (c, v) in rs.columns.iter().zip(row.iter()) {
                    if *v != ferrumdb_core::DbValue::Null {
                        cols.push(format!("\"{}\"", c.name.replace('"', "\"\"")));
                        vals.push(db_value_to_sql_literal(v));
                    }
                }
                if !cols.is_empty() {
                    let qualified = self.qualified_table_ident(&table_name);
                    stmts.push(format!(
                        "INSERT INTO {qualified} ({}) VALUES ({});",
                        cols.join(", "),
                        vals.join(", ")
                    ));
                }
            }
        }
        stmts
    }

    pub fn preview_pending_grid_sql(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.result_table.read(cx).delegate().editing_cell().is_some() {
            self.commit_inline_cell_edit(window, cx);
        }
        let stmts = self.collect_pending_grid_statements(cx);
        if stmts.is_empty() {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.no_pending_sql").to_string();
            cx.notify();
            return;
        }
        let sql_text = stmts.join("\n");
        self.new_tab(window, cx);
        self.load_sql_into_active_tab(sql_text, window, cx);
        self.status_message = ferrumdb_core::tf(
            self.preferences.locale,
            "act_sch.pending_sql_opened",
            &[("count", &stmts.len().to_string())],
        );
        cx.notify();
    }

    pub fn commit_grid_changes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .active_connection()
            .is_some_and(|c| c.read_only || c.block_dml)
        {
            self.status_message =
                ferrumdb_core::t(self.preferences.locale, "act_sch.changes_blocked").to_string();
            cx.notify();
            return;
        }
        if self.result_table.read(cx).delegate().editing_cell().is_some() {
            self.commit_inline_cell_edit(window, cx);
        }
        let stmts = self.collect_pending_grid_statements(cx);
        if stmts.is_empty() {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.no_pending_grid").to_string();
            cx.notify();
            return;
        }

        let needs_confirm = self.preferences.confirm_before_save
            || self.active_connection().is_some_and(|c| {
                c.confirm_data_changes
                    || ((c.is_production
                        || c.connection_type == ferrumdb_core::ConnectionType::Prod)
                        && self.preferences.confirm_prod_data)
            });

        if needs_confirm {
            let has_primary_key = {
                let rs = self.result_table.read(cx).delegate().result();
                self.result_has_primary_key(rs)
            };
            self.grid_confirm_modal = Some(GridConfirmModalState {
                statements: stmts,
                has_primary_key,
            });
            cx.notify();
            return;
        }

        self.execute_pending_grid_changes(stmts, cx);
    }

    pub fn execute_pending_grid_changes(&mut self, stmts: Vec<String>, cx: &mut Context<Self>) {
        self.grid_confirm_modal = None;
        if stmts.is_empty() {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.no_pending_grid").to_string();
            cx.notify();
            return;
        }

        let manage_tx = !self
            .active_connection()
            .is_some_and(|c| c.auto_begin_transaction);
        if manage_tx && let Err(err) = self.rt.block_on(self.session.execute("BEGIN")) {
            let msg = ferrumdb_core::tf(self.preferences.locale, "act_sch.tx_begin_err", &[("err", &err.to_string())]);
            self.report_grid_save_error(msg, cx);
            return;
        }

        let mut total_affected = 0u64;
        for (idx, sql) in stmts.iter().enumerate() {
            match self.rt.block_on(self.session.execute(sql)) {
                Ok(stats) => {
                    if let Err(reason) = validate_dml_rows_affected(sql, stats.rows_affected) {
                        if manage_tx {
                            let _ = self.rt.block_on(self.session.execute("ROLLBACK"));
                        }
                        let idx_str = (idx + 1).to_string();
                        let msg = ferrumdb_core::tf(
                            self.preferences.locale,
                            "act_sch.rollback_stmt_err",
                            &[("idx", &idx_str), ("reason", &reason), ("sql", sql)],
                        );
                        self.report_grid_save_error(msg, cx);
                        return;
                    }
                    total_affected += stats.rows_affected;
                }
                Err(err) => {
                    if manage_tx {
                        let _ = self.rt.block_on(self.session.execute("ROLLBACK"));
                    }
                    let idx_str = (idx + 1).to_string();
                    let err_str = err.to_string();
                    let msg = ferrumdb_core::tf(
                        self.preferences.locale,
                        "act_sch.exec_stmt_rollback",
                        &[("idx", &idx_str), ("err", &err_str), ("sql", sql)],
                    );
                    self.report_grid_save_error(msg, cx);
                    return;
                }
            }
        }

        if manage_tx && let Err(err) = self.rt.block_on(self.session.execute("COMMIT")) {
            let _ = self.rt.block_on(self.session.execute("ROLLBACK"));
            let msg = ferrumdb_core::tf(self.preferences.locale, "act_sch.commit_err", &[("err", &err.to_string())]);
            self.report_grid_save_error(msg, cx);
            return;
        }

        self.pending_grid_sql.clear();
        self.pending_new_row = None;
        if self.preferences.refresh_after_update {
            self.refresh_grid_data(cx);
        }
        self.value_panel_synced = None;
        let stmts_str = stmts.len().to_string();
        let rows_str = total_affected.to_string();
        self.status_message = ferrumdb_core::tf(
            self.preferences.locale,
            "act_sch.grid_saved",
            &[("stmts", &stmts_str), ("rows", &rows_str)],
        );
        cx.notify();
    }

    fn report_grid_save_error(&mut self, msg: String, cx: &mut Context<Self>) {
        self.status_message = msg.lines().next().unwrap_or(&msg).to_string();
        if self.preferences.show_errors_in_dialog || msg.contains("Conflito de concorrência") {
            self.grid_error_modal = Some(msg);
        }
        cx.notify();
    }

    pub fn commit_grid_changes_and_commit_tx(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.commit_grid_changes(window, cx);
        if self
            .active_connection()
            .is_some_and(|c| c.auto_begin_transaction)
        {
            self.commit_transaction(cx);
        }
    }

    pub fn discard_grid_changes(&mut self, cx: &mut Context<Self>) {
        self.cancel_inline_cell_edit(cx);
        self.pending_grid_sql.clear();
        self.pending_new_row = None;
        self.refresh_grid_data(cx);
        self.value_panel_synced = None;
        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.grid_discarded").to_string();
        cx.notify();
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
            self.erd_focus_table = match self.tabs.get(self.active_tab).map(|t| &t.kind) {
                Some(crate::tabs::TabKind::Table { table_name, .. }) => Some(table_name.clone()),
                _ => None,
            };
            self.erd_selected_col = None;
            self.load_erd_diagram(cx);
        } else if mode == BottomViewMode::Dashboard {
            self.load_dashboard_metrics(cx);
        } else if mode == BottomViewMode::ErrorLog {
            self.refresh_error_log_lines();
        } else if mode == BottomViewMode::Compare && self.compare_baseline.is_some() {
            self.refresh_compare_diffs();
        } else if mode == BottomViewMode::Sessions {
            self.load_active_sessions(cx);
        }
        cx.notify();
    }

    pub fn load_active_sessions(&mut self, cx: &mut Context<Self>) {
        self.selected_session_row = None;
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(ferrumdb_core::DriverKind::Sqlite);
        let caps = driver.capabilities();
        if !caps.supports_sessions_view {
            self.active_sessions = ferrumdb_core::ResultSet::default();
            self.status_message = ferrumdb_core::tf(
                self.preferences.locale,
                "act_sch.sessions_unsupported",
                &[("driver", driver.display_name())],
            );
            return;
        }
        let show_locks = self.sessions_show_locks;
        let sql_opt = if show_locks {
            match driver {
                ferrumdb_core::DriverKind::PostgreSql => Some(
                    "SELECT l.pid, a.usename AS usuario, l.locktype AS tipo, COALESCE(c.relname, '-') AS tabela, l.mode AS modo, l.granted AS concedido, left(COALESCE(a.query, ''), 120) AS consulta FROM pg_locks l LEFT JOIN pg_stat_activity a ON a.pid = l.pid LEFT JOIN pg_class c ON c.oid = l.relation ORDER BY l.granted ASC, l.pid;"
                ),
                ferrumdb_core::DriverKind::MySql | ferrumdb_core::DriverKind::MariaDb => Some(
                    "SELECT OBJECT_SCHEMA AS schema_nome, OBJECT_NAME AS tabela, LOCK_TYPE AS tipo, LOCK_MODE AS modo, LOCK_STATUS AS status, ENGINE_TRANSACTION_ID AS tx_id FROM performance_schema.data_locks;"
                ),
                _ => None,
            }
        } else {
            match driver {
                ferrumdb_core::DriverKind::PostgreSql => Some(
                    "SELECT pid, usename AS usuario, datname AS banco, state AS estado, COALESCE(wait_event_type, '-') AS espera, left(COALESCE(query, ''), 160) AS consulta, COALESCE(to_char(now() - query_start, 'HH24:MI:SS'), '-') AS duracao FROM pg_stat_activity ORDER BY pid;"
                ),
                ferrumdb_core::DriverKind::MySql | ferrumdb_core::DriverKind::MariaDb => {
                    Some("SHOW FULL PROCESSLIST;")
                }
                ferrumdb_core::DriverKind::Oracle => Some(
                    "SELECT sid || ',' || serial# AS pid, username, status, sql_id, machine, program FROM v$session WHERE username IS NOT NULL ORDER BY sid"
                ),
                _ => None,
            }
        };
        let Some(sql) = sql_opt else {
            self.active_sessions = ferrumdb_core::ResultSet::default();
            self.status_message =
                ferrumdb_core::t(self.preferences.locale, "act_sch.sessions_pg_mysql").to_string();
            return;
        };
        let kind_label = ferrumdb_core::t(
            self.preferences.locale,
            if show_locks { "act_sch.sessions_kind_locks" } else { "act_sch.sessions_kind_sessions" },
        );
        self.background_loading_label = Some(ferrumdb_core::tf(
            self.preferences.locale,
            "act_sch.loading_kind",
            &[("kind", kind_label)],
        ));
        let session = self.session.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.rt.spawn(async move {
            let res = session.query(sql, Some(200)).await;
            let _ = tx.send(res);
        });
        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.background_loading_label = None;
                    match res {
                        Ok(rs) => {
                            app.active_sessions = rs;
                        }
                        Err(err) => {
                            app.status_message = format!("Erro ao listar {kind_label}: {err}");
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn set_sessions_mode(&mut self, show_locks: bool, cx: &mut Context<Self>) {
        self.sessions_show_locks = show_locks;
        self.load_active_sessions(cx);
        cx.notify();
    }

    pub fn refresh_sessions(&mut self, cx: &mut Context<Self>) {
        self.load_active_sessions(cx);
        cx.notify();
    }

    pub fn terminate_db_session(&mut self, pid: String, cx: &mut Context<Self>) {
        if self.active_connection().is_some_and(|c| c.read_only) {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.ro_kill").to_string();
            cx.notify();
            return;
        }
        let Ok(pid_num) = pid.trim().parse::<i64>() else {
            return;
        };
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(ferrumdb_core::DriverKind::Sqlite);
        let sql_opt = match driver {
            ferrumdb_core::DriverKind::PostgreSql => {
                Some(format!("SELECT pg_terminate_backend({pid_num});"))
            }
            ferrumdb_core::DriverKind::MySql | ferrumdb_core::DriverKind::MariaDb => {
                Some(format!("KILL {pid_num};"))
            }
            _ => None,
        };
        if let Some(sql) = sql_opt {
            match self.rt.block_on(self.session.execute(&sql)) {
                Ok(_) => {
                    let pid_str = pid_num.to_string();
                    self.status_message = ferrumdb_core::tf(self.preferences.locale, "act_sch.session_killed", &[("pid", &pid_str)]);
                    self.load_active_sessions(cx);
                }
                Err(err) => {
                    let pid_str = pid_num.to_string();
                    let err_str = err.to_string();
                    self.status_message = ferrumdb_core::tf(
                        self.preferences.locale,
                        "act_sch.session_kill_err",
                        &[("pid", &pid_str), ("err", &err_str)],
                    );
                }
            }
        }
        cx.notify();
    }

    pub fn select_session_row(&mut self, idx: usize, cx: &mut Context<Self>) {
        self.selected_session_row = Some(idx);
        cx.notify();
    }

    pub fn cancel_db_session(&mut self, pid: String, cx: &mut Context<Self>) {
        if self.active_connection().is_some_and(|c| c.read_only) {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.ro_cancel").to_string();
            cx.notify();
            return;
        }
        let Ok(pid_num) = pid.trim().parse::<i64>() else {
            return;
        };
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(ferrumdb_core::DriverKind::Sqlite);
        if !driver.capabilities().supports_sessions_view {
            return;
        }
        let sql_opt = match driver {
            ferrumdb_core::DriverKind::PostgreSql => Some(format!("SELECT pg_cancel_backend({pid_num});")),
            ferrumdb_core::DriverKind::MySql | ferrumdb_core::DriverKind::MariaDb => {
                Some(format!("KILL QUERY {pid_num};"))
            }
            _ => None,
        };
        if let Some(sql) = sql_opt {
            match self.rt.block_on(self.session.execute(&sql)) {
                Ok(_) => {
                    let pid_str = pid_num.to_string();
                    self.status_message = ferrumdb_core::tf(self.preferences.locale, "act_sch.session_cancelled", &[("pid", &pid_str)]);
                    self.load_active_sessions(cx);
                }
                Err(err) => {
                    let pid_str = pid_num.to_string();
                    let err_str = err.to_string();
                    self.status_message = ferrumdb_core::tf(
                        self.preferences.locale,
                        "act_sch.session_cancel_err",
                        &[("pid", &pid_str), ("err", &err_str)],
                    );
                }
            }
        }
        cx.notify();
    }

    pub fn run_native_maintenance(
        &mut self,
        table_name: Option<String>,
        action: ferrumdb_core::MaintenanceAction,
        cx: &mut Context<Self>,
    ) {
        if self.active_connection().is_some_and(|c| c.read_only) {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.ro_maint").to_string();
            cx.notify();
            return;
        }
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(ferrumdb_core::DriverKind::Sqlite);
        let ident = table_name.as_deref().map(|t| self.qualified_table_ident(t));
        match ferrumdb_core::build_maintenance_sql(&driver, ident.as_deref(), action) {
            Ok(sql) => match self.rt.block_on(self.session.execute(&sql)) {
                Ok(_) => {
                    self.status_message = ferrumdb_core::tf(
                        self.preferences.locale,
                        "act_sch.maint_done",
                        &[("action", action.label()), ("sql", &sql)],
                    );
                }
                Err(err) => {
                    let err_str = err.to_string();
                    self.status_message = ferrumdb_core::tf(
                        self.preferences.locale,
                        "act_sch.maint_err",
                        &[("action", action.label()), ("err", &err_str)],
                    );
                }
            },
            Err(err) => {
                self.status_message = err.to_string();
            }
        }
        cx.notify();
    }

    pub fn inspect_table_grants(&mut self, table_name: &str, cx: &mut Context<Self>) {
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(ferrumdb_core::DriverKind::Sqlite);
        let Some(sql) = ferrumdb_core::build_grants_query(&driver, table_name) else {
            self.status_message = ferrumdb_core::tf(
                self.preferences.locale,
                "act_sch.grants_unsupported",
                &[("driver", driver.display_name())],
            );
            cx.notify();
            return;
        };
        match self.rt.block_on(self.session.query(&sql, Some(200))) {
            Ok(rs) => {
                let count_str = rs.row_count().to_string();
                self.status_message = ferrumdb_core::tf(
                    self.preferences.locale,
                    "act_sch.grants_loaded",
                    &[("table", table_name), ("count", &count_str)],
                );
                let row_offset = self.grid_offset;
                self.result_table.update(cx, |table, cx| {
                    table.delegate_mut().set_row_offset(row_offset);
                    table.delegate_mut().set_result(rs);
                    table.refresh(cx);
                });
                self.sql_results_visible = true;
                self.bottom_view = crate::app::BottomViewMode::Data;
            }
            Err(err) => {
                self.status_message = ferrumdb_core::tf(self.preferences.locale, "act_sch.grants_err", &[("err", &err.to_string())]);
            }
        }
        cx.notify();
    }

    pub fn reload_tasks(&mut self, cx: &mut Context<Self>) {
        self.saved_tasks = self.task_store.load().unwrap_or_default();
        self.task_logs = self.task_store.load_logs().unwrap_or_default();
        cx.notify();
    }

    pub fn select_saved_task(&mut self, id: ferrumdb_core::Uuid, cx: &mut Context<Self>) {
        self.selected_task_id = if self.selected_task_id == Some(id) {
            None
        } else {
            Some(id)
        };
        cx.notify();
    }

    pub fn save_active_sql_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.task_name_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.status_message = "Informe um nome para a tarefa antes de salvar.".to_string();
            cx.notify();
            return;
        }
        let sql = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
            .map(|ed| ed.read(cx).value().trim().to_string())
            .unwrap_or_default();
        if sql.is_empty() {
            self.status_message = "Editor SQL vazio: nada para salvar como tarefa.".to_string();
            cx.notify();
            return;
        }
        let connection_name = self
            .active_connection()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Demo".to_string());
        let task = ferrumdb_core::SavedTask {
            id: ferrumdb_core::Uuid::new_v4(),
            name: name.clone(),
            kind: ferrumdb_core::SavedTaskKind::SqlScript {
                connection_name,
                sql,
            },
            last_run_epoch_secs: None,
            last_status: None,
        };
        match self.task_store.upsert_task(task) {
            Ok(()) => {
                self.task_name_input.update(cx, |inp, cx| inp.set_value("", window, cx));
                self.saved_tasks = self.task_store.load().unwrap_or_default();
                self.status_message = format!("Tarefa '{name}' salva em tasks.json.");
            }
            Err(err) => {
                self.status_message = format!("Erro ao salvar tarefa: {err}");
            }
        }
        cx.notify();
    }

    pub fn delete_saved_task(&mut self, id: ferrumdb_core::Uuid, cx: &mut Context<Self>) {
        if let Err(err) = self.task_store.delete_task(id) {
            self.status_message = ferrumdb_core::tf(self.preferences.locale, "act_sch.task_delete_err", &[("err", &err.to_string())]);
        } else {
            if self.selected_task_id == Some(id) {
                self.selected_task_id = None;
            }
            self.saved_tasks = self.task_store.load().unwrap_or_default();
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.task_deleted").to_string();
        }
        cx.notify();
    }

    pub fn cancel_running_task(&mut self, cx: &mut Context<Self>) {
        self.task_cancel_flag.store(true, std::sync::atomic::Ordering::Relaxed);
        self.task_progress_label = Some(ferrumdb_core::t(self.preferences.locale, "act_sch.task_cancelling").to_string());
        cx.notify();
    }

    pub fn run_saved_task(&mut self, id: ferrumdb_core::Uuid, cx: &mut Context<Self>) {
        let Some(mut task) = self.saved_tasks.iter().find(|t| t.id == id).cloned() else {
            return;
        };
        if self.task_running {
            return;
        }
        let locale = self.preferences.locale;
        self.task_cancel_flag.store(false, std::sync::atomic::Ordering::Relaxed);
        self.task_running = true;
        self.task_progress_label = Some(ferrumdb_core::tf(locale, "act_sch.task_running_short", &[("name", &task.name)]));
        self.background_loading_label = Some(ferrumdb_core::tf(locale, "act_sch.task_running", &[("name", &task.name)]));
        cx.notify();

        let started_epoch_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let session = self.session.clone();
        let connections = self.connections.clone();
        let max_rows = self.max_rows;
        let active_driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(ferrumdb_core::DriverKind::Sqlite);
        let cancel = self.task_cancel_flag.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();

        self.rt.spawn(async move {
            let t0 = std::time::Instant::now();
            let mut step_logs = Vec::new();
            let mut errors = Vec::new();
            let mut cancelled = false;

            let res: Result<String, String> = match &task.kind {
                ferrumdb_core::SavedTaskKind::SqlScript { connection_name, sql } => {
                    let driver = connections
                        .iter()
                        .find(|c| c.name == *connection_name)
                        .map(|c| c.driver.clone())
                        .unwrap_or(active_driver);
                    match ferrumdb_sql::parse_script(sql, &driver) {
                        Err(e) => Err(e.to_string()),
                        Ok(stmts) => {
                            let total = stmts.len();
                            let mut ok_count = 0usize;
                            let mut err_msg = None;
                            for (idx, stmt) in stmts.into_iter().enumerate() {
                                if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                                    cancelled = true;
                                    let idx_str = (idx + 1).to_string();
                                    let total_str = total.to_string();
                                    step_logs.push(ferrumdb_core::tf(locale, "act_sch.task_cancelled_step", &[("idx", &idx_str), ("total", &total_str)]));
                                    break;
                                }
                                let step_res = if stmt.kind == ferrumdb_sql::StatementKind::Query {
                                    session.query(&stmt.sql, Some(max_rows)).await.map(|_| ())
                                } else {
                                    session.execute(&stmt.sql).await.map(|_| ())
                                };
                                match step_res {
                                    Ok(()) => {
                                        ok_count += 1;
                                        let ok_str = ok_count.to_string();
                                        let total_str = total.to_string();
                                        step_logs.push(ferrumdb_core::tf(locale, "act_sch.task_step_done", &[("ok", &ok_str), ("total", &total_str)]));
                                    }
                                    Err(e) => {
                                        let idx_str = (idx + 1).to_string();
                                        let total_str = total.to_string();
                                        let err_str = e.to_string();
                                        let msg = ferrumdb_core::tf(locale, "act_sch.task_step_err", &[("idx", &idx_str), ("total", &total_str), ("err", &err_str)]);
                                        errors.push(msg.clone());
                                        step_logs.push(msg.clone());
                                        err_msg = Some(msg);
                                        break;
                                    }
                                }
                            }
                            if cancelled {
                                Err(ferrumdb_core::tf(locale, "act_sch.task_cancelled", &[("name", &task.name)]))
                            } else if let Some(msg) = err_msg {
                                Err(msg)
                            } else {
                                let ok_str = ok_count.to_string();
                                Ok(ferrumdb_core::tf(locale, "act_sch.task_stmts_done", &[("count", &ok_str)]))
                            }
                        }
                    }
                }
                ferrumdb_core::SavedTaskKind::CsvExport {
                    sql,
                    output_path,
                    ..
                } => {
                    let out = output_path.clone();
                    let r = async {
                        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                            return Err("Cancelada antes de iniciar".to_string());
                        }
                        let mut cursor = session.open_cursor(sql, 500).await.map_err(|e| e.to_string())?;
                        let mut file = std::fs::File::create(&out)
                            .map_err(|e| format!("Falha ao criar '{}': {e}", out.display()))?;
                        ferrumdb_core::export_cursor_to_writer(
                            cursor.as_mut(),
                            ferrumdb_core::ExportFormat::Csv,
                            "export",
                            &ferrumdb_core::CsvExportOptions::default(),
                            &mut file,
                            500,
                            &cancel,
                        )
                        .await
                        .map_err(|e| e.to_string())
                    }
                    .await;
                    match r {
                        Ok(rows) => {
                            step_logs.push(format!("{rows} linha(s) exportada(s) para {}.", out.display()));
                            Ok(format!("{rows} linha(s) exportada(s)."))
                        }
                        Err(e) => {
                            errors.push(e.clone());
                            Err(e)
                        }
                    }
                }
                ferrumdb_core::SavedTaskKind::CsvImport {
                    table_name,
                    input_path,
                    ..
                } => match std::fs::read_to_string(input_path) {
                    Err(e) => {
                        let msg = format!("Falha ao ler '{}': {e}", input_path.display());
                        errors.push(msg.clone());
                        Err(msg)
                    }
                    Ok(raw) => match ferrumdb_core::parse_csv_with_delimiter(&raw, ',') {
                        Err(e) => {
                            let msg = e.to_string();
                            errors.push(msg.clone());
                            Err(msg)
                        }
                        Ok(parsed) => {
                            let columns = ferrumdb_core::infer_csv_columns(&parsed, true);
                            let opts = ferrumdb_core::CsvBatchImportOptions {
                                options: ferrumdb_core::CsvImportOptions {
                                    table_name: table_name.clone(),
                                    delimiter: ',',
                                    has_header: true,
                                    create_table: false,
                                    columns,
                                },
                                batch_size: 200,
                                null_marker: String::new(),
                                use_transaction: true,
                                stop_on_error: false,
                            };
                            let reader = std::io::Cursor::new(raw.into_bytes());
                            match ferrumdb_core::import_csv_reader_in_batches(
                                session.as_ref(),
                                reader,
                                &opts,
                                &cancel,
                                |_, _| {},
                            )
                            .await
                            {
                                Ok(rep) => {
                                    errors.extend(rep.errors.clone());
                                    step_logs.push(format!(
                                        "Importadas {} linha(s) em '{table_name}', {} erro(s).",
                                        rep.imported_rows,
                                        rep.errors.len()
                                    ));
                                    Ok(format!("{} linha(s) importada(s).", rep.imported_rows))
                                }
                                Err(e) => {
                                    let msg = e.to_string();
                                    errors.push(msg.clone());
                                    Err(msg)
                                }
                            }
                        }
                    },
                },
                ferrumdb_core::SavedTaskKind::DataTransfer {
                    source_connection,
                    target_connection,
                    plan,
                } => {
                    let src_cfg = connections.iter().find(|c| c.name == *source_connection).cloned();
                    let dst_cfg = connections.iter().find(|c| c.name == *target_connection).cloned();
                    match (src_cfg, dst_cfg) {
                        (Some(s), Some(d)) => {
                            let mut reg = ferrumdb_core::DriverRegistry::new();
                            ferrumdb_drivers::register_builtin_drivers(&mut reg);
                            let r = async {
                                let (es, _g1) = ferrumdb_core::open_ssh_tunnel_if_needed(&s).map_err(|e| e.to_string())?;
                                let (ed, _g2) = ferrumdb_core::open_ssh_tunnel_if_needed(&d).map_err(|e| e.to_string())?;
                                let sds = reg.connect(es).await.map_err(|e| e.to_string())?;
                                let dds = reg.connect(ed).await.map_err(|e| e.to_string())?;
                                let ss = sds.open_session().await.map_err(|e| e.to_string())?;
                                let ds = dds.open_session().await.map_err(|e| e.to_string())?;
                                ferrumdb_core::execute_data_transfer(ss.as_ref(), ds.as_ref(), plan, &cancel, |_| {})
                                    .await
                                    .map_err(|e| e.to_string())
                            }
                            .await;
                            match r {
                                Ok(rep) => {
                                    step_logs.push(format!(
                                        "{} de {} linha(s) transferida(s) em {} ms.",
                                        rep.transferred_rows, rep.total_rows, rep.elapsed_ms
                                    ));
                                    Ok(format!("{} linha(s) transferida(s).", rep.transferred_rows))
                                }
                                Err(e) => {
                                    errors.push(e.clone());
                                    Err(e)
                                }
                            }
                        }
                        _ => {
                            let msg = ferrumdb_core::t(locale, "act_sch.src_dst_not_found").to_string();
                            errors.push(msg.clone());
                            Err(msg)
                        }
                    }
                }
            };

            let elapsed_ms = t0.elapsed().as_millis() as u64;
            let success = res.is_ok() && !cancelled;
            let summary = match &res {
                Ok(s) => s.clone(),
                Err(e) => e.clone(),
            };
            task.last_run_epoch_secs = Some(started_epoch_secs);
            task.last_status = Some(if cancelled {
                "Cancelada".to_string()
            } else if success {
                "OK".to_string()
            } else {
                format!("Erro: {summary}")
            });
            let log = ferrumdb_core::TaskRunLog {
                task_id: task.id,
                task_name: task.name.clone(),
                started_epoch_secs,
                elapsed_ms,
                success,
                summary: summary.clone(),
                cancelled,
                step_logs,
                errors,
            };
            let _ = tx.send((task, log, summary));
        });

        cx.spawn(async move |this, cx| {
            if let Ok((task, log, summary)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    let _ = app.task_store.upsert_task(task.clone());
                    let _ = app.task_store.append_log(log);
                    app.saved_tasks = app.task_store.load().unwrap_or_default();
                    app.task_logs = app.task_store.load_logs().unwrap_or_default();
                    app.task_running = false;
                    app.task_progress_label = None;
                    app.background_loading_label = None;
                    app.status_message = format!("Tarefa '{}': {summary}", task.name);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn copy_table_ddl(&mut self, table_name: &str, cx: &mut Context<Self>) {
        self.load_table_structure(table_name);
        if let Some(ddl) = self
            .selected_structure
            .as_ref()
            .map(|s| s.ddl.clone())
        {
            self.copy_text_to_clipboard(ddl, &format!("DDL de '{table_name}' copiado"), cx);
        }
    }

    fn build_truncate_table_sql(&self, table_name: &str) -> String {
        let qualified = self.qualified_table_ident(table_name);
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(ferrumdb_core::DriverKind::Sqlite);
        if driver == ferrumdb_core::DriverKind::Sqlite {
            format!("DELETE FROM {qualified};")
        } else {
            format!("TRUNCATE TABLE {qualified};")
        }
    }

    pub fn truncate_table(&mut self, table_name: &str, cx: &mut Context<Self>) {
        let locale = self.preferences.locale;
        if self.active_connection().is_some_and(|c| c.read_only) {
            self.status_message = ferrumdb_core::t(locale, "act_sch.ro_truncate").to_string();
            cx.notify();
            return;
        }
        let sql = self.build_truncate_table_sql(table_name);
        let conn = self.active_connection();
        let active_fallback = ferrumdb_core::t(locale, "act_sch.active_conn_fallback");
        let conn_name = conn
            .map(|c| c.name.as_str())
            .unwrap_or(active_fallback);
        let is_prod = conn.is_some_and(|c| {
            c.is_production || c.connection_type == ferrumdb_core::ConnectionType::Prod
        });
        let prod_tag = if is_prod { ferrumdb_core::t(locale, "act_sch.prod_tag") } else { "" };
        self.action_confirm_modal = Some(crate::actions_query::ActionConfirmModalState {
            title: ferrumdb_core::tf(locale, "act_sch.truncate_title", &[("prod", prod_tag)]),
            subtitle: ferrumdb_core::tf(
                locale,
                "act_sch.truncate_warn",
                &[("table", table_name), ("conn", conn_name)],
            ),
            detail: sql,
            confirm_label: ferrumdb_core::t(locale, "act_sch.truncate_confirm").to_string(),
            action: crate::actions_query::PendingConfirmAction::TruncateTable {
                table_name: table_name.to_string(),
            },
        });
        cx.notify();
    }

    pub(crate) fn truncate_table_confirmed(&mut self, table_name: &str, cx: &mut Context<Self>) {
        let sql = self.build_truncate_table_sql(table_name);
        match self.rt.block_on(self.session.execute(&sql)) {
            Ok(_) => {
                self.status_message = ferrumdb_core::tf(self.preferences.locale, "act_sch.table_truncated", &[("table", table_name)]);
                if self
                    .selected_structure
                    .as_ref()
                    .is_some_and(|s| s.table_name == table_name)
                {
                    self.refresh_grid_data(cx);
                }
            }
            Err(err) => {
                self.status_message = ferrumdb_core::tf(
                    self.preferences.locale,
                    "act_sch.truncate_err",
                    &[("table", table_name), ("err", &err.to_string())],
                );
            }
        }
        cx.notify();
    }

    pub fn compare_table_data_against_connection(
        &mut self,
        table_name: String,
        target_conn_id: ferrumdb_core::ConnectionId,
        cx: &mut Context<Self>,
    ) {
        let Some(target_cfg) = self
            .connections
            .iter()
            .find(|c| c.id == target_conn_id)
            .cloned()
        else {
            return;
        };
        let active_driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(ferrumdb_core::DriverKind::PostgreSql);
        let schema = self.active_schema.clone();
        let qualified = self.qualified_table_ident(&table_name);
        let src_session = self.session.clone();
        let registry = self.registry.clone();
        self.background_loading_label = Some(format!(
            "Comparando dados de '{table_name}' com '{}'...",
            target_cfg.name
        ));
        cx.notify();

        let (tx, rx) = tokio::sync::oneshot::channel();
        self.rt.spawn(async move {
            let outcome: Result<
                (ferrumdb_core::DataDiffReport, Vec<String>),
                String,
            > = async {
                let cols = src_session
                    .list_columns(schema.as_deref(), &table_name)
                    .await
                    .map_err(|e| e.to_string())?;
                let key_col = cols
                    .iter()
                    .find(|c| c.is_primary_key)
                    .or_else(|| cols.first())
                    .map(|c| c.name.clone())
                    .ok_or_else(|| "Tabela sem colunas para comparação.".to_string())?;

                let q = format!("SELECT * FROM {qualified} LIMIT 1000;");
                let src_rs = src_session
                    .query(&q, Some(1000))
                    .await
                    .map_err(|e| e.to_string())?;

                let (eff_cfg, _guard) =
                    ferrumdb_core::open_ssh_tunnel_if_needed(&target_cfg)
                        .map_err(|e| e.to_string())?;
                let ds = registry.connect(eff_cfg).await.map_err(|e| e.to_string())?;
                let dst_session = ds.open_session().await.map_err(|e| e.to_string())?;
                let dst_rs = dst_session
                    .query(&q, Some(1000))
                    .await
                    .map_err(|e| e.to_string())?;

                let report = ferrumdb_core::diff_result_sets(&table_name, &key_col, &src_rs, &dst_rs)
                    .map_err(|e| e.to_string())?;
                let sync_sql =
                    ferrumdb_core::generate_data_sync_sql(&active_driver, &qualified, &report);
                Ok((report, sync_sql))
            }
            .await;
            let _ = tx.send(outcome);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.background_loading_label = None;
                    match res {
                        Ok((report, sync_sql)) => {
                            app.status_message = format!(
                                "Data Diff '{}': +{} adicionada(s), ~{} modificada(s), -{} removida(s)",
                                report.table_name, report.added, report.modified, report.removed
                            );
                            app.data_diff_report = Some(report);
                            app.data_diff_sync_sql = sync_sql;
                            app.sql_results_visible = true;
                            app.bottom_view = crate::app::BottomViewMode::Compare;
                        }
                        Err(err) => {
                            app.status_message = format!("Erro no Data Diff: {err}");
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn backup_database_to_sql(
        &mut self,
        scope: ferrumdb_core::BackupScope,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(conn) = self.active_connection().cloned() else {
            return;
        };
        if conn.driver.is_nosql() {
            self.status_message = "Backup SQL disponível apenas para bancos relacionais.".to_string();
            cx.notify();
            return;
        }
        let table_names: Vec<String> = self
            .tables
            .iter()
            .filter(|t| !t.is_view)
            .map(|t| t.name.clone())
            .collect();
        if table_names.is_empty() {
            self.status_message = "Nenhuma tabela encontrada para backup.".to_string();
            cx.notify();
            return;
        }
        let start_dir = ferrumdb_core::default_scripts_dir();
        let default_name = format!(
            "backup_{}.sql",
            conn.database
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(&conn.name)
                .replace(['/', '\\', ' '], "_")
        );
        let rx = cx.prompt_for_new_path(&start_dir, Some(&default_name));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(out_path))) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    let session = app.session.clone();
                    let driver = conn.driver.clone();
                    let schema = app.active_schema.clone();
                    let tables = table_names.clone();
                    let path_clone = out_path.clone();
                    app.background_loading_label =
                        Some(format!("Gerando backup em {}...", out_path.display()));
                    cx.notify();

                    let (tx, rx_done) = tokio::sync::oneshot::channel();
                    app.rt.spawn(async move {
                        let res: Result<(usize, usize), String> = async {
                            let mut file = std::fs::File::create(&path_clone)
                                .map_err(|e| format!("Erro ao criar arquivo: {e}"))?;
                            ferrumdb_core::write_sql_backup(
                                session.as_ref(),
                                &driver,
                                schema.as_deref(),
                                &tables,
                                scope,
                                &mut file,
                            )
                            .await
                            .map_err(|e| e.to_string())
                        }
                        .await;
                        let _ = tx.send(res);
                    });

                    cx.spawn(async move |this2, cx2| {
                        if let Ok(res) = rx_done.await {
                            let _ = this2.update(cx2, |app2, cx2| {
                                app2.background_loading_label = None;
                                match res {
                                    Ok((tbls, rows)) => {
                                        let msg = format!(
                                            "Backup concluído: {tbls} tabela(s), {rows} linha(s) em {}",
                                            out_path.display()
                                        );
                                        app2.sql_output_log.push(msg.clone());
                                        app2.status_message = msg;
                                    }
                                    Err(err) => {
                                        let msg = format!("Erro no backup: {err}");
                                        app2.error_log_lines.push(msg.clone());
                                        app2.status_message = msg;
                                    }
                                }
                                cx2.notify();
                            });
                        }
                    })
                    .detach();
                });
            }
        })
        .detach();
    }

    pub fn restore_database_from_sql(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_connection().is_some_and(|c| c.read_only) {
            self.status_message = "Conexão em modo somente leitura: restore bloqueado.".to_string();
            cx.notify();
            return;
        }
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Selecionar arquivo de backup (.sql)".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |app, cx| {
                    let sql = match std::fs::read_to_string(&path) {
                        Ok(s) => s,
                        Err(err) => {
                            app.status_message = format!("Erro ao ler backup: {err}");
                            cx.notify();
                            return;
                        }
                    };
                    let driver = app
                        .active_connection()
                        .map(|c| c.driver.clone())
                        .unwrap_or(ferrumdb_core::DriverKind::PostgreSql);
                    let stmts = match ferrumdb_sql::parse_script(&sql, &driver) {
                        Ok(s) => s,
                        Err(err) => {
                            app.status_message = format!("Erro de sintaxe no backup: {err}");
                            cx.notify();
                            return;
                        }
                    };
                    let session = app.session.clone();
                    let total = stmts.len();
                    app.background_loading_label =
                        Some(format!("Restaurando {total} instrução(ões) de {}...", path.display()));
                    cx.notify();

                    let (tx, rx_done) = tokio::sync::oneshot::channel();
                    app.rt.spawn(async move {
                        let mut ok_count = 0usize;
                        let mut err_msg: Option<String> = None;
                        for stmt in stmts {
                            if let Err(e) = session.execute(&stmt.sql).await {
                                err_msg = Some(e.to_string());
                                break;
                            }
                            ok_count += 1;
                        }
                        let _ = tx.send((ok_count, total, err_msg));
                    });

                    cx.spawn(async move |this2, cx2| {
                        if let Ok((ok_count, total, err_msg)) = rx_done.await {
                            let _ = this2.update(cx2, |app2, cx2| {
                                app2.background_loading_label = None;
                                match err_msg {
                                    None => {
                                        let msg = format!(
                                            "Restore concluído: {ok_count}/{total} instrução(ões) executadas de {}",
                                            path.display()
                                        );
                                        app2.sql_output_log.push(msg.clone());
                                        app2.status_message = msg;
                                        app2.refresh_schema_action(cx2);
                                    }
                                    Some(err) => {
                                        let msg = format!(
                                            "Restore interrompido após {ok_count}/{total}: {err}"
                                        );
                                        app2.error_log_lines.push(msg.clone());
                                        app2.status_message = msg;
                                    }
                                }
                                cx2.notify();
                            });
                        }
                    })
                    .detach();
                });
            }
        })
        .detach();
    }

    pub fn open_data_diff_sync_sql(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.data_diff_sync_sql.is_empty() {
            return;
        }
        let tbl = self
            .data_diff_report
            .as_ref()
            .map_or("dados", |r| r.table_name.as_str());
        let sql = format!(
            "-- Script de sincronização gerado pelo Data Diff ({tbl})\n\n{}",
            self.data_diff_sync_sql.join("\n")
        );
        self.new_sql_tab_with_content(format!("Sync: {tbl}"), sql, window, cx);
    }

    pub fn generate_seed_sql_for_table(
        &mut self,
        table_name: &str,
        row_count: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(ferrumdb_core::DriverKind::PostgreSql);
        if driver.is_nosql() {
            self.status_message = "Seed SQL disponível apenas para bancos relacionais.".to_string();
            cx.notify();
            return;
        }
        let schema = self.active_schema.clone();
        let qualified = self.qualified_table_ident(table_name);
        let session = self.session.clone();
        let tbl_owned = table_name.to_string();
        self.background_loading_label = Some(format!("Gerando seed para '{tbl_owned}'..."));
        cx.notify();

        let (tx, rx) = tokio::sync::oneshot::channel();
        self.rt.spawn(async move {
            let cols = session
                .list_columns(schema.as_deref(), &tbl_owned)
                .await
                .unwrap_or_default();
            let _ = tx.send((tbl_owned, cols));
        });

        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            if let Ok((tbl_name, cols)) = rx.await {
                let _ = cx.update_window(window_handle, |_, window, cx| {
                    let _ = this.update(cx, |app, cx| {
                        app.background_loading_label = None;
                        if cols.is_empty() {
                            app.status_message = format!(
                                "Nenhuma coluna encontrada para gerar seed em '{tbl_name}'."
                            );
                        } else {
                            let seed = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map_or(42, |d| d.as_secs());
                            let stmts = ferrumdb_core::generate_seed_inserts(
                                &driver,
                                &qualified,
                                &cols,
                                row_count,
                                seed,
                            );
                            let sql = if stmts.is_empty() {
                                format!("-- Nenhuma coluna elegível para seed em {qualified}")
                            } else {
                                format!(
                                    "-- Seed gerado automaticamente ({row_count} linhas)\n\n{}",
                                    stmts.join("\n\n")
                                )
                            };
                            app.new_sql_tab_with_content(
                                format!("Seed: {tbl_name}"),
                                sql,
                                window,
                                cx,
                            );
                            app.status_message = format!(
                                "Script de seed com {row_count} linhas gerado para '{tbl_name}'."
                            );
                        }
                        cx.notify();
                    });
                });
            }
        })
        .detach();
    }

    pub fn drop_table(&mut self, table_name: &str, cx: &mut Context<Self>) {
        let locale = self.preferences.locale;
        if self.active_connection().is_some_and(|c| c.read_only) {
            self.status_message = ferrumdb_core::t(locale, "act_sch.ro_drop").to_string();
            cx.notify();
            return;
        }
        let conn = self.active_connection();
        let driver = conn.map(|c| c.driver.clone());
        let qualified = self.qualified_table_ident(table_name);
        let sql = match driver {
            Some(ferrumdb_core::DriverKind::Redis) => {
                format!("DEL \"{}\"", table_name.replace('"', "\\\""))
            }
            Some(ferrumdb_core::DriverKind::MongoDb) => {
                serde_json::json!({ "drop": table_name }).to_string()
            }
            _ => format!("DROP TABLE {qualified};"),
        };
        let active_fallback = ferrumdb_core::t(locale, "act_sch.active_conn_fallback");
        let conn_name = conn
            .map(|c| c.name.as_str())
            .unwrap_or(active_fallback);
        let is_prod = conn.is_some_and(|c| {
            c.is_production || c.connection_type == ferrumdb_core::ConnectionType::Prod
        });
        let prod_tag = if is_prod { ferrumdb_core::t(locale, "act_sch.prod_tag") } else { "" };
        self.action_confirm_modal = Some(crate::actions_query::ActionConfirmModalState {
            title: ferrumdb_core::tf(locale, "act_sch.drop_table_title", &[("prod", prod_tag)]),
            subtitle: ferrumdb_core::tf(
                locale,
                "act_sch.drop_table_warn",
                &[("table", table_name), ("conn", conn_name)],
            ),
            detail: sql,
            confirm_label: ferrumdb_core::t(locale, "act_sch.drop_table_confirm").to_string(),
            action: crate::actions_query::PendingConfirmAction::DropTable {
                table_name: table_name.to_string(),
            },
        });
        cx.notify();
    }

    pub(crate) fn drop_table_confirmed(&mut self, table_name: &str, cx: &mut Context<Self>) {
        let qualified = self.qualified_table_ident(table_name);
        let sql = format!("DROP TABLE {qualified};");
        match self.rt.block_on(self.session.execute(&sql)) {
            Ok(_) => {
                self.status_message = ferrumdb_core::tf(self.preferences.locale, "act_sch.table_dropped", &[("table", table_name)]);
                self.refresh_tables();
            }
            Err(err) => {
                self.status_message = ferrumdb_core::tf(
                    self.preferences.locale,
                    "act_sch.drop_table_err",
                    &[("table", table_name), ("err", &err.to_string())],
                );
            }
        }
        cx.notify();
    }

    pub fn drop_view(&mut self, view_name: &str, cx: &mut Context<Self>) {
        let locale = self.preferences.locale;
        if self.active_connection().is_some_and(|c| c.read_only) {
            self.status_message = ferrumdb_core::t(locale, "act_sch.ro_drop_view").to_string();
            cx.notify();
            return;
        }
        let qualified = self.qualified_table_ident(view_name);
        let sql = format!("DROP VIEW {qualified};");
        let conn = self.active_connection();
        let active_fallback = ferrumdb_core::t(locale, "act_sch.active_conn_fallback");
        let conn_name = conn
            .map(|c| c.name.as_str())
            .unwrap_or(active_fallback);
        let is_prod = conn.is_some_and(|c| {
            c.is_production || c.connection_type == ferrumdb_core::ConnectionType::Prod
        });
        let prod_tag = if is_prod { ferrumdb_core::t(locale, "act_sch.prod_tag") } else { "" };
        self.action_confirm_modal = Some(crate::actions_query::ActionConfirmModalState {
            title: ferrumdb_core::tf(locale, "act_sch.drop_view_title", &[("prod", prod_tag)]),
            subtitle: ferrumdb_core::tf(
                locale,
                "act_sch.drop_view_warn",
                &[("view", view_name), ("conn", conn_name)],
            ),
            detail: sql,
            confirm_label: ferrumdb_core::t(locale, "act_sch.drop_view_confirm").to_string(),
            action: crate::actions_query::PendingConfirmAction::DropView {
                view_name: view_name.to_string(),
            },
        });
        cx.notify();
    }

    pub(crate) fn drop_view_confirmed(&mut self, view_name: &str, cx: &mut Context<Self>) {
        let qualified = self.qualified_table_ident(view_name);
        let sql = format!("DROP VIEW {qualified};");
        match self.rt.block_on(self.session.execute(&sql)) {
            Ok(_) => {
                self.status_message = ferrumdb_core::tf(self.preferences.locale, "act_sch.view_dropped", &[("view", view_name)]);
                self.refresh_tables();
            }
            Err(err) => {
                self.status_message = ferrumdb_core::tf(
                    self.preferences.locale,
                    "act_sch.drop_view_err",
                    &[("view", view_name), ("err", &err.to_string())],
                );
            }
        }
        cx.notify();
    }

    pub fn open_create_table_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_connection().is_some_and(|c| c.read_only) {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.ro_create").to_string();
            cx.notify();
            return;
        }
        let comment_ph = ferrumdb_core::t(self.preferences.locale, "act_sch.comment_ph");
        use gpui_kit::Focusable as _;
        use gpui_kit::component::input::InputState;
        self.create_table_name.update(cx, |i, cx| {
            i.set_value(String::new(), window, cx);
        });
        let id_col = crate::create_table_modal::CreateColumnDraft {
            name_input: cx.new(|cx| {
                let mut i = InputState::new(window, cx);
                i.set_value("id", window, cx);
                i
            }),
            type_input: cx.new(|cx| {
                let mut i = InputState::new(window, cx);
                i.set_value("uuid", window, cx);
                i
            }),
            default_input: cx.new(|cx| InputState::new(window, cx).placeholder("default")),
            check_input: cx.new(|cx| InputState::new(window, cx).placeholder("CHECK")),
            comment_input: cx.new(|cx| InputState::new(window, cx).placeholder(comment_ph)),
            is_pk: true,
            nullable: false,
            is_unique: false,
            auto_increment: false,
        };
        let name_col = crate::create_table_modal::CreateColumnDraft {
            name_input: cx.new(|cx| {
                let mut i = InputState::new(window, cx);
                i.set_value("nome", window, cx);
                i
            }),
            type_input: cx.new(|cx| {
                let mut i = InputState::new(window, cx);
                i.set_value("varchar(255)", window, cx);
                i
            }),
            default_input: cx.new(|cx| InputState::new(window, cx).placeholder("default")),
            check_input: cx.new(|cx| InputState::new(window, cx).placeholder("CHECK")),
            comment_input: cx.new(|cx| InputState::new(window, cx).placeholder(comment_ph)),
            is_pk: false,
            nullable: false,
            is_unique: false,
            auto_increment: false,
        };
        self.create_table_cols = vec![id_col, name_col];
        self.create_table_type_dropdown = None;
        self.create_table_preview_open = false;
        self.create_table_open = true;
        let handle = self.create_table_name.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    pub fn close_create_table_modal(&mut self, cx: &mut Context<Self>) {
        self.create_table_open = false;
        self.create_table_type_dropdown = None;
        self.create_table_cols.clear();
        cx.notify();
    }

    pub fn add_create_table_column(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::component::input::InputState;
        let col_ph = ferrumdb_core::t(self.preferences.locale, "act_sch.col_ph");
        let comment_ph = ferrumdb_core::t(self.preferences.locale, "act_sch.comment_ph");
        self.create_table_cols.push(crate::create_table_modal::CreateColumnDraft {
            name_input: cx.new(|cx| InputState::new(window, cx).placeholder(col_ph)),
            type_input: cx.new(|cx| {
                let mut i = InputState::new(window, cx);
                i.set_value("varchar(255)", window, cx);
                i
            }),
            default_input: cx.new(|cx| InputState::new(window, cx).placeholder("default")),
            check_input: cx.new(|cx| InputState::new(window, cx).placeholder("CHECK")),
            comment_input: cx.new(|cx| InputState::new(window, cx).placeholder(comment_ph)),
            is_pk: false,
            nullable: true,
            is_unique: false,
            auto_increment: false,
        });
        cx.notify();
    }

    pub fn remove_create_table_column(&mut self, idx: usize, cx: &mut Context<Self>) {
        if self.create_table_cols.len() > 1 && idx < self.create_table_cols.len() {
            self.create_table_cols.remove(idx);
            cx.notify();
        }
    }

    pub fn toggle_create_col_pk(&mut self, idx: usize, cx: &mut Context<Self>) {
        if let Some(col) = self.create_table_cols.get_mut(idx) {
            col.is_pk = !col.is_pk;
            if col.is_pk {
                col.nullable = false;
            }
            cx.notify();
        }
    }

    pub fn toggle_create_col_nullable(&mut self, idx: usize, cx: &mut Context<Self>) {
        if let Some(col) = self.create_table_cols.get_mut(idx) {
            col.nullable = !col.nullable;
            cx.notify();
        }
    }

    pub fn toggle_create_col_unique(&mut self, idx: usize, cx: &mut Context<Self>) {
        if let Some(col) = self.create_table_cols.get_mut(idx) {
            col.is_unique = !col.is_unique;
            cx.notify();
        }
    }

    pub fn toggle_create_col_auto_inc(&mut self, idx: usize, cx: &mut Context<Self>) {
        if let Some(col) = self.create_table_cols.get_mut(idx) {
            col.auto_increment = !col.auto_increment;
            if col.auto_increment {
                col.nullable = false;
            }
            cx.notify();
        }
    }

    pub fn toggle_create_table_preview(&mut self, cx: &mut Context<Self>) {
        self.create_table_preview_open = !self.create_table_preview_open;
        cx.notify();
    }

    pub fn build_create_table_ddl(&self, cx: &App) -> Result<(String, String), String> {
        let table_name = self.create_table_name.read(cx).value().trim().to_string();
        if table_name.is_empty() {
            return Err("Informe o nome da nova tabela.".to_string());
        }
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(ferrumdb_core::DriverKind::Sqlite);
        let q = |ident: &str| format!("\"{}\"", ident.replace('"', "\"\""));
        let full_name = match self.active_schema.as_deref() {
            Some(s) if !s.is_empty() && s != "main" => format!("{}.{}", q(s), q(&table_name)),
            _ => q(&table_name),
        };

        let mut defs = Vec::new();
        let mut pk_cols = Vec::new();
        let mut post_stmts = Vec::new();

        for draft in &self.create_table_cols {
            let col_name = draft.name_input.read(cx).value().trim().to_string();
            let col_type = draft.type_input.read(cx).value().trim().to_string();
            if col_name.is_empty() || col_type.is_empty() {
                continue;
            }
            let def_val = draft.default_input.read(cx).value().trim().to_string();
            let check_expr = draft.check_input.read(cx).value().trim().to_string();
            let comment = draft.comment_input.read(cx).value().trim().to_string();

            let mut parts = Vec::new();
            let effective_type = if draft.auto_increment
                && driver == ferrumdb_core::DriverKind::PostgreSql
            {
                "SERIAL".to_string()
            } else {
                col_type
            };
            parts.push(format!("{} {}", q(&col_name), effective_type));
            if !draft.nullable {
                parts.push("NOT NULL".to_string());
            }
            if draft.auto_increment {
                match driver {
                    ferrumdb_core::DriverKind::MySql | ferrumdb_core::DriverKind::MariaDb => {
                        parts.push("AUTO_INCREMENT".to_string())
                    }
                    ferrumdb_core::DriverKind::Sqlite if draft.is_pk => {
                        parts.push("PRIMARY KEY AUTOINCREMENT".to_string());
                    }
                    _ => {}
                }
            }
            if !def_val.is_empty() {
                parts.push(format!("DEFAULT {def_val}"));
            }
            if draft.is_unique {
                parts.push("UNIQUE".to_string());
            }
            if !check_expr.is_empty() {
                parts.push(format!("CHECK ({check_expr})"));
            }
            if !comment.is_empty() {
                let esc = comment.replace('\'', "''");
                if matches!(
                    driver,
                    ferrumdb_core::DriverKind::MySql | ferrumdb_core::DriverKind::MariaDb
                ) {
                    parts.push(format!("COMMENT '{esc}'"));
                } else if driver == ferrumdb_core::DriverKind::PostgreSql {
                    post_stmts.push(format!(
                        "COMMENT ON COLUMN {full_name}.{} IS '{esc}';",
                        q(&col_name)
                    ));
                }
            }
            if draft.is_pk
                && !(draft.auto_increment && driver == ferrumdb_core::DriverKind::Sqlite)
            {
                pk_cols.push(q(&col_name));
            }
            defs.push(format!("    {}", parts.join(" ")));
        }

        if defs.is_empty() {
            return Err(ferrumdb_core::t(self.preferences.locale, "act_sch.add_valid_col").to_string());
        }
        if !pk_cols.is_empty() {
            defs.push(format!("    PRIMARY KEY ({})", pk_cols.join(", ")));
        }
        let mut ddl = format!("CREATE TABLE {full_name} (\n{}\n);", defs.join(",\n"));
        for st in post_stmts {
            ddl.push('\n');
            ddl.push_str(&st);
        }
        Ok((table_name, ddl))
    }

    pub fn submit_create_table(&mut self, cx: &mut Context<Self>) {
        let (table_name, ddl) = match self.build_create_table_ddl(cx) {
            Ok(v) => v,
            Err(msg) => {
                self.status_message = msg;
                cx.notify();
                return;
            }
        };
        match self.rt.block_on(self.session.execute(&ddl)) {
            Ok(_) => {
                self.create_table_open = false;
                self.create_table_preview_open = false;
                self.create_table_cols.clear();
                self.refresh_tables();
                self.status_message = format!("Tabela '{table_name}' criada.");
            }
            Err(err) => {
                self.status_message = format!("Erro ao criar tabela '{table_name}': {err}");
            }
        }
        cx.notify();
    }

    pub fn select_result_tab(&mut self, idx: usize, cx: &mut Context<Self>) {
        if let Some((_, rs)) = self.query_result_sets.get(idx).cloned() {
            self.active_result_tab = idx;
            self.result_table.update(cx, |table, cx| {
                table.delegate_mut().set_result(rs);
                table.refresh(cx);
            });
            self.bottom_view = BottomViewMode::Data;
            cx.notify();
        }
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
        let schema = self.active_schema.clone();
        let session = self.session.clone();
        let catalog = self.completion_catalog.clone();
        let schemas: Vec<String> = self.schemas.iter().map(|s| s.name.clone()).collect();
        self.expanded_columns.clear();
        self.background_loading_label = Some("Atualizando schema...".to_string());
        cx.notify();

        let (tx, rx) = tokio::sync::oneshot::channel();
        self.rt.spawn(async move {
            let tables_res = session.list_tables(schema.as_deref()).await;
            if let Ok(ref tables) = tables_res {
                let table_names: Vec<String> = tables.iter().map(|t| t.name.clone()).collect();
                let mut columns = Vec::new();
                for tbl in table_names.iter().take(60) {
                    if let Ok(cols) = session.list_columns(schema.as_deref(), tbl).await {
                        for c in cols {
                            columns.push((tbl.clone(), c.name, c.type_name));
                        }
                    }
                }
                if let Ok(mut shared) = catalog.write() {
                    shared.schemas = schemas;
                    shared.tables = table_names;
                    shared.columns = columns;
                }
            }
            let _ = tx.send(tables_res);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(tables_res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.background_loading_label = None;
                    match tables_res {
                        Ok(tables) => {
                            app.tables = tables;
                            app.status_message =
                                format!("Schema atualizado ({} tabelas)", app.tables.len());
                        }
                        Err(err) => {
                            app.status_message = format!("Erro ao atualizar schema: {err}");
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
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
            shared.enabled = self.preferences.sql_autocomplete;
            shared.schemas = self.schemas.iter().map(|s| s.name.clone()).collect();
            shared.tables = table_names;
            shared.columns = columns;
        }
    }

    pub(crate) fn load_table_structure(&mut self, table_name: &str) {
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
            let triggers = self.load_table_triggers(&driver, schema, table_name);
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
                triggers,
                ddl,
            });
        }
    }

    fn table_triggers_sql(
        driver: &DriverKind,
        schema: Option<&str>,
        table_name: &str,
    ) -> Option<String> {
        let tbl_esc = table_name.replace('\'', "''");
        match driver {
            DriverKind::Sqlite => Some(format!(
                "SELECT name, COALESCE(sql, '') FROM sqlite_master WHERE type = 'trigger' AND tbl_name = '{tbl_esc}' ORDER BY name"
            )),
            DriverKind::PostgreSql => {
                let sch = schema.unwrap_or("public").replace('\'', "''");
                Some(format!(
                    "SELECT trigger_name, action_timing || ' ' || event_manipulation || ' — ' || COALESCE(action_statement, '') \
                     FROM information_schema.triggers WHERE event_object_table = '{tbl_esc}' AND trigger_schema = '{sch}' ORDER BY trigger_name"
                ))
            }
            DriverKind::MySql | DriverKind::MariaDb => {
                let sch = schema.unwrap_or("").replace('\'', "''");
                if sch.is_empty() {
                    Some(format!(
                        "SELECT TRIGGER_NAME, CONCAT(ACTION_TIMING, ' ', EVENT_MANIPULATION, ' — ', COALESCE(ACTION_STATEMENT, '')) \
                         FROM information_schema.TRIGGERS WHERE EVENT_OBJECT_TABLE = '{tbl_esc}' ORDER BY TRIGGER_NAME"
                    ))
                } else {
                    Some(format!(
                        "SELECT TRIGGER_NAME, CONCAT(ACTION_TIMING, ' ', EVENT_MANIPULATION, ' — ', COALESCE(ACTION_STATEMENT, '')) \
                         FROM information_schema.TRIGGERS WHERE EVENT_OBJECT_TABLE = '{tbl_esc}' AND TRIGGER_SCHEMA = '{sch}' ORDER BY TRIGGER_NAME"
                    ))
                }
            }
            _ => None,
        }
    }

    fn load_table_triggers(
        &self,
        driver: &DriverKind,
        schema: Option<&str>,
        table_name: &str,
    ) -> Vec<(String, String)> {
        let Some(sql) = Self::table_triggers_sql(driver, schema, table_name) else {
            return Vec::new();
        };
        let Ok(rs) = self.rt.block_on(self.session.query(&sql, Some(200))) else {
            return Vec::new();
        };
        rs.rows
            .into_iter()
            .filter_map(|row| {
                let name = row.first().map(|v| v.display_string()).unwrap_or_default();
                let def = row.get(1).map(|v| v.display_string()).unwrap_or_default();
                if name.is_empty() { None } else { Some((name, def)) }
            })
            .collect()
    }

    fn guard_writable(&mut self, cx: &mut Context<Self>) -> bool {
        if self.active_connection().is_some_and(|c| c.read_only) {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.ro_op").to_string();
            cx.notify();
            false
        } else if self.active_connection().is_some_and(|c| c.block_ddl) {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.ddl_blocked").to_string();
            cx.notify();
            false
        } else {
            true
        }
    }

    #[allow(dead_code)]
    pub fn toggle_fk_create_form(&mut self, cx: &mut Context<Self>) {
        self.structure_form.fk_create_open = !self.structure_form.fk_create_open;
        cx.notify();
    }

    #[allow(dead_code)]
    pub fn toggle_idx_create_form(&mut self, cx: &mut Context<Self>) {
        self.structure_form.idx_create_open = !self.structure_form.idx_create_open;
        cx.notify();
    }

    pub fn toggle_idx_unique(&mut self, cx: &mut Context<Self>) {
        self.structure_form.idx_unique = !self.structure_form.idx_unique;
        cx.notify();
    }

    pub fn create_index_from_structure(&mut self, cx: &mut Context<Self>) {
        if !self.guard_writable(cx) {
            return;
        }
        let Some(table_name) = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
        else {
            return;
        };
        let idx_name = self
            .structure_form
            .idx_name_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let cols_raw = self
            .structure_form
            .idx_cols_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let cols: Vec<&str> = cols_raw
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if idx_name.is_empty() || cols.is_empty() {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.idx_req").to_string();
            cx.notify();
            return;
        }
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        let schema = self.active_schema.as_deref();
        let sql = build_create_index_sql(
            &driver,
            schema,
            &table_name,
            &idx_name,
            &cols,
            self.structure_form.idx_unique,
        );
        match self.rt.block_on(self.session.execute(&sql)) {
            Ok(_) => {
                self.structure_form.idx_create_open = false;
                self.load_table_structure(&table_name);
                self.status_message = ferrumdb_core::tf(
                    self.preferences.locale,
                    "act_sch.idx_created",
                    &[("idx", &idx_name), ("table", &table_name)],
                );
            }
            Err(err) => {
                self.status_message = ferrumdb_core::tf(
                    self.preferences.locale,
                    "act_sch.idx_create_err",
                    &[("idx", &idx_name), ("err", &err.to_string())],
                );
            }
        }
        cx.notify();
    }

    pub fn drop_index_from_structure(&mut self, idx_name: String, cx: &mut Context<Self>) {
        if !self.guard_writable(cx) {
            return;
        }
        let Some(table_name) = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
        else {
            return;
        };
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        let schema = self.active_schema.as_deref();
        let sql = build_drop_index_sql(&driver, schema, &table_name, &idx_name);
        match self.rt.block_on(self.session.execute(&sql)) {
            Ok(_) => {
                self.load_table_structure(&table_name);
                self.status_message = ferrumdb_core::tf(self.preferences.locale, "act_sch.idx_dropped", &[("idx", &idx_name)]);
            }
            Err(err) => {
                self.status_message = ferrumdb_core::tf(
                    self.preferences.locale,
                    "act_sch.idx_drop_err",
                    &[("idx", &idx_name), ("err", &err.to_string())],
                );
            }
        }
        cx.notify();
    }

    pub fn create_fk_from_structure(&mut self, cx: &mut Context<Self>) {
        if !self.guard_writable(cx) {
            return;
        }
        let Some(table_name) = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
        else {
            return;
        };
        let col = self
            .structure_form
            .fk_col_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let ref_table = self
            .structure_form
            .fk_ref_table_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let ref_col = self
            .structure_form
            .fk_ref_col_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if col.is_empty() || ref_table.is_empty() || ref_col.is_empty() {
            self.status_message =
                ferrumdb_core::t(self.preferences.locale, "act_sch.fk_fields_req").to_string();
            cx.notify();
            return;
        }
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        if matches!(driver, DriverKind::Sqlite) {
            self.status_message =
                ferrumdb_core::t(self.preferences.locale, "act_sch.sqlite_fk_add").to_string();
            cx.notify();
            return;
        }
        let schema = self.active_schema.as_deref();
        let fk_name = format!("fk_{table_name}_{col}");
        let sql = build_add_fk_sql(
            &driver,
            schema,
            &table_name,
            &fk_name,
            &col,
            &ref_table,
            &ref_col,
        );
        match self.rt.block_on(self.session.execute(&sql)) {
            Ok(_) => {
                self.structure_form.fk_create_open = false;
                self.load_table_structure(&table_name);
                self.status_message = ferrumdb_core::tf(
                    self.preferences.locale,
                    "act_sch.fk_created_on",
                    &[("fk", &fk_name), ("table", &table_name)],
                );
            }
            Err(err) => {
                self.status_message = ferrumdb_core::tf(
                    self.preferences.locale,
                    "act_sch.fk_create_named_err",
                    &[("fk", &fk_name), ("err", &err.to_string())],
                );
            }
        }
        cx.notify();
    }

    pub fn drop_fk_from_structure(&mut self, fk_name: String, cx: &mut Context<Self>) {
        if !self.guard_writable(cx) {
            return;
        }
        let Some(table_name) = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
        else {
            return;
        };
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        if matches!(driver, DriverKind::Sqlite) {
            self.status_message =
                ferrumdb_core::t(self.preferences.locale, "act_sch.sqlite_fk_drop").to_string();
            cx.notify();
            return;
        }
        let schema = self.active_schema.as_deref();
        let sql = build_drop_fk_sql(&driver, schema, &table_name, &fk_name);
        match self.rt.block_on(self.session.execute(&sql)) {
            Ok(_) => {
                self.load_table_structure(&table_name);
                self.status_message = ferrumdb_core::tf(self.preferences.locale, "act_sch.fk_dropped", &[("fk", &fk_name)]);
            }
            Err(err) => {
                self.status_message = ferrumdb_core::tf(
                    self.preferences.locale,
                    "act_sch.fk_drop_err",
                    &[("fk", &fk_name), ("err", &err.to_string())],
                );
            }
        }
        cx.notify();
    }

    pub fn open_constraint_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tbl = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
            .unwrap_or_else(|| "tabela".to_string());
        self.structure_modal.kind = Some(crate::structure_modals::StructureModalKind::Constraint);
        self.structure_modal.error = None;
        self.structure_modal.cons_kind = crate::structure_modals::ConstraintKind::UniqueKey;
        self.structure_modal.cons_selected_cols.clear();
        self.structure_modal
            .cons_name_input
            .update(cx, |inp, cx| inp.set_value(format!("{tbl}_unique"), window, cx));
        self.structure_modal
            .cons_check_expr_input
            .update(cx, |inp, cx| inp.set_value(String::new(), window, cx));
        cx.notify();
    }

    pub fn open_fk_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (tbl, first_col) = self
            .selected_structure
            .as_ref()
            .map(|s| {
                (
                    s.table_name.clone(),
                    s.columns
                        .iter()
                        .find(|c| !c.is_primary_key)
                        .or_else(|| s.columns.first())
                        .map(|c| c.name.clone())
                        .unwrap_or_default(),
                )
            })
            .unwrap_or_else(|| ("tabela".to_string(), String::new()));
        self.structure_modal.kind = Some(crate::structure_modals::StructureModalKind::ForeignKey);
        self.structure_modal.error = None;
        self.structure_modal.fk_local_col = first_col.clone();
        self.structure_modal.fk_on_delete = "NO ACTION";
        self.structure_modal.fk_on_update = "NO ACTION";
        self.structure_modal.fk_name_input.update(cx, |inp, cx| {
            let def = if first_col.is_empty() {
                format!("{tbl}_fkey")
            } else {
                format!("{tbl}_{first_col}_fkey")
            };
            inp.set_value(def, window, cx);
        });
        self.structure_modal
            .fk_ref_table_input
            .update(cx, |inp, cx| inp.set_value(String::new(), window, cx));
        self.structure_modal
            .fk_ref_col_input
            .update(cx, |inp, cx| inp.set_value("id".to_string(), window, cx));
        cx.notify();
    }

    pub fn open_index_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tbl = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
            .unwrap_or_else(|| "tabela".to_string());
        self.structure_modal.kind = Some(crate::structure_modals::StructureModalKind::Index);
        self.structure_modal.error = None;
        self.structure_modal.idx_unique = false;
        self.structure_modal.idx_selected_cols.clear();
        self.structure_modal
            .idx_name_input
            .update(cx, |inp, cx| inp.set_value(format!("{tbl}_idx"), window, cx));
        cx.notify();
    }

    pub fn open_trigger_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tbl = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
            .unwrap_or_else(|| "tabela".to_string());
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        self.structure_modal.kind = Some(crate::structure_modals::StructureModalKind::Trigger);
        self.structure_modal.error = None;
        self.structure_modal.trg_timing = "AFTER";
        self.structure_modal.trg_insert = true;
        self.structure_modal.trg_update = false;
        self.structure_modal.trg_delete = false;
        self.structure_modal
            .trg_name_input
            .update(cx, |inp, cx| inp.set_value(format!("trg_{tbl}_audit"), window, cx));
        let default_body = match driver {
            DriverKind::PostgreSql => "EXECUTE FUNCTION sua_funcao_trigger()".to_string(),
            _ => "/* comandos SQL */".to_string(),
        };
        self.structure_modal
            .trg_body_input
            .update(cx, |inp, cx| inp.set_value(default_body, window, cx));
        cx.notify();
    }

    pub fn close_structure_modal(&mut self, cx: &mut Context<Self>) {
        self.structure_modal.kind = None;
        self.structure_modal.error = None;
        cx.notify();
    }

    fn build_structure_modal_sql(&self, cx: &App) -> Result<(String, String), String> {
        let kind = self
            .structure_modal
            .kind
            .ok_or_else(|| "Nenhum modal ativo.".to_string())?;
        let table_name = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
            .ok_or_else(|| "Nenhuma tabela selecionada.".to_string())?;
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        let schema = self.active_schema.as_deref();

        let sql = match kind {
            crate::structure_modals::StructureModalKind::Constraint => {
                let name = self
                    .structure_modal
                    .cons_name_input
                    .read(cx)
                    .value()
                    .trim()
                    .to_string();
                let ck = self.structure_modal.cons_kind;
                let cols = self.structure_modal.cons_selected_cols.clone();
                let expr = self
                    .structure_modal
                    .cons_check_expr_input
                    .read(cx)
                    .value()
                    .trim()
                    .to_string();
                if name.is_empty() {
                    return Err("Informe o nome da constraint.".to_string());
                }
                crate::structure_modals::build_add_constraint_sql(
                    &driver, schema, &table_name, &name, ck, &cols, &expr,
                )
            }
            crate::structure_modals::StructureModalKind::ForeignKey => {
                let name = self
                    .structure_modal
                    .fk_name_input
                    .read(cx)
                    .value()
                    .trim()
                    .to_string();
                let local_col = self.structure_modal.fk_local_col.clone();
                let ref_table = self
                    .structure_modal
                    .fk_ref_table_input
                    .read(cx)
                    .value()
                    .trim()
                    .to_string();
                let ref_col = self
                    .structure_modal
                    .fk_ref_col_input
                    .read(cx)
                    .value()
                    .trim()
                    .to_string();
                if name.is_empty()
                    || local_col.is_empty()
                    || ref_table.is_empty()
                    || ref_col.is_empty()
                {
                    return Err(
                        "Preencha nome, coluna local, tabela e coluna referenciada.".to_string()
                    );
                }
                crate::structure_modals::build_add_fk_sql(
                    &driver,
                    schema,
                    &table_name,
                    &name,
                    &local_col,
                    &ref_table,
                    &ref_col,
                    self.structure_modal.fk_on_delete,
                    self.structure_modal.fk_on_update,
                )
            }
            crate::structure_modals::StructureModalKind::Index => {
                let name = self
                    .structure_modal
                    .idx_name_input
                    .read(cx)
                    .value()
                    .trim()
                    .to_string();
                let cols: Vec<String> = self.structure_modal.idx_selected_cols.clone();
                let col_refs: Vec<&str> = cols.iter().map(String::as_str).collect();
                if name.is_empty() || col_refs.is_empty() {
                    return Err(
                        ferrumdb_core::t(self.preferences.locale, "act_sch.idx_name_col_req").to_string()
                    );
                }
                build_create_index_sql(
                    &driver,
                    schema,
                    &table_name,
                    &name,
                    &col_refs,
                    self.structure_modal.idx_unique,
                )
            }
            crate::structure_modals::StructureModalKind::Trigger => {
                let name = self
                    .structure_modal
                    .trg_name_input
                    .read(cx)
                    .value()
                    .trim()
                    .to_string();
                let body = self
                    .structure_modal
                    .trg_body_input
                    .read(cx)
                    .value()
                    .trim()
                    .to_string();
                let mut events = Vec::new();
                if self.structure_modal.trg_insert {
                    events.push("INSERT");
                }
                if self.structure_modal.trg_update {
                    events.push("UPDATE");
                }
                if self.structure_modal.trg_delete {
                    events.push("DELETE");
                }
                if name.is_empty() || events.is_empty() || body.is_empty() {
                    return Err(
                        ferrumdb_core::t(self.preferences.locale, "act_sch.trg_req").to_string()
                    );
                }
                crate::structure_modals::build_create_trigger_sql(
                    &driver,
                    schema,
                    &table_name,
                    &name,
                    self.structure_modal.trg_timing,
                    &events,
                    &body,
                )
            }
        };
        Ok((table_name, sql))
    }

    pub fn open_structure_modal_in_editor(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sql = match self.build_structure_modal_sql(cx) {
            Ok((_, sql)) => sql,
            Err(msg) => {
                self.structure_modal.error = Some(msg);
                cx.notify();
                return;
            }
        };
        self.structure_modal.kind = None;
        self.structure_modal.error = None;
        self.new_tab(window, cx);
        self.load_sql_into_active_tab(sql, window, cx);
        self.status_message = "SQL aberto no Editor.".to_string();
        cx.notify();
    }

    pub fn submit_structure_modal(&mut self, cx: &mut Context<Self>) {
        if !self.guard_writable(cx) {
            return;
        }
        let (table_name, sql) = match self.build_structure_modal_sql(cx) {
            Ok(res) => res,
            Err(msg) => {
                self.structure_modal.error = Some(msg);
                cx.notify();
                return;
            }
        };

        match self.rt.block_on(self.session.execute(&sql)) {
            Ok(_) => {
                self.structure_modal.kind = None;
                self.structure_modal.error = None;
                self.load_table_structure(&table_name);
                self.status_message = format!("Objeto criado em '{table_name}'.");
            }
            Err(err) => {
                self.structure_modal.error = Some(err.to_string());
            }
        }
        cx.notify();
    }

    #[allow(dead_code)]
    pub fn open_create_constraint_template(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tbl = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
            .unwrap_or_else(|| "tabela".to_string());
        let qualified = self.qualified_table_ident(&tbl);
        let sql = format!(
            "-- Criar nova Constraint (UNIQUE ou CHECK)\n\
             ALTER TABLE {qualified}\n    ADD CONSTRAINT uq_{tbl}_coluna UNIQUE (\"coluna\");\n\n\
             -- Ou CHECK:\n\
             -- ALTER TABLE {qualified} ADD CONSTRAINT chk_{tbl}_regra CHECK (\"coluna\" <> '');\n"
        );
        self.new_tab(window, cx);
        self.load_sql_into_active_tab(sql, window, cx);
        self.status_message = "Template de Constraint aberto no Editor SQL.".to_string();
        cx.notify();
    }

    pub fn drop_constraint_from_structure(&mut self, name: String, cx: &mut Context<Self>) {
        if !self.guard_writable(cx) {
            return;
        }
        let Some(table_name) = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
        else {
            return;
        };
        let qualified = self.qualified_table_ident(&table_name);
        let q_name = format!("\"{}\"", name.replace('"', "\"\""));
        let sql = format!("ALTER TABLE {qualified} DROP CONSTRAINT {q_name};");
        match self.rt.block_on(self.session.execute(&sql)) {
            Ok(_) => {
                self.load_table_structure(&table_name);
                self.status_message = ferrumdb_core::tf(self.preferences.locale, "act_sch.cons_dropped", &[("name", &name)]);
            }
            Err(err) => {
                self.status_message = ferrumdb_core::tf(
                    self.preferences.locale,
                    "act_sch.cons_drop_err",
                    &[("name", &name), ("err", &err.to_string())],
                );
            }
        }
        cx.notify();
    }

    #[allow(dead_code)]
    pub fn open_create_trigger_template(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tbl = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
            .unwrap_or_else(|| "tabela".to_string());
        let qualified = self.qualified_table_ident(&tbl);
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        let sql = match driver {
            DriverKind::PostgreSql => format!(
                "-- Criar Trigger (PostgreSQL)\n\
                 CREATE TRIGGER trg_{tbl}_audit\n\
                 AFTER INSERT OR UPDATE ON {qualified}\n\
                 FOR EACH ROW\n\
                 EXECUTE FUNCTION sua_funcao_trigger();\n"
            ),
            _ => format!(
                "-- Criar Trigger\n\
                 CREATE TRIGGER trg_{tbl}_audit\n\
                 AFTER INSERT ON {qualified}\n\
                 FOR EACH ROW\n\
                 BEGIN\n\
                     -- comandos aqui\n\
                 END;\n"
            ),
        };
        self.new_tab(window, cx);
        self.load_sql_into_active_tab(sql, window, cx);
        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.trg_template_opened").to_string();
        cx.notify();
    }

    pub fn drop_trigger_from_structure(&mut self, name: String, cx: &mut Context<Self>) {
        if !self.guard_writable(cx) {
            return;
        }
        let Some(table_name) = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
        else {
            return;
        };
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        let q_name = format!("\"{}\"", name.replace('"', "\"\""));
        let sql = match driver {
            DriverKind::PostgreSql => {
                let qualified = self.qualified_table_ident(&table_name);
                format!("DROP TRIGGER {q_name} ON {qualified};")
            }
            _ => format!("DROP TRIGGER {q_name};"),
        };
        match self.rt.block_on(self.session.execute(&sql)) {
            Ok(_) => {
                self.load_table_structure(&table_name);
                self.status_message = ferrumdb_core::tf(self.preferences.locale, "act_sch.trg_dropped", &[("name", &name)]);
            }
            Err(err) => {
                self.status_message = ferrumdb_core::tf(
                    self.preferences.locale,
                    "act_sch.trg_drop_err",
                    &[("name", &name), ("err", &err.to_string())],
                );
            }
        }
        cx.notify();
    }

    pub(crate) fn load_erd_diagram(&mut self, cx: &mut Context<Self>) {
        let schema = self.active_schema.clone();
        let table_names: Vec<String> = self.tables.iter().map(|t| t.name.clone()).collect();
        let session = self.session.clone();
        self.background_loading_label = Some("Carregando Diagrama ER...".to_string());
        cx.notify();

        let (tx, rx) = tokio::sync::oneshot::channel();
        self.rt.spawn(async move {
            let mut nodes = Vec::with_capacity(table_names.len());
            for name in table_names {
                let (cols_res, fks_res) = tokio::join!(
                    session.list_columns(schema.as_deref(), &name),
                    session.list_foreign_keys(schema.as_deref(), &name),
                );
                nodes.push(ErdTableNode {
                    name,
                    columns: cols_res.unwrap_or_default(),
                    foreign_keys: fks_res.unwrap_or_default(),
                });
            }
            let _ = tx.send(nodes);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(nodes) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.erd_nodes = nodes;
                    app.background_loading_label = None;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(crate) fn load_dashboard_metrics(&mut self, cx: &mut Context<Self>) {
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        let driver_name = driver.display_name().to_string();
        let schema = self.active_schema.clone();
        let tables = self.tables.clone();
        let session = self.session.clone();
        let widgets = self.dashboard_widgets.clone();
        let connected_count = self.connected_connections.len().max(1);
        let queries_run = self.history.entries().len();
        let successes = self.history.entries().iter().filter(|e| e.success).count();
        let success_rate_pct = (successes * 100).checked_div(queries_run).unwrap_or(100);
        let total_ms: u64 = self.history.entries().iter().map(|e| e.elapsed_ms).sum();
        let avg_elapsed_ms = if queries_run == 0 {
            0
        } else {
            total_ms / (queries_run as u64)
        };

        self.background_loading_label = Some(ferrumdb_core::t(self.preferences.locale, "act_sch.dash_loading").to_string());
        cx.notify();

        let (tx, rx) = tokio::sync::oneshot::channel();
        self.rt.spawn(async move {
            let version_sql = match driver {
                DriverKind::Sqlite => "SELECT sqlite_version()",
                DriverKind::PostgreSql | DriverKind::MySql | DriverKind::MariaDb => "SELECT version()",
                DriverKind::Oracle => "SELECT banner FROM v$version WHERE ROWNUM = 1",
                DriverKind::Redis => "INFO server",
                DriverKind::MongoDb => r#"{"buildInfo": 1}"#,
                _ => "SELECT 'N/A'",
            };
            let server_version = session
                .query(version_sql, Some(1))
                .await
                .ok()
                .and_then(|rs| rs.rows.first().and_then(|r| r.first()).cloned())
                .map(|v| v.display_string())
                .unwrap_or_else(|| "Desconhecida".to_string());

            let total_tables = tables.iter().filter(|t| !t.is_view).count();
            let total_views = tables.iter().filter(|t| t.is_view).count();
            let mut total_columns = 0usize;
            let mut total_indexes = 0usize;
            let mut total_fks = 0usize;
            let mut table_column_counts = Vec::with_capacity(tables.len().min(30));

            for tbl in tables.iter().take(30) {
                let (cols_res, idxs_res, fks_res) = tokio::join!(
                    session.list_columns(schema.as_deref(), &tbl.name),
                    session.list_indexes(schema.as_deref(), &tbl.name),
                    session.list_foreign_keys(schema.as_deref(), &tbl.name),
                );
                let cols = cols_res.unwrap_or_default();
                let idxs = idxs_res.unwrap_or_default();
                let fks = fks_res.unwrap_or_default();

                total_columns += cols.len();
                total_indexes += idxs.len();
                total_fks += fks.len();
                table_column_counts.push((tbl.name.clone(), cols.len()));
            }
            table_column_counts.sort_by_key(|a| std::cmp::Reverse(a.1));

            let mut top_table_sizes: Vec<(String, u64)> = tables
                .iter()
                .filter_map(|t| t.size_bytes.map(|b| (t.name.clone(), b)))
                .collect();
            top_table_sizes.sort_by_key(|a| std::cmp::Reverse(a.1));
            let total_size_bytes = if top_table_sizes.is_empty() {
                None
            } else {
                Some(top_table_sizes.iter().map(|(_, b)| *b).sum())
            };
            let active_sessions_count = match driver {
                DriverKind::PostgreSql => session
                    .query("SELECT pid FROM pg_stat_activity;", Some(200))
                    .await
                    .map(|rs| rs.row_count())
                    .unwrap_or(connected_count),
                DriverKind::MySql | DriverKind::MariaDb => session
                    .query("SHOW PROCESSLIST;", Some(200))
                    .await
                    .map(|rs| rs.row_count())
                    .unwrap_or(connected_count),
                _ => connected_count,
            };

            let metrics = DashboardMetrics {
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
                active_sessions_count,
                total_size_bytes,
                top_table_sizes,
            };

            let mut widget_results = Vec::with_capacity(widgets.len());
            for w in &widgets {
                let res = session
                    .query(&w.sql, Some(20))
                    .await
                    .map_err(|e| e.to_string());
                widget_results.push((w.id.clone(), w.title.clone(), res));
            }
            let _ = tx.send((metrics, widget_results));
        });

        cx.spawn(async move |this, cx| {
            if let Ok((metrics, widget_results)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.dashboard_metrics = Some(metrics);
                    app.dashboard_widget_results = widget_results;
                    app.background_loading_label = None;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn add_dashboard_widget(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self
            .dashboard_widget_title_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let sql = self
            .dashboard_widget_sql_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if title.is_empty() || sql.is_empty() {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.widget_req").to_string();
            cx.notify();
            return;
        }
        let id = format!("w-{}", ferrumdb_core::Uuid::new_v4());
        self.dashboard_widgets
            .push(ferrumdb_core::DashboardWidgetConfig { id, title, sql });
        self.dashboard_widget_title_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        self.dashboard_widget_sql_input
            .update(cx, |inp, cx| inp.set_value("", window, cx));
        self.load_dashboard_metrics(cx);
        self.persist_workspace(cx);
        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.widget_added").to_string();
        cx.notify();
    }

    pub fn remove_dashboard_widget(&mut self, id: String, cx: &mut Context<Self>) {
        self.dashboard_widgets.retain(|w| w.id != id);
        self.dashboard_widget_results.retain(|(wid, _, _)| *wid != id);
        self.persist_workspace(cx);
        cx.notify();
    }

    pub fn set_dashboard_refresh(&mut self, secs: u64, cx: &mut Context<Self>) {
        self.dashboard_refresh_secs = secs;
        self.persist_workspace(cx);
        if secs > 0 {
            let expected_secs = secs;
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_secs(expected_secs))
                        .await;
                    let should_continue = this
                        .update(cx, |app, cx| {
                            if app.dashboard_refresh_secs != expected_secs {
                                return false;
                            }
                            if app.bottom_view == crate::app::BottomViewMode::Dashboard {
                                app.load_dashboard_metrics(cx);
                                cx.notify();
                            }
                            true
                        })
                        .unwrap_or(false);
                    if !should_continue {
                        break;
                    }
                }
            })
            .detach();
        }
        self.status_message = if secs == 0 {
            ferrumdb_core::t(self.preferences.locale, "act_sch.dash_auto_off").to_string()
        } else {
            let secs_str = secs.to_string();
            ferrumdb_core::tf(self.preferences.locale, "act_sch.dash_auto_on", &[("secs", &secs_str)])
        };
        cx.notify();
    }

    pub fn mark_erd_fk_source(&mut self, cx: &mut Context<Self>) {
        if let Some((tbl, col)) = self.erd_selected_col.clone() {
            self.erd_fk_source = Some((tbl.clone(), col.clone()));
            self.status_message = ferrumdb_core::tf(
                self.preferences.locale,
                "act_sch.erd_fk_source_set",
                &[("tbl", &tbl), ("col", &col)],
            );
            cx.notify();
        }
    }

    pub fn create_erd_fk_relation(&mut self, cx: &mut Context<Self>) {
        if self.active_connection().is_some_and(|c| c.read_only) {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.ro_fk").to_string();
            cx.notify();
            return;
        }
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(ferrumdb_core::DriverKind::Sqlite);
        if driver == ferrumdb_core::DriverKind::Sqlite {
            self.status_message =
                ferrumdb_core::t(self.preferences.locale, "act_sch.sqlite_fk_recreate").to_string();
            cx.notify();
            return;
        }
        let (Some((src_tbl, src_col)), Some((dst_tbl, dst_col))) =
            (self.erd_fk_source.clone(), self.erd_selected_col.clone())
        else {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.erd_fk_select_both").to_string();
            cx.notify();
            return;
        };
        if src_tbl == dst_tbl && src_col == dst_col {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.fk_same_col").to_string();
            cx.notify();
            return;
        }
        let fk_name = format!("fk_{src_tbl}_{src_col}");
        let sql = format!(
            "ALTER TABLE \"{src_tbl}\" ADD CONSTRAINT \"{fk_name}\" FOREIGN KEY (\"{src_col}\") REFERENCES \"{dst_tbl}\" (\"{dst_col}\");"
        );
        match self.rt.block_on(self.session.execute(&sql)) {
            Ok(_) => {
                self.erd_fk_source = None;
                self.load_erd_diagram(cx);
                self.status_message = ferrumdb_core::tf(
                    self.preferences.locale,
                    "act_sch.fk_created",
                    &[("src_tbl", &src_tbl), ("src_col", &src_col), ("dst_tbl", &dst_tbl), ("dst_col", &dst_col)],
                );
            }
            Err(err) => {
                self.status_message = ferrumdb_core::tf(self.preferences.locale, "act_sch.fk_create_err", &[("err", &err.to_string())]);
            }
        }
        cx.notify();
    }

    #[allow(dead_code)]
    pub fn apply_layout_preset(
        &mut self,
        preset: ferrumdb_core::WorkbenchLayoutPreset,
        cx: &mut Context<Self>,
    ) {
        self.layout_preset = preset;
        match preset {
            ferrumdb_core::WorkbenchLayoutPreset::Standard => {
                self.sql_editor_open = true;
                self.sql_results_visible = true;
                self.bottom_view = crate::app::BottomViewMode::Data;
            }
            ferrumdb_core::WorkbenchLayoutPreset::SqlFocus => {
                self.sql_editor_open = true;
                self.sql_results_visible = true;
                self.bottom_view = crate::app::BottomViewMode::Output;
            }
            ferrumdb_core::WorkbenchLayoutPreset::DataFocus => {
                self.sql_editor_open = false;
                self.sql_results_visible = true;
                self.bottom_view = crate::app::BottomViewMode::Data;
            }
            ferrumdb_core::WorkbenchLayoutPreset::Observability => {
                self.sql_editor_open = false;
                self.sql_results_visible = true;
                self.bottom_view = crate::app::BottomViewMode::Dashboard;
                self.load_dashboard_metrics(cx);
            }
        }
        self.persist_workspace(cx);
        cx.notify();
    }

    pub fn refresh_dashboard_action(&mut self, cx: &mut Context<Self>) {
        self.load_dashboard_metrics(cx);
        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.dash_refreshed").to_string();
        cx.notify();
    }

    pub fn copy_dashboard_summary(&mut self, cx: &mut Context<Self>) {
        let Some(m) = &self.dashboard_metrics else {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.dash_no_metrics").to_string();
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
        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.dash_copied").to_string();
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
            .map(|tbl| {
                let columns = self
                    .rt
                    .block_on(self.session.list_columns(schema, &tbl.name))
                    .unwrap_or_default();
                let indexes = self
                    .rt
                    .block_on(self.session.list_indexes(schema, &tbl.name))
                    .unwrap_or_default();
                let foreign_keys = self
                    .rt
                    .block_on(self.session.list_foreign_keys(schema, &tbl.name))
                    .unwrap_or_default();
                TableSchemaSnapshot {
                    name: tbl.name.clone(),
                    columns,
                    indexes,
                    foreign_keys,
                    is_view: tbl.is_view,
                    comment: tbl.comment.clone(),
                }
            })
            .collect()
    }

    fn refresh_compare_diffs(&mut self) {
        if let Some((_, base_snaps)) = &self.compare_baseline {
            let current_snaps = self.capture_current_schema_snapshots();
            let driver = self
                .active_connection()
                .map(|c| c.driver.clone())
                .unwrap_or(DriverKind::PostgreSql);
            self.compare_diffs = diff_schemas(base_snaps, &current_snaps);
            self.compare_steps =
                ferrumdb_core::generate_diff_steps(&self.compare_diffs, &current_snaps, &driver);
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
        self.compare_steps.clear();
        self.status_message = format!("Baseline capturado: {label} ({count} objetos).");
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
        let count_str = self.compare_diffs.len().to_string();
        self.status_message = ferrumdb_core::tf(
            self.preferences.locale,
            "act_sch.cmp_baseline_diff",
            &[("label", base_label), ("count", &count_str)],
        );
        cx.notify();
    }

    pub fn compare_against_connection(&mut self, conn_id: ConnectionId, cx: &mut Context<Self>) {
        let Some(cfg) = self.connections.iter().find(|c| c.id == conn_id).cloned() else {
            return;
        };
        let label = format!("{} ({})", cfg.name, cfg.driver.display_name());
        self.background_loading_label = Some(ferrumdb_core::tf(
            self.preferences.locale,
            "act_sch.cmp_comparing",
            &[("label", &label)],
        ));
        cx.notify();

        let cancel = self.task_cancel_flag.clone();
        cancel.store(false, std::sync::atomic::Ordering::Relaxed);
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.rt.spawn(async move {
            let mut reg = ferrumdb_core::DriverRegistry::new();
            ferrumdb_drivers::register_builtin_drivers(&mut reg);
            let res = async {
                let ds = reg.connect(cfg).await?;
                let session = ds.open_session().await?;
                let tables = session.list_tables(None).await?;
                let mut snaps = Vec::new();
                for tbl in tables {
                    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                        return Err(ferrumdb_core::DbError::Cancelled);
                    }
                    let (cols_res, idxs_res, fks_res) = tokio::join!(
                        session.list_columns(None, &tbl.name),
                        session.list_indexes(None, &tbl.name),
                        session.list_foreign_keys(None, &tbl.name),
                    );
                    snaps.push(TableSchemaSnapshot {
                        name: tbl.name,
                        columns: cols_res?,
                        indexes: idxs_res.unwrap_or_default(),
                        foreign_keys: fks_res.unwrap_or_default(),
                        is_view: tbl.is_view,
                        comment: tbl.comment,
                    });
                }
                Ok::<_, ferrumdb_core::DbError>(snaps)
            }
            .await;
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.background_loading_label = None;
                    match res {
                        Ok(snaps) => {
                            app.compare_baseline = Some((label.clone(), snaps));
                            app.refresh_compare_diffs();
                            let count_str = app.compare_diffs.len().to_string();
                            app.status_message = ferrumdb_core::tf(
                                app.preferences.locale,
                                "act_sch.cmp_vs_current",
                                &[("label", &label), ("count", &count_str)],
                            );
                        }
                        Err(err) => {
                            app.status_message = ferrumdb_core::tf(
                                app.preferences.locale,
                                "act_sch.cmp_conn_err",
                                &[("label", &label), ("err", &err.to_string())],
                            );
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn compare_against_local_schema(
        &mut self,
        target_schema: String,
        cx: &mut Context<Self>,
    ) {
        let session = self.session.clone();
        let label = format!("schema {target_schema}");
        self.background_loading_label = Some(format!("Comparando com '{label}'..."));
        cx.notify();

        let cancel = self.task_cancel_flag.clone();
        cancel.store(false, std::sync::atomic::Ordering::Relaxed);
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.rt.spawn(async move {
            let res = async {
                let tables = session.list_tables(Some(&target_schema)).await?;
                let mut snaps = Vec::new();
                for tbl in tables {
                    if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                        return Err(ferrumdb_core::DbError::Cancelled);
                    }
                    let (cols_res, idxs_res, fks_res) = tokio::join!(
                        session.list_columns(Some(&target_schema), &tbl.name),
                        session.list_indexes(Some(&target_schema), &tbl.name),
                        session.list_foreign_keys(Some(&target_schema), &tbl.name),
                    );
                    snaps.push(TableSchemaSnapshot {
                        name: tbl.name,
                        columns: cols_res?,
                        indexes: idxs_res.unwrap_or_default(),
                        foreign_keys: fks_res.unwrap_or_default(),
                        is_view: tbl.is_view,
                        comment: tbl.comment,
                    });
                }
                Ok::<_, ferrumdb_core::DbError>(snaps)
            }
            .await;
            let _ = tx.send((target_schema, res));
        });

        cx.spawn(async move |this, cx| {
            if let Ok((target_schema, res)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.background_loading_label = None;
                    match res {
                        Ok(snaps) => {
                            let label = format!("schema {target_schema}");
                            app.compare_baseline = Some((label.clone(), snaps));
                            app.refresh_compare_diffs();
                            let count_str = app.compare_diffs.len().to_string();
                            app.status_message = ferrumdb_core::tf(
                                app.preferences.locale,
                                "act_sch.cmp_vs_current",
                                &[("label", &label), ("count", &count_str)],
                            );
                        }
                        Err(err) => {
                            app.status_message = ferrumdb_core::tf(
                                app.preferences.locale,
                                "act_sch.cmp_schema_err",
                                &[("schema", &target_schema), ("err", &err.to_string())],
                            );
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn copy_compare_summary(&mut self, cx: &mut Context<Self>) {
        let Some((base_label, _)) = &self.compare_baseline else {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.cmp_no_baseline_copy").to_string();
            cx.notify();
            return;
        };

        let target_label = self.compare_target_label.as_deref().unwrap_or("-");
        let mut out = format!("Schema Diff: {base_label} -> {target_label}\n");
        if self.compare_diffs.is_empty() {
            out.push_str(ferrumdb_core::t(self.preferences.locale, "act_sch.cmp_no_diff"));
        } else {
            for diff in &self.compare_diffs {
                match diff {
                    TableDiff::Added(name) => out.push_str(&format!("+ Tabela: {name}\n")),
                    TableDiff::Removed(name) => out.push_str(&format!("- Tabela: {name}\n")),
                    TableDiff::Modified {
                        table,
                        column_diffs,
                        index_diffs,
                        fk_diffs,
                        ..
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
                                    ..
                                } => out.push_str(&format!(
                                    "  ~ {column}: {left_type} (null={left_nullable}) -> {right_type} (null={right_nullable})\n"
                                )),
                            }
                        }
                        for idxd in index_diffs {
                            out.push_str(&format!("  ~ Índice: {idxd:?}\n"));
                        }
                        for fkd in fk_diffs {
                            out.push_str(&format!("  ~ FK: {fkd:?}\n"));
                        }
                    }
                }
            }
        }

        cx.write_to_clipboard(ClipboardItem::new_string(out));
        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.cmp_copied").to_string();
        cx.notify();
    }

    pub fn open_compare_diff_sql(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.compare_baseline.is_none() {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.cmp_no_baseline_sql").to_string();
            cx.notify();
            return;
        }
        if self.compare_steps.is_empty() {
            self.refresh_compare_diffs();
        }
        let selected: Vec<_> = self.compare_steps.iter().filter(|s| s.selected).collect();
        let sql = if selected.is_empty() {
            let right = self.capture_current_schema_snapshots();
            generate_diff_sql(&self.compare_diffs, &right)
        } else {
            let mut out = String::from("-- FerrumDB Schema Diff Migration Script (selecionados)\n");
            for step in selected {
                if step.destructive {
                    out.push_str(&format!("-- [DESTRUTIVO] {}\n", step.label));
                }
                out.push_str(&step.sql);
                out.push('\n');
            }
            out
        };
        self.new_tab(window, cx);
        self.load_sql_into_active_tab(sql, window, cx);
        self.status_message =
            ferrumdb_core::t(self.preferences.locale, "act_sch.cmp_migration_opened").to_string();
        cx.notify();
    }

    pub fn toggle_compare_step(&mut self, idx: usize, cx: &mut Context<Self>) {
        if let Some(step) = self.compare_steps.get_mut(idx) {
            step.selected = !step.selected;
            cx.notify();
        }
    }

    pub fn apply_selected_compare_steps(&mut self, cx: &mut Context<Self>) {
        if self
            .active_connection()
            .is_some_and(|c| c.read_only || c.block_ddl)
        {
            self.status_message =
                ferrumdb_core::t(self.preferences.locale, "act_sch.cmp_blocked").to_string();
            cx.notify();
            return;
        }
        let statements: Vec<String> = self
            .compare_steps
            .iter()
            .filter(|s| s.selected && !s.sql.trim_start().starts_with("--"))
            .map(|s| s.sql.clone())
            .collect();
        if statements.is_empty() {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_sch.cmp_no_exec").to_string();
            cx.notify();
            return;
        }

        let manage_tx = !self
            .active_connection()
            .is_some_and(|c| c.auto_begin_transaction);
        if manage_tx && let Err(err) = self.rt.block_on(self.session.execute("BEGIN")) {
            self.status_message = ferrumdb_core::tf(self.preferences.locale, "act_sch.cmp_tx_err", &[("err", &err.to_string())]);
            cx.notify();
            return;
        }

        let mut applied = 0usize;
        for sql in &statements {
            if let Err(err) = self.rt.block_on(self.session.execute(sql)) {
                if manage_tx {
                    let _ = self.rt.block_on(self.session.execute("ROLLBACK"));
                }
                self.status_message =
                    ferrumdb_core::tf(self.preferences.locale, "act_sch.cmp_apply_err", &[("err", &err.to_string())]);
                cx.notify();
                return;
            }
            applied += 1;
        }

        if manage_tx && let Err(err) = self.rt.block_on(self.session.execute("COMMIT")) {
            let _ = self.rt.block_on(self.session.execute("ROLLBACK"));
            self.status_message = ferrumdb_core::tf(self.preferences.locale, "act_sch.commit_err", &[("err", &err.to_string())]);
            cx.notify();
            return;
        }

        self.refresh_tables();
        self.refresh_compare_diffs();
        let applied_str = applied.to_string();
        self.status_message = ferrumdb_core::tf(self.preferences.locale, "act_sch.cmp_applied", &[("count", &applied_str)]);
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
            ferrumdb_core::t(self.preferences.locale, "act_sch.erd_mermaid_copied").to_string();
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
        let schema_for_sql = if self.preferences.sql_qualify_schema {
            self.active_schema.as_deref()
        } else {
            None
        };
        let sql = generate_select_template(
            &driver,
            schema_for_sql,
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
        let schema_for_sql = if self.preferences.sql_qualify_schema {
            self.active_schema.as_deref()
        } else {
            None
        };
        let sql = generate_insert_template(
            &driver,
            schema_for_sql,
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

    pub fn open_update_delete_template_for_table(
        &mut self,
        table_name: &str,
        is_delete: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let schema = self.active_schema.as_deref();
        let cols = self
            .rt
            .block_on(self.session.list_columns(schema, table_name))
            .unwrap_or_default();
        let qualified = if self.preferences.sql_qualify_schema {
            match schema {
                Some(s) if s != "main" => format!("\"{s}\".\"{table_name}\""),
                _ => format!("\"{table_name}\""),
            }
        } else {
            format!("\"{table_name}\"")
        };
        let pk_col = cols
            .iter()
            .find(|c| c.is_primary_key)
            .or_else(|| cols.first())
            .map(|c| c.name.as_str())
            .unwrap_or("id");
        let sql = if is_delete {
            format!("DELETE FROM {qualified}\nWHERE \"{pk_col}\" = ?;")
        } else {
            let assignments: Vec<String> = cols
                .iter()
                .filter(|c| c.name != pk_col)
                .map(|c| format!("\"{}\" = ?", c.name))
                .collect();
            let set_clause = if assignments.is_empty() {
                format!("\"{pk_col}\" = ?")
            } else {
                assignments.join(", ")
            };
            format!("UPDATE {qualified}\nSET {set_clause}\nWHERE \"{pk_col}\" = ?;")
        };
        self.new_tab(window, cx);
        self.load_sql_into_active_tab(sql, window, cx);
        self.status_message = format!(
            "Template {} gerado para '{table_name}'.",
            if is_delete { "DELETE" } else { "UPDATE" }
        );
        cx.notify();
    }

    pub fn open_merge_template_for_table(
        &mut self,
        table_name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let schema = self.active_schema.as_deref();
        let cols = self
            .rt
            .block_on(self.session.list_columns(schema, table_name))
            .unwrap_or_default();
        let qualified = if self.preferences.sql_qualify_schema {
            match schema {
                Some(s) if s != "main" => format!("\"{s}\".\"{table_name}\""),
                _ => format!("\"{table_name}\""),
            }
        } else {
            format!("\"{table_name}\"")
        };
        let pk_col = cols
            .iter()
            .find(|c| c.is_primary_key)
            .or_else(|| cols.first())
            .map(|c| c.name.as_str())
            .unwrap_or("id");
        let non_pk: Vec<&str> = cols
            .iter()
            .filter(|c| c.name != pk_col)
            .map(|c| c.name.as_str())
            .collect();
        let update_set = if non_pk.is_empty() {
            format!("t.\"{pk_col}\" = s.\"{pk_col}\"")
        } else {
            non_pk
                .iter()
                .map(|c| format!("t.\"{c}\" = s.\"{c}\""))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let all_cols: Vec<String> = cols.iter().map(|c| format!("\"{}\"", c.name)).collect();
        let src_cols: Vec<String> = cols.iter().map(|c| format!("s.\"{}\"", c.name)).collect();
        let sql = format!(
            "MERGE INTO {qualified} AS t\nUSING (VALUES (...)) AS s ({})\nON t.\"{pk_col}\" = s.\"{pk_col}\"\nWHEN MATCHED THEN\n  UPDATE SET {update_set}\nWHEN NOT MATCHED THEN\n  INSERT ({})\n  VALUES ({});",
            all_cols.join(", "),
            all_cols.join(", "),
            src_cols.join(", ")
        );
        self.new_tab(window, cx);
        self.load_sql_into_active_tab(sql, window, cx);
        self.status_message = format!("Template MERGE gerado para '{table_name}'.");
        cx.notify();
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

    pub fn export_erd_svg(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.erd_nodes.is_empty() {
            self.status_message = "Nenhuma tabela no Diagrama ER para exportar.".to_string();
            cx.notify();
            return;
        }
        let svg = build_erd_svg(&self.erd_nodes, &self.erd_positions);
        let default_name = match self.active_schema.as_deref() {
            Some(s) if !s.is_empty() => format!("erd_{s}.svg"),
            _ => "diagrama_er.svg".to_string(),
        };
        let start_dir = std::env::var("HOME")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| std::env::current_dir().unwrap_or_default());
        let rx = cx.prompt_for_new_path(&start_dir, Some(&default_name));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(path))) = rx.await {
                let msg = match std::fs::write(&path, svg) {
                    Ok(()) => format!("Diagrama ER salvo em {}", path.display()),
                    Err(err) => format!("Erro ao salvar SVG: {err}"),
                };
                let _ = this.update_in(cx, |app, _window, cx| {
                    app.status_message = msg;
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn build_erd_svg(
    nodes: &[crate::erd_panel::ErdTableNode],
    erd_positions: &std::collections::HashMap<String, (f32, f32)>,
) -> String {
    use std::fmt::Write as _;
    let card_w = 240.0f32;
    let cols_per_row = 3usize;
    let mut col_y = vec![16.0f32; cols_per_row];
    let mut max_w = 820.0f32;
    let mut max_h = 480.0f32;
    let mut rects: std::collections::HashMap<&str, (f32, f32, f32, f32)> =
        std::collections::HashMap::new();

    for (idx, node) in nodes.iter().enumerate() {
        let col_idx = idx % cols_per_row;
        let est_h = 36.0 + (node.columns.len() as f32) * 20.0 + 10.0;
        let dx = col_idx as f32 * (card_w + 36.0) + 16.0;
        let dy = col_y[col_idx];
        col_y[col_idx] += est_h + 24.0;
        let (px, py) = erd_positions.get(&node.name).copied().unwrap_or((dx, dy));
        max_w = max_w.max(px + card_w + 32.0);
        max_h = max_h.max(py + est_h + 32.0);
        rects.insert(node.name.as_str(), (px, py, card_w, est_h));
    }

    let mut out = String::new();
    let _ = writeln!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{max_w:.0}\" height=\"{max_h:.0}\" viewBox=\"0 0 {max_w:.0} {max_h:.0}\">"
    );
    let _ = writeln!(
        out,
        "  <rect width=\"100%\" height=\"100%\" fill=\"#f8fafc\"/>"
    );
    let _ = writeln!(
        out,
        "  <style>text {{ font-family: sans-serif; font-size: 11px; fill: #1e293b; }} .hdr {{ font-weight: bold; font-size: 12px; }} .type {{ fill: #64748b; }}</style>"
    );

    for node in nodes {
        let Some(&(sx, sy, sw, sh)) = rects.get(node.name.as_str()) else {
            continue;
        };
        for fk in &node.foreign_keys {
            let Some(&(dx, dy, dw, dh)) = rects.get(fk.referenced_table.as_str()) else {
                continue;
            };
            if node.name == fk.referenced_table {
                continue;
            }
            let src_y = sy + (sh * 0.5).min(48.0);
            let dst_y = dy + (dh * 0.5).min(48.0);
            let (src_x, dst_x) = if dx >= sx + sw {
                (sx + sw, dx)
            } else if sx >= dx + dw {
                (sx, dx + dw)
            } else {
                (sx + sw, dx + dw)
            };
            let mid_x = if (src_x - dst_x).abs() < 12.0 {
                src_x.max(dst_x) + 18.0
            } else {
                (src_x + dst_x) * 0.5
            };
            let _ = writeln!(
                out,
                "  <polyline points=\"{src_x:.1},{src_y:.1} {mid_x:.1},{src_y:.1} {mid_x:.1},{dst_y:.1} {dst_x:.1},{dst_y:.1}\" fill=\"none\" stroke=\"#94a3b8\" stroke-width=\"1.5\"/>"
            );
            let _ = writeln!(
                out,
                "  <circle cx=\"{dst_x:.1}\" cy=\"{dst_y:.1}\" r=\"3\" fill=\"#3b82f6\"/>"
            );
        }
    }

    for node in nodes {
        let Some(&(px, py, pw, ph)) = rects.get(node.name.as_str()) else {
            continue;
        };
        let _ = writeln!(
            out,
            "  <rect x=\"{px:.1}\" y=\"{py:.1}\" width=\"{pw:.1}\" height=\"{ph:.1}\" rx=\"6\" fill=\"#ffffff\" stroke=\"#cbd5e1\"/>"
        );
        let _ = writeln!(
            out,
            "  <rect x=\"{px:.1}\" y=\"{py:.1}\" width=\"{pw:.1}\" height=\"28\" rx=\"6\" fill=\"#f1f5f9\" stroke=\"#cbd5e1\"/>"
        );
        let _ = writeln!(
            out,
            "  <text x=\"{:.1}\" y=\"{:.1}\" class=\"hdr\">{}</text>",
            px + 10.0,
            py + 18.0,
            xml_escape(&node.name)
        );
        for (ci, col) in node.columns.iter().enumerate() {
            let cy = py + 46.0 + (ci as f32) * 20.0;
            let prefix = if col.is_primary_key { "PK " } else { "" };
            let _ = writeln!(
                out,
                "  <text x=\"{:.1}\" y=\"{cy:.1}\">{prefix}{}</text>",
                px + 10.0,
                xml_escape(&col.name)
            );
            let _ = writeln!(
                out,
                "  <text x=\"{:.1}\" y=\"{cy:.1}\" text-anchor=\"end\" class=\"type\">{}</text>",
                px + pw - 10.0,
                xml_escape(&col.type_name)
            );
        }
    }

    out.push_str("</svg>\n");
    out
}

fn parse_cell_input_for_type(
    raw: &str,
    data_type: Option<&ferrumdb_core::DataType>,
) -> ferrumdb_core::DbValue {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("NULL") {
        return ferrumdb_core::DbValue::Null;
    }
    match data_type {
        Some(ferrumdb_core::DataType::Text | ferrumdb_core::DataType::Blob) => {
            ferrumdb_core::DbValue::Text(raw.to_string())
        }
        Some(ferrumdb_core::DataType::Date) => ferrumdb_core::DbValue::Date(trimmed.to_string()),
        Some(ferrumdb_core::DataType::Time) => ferrumdb_core::DbValue::Time(trimmed.to_string()),
        Some(ferrumdb_core::DataType::Timestamp) => {
            ferrumdb_core::DbValue::Timestamp(trimmed.to_string())
        }
        Some(ferrumdb_core::DataType::Uuid) => ferrumdb_core::DbValue::Uuid(trimmed.to_string()),
        Some(ferrumdb_core::DataType::Decimal) => {
            if trimmed.parse::<f64>().is_ok() {
                ferrumdb_core::DbValue::Decimal(trimmed.to_string())
            } else {
                ferrumdb_core::DbValue::Text(raw.to_string())
            }
        }
        Some(ferrumdb_core::DataType::Boolean) => {
            if trimmed.eq_ignore_ascii_case("TRUE")
                || trimmed == "1"
                || trimmed.eq_ignore_ascii_case("sim")
            {
                ferrumdb_core::DbValue::Bool(true)
            } else if trimmed.eq_ignore_ascii_case("FALSE")
                || trimmed == "0"
                || trimmed.eq_ignore_ascii_case("nao")
                || trimmed.eq_ignore_ascii_case("não")
            {
                ferrumdb_core::DbValue::Bool(false)
            } else {
                ferrumdb_core::DbValue::Text(raw.to_string())
            }
        }
        Some(ferrumdb_core::DataType::Integer) => trimmed
            .parse::<i64>()
            .map(ferrumdb_core::DbValue::Int)
            .unwrap_or_else(|_| ferrumdb_core::DbValue::Text(raw.to_string())),
        Some(ferrumdb_core::DataType::Float) => trimmed
            .parse::<f64>()
            .map(ferrumdb_core::DbValue::Float)
            .unwrap_or_else(|_| ferrumdb_core::DbValue::Text(raw.to_string())),
        Some(ferrumdb_core::DataType::Json) => serde_json::from_str::<serde_json::Value>(trimmed)
            .map(ferrumdb_core::DbValue::Json)
            .unwrap_or_else(|_| ferrumdb_core::DbValue::Text(raw.to_string())),
        _ => {
            if trimmed.eq_ignore_ascii_case("TRUE") {
                ferrumdb_core::DbValue::Bool(true)
            } else if trimmed.eq_ignore_ascii_case("FALSE") {
                ferrumdb_core::DbValue::Bool(false)
            } else if let Ok(i) = trimmed.parse::<i64>() {
                ferrumdb_core::DbValue::Int(i)
            } else if let Ok(f) = trimmed.parse::<f64>() {
                ferrumdb_core::DbValue::Float(f)
            } else {
                ferrumdb_core::DbValue::Text(raw.to_string())
            }
        }
    }
}

fn db_value_to_sql_literal(val: &ferrumdb_core::DbValue) -> String {
    match val {
        ferrumdb_core::DbValue::Null => "NULL".to_string(),
        ferrumdb_core::DbValue::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
        ferrumdb_core::DbValue::Int(i) => i.to_string(),
        ferrumdb_core::DbValue::Float(f) => f.to_string(),
        ferrumdb_core::DbValue::Decimal(d) => {
            if d.parse::<f64>().is_ok() {
                d.clone()
            } else {
                format!("'{}'", d.replace('\'', "''"))
            }
        }
        ferrumdb_core::DbValue::Text(s)
        | ferrumdb_core::DbValue::Date(s)
        | ferrumdb_core::DbValue::Time(s)
        | ferrumdb_core::DbValue::Timestamp(s)
        | ferrumdb_core::DbValue::Uuid(s)
        | ferrumdb_core::DbValue::Raw { value: s, .. } => {
            format!("'{}'", s.replace('\'', "''"))
        }
        ferrumdb_core::DbValue::Bytes(b) => {
            let hex: String = b.iter().map(|byte| format!("{byte:02x}")).collect();
            format!("X'{hex}'")
        }
        ferrumdb_core::DbValue::Json(v) => format!("'{}'", v.to_string().replace('\'', "''")),
        ferrumdb_core::DbValue::Array(items) => {
            let parts: Vec<String> = items.iter().map(db_value_to_sql_literal).collect();
            format!("ARRAY[{}]", parts.join(", "))
        }
    }
}

pub fn normalize_nosql_filter(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some((_, rhs)) = trimmed.split_once('=') {
        let val = rhs.trim().trim_matches('\'').trim_matches('"');
        if !val.is_empty() {
            return val.replace("''", "'");
        }
    }
    trimmed.to_string()
}

pub fn looks_like_sql_where(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    let lower = trimmed.to_lowercase();
    lower.starts_with("where ")
        || lower.contains('=')
        || lower.contains('<')
        || lower.contains('>')
        || lower.contains(" like ")
        || lower.contains(" ilike ")
        || lower.contains(" is ")
        || lower.contains(" in ")
        || lower.contains(" and ")
        || lower.contains(" or ")
        || lower.contains(" between ")
}

/// Formats grid rows with space-padded columns so pasted text stays aligned.
fn format_aligned_rows(rows: &[Vec<ferrumdb_core::DbValue>]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let str_rows: Vec<Vec<String>> = rows
        .iter()
        .map(|r| r.iter().map(|v| v.display_string()).collect())
        .collect();
    let num_cols = str_rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut widths = vec![0usize; num_cols];
    for row in &str_rows {
        for (i, cell) in row.iter().enumerate() {
            widths[i] = widths[i].max(cell.chars().count());
        }
    }
    str_rows
        .into_iter()
        .map(|row| {
            let mut line = String::new();
            let last_idx = row.len().saturating_sub(1);
            for (i, cell) in row.into_iter().enumerate() {
                line.push_str(&cell);
                if i < last_idx {
                    let pad = widths[i].saturating_sub(cell.chars().count()) + 2;
                    for _ in 0..pad {
                        line.push(' ');
                    }
                }
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::{build_erd_svg, format_aligned_rows, looks_like_sql_where, xml_escape};
    use crate::erd_panel::ErdTableNode;
    use ferrumdb_core::{ColumnInfo, DbValue, ForeignKeyInfo};
    use std::collections::HashMap;

    #[test]
    fn formats_copied_rows_aligned_with_spaces() {
        let rows = vec![
            vec![
                DbValue::Int(1),
                DbValue::Null,
                DbValue::Text("Ana Claudia".to_string()),
            ],
            vec![
                DbValue::Int(100),
                DbValue::Text("abc-123".to_string()),
                DbValue::Text("Bruno".to_string()),
            ],
        ];
        let out = format_aligned_rows(&rows);
        assert_eq!(
            out,
            "1    [NULL]   Ana Claudia\n100  abc-123  Bruno"
        );
    }

    #[test]
    fn builds_valid_erd_svg_with_nodes_and_fk_lines() {
        let nodes = vec![
            ErdTableNode {
                name: "users".to_string(),
                columns: vec![ColumnInfo {
                    name: "id".to_string(),
                    ordinal_position: 1,
                    type_name: "uuid".to_string(),
                    nullable: false,
                    default_value: None,
                    is_primary_key: true,
                    comment: None,
                }],
                foreign_keys: Vec::new(),
            },
            ErdTableNode {
                name: "orders".to_string(),
                columns: vec![ColumnInfo {
                    name: "user_id".to_string(),
                    ordinal_position: 1,
                    type_name: "uuid".to_string(),
                    nullable: false,
                    default_value: None,
                    is_primary_key: false,
                    comment: None,
                }],
                foreign_keys: vec![ForeignKeyInfo {
                    name: "fk_orders_user".to_string(),
                    columns: vec!["user_id".to_string()],
                    referenced_table: "users".to_string(),
                    referenced_columns: vec!["id".to_string()],
                }],
            },
        ];
        let svg = build_erd_svg(&nodes, &HashMap::new());
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("users"));
        assert!(svg.contains("orders"));
        assert!(svg.contains("<polyline "));
        assert_eq!(xml_escape("a<b>&\"c"), "a&lt;b&gt;&amp;&quot;c");
        assert!(looks_like_sql_where("id = 1"));
    }

    #[test]
    fn parses_cell_input_respecting_column_type() {
        use super::parse_cell_input_for_type;
        use ferrumdb_core::{DataType, DbValue};

        assert_eq!(
            parse_cell_input_for_type("01234", Some(&DataType::Text)),
            DbValue::Text("01234".to_string())
        );
        assert_eq!(
            parse_cell_input_for_type("01234", Some(&DataType::Integer)),
            DbValue::Int(1234)
        );
        assert_eq!(
            parse_cell_input_for_type("null", Some(&DataType::Integer)),
            DbValue::Null
        );
        assert_eq!(
            parse_cell_input_for_type("sim", Some(&DataType::Boolean)),
            DbValue::Bool(true)
        );
    }

    #[::core::prelude::v1::test]
    fn builds_index_and_fk_ddl_for_drivers() {
        use super::{
            build_add_fk_sql, build_create_index_sql, build_drop_fk_sql, build_drop_index_sql,
        };
        use ferrumdb_core::DriverKind;

        assert_eq!(
            build_create_index_sql(
                &DriverKind::PostgreSql,
                Some("public"),
                "users",
                "idx_users_email",
                &["email"],
                true
            ),
            "CREATE UNIQUE INDEX \"idx_users_email\" ON \"public\".\"users\" (\"email\")"
        );
        assert_eq!(
            build_drop_index_sql(
                &DriverKind::MySql,
                Some("app"),
                "users",
                "idx_users_email"
            ),
            "DROP INDEX `idx_users_email` ON `app`.`users`"
        );
        assert_eq!(
            build_add_fk_sql(
                &DriverKind::PostgreSql,
                Some("public"),
                "orders",
                "fk_orders_user",
                "user_id",
                "users",
                "id"
            ),
            "ALTER TABLE \"public\".\"orders\" ADD CONSTRAINT \"fk_orders_user\" FOREIGN KEY (\"user_id\") REFERENCES \"public\".\"users\" (\"id\")"
        );
        assert_eq!(
            build_drop_fk_sql(
                &DriverKind::MySql,
                None,
                "orders",
                "fk_orders_user"
            ),
            "ALTER TABLE `orders` DROP FOREIGN KEY `fk_orders_user`"
        );
    }

    #[::core::prelude::v1::test]
    fn builds_fk_filter_clause_for_referenced_column() {
        use super::build_fk_filter_clause;
        use ferrumdb_core::{DbValue, DriverKind};

        assert_eq!(
            build_fk_filter_clause(&DriverKind::PostgreSql, "id", &DbValue::Int(42)),
            "\"id\" = 42"
        );
        assert_eq!(
            build_fk_filter_clause(&DriverKind::MySql, "user_id", &DbValue::Text("abc".into())),
            "`user_id` = 'abc'"
        );
    }
}

fn quote_ident(driver: &DriverKind, ident: &str) -> String {
    match driver {
        DriverKind::MySql | DriverKind::MariaDb => {
            format!("`{}`", ident.replace('`', "``"))
        }
        _ => format!("\"{}\"", ident.replace('"', "\"\"")),
    }
}

pub(crate) fn build_fk_filter_clause(
    driver: &DriverKind,
    ref_col: &str,
    val: &ferrumdb_core::DbValue,
) -> String {
    format!("{} = {}", quote_ident(driver, ref_col), db_value_to_sql_literal(val))
}

fn quote_table_name(driver: &DriverKind, schema: Option<&str>, table: &str) -> String {
    let q_tbl = quote_ident(driver, table);
    match schema.filter(|s| !s.is_empty() && *s != "main") {
        Some(s) => format!("{}.{q_tbl}", quote_ident(driver, s)),
        None => q_tbl,
    }
}

pub fn build_create_index_sql(
    driver: &DriverKind,
    schema: Option<&str>,
    table_name: &str,
    index_name: &str,
    columns: &[&str],
    unique: bool,
) -> String {
    let uniq = if unique { "UNIQUE " } else { "" };
    let q_idx = quote_ident(driver, index_name);
    let q_tbl = quote_table_name(driver, schema, table_name);
    let q_cols = columns
        .iter()
        .map(|c| quote_ident(driver, c))
        .collect::<Vec<_>>()
        .join(", ");
    format!("CREATE {uniq}INDEX {q_idx} ON {q_tbl} ({q_cols})")
}

pub fn build_drop_index_sql(
    driver: &DriverKind,
    schema: Option<&str>,
    table_name: &str,
    index_name: &str,
) -> String {
    let q_idx = quote_ident(driver, index_name);
    match driver {
        DriverKind::MySql | DriverKind::MariaDb => {
            let q_tbl = quote_table_name(driver, schema, table_name);
            format!("DROP INDEX {q_idx} ON {q_tbl}")
        }
        DriverKind::PostgreSql => {
            let qualified_idx = match schema.filter(|s| !s.is_empty()) {
                Some(s) => format!("{}.{q_idx}", quote_ident(driver, s)),
                None => q_idx,
            };
            format!("DROP INDEX {qualified_idx}")
        }
        _ => format!("DROP INDEX {q_idx}"),
    }
}

pub fn build_add_fk_sql(
    driver: &DriverKind,
    schema: Option<&str>,
    table_name: &str,
    fk_name: &str,
    col: &str,
    ref_table: &str,
    ref_col: &str,
) -> String {
    let q_tbl = quote_table_name(driver, schema, table_name);
    let q_fk = quote_ident(driver, fk_name);
    let q_col = quote_ident(driver, col);
    let q_ref_tbl = quote_table_name(driver, schema, ref_table);
    let q_ref_col = quote_ident(driver, ref_col);
    format!(
        "ALTER TABLE {q_tbl} ADD CONSTRAINT {q_fk} FOREIGN KEY ({q_col}) REFERENCES {q_ref_tbl} ({q_ref_col})"
    )
}

pub fn build_drop_fk_sql(
    driver: &DriverKind,
    schema: Option<&str>,
    table_name: &str,
    fk_name: &str,
) -> String {
    let q_tbl = quote_table_name(driver, schema, table_name);
    let q_fk = quote_ident(driver, fk_name);
    match driver {
        DriverKind::MySql | DriverKind::MariaDb => {
            format!("ALTER TABLE {q_tbl} DROP FOREIGN KEY {q_fk}")
        }
        _ => format!("ALTER TABLE {q_tbl} DROP CONSTRAINT {q_fk}"),
    }
}

#[derive(Debug, Clone)]
pub struct GridConfirmModalState {
    pub statements: Vec<String>,
    pub has_primary_key: bool,
}

pub fn validate_dml_rows_affected(sql: &str, rows_affected: u64) -> Result<(), String> {
    let upper = sql.trim_start().to_ascii_uppercase();
    if upper.starts_with("UPDATE ") || upper.starts_with("DELETE ") {
        if rows_affected == 0 {
            return Err("Conflito de concorrência ou registro não encontrado (0 linhas afetadas)".to_string());
        }
        if rows_affected > 1 {
            return Err(format!(
                "Conflito de identidade: afetaria {rows_affected} linhas em vez de 1"
            ));
        }
    }
    Ok(())
}

pub fn render_grid_confirm_modal(
    state: &GridConfirmModalState,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    use gpui_kit::component::Sizable as _;
    use gpui_kit::component::StyledExt as _;
    use gpui_kit::component::button::{Button, ButtonVariants as _};
    use gpui_kit::component::ActiveTheme as _;
    use gpui_kit::prelude::FluentBuilder as _;

    let theme = cx.theme();
    let bg = theme.background;
    let border_color = theme.border;
    let subtle = theme.secondary;
    let preview = state.statements.join("\n");
    let count = state.statements.len();
    let stmts_to_run = state.statements.clone();

    div()
        .id("grid-confirm-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x00000088))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.grid_confirm_modal = None;
            cx.notify();
        }))
        .child(
            div()
                .id("grid-confirm-card")
                .w(px(640.))
                .bg(bg)
                .border_1()
                .border_color(border_color)
                .rounded_lg()
                .shadow_lg()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pb_2()
                        .border_b_1()
                        .border_color(border_color)
                        .child(
                            div()
                                .text_base()
                                .font_semibold()
                                .child({
                                    let count_str = count.to_string();
                                    ferrumdb_core::tf(crate::app::current_locale(cx), "act_sch.grid_confirm_title", &[("count", &count_str)])
                                }),
                        )
                        .child(
                            Button::new("grid-confirm-close")
                                .ghost()
                                .xsmall()
                                .label("×")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.grid_confirm_modal = None;
                                    cx.notify();
                                })),
                        ),
                )
                .when(!state.has_primary_key, |card| {
                    card.child(
                        div()
                            .p_2()
                            .rounded_md()
                            .border_1()
                            .border_color(theme.warning)
                            .text_xs()
                            .text_color(theme.warning)
                            .child(ferrumdb_core::t(crate::app::current_locale(cx), "act_sch.grid_no_pk_warn")),
                    )
                })
                .child(
                    div()
                        .id("grid-confirm-sql-preview")
                        .max_h(px(260.))
                        .overflow_y_scroll()
                        .p_3()
                        .rounded_md()
                        .bg(subtle)
                        .border_1()
                        .border_color(border_color)
                        .font_family("monospace")
                        .text_xs()
                        .child(preview),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .pt_2()
                        .border_t_1()
                        .border_color(border_color)
                        .child(
                            Button::new("grid-confirm-open-editor")
                                .outline()
                                .small()
                                .label(ferrumdb_core::t(crate::app::current_locale(cx), "act_sch.open_in_editor"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.grid_confirm_modal = None;
                                    this.preview_pending_grid_sql(window, cx);
                                })),
                        )
                        .child(
                            Button::new("grid-confirm-cancel")
                                .outline()
                                .small()
                                .label(ferrumdb_core::t(crate::app::current_locale(cx), "common.cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.grid_confirm_modal = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("grid-confirm-apply")
                                .primary()
                                .small()
                                .label(ferrumdb_core::t(crate::app::current_locale(cx), "act_sch.apply_changes"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.execute_pending_grid_changes(stmts_to_run.clone(), cx);
                                })),
                        ),
                ),
        )
}

pub fn render_grid_error_modal(
    error_message: &str,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    use gpui_kit::component::Sizable as _;
    use gpui_kit::component::StyledExt as _;
    use gpui_kit::component::button::{Button, ButtonVariants as _};
    use gpui_kit::component::ActiveTheme as _;

    let theme = cx.theme();
    let bg = theme.background;
    let border_color = theme.border;
    let subtle = theme.secondary;
    let msg_owned = error_message.to_string();
    let msg_for_copy = msg_owned.clone();

    div()
        .id("grid-error-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x00000088))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.grid_error_modal = None;
            cx.notify();
        }))
        .child(
            div()
                .id("grid-error-card")
                .w(px(580.))
                .bg(bg)
                .border_1()
                .border_color(border_color)
                .rounded_lg()
                .shadow_lg()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pb_2()
                        .border_b_1()
                        .border_color(border_color)
                        .child(
                            div()
                                .text_base()
                                .font_semibold()
                                .text_color(theme.danger)
                                .child(ferrumdb_core::t(crate::app::current_locale(cx), "act_sch.grid_err_title")),
                        )
                        .child(
                            Button::new("grid-error-close")
                                .ghost()
                                .xsmall()
                                .label("×")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.grid_error_modal = None;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .id("grid-error-details")
                        .max_h(px(240.))
                        .overflow_y_scroll()
                        .p_3()
                        .rounded_md()
                        .bg(subtle)
                        .border_1()
                        .border_color(border_color)
                        .font_family("monospace")
                        .text_xs()
                        .child(msg_owned),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .pt_2()
                        .border_t_1()
                        .border_color(border_color)
                        .child(
                            Button::new("grid-error-copy")
                                .outline()
                                .small()
                                .label(ferrumdb_core::t(crate::app::current_locale(cx), "act_sch.copy_details"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        msg_for_copy.clone(),
                                    ));
                                    this.status_message = ferrumdb_core::t(this.preferences.locale, "act_sch.err_details_copied").to_string();
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("grid-error-ok")
                                .primary()
                                .small()
                                .label(ferrumdb_core::t(crate::app::current_locale(cx), "common.close"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.grid_error_modal = None;
                                    cx.notify();
                                })),
                        ),
                ),
        )
}

#[cfg(test)]
mod grid_safety_tests {
    use super::validate_dml_rows_affected;

    #[test]
    fn validates_dml_rows_affected_for_concurrency_and_identity() {
        assert!(validate_dml_rows_affected("UPDATE t SET a = 1 WHERE id = 1;", 1).is_ok());
        assert!(validate_dml_rows_affected("DELETE FROM t WHERE id = 1;", 1).is_ok());
        assert!(validate_dml_rows_affected("INSERT INTO t (a) VALUES (1);", 1).is_ok());
        assert!(validate_dml_rows_affected("UPDATE t SET a = 1 WHERE id = 1;", 0).is_err());
        assert!(validate_dml_rows_affected("DELETE FROM t WHERE id = 1;", 2).is_err());
    }

    #[test]
    fn formats_hex_dump_and_pretty_xml() {
        let hex = crate::value_modal::format_hex_dump(b"ABC");
        assert!(hex.contains("00000000: 41 42 43"));
        assert!(hex.contains("ABC"));

        let xml = crate::value_modal::format_xml_pretty("<root><item id=\"1\">ok</item></root>");
        assert!(xml.contains("<root>\n  <item id=\"1\">\n    ok\n  </item>\n</root>"));
    }
}
