use crate::app::{ConnectionNavCache, FerrumDbApp};
use crate::connection_dialog::ConnectionModalTab;
use crate::demo::{INITIAL_SQL, setup_demo_session};
use ferrumdb_core::{
    ConnectionConfig, ConnectionId, DriverKind, SchemaInfo, SshTunnelConfig, SslMode,
    open_ssh_tunnel_if_needed,
};
pub use ferrumdb_core::SshTunnelGuard;
use gpui_kit::component::input::InputState;
use gpui_kit::*;

impl FerrumDbApp {
    pub fn active_connection(&self) -> Option<&ConnectionConfig> {
        self.connections
            .iter()
            .find(|c| c.id == self.active_connection_id)
    }

    pub fn open_preferences_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cur = self.max_rows.to_string();
        self.preferences.max_rows_input.update(cx, |inp, cx| {
            inp.set_value(cur, window, cx);
        });
        self.preferences.begin_edit();
        cx.notify();
    }

    pub fn open_preferences_section(
        &mut self,
        section: crate::preferences_modal::PreferencesSection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_preferences_modal(window, cx);
        self.preferences.section = section;
        cx.notify();
    }

    pub fn open_grid_config_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cur = self.max_rows.to_string();
        self.preferences.max_rows_input.update(cx, |inp, cx| {
            inp.set_value(cur, window, cx);
        });
        self.preferences.begin_grid_edit();
        cx.notify();
    }

    pub fn close_grid_config_modal(&mut self, cx: &mut Context<Self>) {
        self.preferences.cancel_grid_edit();
        cx.notify();
    }

    pub fn save_grid_config_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save_preferences_modal(window, cx);
        self.preferences.grid_modal_open = false;
        cx.notify();
    }

    pub fn open_active_connection_tab(
        &mut self,
        tab: ConnectionModalTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(id) = self.active_connection().map(|c| c.id) {
            self.edit_connection(id, window, cx);
            self.connection_form.active_tab = tab;
            cx.notify();
        } else {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "status.no_active_conn").to_string();
            self.open_connection_form(cx);
        }
    }

    pub fn close_preferences_modal(&mut self, cx: &mut Context<Self>) {
        self.preferences.cancel_edit();
        cx.notify();
    }

    pub fn restore_preferences_defaults(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.preferences.max_rows_input.update(cx, |input, cx| {
            input.set_value("100".to_string(), window, cx);
        });
        self.preferences.editor_font_size = 13;
        self.preferences.grid_font_size = 12;
        self.preferences.default_auto_commit = true;
        self.preferences.confirm_prod_sql = true;
        self.preferences.confirm_prod_data = true;
        self.preferences.disable_edit_if_key_missing = false;
        self.preferences.use_all_columns_as_key = true;
        self.preferences.confirm_before_save = false;
        self.preferences.refresh_after_update = true;
        self.preferences.automatic_row_count = true;
        self.preferences.show_errors_in_dialog = false;
        self.preferences.locale = ferrumdb_core::UiLocale::System;
        self.preferences.preferred_ip_stack = "Auto".to_string();
        self.preferences.ssl_debug_logging = false;
        self.preferences.confirm_close_dirty_tab = true;
        self.preferences.history_retention = 500;
        self.preferences.default_isolation = "Read Committed".to_string();
        self.preferences.connect_timeout_secs = 15;
        self.preferences.auto_reconnect = true;
        self.preferences.script_stop_on_error = true;
        self.preferences.nav_show_table_sizes = true;
        self.preferences.nav_sort_alphabetical = true;
        self.preferences.nav_auto_expand_schema = true;
        self.preferences.sql_autocomplete = true;
        self.preferences.sql_uppercase_keywords = true;
        self.preferences.confirm_destructive_ddl = true;
        self.preferences.diag_log_level = "Info".to_string();
        self.preferences.tb_show_save_cancel = true;
        self.preferences.tb_show_row_ops = true;
        self.preferences.tb_show_pagination = true;
        self.preferences.tb_show_export = true;
        self.preferences.tb_show_limit = true;
        self.preferences.grid_show_row_numbers = true;
        self.preferences.grid_show_null_badge = true;
        self.preferences.grid_zebra_stripes = true;
        self.preferences.grid_auto_resize_cols = true;
        self.preferences.text_max_col_width = 80;
        self.preferences.text_show_null_as_empty = false;
        self.preferences.binary_format = "Hex".to_string();
        self.preferences.binary_max_preview_bytes = 4096;
        self.preferences.format_null_label = "[NULL]".to_string();
        self.preferences.sql_auto_save_on_close = true;
        self.preferences.sql_replace_active_result_tab = true;
        self.preferences.sql_open_output_on_msg = true;
        self.preferences.sql_max_result_tabs = 20;
        self.preferences.transfer_batch_size = 1000;
        self.preferences.transfer_use_transaction = true;
        self.preferences.preferred_ip_addr = "Auto".to_string();
        self.preferences.ui_high_contrast = false;
        self.preferences.ui_font_size = 13;
        self.preferences.notify_task_completion = true;
        self.preferences.ws_auto_save = true;
        self.preferences.ws_reopen_tabs = true;
        self.preferences.client_app_name = "FerrumDB".to_string();
        self.preferences.client_send_os_user = true;
        self.preferences.default_conn_type = "Desenvolvimento".to_string();
        self.preferences.prod_block_ddl_default = false;
        self.preferences.ssh_keepalive_secs = 30;
        self.preferences.meta_cache_enabled = true;
        self.preferences.qm_log_selects = true;
        self.preferences.qm_log_transactions = true;
        self.preferences.erd_show_types = true;
        self.preferences.erd_show_grid = true;
        self.preferences.erd_orthogonal_lines = false;
        self.preferences.tb_apply_changes = true;
        self.preferences.tb_reject_changes = true;
        self.preferences.tb_undo = false;
        self.preferences.tb_redo = false;
        self.preferences.tb_edit_cell = true;
        self.preferences.tb_add_row = true;
        self.preferences.tb_dup_row = true;
        self.preferences.tb_del_row = true;
        self.preferences.tb_first_row = true;
        self.preferences.tb_prev_row = true;
        self.preferences.tb_next_row = true;
        self.preferences.tb_last_row = true;
        self.preferences.tb_fetch_next_page = true;
        self.preferences.tb_fetch_all = true;
        self.preferences.tb_goto_row = true;
        self.preferences.tb_goto_col = true;
        self.preferences.tb_zoom_out = true;
        self.preferences.tb_zoom_in = true;
        self.preferences.tb_sql_show_output = true;
        self.preferences.tb_sql_show_log = true;
        self.preferences.tb_sql_show_vars = true;
        self.preferences.tb_sql_show_structure = true;
        self.preferences.dict_resolve_fk_labels = true;
        self.preferences.sql_auto_close_brackets = true;
        self.preferences.sql_highlight_current_line = true;
        self.preferences.sql_qualify_schema = false;
        self.preferences.sql_auto_insert_single_proposal = true;
        self.preferences.sql_scripts_confirm_delete = true;
        self.preferences.sql_terminal_show_output = true;
        self.preferences.save_error = None;
        cx.notify();
    }

    pub fn save_preferences_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw_max = self.preferences.max_rows_input.read(cx).value().trim().to_string();
        let Ok(max_rows) = raw_max.parse::<usize>() else {
            self.preferences.save_error = Some(
                ferrumdb_core::t(self.preferences.locale, "act_conn.invalid_max_rows").to_string(),
            );
            cx.notify();
            return;
        };
        if !(1..=1_000_000).contains(&max_rows) {
            self.preferences.save_error = Some("O limite de linhas deve estar entre 1 e 1.000.000.".to_string());
            cx.notify();
            return;
        }
        let mut shortcuts = serde_json::Map::new();
        for (key, _, inp) in &self.preferences.shortcut_inputs {
            shortcuts.insert(
                key.clone(),
                serde_json::Value::String(inp.read(cx).value().trim().to_string()),
            );
        }
        let prefs_json = serde_json::json!({
            "max_rows": max_rows,
            "editor_font_size": self.preferences.editor_font_size,
            "grid_font_size": self.preferences.grid_font_size,
            "default_auto_commit": self.preferences.default_auto_commit,
            "confirm_prod_sql": self.preferences.confirm_prod_sql,
            "confirm_prod_data": self.preferences.confirm_prod_data,
            "disable_edit_if_key_missing": self.preferences.disable_edit_if_key_missing,
            "use_all_columns_as_key": self.preferences.use_all_columns_as_key,
            "confirm_before_save": self.preferences.confirm_before_save,
            "refresh_after_update": self.preferences.refresh_after_update,
            "automatic_row_count": self.preferences.automatic_row_count,
            "show_errors_in_dialog": self.preferences.show_errors_in_dialog,
            "csv_delimiter_comma": self.preferences.csv_delimiter_comma,
            "cancel_timeout_secs": self.preferences.cancel_timeout_secs,
            "locale": self.preferences.locale.code(),
            "max_rows_use_sql": self.preferences.max_rows_use_sql,
            "auto_fetch_next_segment": self.preferences.auto_fetch_next_segment,
            "reread_on_scrolling": self.preferences.reread_on_scrolling,
            "ordering_strategy_server": self.preferences.ordering_strategy_server,
            "force_subselect_for_filters": self.preferences.force_subselect_for_filters,
            "insert_new_rows_after_current": self.preferences.insert_new_rows_after_current,
            "mark_cell_value_occurrences": self.preferences.mark_cell_value_occurrences,
            "edit_undo_level": self.preferences.edit_undo_level,
            "ordering_policy_default_asc": self.preferences.ordering_policy_default_asc,
            "ignore_column_label": self.preferences.ignore_column_label,
            "use_fetch_size": self.preferences.use_fetch_size,
            "keep_statement_open": self.preferences.keep_statement_open,
            "use_navigator_filters": self.preferences.use_navigator_filters,
            "use_datetime_editor": self.preferences.use_datetime_editor,
            "image_browser_renderer": self.preferences.image_browser_renderer,
            "preferred_ip_stack": self.preferences.preferred_ip_stack,
            "ssl_debug_logging": self.preferences.ssl_debug_logging,
            "network_profiles": self
                .preferences
                .network_profiles
                .iter()
                .map(crate::preferences_modal::NetworkProfile::to_json)
                .collect::<Vec<_>>(),
            "confirm_close_dirty_tab": self.preferences.confirm_close_dirty_tab,
            "history_retention": self.preferences.history_retention,
            "default_isolation": self.preferences.default_isolation,
            "connect_timeout_secs": self.preferences.connect_timeout_secs,
            "auto_reconnect": self.preferences.auto_reconnect,
            "script_stop_on_error": self.preferences.script_stop_on_error,
            "nav_show_table_sizes": self.preferences.nav_show_table_sizes,
            "nav_sort_alphabetical": self.preferences.nav_sort_alphabetical,
            "nav_auto_expand_schema": self.preferences.nav_auto_expand_schema,
            "sql_autocomplete": self.preferences.sql_autocomplete,
            "sql_uppercase_keywords": self.preferences.sql_uppercase_keywords,
            "confirm_destructive_ddl": self.preferences.confirm_destructive_ddl,
            "diag_log_level": self.preferences.diag_log_level,
            "tb_show_save_cancel": self.preferences.tb_show_save_cancel,
            "tb_show_row_ops": self.preferences.tb_show_row_ops,
            "tb_show_pagination": self.preferences.tb_show_pagination,
            "tb_show_export": self.preferences.tb_show_export,
            "tb_show_limit": self.preferences.tb_show_limit,
            "grid_show_row_numbers": self.preferences.grid_show_row_numbers,
            "grid_show_null_badge": self.preferences.grid_show_null_badge,
            "grid_zebra_stripes": self.preferences.grid_zebra_stripes,
            "grid_auto_resize_cols": self.preferences.grid_auto_resize_cols,
            "text_max_col_width": self.preferences.text_max_col_width,
            "text_show_null_as_empty": self.preferences.text_show_null_as_empty,
            "binary_format": self.preferences.binary_format,
            "binary_max_preview_bytes": self.preferences.binary_max_preview_bytes,
            "format_null_label": self.preferences.format_null_label,
            "sql_auto_save_on_close": self.preferences.sql_auto_save_on_close,
            "sql_replace_active_result_tab": self.preferences.sql_replace_active_result_tab,
            "sql_open_output_on_msg": self.preferences.sql_open_output_on_msg,
            "sql_max_result_tabs": self.preferences.sql_max_result_tabs,
            "transfer_batch_size": self.preferences.transfer_batch_size,
            "transfer_use_transaction": self.preferences.transfer_use_transaction,
            "preferred_ip_addr": self.preferences.preferred_ip_addr,
            "ui_high_contrast": self.preferences.ui_high_contrast,
            "ui_font_size": self.preferences.ui_font_size,
            "notify_task_completion": self.preferences.notify_task_completion,
            "ws_auto_save": self.preferences.ws_auto_save,
            "ws_reopen_tabs": self.preferences.ws_reopen_tabs,
            "client_app_name": self.preferences.client_app_name,
            "client_send_os_user": self.preferences.client_send_os_user,
            "default_conn_type": self.preferences.default_conn_type,
            "prod_block_ddl_default": self.preferences.prod_block_ddl_default,
            "ssh_keepalive_secs": self.preferences.ssh_keepalive_secs,
            "meta_cache_enabled": self.preferences.meta_cache_enabled,
            "qm_log_selects": self.preferences.qm_log_selects,
            "qm_log_transactions": self.preferences.qm_log_transactions,
            "erd_show_types": self.preferences.erd_show_types,
            "erd_show_grid": self.preferences.erd_show_grid,
            "erd_orthogonal_lines": self.preferences.erd_orthogonal_lines,
            "tb_apply_changes": self.preferences.tb_apply_changes,
            "tb_reject_changes": self.preferences.tb_reject_changes,
            "tb_undo": self.preferences.tb_undo,
            "tb_redo": self.preferences.tb_redo,
            "tb_edit_cell": self.preferences.tb_edit_cell,
            "tb_add_row": self.preferences.tb_add_row,
            "tb_dup_row": self.preferences.tb_dup_row,
            "tb_del_row": self.preferences.tb_del_row,
            "tb_first_row": self.preferences.tb_first_row,
            "tb_prev_row": self.preferences.tb_prev_row,
            "tb_next_row": self.preferences.tb_next_row,
            "tb_last_row": self.preferences.tb_last_row,
            "tb_fetch_next_page": self.preferences.tb_fetch_next_page,
            "tb_fetch_all": self.preferences.tb_fetch_all,
            "tb_goto_row": self.preferences.tb_goto_row,
            "tb_goto_col": self.preferences.tb_goto_col,
            "tb_zoom_out": self.preferences.tb_zoom_out,
            "tb_zoom_in": self.preferences.tb_zoom_in,
            "tb_sql_show_output": self.preferences.tb_sql_show_output,
            "tb_sql_show_log": self.preferences.tb_sql_show_log,
            "tb_sql_show_vars": self.preferences.tb_sql_show_vars,
            "tb_sql_show_structure": self.preferences.tb_sql_show_structure,
            "dict_resolve_fk_labels": self.preferences.dict_resolve_fk_labels,
            "sql_auto_close_brackets": self.preferences.sql_auto_close_brackets,
            "sql_highlight_current_line": self.preferences.sql_highlight_current_line,
            "sql_qualify_schema": self.preferences.sql_qualify_schema,
            "sql_auto_insert_single_proposal": self.preferences.sql_auto_insert_single_proposal,
            "sql_scripts_confirm_delete": self.preferences.sql_scripts_confirm_delete,
            "sql_terminal_show_output": self.preferences.sql_terminal_show_output,
            "shortcuts": serde_json::Value::Object(shortcuts),
        });
        let prefs_path = ferrumdb_core::default_config_dir().join("preferences.json");
        let result = ferrumdb_core::write_restricted_file(&prefs_path, prefs_json.to_string().as_bytes());
        if let Err(err) = result {
            self.preferences.save_error = Some(ferrumdb_core::tf(
                self.preferences.locale,
                "act_conn.pref_save_err",
                &[("err", &err.to_string())],
            ));
            cx.notify();
            return;
        }
        self.max_rows = max_rows;
        self.stop_on_error = self.preferences.script_stop_on_error;
        self.history.set_capacity(self.preferences.history_retention);
        self.max_rows_input.update(cx, |inp, cx| {
            inp.set_value(max_rows.to_string(), window, cx);
        });
        let zebra = self.preferences.grid_zebra_stripes;
        if let Ok(mut cat) = self.completion_catalog.write() {
            cat.enabled = self.preferences.sql_autocomplete;
        }
        let show_row_nums = self.preferences.grid_show_row_numbers;
        let show_null_badge = self.preferences.grid_show_null_badge;
        let null_label = self.preferences.format_null_label.clone();
        self.result_table.update(cx, |tbl, cx| {
            tbl.delegate_mut().set_zebra_stripes(zebra);
            tbl.delegate_mut().set_grid_display_prefs(
                show_row_nums,
                show_null_badge,
                null_label,
            );
            tbl.refresh(cx);
        });
        self.preferences.finish_edit();
        self.status_message = ferrumdb_core::tf(
            self.preferences.locale,
            "status.prefs_saved",
            &[("max_rows", &self.max_rows.to_string())],
        );
        cx.notify();
    }

    pub fn refresh_error_log_lines(&mut self) {
        let mut lines = vec!["=== Log de Erros Recentes (Consultas e Tarefas) ===".to_string()];
        let failed_queries: Vec<_> = self
            .history
            .entries()
            .iter()
            .filter(|e| !e.success)
            .take(30)
            .collect();
        if failed_queries.is_empty() {
            lines.push("• Nenhuma consulta com erro registrada.".to_string());
        } else {
            for e in failed_queries {
                lines.push(format!(
                    "[SQL] {} ({} ms) — {} | {}",
                    e.connection_name,
                    e.elapsed_ms,
                    e.error.as_deref().unwrap_or("erro"),
                    e.sql.split_whitespace().collect::<Vec<_>>().join(" ")
                ));
            }
        }
        let failed_tasks: Vec<_> = self
            .task_logs
            .iter()
            .filter(|l| !l.success)
            .take(20)
            .collect();
        if !failed_tasks.is_empty() {
            lines.push(String::new());
            lines.push("--- Falhas em Tarefas ---".to_string());
            for l in failed_tasks {
                lines.push(format!("[TAREFA] {} ({} ms): {}", l.task_name, l.elapsed_ms, l.summary));
                for err in &l.errors {
                    lines.push(format!("    ✗ {err}"));
                }
            }
        }
        self.error_log_lines = lines;
    }

    pub fn open_error_log_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let loc = self.preferences.locale;
        self.refresh_error_log_lines();
        self.open_workbench_view(
            ferrumdb_core::t(loc, "help.errlog.tab"),
            crate::app::BottomViewMode::ErrorLog,
            window,
            cx,
        );
        self.status_message = ferrumdb_core::t(loc, "help.errlog.status").to_string();
        cx.notify();
    }

    pub fn open_contextual_help(&mut self, cx: &mut Context<Self>) {
        let loc = self.preferences.locale;
        let driver = self
            .active_connection()
            .map(|c| c.driver.display_name())
            .unwrap_or_else(|| ferrumdb_core::t(loc, "help.ctx.none"));
        let matrix = ferrumdb_core::format_capabilities_matrix_markdown();
        let mut lines = vec![
            ferrumdb_core::tf(loc, "help.ctx.header", &[("driver", driver)]),
            ferrumdb_core::t(loc, "act_conn.shortcuts_status").to_string(),
            String::new(),
            ferrumdb_core::t(loc, "help.ctx.matrix_title").to_string(),
        ];
        lines.extend(matrix.lines().map(str::to_string));
        self.sql_output_log = lines;
        self.sql_results_visible = true;
        self.bottom_view = crate::app::BottomViewMode::Output;
        self.status_message = ferrumdb_core::t(loc, "help.ctx.status").to_string();
        cx.notify();
    }

    pub fn export_workspace_backup_json(&mut self, cx: &mut Context<Self>) {
        let backup_dir = ferrumdb_core::default_config_dir();
        let ws = self.workspace_store.load().unwrap_or_default();
        let tasks = self.task_store.load().unwrap_or_default();
        let backup = serde_json::json!({
            "workspace": ws,
            "tasks": tasks,
            "snippets": self.snippets,
        });
        let backup_path = backup_dir.join("ferrumdb_backup.json");
        match ferrumdb_core::write_restricted_file(
            &backup_path,
            serde_json::to_string_pretty(&backup)
                .unwrap_or_default()
                .as_bytes(),
        ) {
            Ok(()) => {
                self.status_message = format!("Backup salvo em {}", backup_path.display());
            }
            Err(err) => {
                self.status_message = format!("Erro ao exportar backup: {err}");
            }
        }
        cx.notify();
    }

    pub fn collect_diagnostic_info(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let l = self.preferences.locale;
        let conn_info = self
            .active_connection()
            .map(|c| format!("{} ({})", c.name, c.driver.display_name()))
            .unwrap_or_else(|| ferrumdb_core::t(l, "act_conn.diag_none").to_string());
        let report = ferrumdb_core::tf(
            l,
            "act_conn.diag_report",
            &[
                ("os", std::env::consts::OS),
                ("arch", std::env::consts::ARCH),
                ("cfg", &ferrumdb_core::default_config_dir().display().to_string()),
                ("scripts", &ferrumdb_core::default_scripts_dir().display().to_string()),
                ("cache", &ferrumdb_core::default_cache_dir().display().to_string()),
                ("conn", &conn_info),
                ("total", &self.connections.len().to_string()),
                ("connected", &self.connected_connections.len().to_string()),
                ("tabs", &self.tabs.len().to_string()),
                ("hist", &self.history.entries().len().to_string()),
            ],
        );
        self.new_tab(window, cx);
        self.load_sql_into_active_tab(report, window, cx);
        self.status_message = ferrumdb_core::t(l, "act_conn.diag_collected").to_string();
        cx.notify();
    }

    pub fn reset_user_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.max_rows = 100;
        self.restore_preferences_defaults(window, cx);
        self.saved_grid_filters.clear();
        let cfg_dir = ferrumdb_core::default_config_dir();
        let _ = std::fs::remove_file(cfg_dir.join("preferences.json"));
        let _ = std::fs::remove_file(&self.grid_filters_path);
        self.status_message = ferrumdb_core::t(self.preferences.locale, "status.prefs_reset").to_string();
        cx.notify();
    }

    pub fn open_connection_form(&mut self, cx: &mut Context<Self>) {
        let proj = self.active_project.clone();
        self.open_connection_form_in_project(proj, cx);
    }

    pub fn open_connection_form_in_project(&mut self, project: String, cx: &mut Context<Self>) {
        self.connection_form.visible = true;
        self.connection_form.wizard_step = 0;
        self.connection_form.active_tab = ConnectionModalTab::Main;
        self.connection_form.editing_id = None;
        self.connection_form.project = project;
        self.connection_form.read_only = false;
        let default_ct = match self.preferences.default_conn_type.as_str() {
            "Produção" => ferrumdb_core::ConnectionType::Prod,
            "Teste" => ferrumdb_core::ConnectionType::Test,
            _ => ferrumdb_core::ConnectionType::Dev,
        };
        let is_prod_default = default_ct == ferrumdb_core::ConnectionType::Prod;
        self.connection_form.block_ddl = is_prod_default && self.preferences.prod_block_ddl_default;
        self.connection_form.block_dml = false;
        self.connection_form.block_export = false;
        self.connection_form.is_production = is_prod_default;
        self.connection_form.connection_type = default_ct;
        self.connection_form.confirm_sql_execution = is_prod_default;
        self.connection_form.confirm_data_changes = is_prod_default;
        self.connection_form.auto_begin_transaction = !self.preferences.default_auto_commit;
        self.connection_form.isolation_level = match self.preferences.default_isolation.as_str() {
            "Read Uncommitted" => ferrumdb_core::IsolationLevel::ReadUncommitted,
            "Read Committed" => ferrumdb_core::IsolationLevel::ReadCommitted,
            "Repeatable Read" => ferrumdb_core::IsolationLevel::RepeatableRead,
            "Serializable" => ferrumdb_core::IsolationLevel::Serializable,
            _ => ferrumdb_core::IsolationLevel::DriverDefault,
        };
        self.connection_form.navigator_view = ferrumdb_core::NavigatorViewMode::Advanced;
        self.connection_form.script_error_policy = if self.preferences.script_stop_on_error {
            ferrumdb_core::ScriptErrorPolicy::StopOnError
        } else {
            ferrumdb_core::ScriptErrorPolicy::ContinueOnError
        };
        self.connection_form.prop_entries.clear();
        self.connection_form.ask_password = false;
        self.connection_form.ssh_enabled = false;
        self.connection_form.test_status = None;
        cx.notify();
    }

    pub fn set_form_tab(&mut self, tab: ConnectionModalTab, cx: &mut Context<Self>) {
        self.connection_form.active_tab = tab;
        cx.notify();
    }

    pub fn set_form_wizard_step(&mut self, step: u8, cx: &mut Context<Self>) {
        self.connection_form.wizard_step = step;
        cx.notify();
    }

    pub fn set_form_driver_category(&mut self, cat: &'static str, cx: &mut Context<Self>) {
        self.connection_form.driver_category = cat;
        cx.notify();
    }

    pub fn set_form_driver_sort(&mut self, by_title: bool, cx: &mut Context<Self>) {
        self.connection_form.driver_sort_by_title = by_title;
        cx.notify();
    }

    pub fn set_form_connect_by_url(&mut self, by_url: bool, cx: &mut Context<Self>) {
        self.connection_form.connect_by_url = by_url;
        cx.notify();
    }

    pub fn toggle_form_show_all_databases(&mut self, cx: &mut Context<Self>) {
        self.connection_form.show_all_databases = !self.connection_form.show_all_databases;
        cx.notify();
    }

    pub fn set_form_project(&mut self, project: String, cx: &mut Context<Self>) {
        self.connection_form.project = project;
        cx.notify();
    }

    pub fn open_project_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.project_rename_target = None;
        self.project_modal_error = None;
        self.project_name_input.update(cx, |input, cx| {
            input.set_value(String::new(), window, cx);
            input.focus(window, cx);
        });
        self.project_modal_open = true;
        cx.notify();
    }

    pub fn open_rename_project_modal(
        &mut self,
        old_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if old_name == "General" {
            return;
        }
        self.project_rename_target = Some(old_name.clone());
        self.project_modal_error = None;
        self.project_name_input.update(cx, |input, cx| {
            input.set_value(old_name, window, cx);
            input.focus(window, cx);
        });
        self.project_modal_open = true;
        cx.notify();
    }

    pub fn close_project_modal(&mut self, cx: &mut Context<Self>) {
        self.project_modal_open = false;
        self.project_rename_target = None;
        self.project_modal_error = None;
        cx.notify();
    }

    pub fn create_project_from_modal(&mut self, cx: &mut Context<Self>) {
        let raw = self.project_name_input.read(cx).value().to_string();
        let name = raw.trim().to_string();
        if name.is_empty() {
            self.project_modal_error = Some("Informe um nome para o projeto.".to_string());
            cx.notify();
            return;
        }
        if let Some(old_name) = self.project_rename_target.clone() {
            if old_name != name
                && self.projects.iter().any(|p| p.eq_ignore_ascii_case(&name))
            {
                self.project_modal_error = Some(ferrumdb_core::tf(
                self.preferences.locale,
                "act_conn.proj_exists",
                &[("name", &name)],
            ));
                cx.notify();
                return;
            }
            if let Some(slot) = self.projects.iter_mut().find(|p| **p == old_name) {
                *slot = name.clone();
            }
            let mut moved = false;
            for conn in &mut self.connections {
                if conn.project_name() == old_name {
                    conn.project = Some(name.clone());
                    moved = true;
                }
            }
            if moved {
                self.persist_connections();
            }
            if self.active_project == old_name {
                self.active_project = name.clone();
            }
            if self.projects_expanded.remove(&format!("proj:{old_name}")) {
                self.projects_expanded.insert(format!("proj:{name}"));
            }
            self.project_modal_open = false;
            self.project_rename_target = None;
            self.project_modal_error = None;
            self.status_message = format!("Projeto '{old_name}' renomeado para '{name}'.");
            self.persist_workspace(cx);
            cx.notify();
            return;
        }
        if self
            .projects
            .iter()
            .any(|p| p.eq_ignore_ascii_case(&name))
        {
            self.project_modal_error = Some(ferrumdb_core::tf(
                self.preferences.locale,
                "act_conn.proj_exists",
                &[("name", &name)],
            ));
            cx.notify();
            return;
        }
        self.projects.push(name.clone());
        self.projects_expanded.insert(format!("proj:{name}"));
        self.project_modal_open = false;
        self.project_rename_target = None;
        self.project_modal_error = None;
        self.status_message = format!("Projeto '{name}' criado.");
        self.persist_workspace(cx);
        cx.notify();
    }

    pub fn set_active_project_only(&mut self, name: String, cx: &mut Context<Self>) {
        if !self.projects.iter().any(|p| p == &name) {
            return;
        }
        self.active_project = name.clone();
        self.projects_expanded.insert(format!("proj:{name}"));
        self.persist_workspace(cx);
    }

    pub fn set_active_project(
        &mut self,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.projects.iter().any(|p| p == &name) {
            return;
        }
        self.set_active_project_only(name.clone(), cx);

        let active_in_project = self
            .active_connection()
            .is_some_and(|c| c.project_name() == name);
        if !active_in_project
            && let Some(first_id) = self
                .connections
                .iter()
                .find(|c| c.project_name() == name)
                .map(|c| c.id)
        {
            self.switch_connection(first_id, window, cx);
            return;
        }
        self.status_message = format!("Projeto ativo: {name}");
        cx.notify();
    }

    pub fn delete_project(&mut self, name: &str, cx: &mut Context<Self>) {
        if name == "General" {
            return;
        }
        let mut moved = false;
        for conn in &mut self.connections {
            if conn.project_name() == name {
                conn.project = None;
                moved = true;
            }
        }
        if moved {
            self.persist_connections();
        }
        self.projects.retain(|p| p != name);
        if self.active_project == name {
            self.active_project = "General".to_string();
        }
        self.persist_workspace(cx);
        self.status_message = ferrumdb_core::tf(
            self.preferences.locale,
            "act_conn.proj_deleted",
            &[("name", name)],
        );
        cx.notify();
    }

    pub fn move_connection_to_project(
        &mut self,
        id: ConnectionId,
        project: String,
        cx: &mut Context<Self>,
    ) {
        if let Some(conn) = self.connections.iter_mut().find(|c| c.id == id) {
            conn.project = if project == "General" {
                None
            } else {
                Some(project.clone())
            };
            let cname = conn.name.clone();
            self.persist_connections();
            self.status_message = ferrumdb_core::tf(
                self.preferences.locale,
                "act_conn.conn_moved",
                &[("name", &cname), ("project", &project)],
            );
            cx.notify();
        }
    }

    pub fn edit_connection(
        &mut self,
        id: ConnectionId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(cfg) = self.connections.iter().find(|c| c.id == id).cloned() else {
            return;
        };
        self.connection_form.wizard_step = 1;
        self.connection_form.active_tab = ConnectionModalTab::Main;
        self.connection_form.editing_id = Some(id);
        self.connection_form.project = cfg.project_name().to_string();
        self.connection_form.driver = cfg.driver.clone();
        self.connection_form.show_all_databases = cfg.show_all_databases;
        self.connection_form.ssl_mode = cfg.ssl_mode;
        self.connection_form.read_only = cfg.read_only;
        self.connection_form.block_ddl = cfg.block_ddl;
        self.connection_form.block_dml = cfg.block_dml;
        self.connection_form.block_export = cfg.block_export;
        self.connection_form.is_production = cfg.is_production;
        self.connection_form.isolation_level = cfg.isolation_level;
        self.connection_form.navigator_view = cfg.navigator_view;
        self.connection_form.script_error_policy = cfg.script_error_policy;
        self.connection_form.prop_entries = cfg
            .properties
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        self.connection_form.prop_entries.sort_by(|a, b| a.0.cmp(&b.0));
        self.connection_form.connection_type = if cfg.is_production
            && cfg.connection_type == ferrumdb_core::ConnectionType::Dev
        {
            ferrumdb_core::ConnectionType::Prod
        } else {
            cfg.connection_type
        };
        self.connection_form.confirm_sql_execution = cfg.confirm_sql_execution;
        self.connection_form.confirm_data_changes = cfg.confirm_data_changes;
        self.connection_form.auto_begin_transaction = cfg.auto_begin_transaction;
        self.connection_form.ask_password = cfg.ask_password;
        self.connection_form.ssh_enabled = cfg.ssh_tunnel.is_some();
        if let Some(ssh) = cfg.ssh_tunnel {
            self.connection_form
                .ssh_host_input
                .update(cx, |i, cx| i.set_value(ssh.host, window, cx));
            self.connection_form
                .ssh_port_input
                .update(cx, |i, cx| i.set_value(ssh.port.to_string(), window, cx));
            self.connection_form
                .ssh_user_input
                .update(cx, |i, cx| i.set_value(ssh.username, window, cx));
            self.connection_form.ssh_key_input.update(cx, |i, cx| {
                i.set_value(ssh.private_key_path.unwrap_or_default(), window, cx);
            });
            self.connection_form
                .ssh_passphrase_input
                .update(cx, |i, cx| i.set_value(ssh.passphrase.unwrap_or_default(), window, cx));
            self.connection_form
                .ssh_local_port_input
                .update(cx, |i, cx| {
                    i.set_value(
                        ssh.local_port.map(|p| p.to_string()).unwrap_or_default(),
                        window,
                        cx,
                    );
                });
        }
        self.connection_form.ssl_ca_input.update(cx, |i, cx| {
            i.set_value(cfg.ssl_ca_cert.unwrap_or_default(), window, cx);
        });
        self.connection_form.ssl_cert_input.update(cx, |i, cx| {
            i.set_value(cfg.ssl_client_cert.unwrap_or_default(), window, cx);
        });
        self.connection_form.ssl_key_input.update(cx, |i, cx| {
            i.set_value(cfg.ssl_client_key.unwrap_or_default(), window, cx);
        });
        self.connection_form.bootstrap_input.update(cx, |i, cx| {
            i.set_value(cfg.bootstrap_queries.join("; "), window, cx);
        });
        self.connection_form.keep_alive_input.update(cx, |i, cx| {
            i.set_value(
                cfg.keep_alive_secs.map(|v| v.to_string()).unwrap_or_default(),
                window,
                cx,
            );
        });
        self.connection_form
            .max_rows_override_input
            .update(cx, |i, cx| {
                i.set_value(
                    cfg.max_rows_override
                        .map(|v| v.to_string())
                        .unwrap_or_default(),
                    window,
                    cx,
                );
            });
        self.connection_form
            .filter_include_input
            .update(cx, |i, cx| {
                i.set_value(cfg.filter_include.join(", "), window, cx);
            });
        self.connection_form
            .filter_exclude_input
            .update(cx, |i, cx| {
                i.set_value(cfg.filter_exclude.join(", "), window, cx);
            });
        self.connection_form
            .connect_timeout_input
            .update(cx, |i, cx| {
                i.set_value(
                    cfg.connect_timeout_secs
                        .map(|v| v.to_string())
                        .unwrap_or_default(),
                    window,
                    cx,
                );
            });
        self.connection_form
            .query_timeout_input
            .update(cx, |i, cx| {
                i.set_value(
                    cfg.query_timeout_secs
                        .map(|v| v.to_string())
                        .unwrap_or_default(),
                    window,
                    cx,
                );
            });
        self.connection_form.test_status = None;

        self.connection_form.name_input.update(cx, |i, cx| {
            i.set_value(cfg.name.clone(), window, cx);
        });
        self.connection_form.description_input.update(cx, |i, cx| {
            i.set_value(cfg.description.unwrap_or_default(), window, cx);
        });
        self.connection_form.url_input.update(cx, |i, cx| {
            i.set_value(String::new(), window, cx);
        });
        self.connection_form.path_input.update(cx, |i, cx| {
            i.set_value(cfg.file_path.unwrap_or_default(), window, cx);
        });
        self.connection_form.host_input.update(cx, |i, cx| {
            i.set_value(cfg.host.unwrap_or_default(), window, cx);
        });
        self.connection_form.port_input.update(cx, |i, cx| {
            i.set_value(
                cfg.port.map(|p| p.to_string()).unwrap_or_default(),
                window,
                cx,
            );
        });
        self.connection_form.database_input.update(cx, |i, cx| {
            i.set_value(cfg.database.unwrap_or_default(), window, cx);
        });
        self.connection_form.user_input.update(cx, |i, cx| {
            i.set_value(cfg.username.unwrap_or_default(), window, cx);
        });
        self.connection_form.password_input.update(cx, |i, cx| {
            i.set_value(cfg.password.unwrap_or_default(), window, cx);
        });

        self.connection_form.visible = true;
        cx.notify();
    }

    pub fn close_connection_form(&mut self, cx: &mut Context<Self>) {
        self.connection_form.visible = false;
        self.connection_form.editing_id = None;
        self.connection_form.test_status = None;
        cx.notify();
    }

    pub fn create_demo_connection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let existing_id = self
            .connections
            .iter()
            .find(|c| c.name == "FerrumDB Demo" && c.file_path.as_deref() == Some(":memory:"))
            .map(|c| c.id);
        let demo_id = match existing_id {
            Some(id) => id,
            None => {
                let mut demo_cfg = ConnectionConfig::sqlite_in_memory("FerrumDB Demo");
                if self.active_project != "General" {
                    demo_cfg.project = Some(self.active_project.clone());
                }
                let id = demo_cfg.id;
                self.connections.insert(0, demo_cfg);
                id
            }
        };
        self.connection_form.visible = false;
        self.connection_form.editing_id = None;
        self.connection_form.test_status = None;
        self.switch_connection(demo_id, window, cx);
        if let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|tab| tab.editor.as_ref())
            && ed.read(cx).value().trim().is_empty()
        {
            self.load_sql_into_active_tab(INITIAL_SQL.to_string(), window, cx);
        }
    }

    pub fn set_form_driver(
        &mut self,
        driver: DriverKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let port = ferrumdb_core::default_port_for_driver(&driver);
        let ph = ferrumdb_core::tf(
            self.preferences.locale,
            "conn.ph.port",
            &[("port", &port.to_string())],
        );
        let current_val = self.connection_form.port_input.read(cx).value().to_string();
        self.connection_form.port_input = cx.new(|cx| {
            let mut st = gpui_kit::component::input::InputState::new(window, cx).placeholder(ph);
            if !current_val.trim().is_empty() {
                st.set_value(current_val, window, cx);
            }
            st
        });
        self.connection_form.driver = driver;
        self.connection_form.test_status = None;
        cx.notify();
    }

    pub fn set_form_ssl_mode(&mut self, ssl_mode: SslMode, cx: &mut Context<Self>) {
        self.connection_form.ssl_mode = ssl_mode;
        self.connection_form.test_status = None;
        cx.notify();
    }

    pub fn toggle_form_read_only(&mut self, cx: &mut Context<Self>) {
        self.connection_form.read_only = !self.connection_form.read_only;
        cx.notify();
    }

    pub fn toggle_form_block_ddl(&mut self, cx: &mut Context<Self>) {
        self.connection_form.block_ddl = !self.connection_form.block_ddl;
        cx.notify();
    }

    pub fn toggle_form_block_dml(&mut self, cx: &mut Context<Self>) {
        self.connection_form.block_dml = !self.connection_form.block_dml;
        cx.notify();
    }

    pub fn toggle_form_block_export(&mut self, cx: &mut Context<Self>) {
        self.connection_form.block_export = !self.connection_form.block_export;
        cx.notify();
    }

    pub fn set_form_isolation_level(
        &mut self,
        iso: ferrumdb_core::IsolationLevel,
        cx: &mut Context<Self>,
    ) {
        self.connection_form.isolation_level = iso;
        cx.notify();
    }

    pub fn set_form_navigator_view(
        &mut self,
        view: ferrumdb_core::NavigatorViewMode,
        cx: &mut Context<Self>,
    ) {
        self.connection_form.navigator_view = view;
        cx.notify();
    }

    pub fn set_form_script_error_policy(
        &mut self,
        pol: ferrumdb_core::ScriptErrorPolicy,
        cx: &mut Context<Self>,
    ) {
        self.connection_form.script_error_policy = pol;
        cx.notify();
    }

    pub fn add_form_driver_property(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let k = self
            .connection_form
            .prop_key_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        let v = self
            .connection_form
            .prop_val_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        if k.is_empty() {
            return;
        }
        if let Some(existing) = self
            .connection_form
            .prop_entries
            .iter_mut()
            .find(|(ek, _)| ek == &k)
        {
            existing.1 = v;
        } else {
            self.connection_form.prop_entries.push((k, v));
        }
        self.connection_form
            .prop_key_input
            .update(cx, |i, cx| i.set_value(String::new(), window, cx));
        self.connection_form
            .prop_val_input
            .update(cx, |i, cx| i.set_value(String::new(), window, cx));
        cx.notify();
    }

    pub fn remove_form_driver_property(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.connection_form.prop_entries.len() {
            self.connection_form.prop_entries.remove(idx);
            cx.notify();
        }
    }

    pub fn set_form_connection_type(
        &mut self,
        ct: ferrumdb_core::ConnectionType,
        cx: &mut Context<Self>,
    ) {
        self.connection_form.connection_type = ct;
        self.connection_form.is_production = ct == ferrumdb_core::ConnectionType::Prod;
        if ct == ferrumdb_core::ConnectionType::Prod {
            self.connection_form.confirm_sql_execution = true;
            self.connection_form.confirm_data_changes = true;
        }
        cx.notify();
    }

    pub fn toggle_form_confirm_sql(&mut self, cx: &mut Context<Self>) {
        self.connection_form.confirm_sql_execution = !self.connection_form.confirm_sql_execution;
        cx.notify();
    }

    pub fn toggle_form_confirm_data(&mut self, cx: &mut Context<Self>) {
        self.connection_form.confirm_data_changes = !self.connection_form.confirm_data_changes;
        cx.notify();
    }

    pub fn toggle_form_auto_begin(&mut self, cx: &mut Context<Self>) {
        self.connection_form.auto_begin_transaction = !self.connection_form.auto_begin_transaction;
        cx.notify();
    }

    pub fn toggle_form_ask_password(&mut self, cx: &mut Context<Self>) {
        self.connection_form.ask_password = !self.connection_form.ask_password;
        cx.notify();
    }

    pub fn toggle_form_ssh(&mut self, cx: &mut Context<Self>) {
        self.connection_form.ssh_enabled = !self.connection_form.ssh_enabled;
        cx.notify();
    }

    pub fn save_network_profile_from_prefs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.preferences.np_name_input.read(cx).value().to_string();
        let name = name.trim().to_string();
        if name.is_empty() {
            self.preferences.save_error = Some("Informe um nome para o perfil de rede.".to_string());
            cx.notify();
            return;
        }
        let profile = crate::preferences_modal::NetworkProfile {
            name: name.clone(),
            ssl_mode: self.preferences.np_ssl_mode.clone(),
            ssl_ca_path: self.preferences.np_ssl_ca_input.read(cx).value().trim().to_string(),
            ssl_cert_path: self.preferences.np_ssl_cert_input.read(cx).value().trim().to_string(),
            ssl_key_path: self.preferences.np_ssl_key_input.read(cx).value().trim().to_string(),
            ssh_enabled: self.preferences.np_ssh_enabled,
            ssh_host: self.preferences.np_ssh_host_input.read(cx).value().trim().to_string(),
            ssh_port: self.preferences.np_ssh_port_input.read(cx).value().trim().to_string(),
            ssh_user: self.preferences.np_ssh_user_input.read(cx).value().trim().to_string(),
            ssh_key_path: self.preferences.np_ssh_key_input.read(cx).value().trim().to_string(),
            ssh_local_port: self.preferences.np_ssh_local_port_input.read(cx).value().trim().to_string(),
        };
        if let Some(idx) = self.preferences.np_editing_idx {
            if let Some(slot) = self.preferences.network_profiles.get_mut(idx) {
                *slot = profile;
            }
        } else if let Some(existing) = self
            .preferences
            .network_profiles
            .iter_mut()
            .find(|p| p.name.eq_ignore_ascii_case(&name))
        {
            *existing = profile;
        } else {
            self.preferences.network_profiles.push(profile);
        }
        self.preferences.save_error = None;
        self.reset_network_profile_editor(window, cx);
        self.status_message = format!("Perfil de rede '{}' salvo.", name);
        cx.notify();
    }

    pub fn load_network_profile_into_prefs_editor(
        &mut self,
        idx: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(p) = self.preferences.network_profiles.get(idx).cloned() else {
            return;
        };
        self.preferences.np_editing_idx = Some(idx);
        self.preferences.np_ssl_mode = p.ssl_mode;
        self.preferences.np_ssh_enabled = p.ssh_enabled;
        self.preferences.np_name_input.update(cx, |inp, cx| inp.set_value(p.name, window, cx));
        self.preferences.np_ssl_ca_input.update(cx, |inp, cx| inp.set_value(p.ssl_ca_path, window, cx));
        self.preferences.np_ssl_cert_input.update(cx, |inp, cx| inp.set_value(p.ssl_cert_path, window, cx));
        self.preferences.np_ssl_key_input.update(cx, |inp, cx| inp.set_value(p.ssl_key_path, window, cx));
        self.preferences.np_ssh_host_input.update(cx, |inp, cx| inp.set_value(p.ssh_host, window, cx));
        self.preferences.np_ssh_port_input.update(cx, |inp, cx| inp.set_value(p.ssh_port, window, cx));
        self.preferences.np_ssh_user_input.update(cx, |inp, cx| inp.set_value(p.ssh_user, window, cx));
        self.preferences.np_ssh_key_input.update(cx, |inp, cx| inp.set_value(p.ssh_key_path, window, cx));
        self.preferences.np_ssh_local_port_input.update(cx, |inp, cx| inp.set_value(p.ssh_local_port, window, cx));
        cx.notify();
    }

    pub fn delete_network_profile(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.preferences.network_profiles.len() {
            let removed = self.preferences.network_profiles.remove(idx);
            if self.preferences.np_editing_idx == Some(idx) {
                self.preferences.np_editing_idx = None;
            }
            self.status_message = format!("Perfil de rede '{}' removido.", removed.name);
            cx.notify();
        }
    }

    pub fn reset_network_profile_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.preferences.np_editing_idx = None;
        self.preferences.np_ssl_mode = "Prefer".to_string();
        self.preferences.np_ssh_enabled = false;
        for inp in [
            &self.preferences.np_name_input,
            &self.preferences.np_ssl_ca_input,
            &self.preferences.np_ssl_cert_input,
            &self.preferences.np_ssl_key_input,
            &self.preferences.np_ssh_host_input,
            &self.preferences.np_ssh_port_input,
            &self.preferences.np_ssh_user_input,
            &self.preferences.np_ssh_key_input,
            &self.preferences.np_ssh_local_port_input,
        ] {
            inp.update(cx, |st, cx| st.set_value(String::new(), window, cx));
        }
        cx.notify();
    }

    pub fn apply_network_profile_to_connection_form(
        &mut self,
        idx: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(p) = self.preferences.network_profiles.get(idx).cloned() else {
            return;
        };
        let ssl_mode = match p.ssl_mode.as_str() {
            "Disable" => SslMode::Disable,
            "Require" => SslMode::Require,
            "VerifyCa" => SslMode::VerifyCa,
            "VerifyFull" => SslMode::VerifyFull,
            _ => SslMode::Prefer,
        };
        self.connection_form.ssl_mode = ssl_mode;
        self.connection_form.ssh_enabled = p.ssh_enabled;
        self.connection_form.ssl_ca_input.update(cx, |inp, cx| inp.set_value(p.ssl_ca_path, window, cx));
        self.connection_form.ssl_cert_input.update(cx, |inp, cx| inp.set_value(p.ssl_cert_path, window, cx));
        self.connection_form.ssl_key_input.update(cx, |inp, cx| inp.set_value(p.ssl_key_path, window, cx));
        self.connection_form.ssh_host_input.update(cx, |inp, cx| inp.set_value(p.ssh_host, window, cx));
        self.connection_form.ssh_port_input.update(cx, |inp, cx| inp.set_value(p.ssh_port, window, cx));
        self.connection_form.ssh_user_input.update(cx, |inp, cx| inp.set_value(p.ssh_user, window, cx));
        self.connection_form.ssh_key_input.update(cx, |inp, cx| inp.set_value(p.ssh_key_path, window, cx));
        self.connection_form.ssh_local_port_input.update(cx, |inp, cx| inp.set_value(p.ssh_local_port, window, cx));
        self.connection_form.test_status = None;
        self.status_message = ferrumdb_core::tf(
            self.preferences.locale,
            "act_conn.net_profile_applied",
            &[("name", &p.name)],
        );
        cx.notify();
    }

    pub fn save_connection_form_as_network_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let conn_name = self.connection_form.name_input.read(cx).value().trim().to_string();
        let host_name = self.connection_form.host_input.read(cx).value().trim().to_string();
        let profile_name = if !conn_name.is_empty() {
            conn_name
        } else if !host_name.is_empty() {
            format!("Perfil {}", host_name)
        } else {
            format!("Perfil {}", self.preferences.network_profiles.len() + 1)
        };
        let ssl_mode = match self.connection_form.ssl_mode {
            SslMode::Disable => "Disable",
            SslMode::Prefer => "Prefer",
            SslMode::Require => "Require",
            SslMode::VerifyCa => "VerifyCa",
            SslMode::VerifyFull => "VerifyFull",
        }
        .to_string();
        let profile = crate::preferences_modal::NetworkProfile {
            name: profile_name.clone(),
            ssl_mode,
            ssl_ca_path: self.connection_form.ssl_ca_input.read(cx).value().trim().to_string(),
            ssl_cert_path: self.connection_form.ssl_cert_input.read(cx).value().trim().to_string(),
            ssl_key_path: self.connection_form.ssl_key_input.read(cx).value().trim().to_string(),
            ssh_enabled: self.connection_form.ssh_enabled,
            ssh_host: self.connection_form.ssh_host_input.read(cx).value().trim().to_string(),
            ssh_port: self.connection_form.ssh_port_input.read(cx).value().trim().to_string(),
            ssh_user: self.connection_form.ssh_user_input.read(cx).value().trim().to_string(),
            ssh_key_path: self.connection_form.ssh_key_input.read(cx).value().trim().to_string(),
            ssh_local_port: self.connection_form.ssh_local_port_input.read(cx).value().trim().to_string(),
        };
        if let Some(existing) = self
            .preferences
            .network_profiles
            .iter_mut()
            .find(|p| p.name.eq_ignore_ascii_case(&profile_name))
        {
            *existing = profile;
        } else {
            self.preferences.network_profiles.push(profile);
        }
        self.save_preferences_modal(window, cx);
        self.status_message = ferrumdb_core::tf(
            self.preferences.locale,
            "act_conn.net_profile_saved",
            &[("name", &profile_name)],
        );
        cx.notify();
    }

    pub fn browse_sqlite_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Selecionar banco SQLite".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(path) = paths.into_iter().next()
            {
                let path_str = path.to_string_lossy().into_owned();
                let _ = this.update_in(cx, |app, window, cx| {
                    app.connection_form.path_input.update(cx, |input, cx| {
                        input.set_value(path_str, window, cx);
                    });
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn test_connection_from_form(&mut self, cx: &mut Context<Self>) {
        let Some(cfg) = self.build_config_from_form(false, cx) else {
            return;
        };

        let (eff_cfg, _tunnel_guard) = match open_ssh_tunnel_if_needed(&cfg) {
            Ok(res) => res,
            Err(err) => {
                self.connection_form.test_status = Some((
                    false,
                    ferrumdb_core::tf(
                        self.preferences.locale,
                        "act_conn.ssh_tunnel_err",
                        &[("err", &err.to_string())],
                    ),
                ));
                cx.notify();
                return;
            }
        };

        let result = self.rt.block_on(async {
            let ds = self.registry.connect(eff_cfg).await?;
            ds.test_connection().await
        });

        self.connection_form.test_status = Some(match result {
            Ok(()) => (
                true,
                ferrumdb_core::t(self.preferences.locale, "act_conn.test_ok").to_string(),
            ),
            Err(err) => (
                false,
                ferrumdb_core::tf(
                    self.preferences.locale,
                    "act_conn.test_err",
                    &[("err", &err.to_string())],
                ),
            ),
        });
        cx.notify();
    }

    pub fn create_connection_from_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut cfg) = self.build_config_from_form(true, cx) else {
            return;
        };

        let id = if let Some(edit_id) = self.connection_form.editing_id {
            cfg.id = edit_id;
            if let Some(slot) = self.connections.iter_mut().find(|c| c.id == edit_id) {
                *slot = cfg;
            }
            edit_id
        } else {
            let new_id = cfg.id;
            self.connections.push(cfg);
            new_id
        };

        self.persist_connections();
        self.connection_form.visible = false;
        self.connection_form.editing_id = None;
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
        let auto_name = match self.connection_form.driver {
            DriverKind::Sqlite => {
                let p = self.connection_form.path_input.read(cx).value().trim().to_string();
                let fname = std::path::Path::new(&p)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("sqlite");
                format!("SQLite - {fname}")
            }
            _ => {
                let h = self.connection_form.host_input.read(cx).value().trim().to_string();
                let host = if h.is_empty() { "localhost" } else { h.as_str() };
                format!("{}@{host}", self.connection_form.driver.display_name())
            }
        };
        let effective_name = if trimmed_name.is_empty() {
            if require_name {
                auto_name.as_str()
            } else {
                "Teste"
            }
        } else {
            trimmed_name
        };

        let mut cfg = match self.connection_form.driver {
            DriverKind::PostgreSql
            | DriverKind::MySql
            | DriverKind::MariaDb
            | DriverKind::Oracle
            | DriverKind::Redis
            | DriverKind::MongoDb => {
                let is_mysql = matches!(
                    self.connection_form.driver,
                    DriverKind::MySql | DriverKind::MariaDb
                );
                let is_pg = matches!(self.connection_form.driver, DriverKind::PostgreSql);
                let pg_url = self.connection_form.url_input.read(cx).value().to_string();
                if is_pg && self.connection_form.connect_by_url && !pg_url.trim().is_empty() {
                    match ConnectionConfig::from_postgres_url(effective_name, &pg_url) {
                        Ok(parsed) => parsed,
                        Err(err) => {
                            self.connection_form.test_status = Some((false, err));
                            return None;
                        }
                    }
                } else {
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

                let is_oracle = matches!(
                    self.connection_form.driver,
                    ferrumdb_core::DriverKind::Oracle
                );
                let is_redis = matches!(
                    self.connection_form.driver,
                    ferrumdb_core::DriverKind::Redis
                );
                let is_mongo = matches!(
                    self.connection_form.driver,
                    ferrumdb_core::DriverKind::MongoDb
                );
                let default_port = ferrumdb_core::default_port_for_driver(&self.connection_form.driver);
                let default_user = if is_mysql {
                    "root"
                } else if is_oracle {
                    "system"
                } else if is_redis || is_mongo {
                    ""
                } else {
                    "postgres"
                };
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

                let mut conn_cfg = if is_mysql {
                    ConnectionConfig::mysql(
                        effective_name,
                        self.connection_form.driver.clone(),
                        host_val,
                        port,
                        database.trim(),
                        user_val,
                        pass_opt,
                    )
                } else if is_oracle {
                    ConnectionConfig::oracle(
                        effective_name,
                        host_val,
                        port,
                        database.trim(),
                        user_val,
                        pass_opt,
                    )
                } else if is_redis {
                    let db_idx = if database.trim().is_empty() {
                        "0"
                    } else {
                        database.trim()
                    };
                    let user_opt = (!user_val.is_empty()).then(|| user_val.to_string());
                    ConnectionConfig::redis(
                        effective_name,
                        host_val,
                        port,
                        db_idx,
                        user_opt,
                        pass_opt,
                    )
                } else if is_mongo {
                    let db_name = if database.trim().is_empty() {
                        "admin"
                    } else {
                        database.trim()
                    };
                    let user_opt = (!user_val.is_empty()).then(|| user_val.to_string());
                    ConnectionConfig::mongodb(
                        effective_name,
                        host_val,
                        port,
                        db_name,
                        user_opt,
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
                };
                conn_cfg.ssl_mode = self.connection_form.ssl_mode;
                conn_cfg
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
        cfg.read_only = self.connection_form.read_only;
        cfg.show_all_databases = self.connection_form.show_all_databases;
        cfg.block_ddl = self.connection_form.block_ddl;
        cfg.block_dml = self.connection_form.block_dml;
        cfg.block_export = self.connection_form.block_export;
        cfg.isolation_level = self.connection_form.isolation_level;
        cfg.navigator_view = self.connection_form.navigator_view;
        cfg.script_error_policy = self.connection_form.script_error_policy;
        cfg.properties = self.connection_form.prop_entries.iter().cloned().collect();
        let opt_str = |e: &Entity<InputState>| {
            let s = e.read(cx).value().trim().to_string();
            if s.is_empty() { None } else { Some(s) }
        };
        cfg.ssl_ca_cert = opt_str(&self.connection_form.ssl_ca_input);
        cfg.ssl_client_cert = opt_str(&self.connection_form.ssl_cert_input);
        cfg.ssl_client_key = opt_str(&self.connection_form.ssl_key_input);
        cfg.bootstrap_queries = self
            .connection_form
            .bootstrap_input
            .read(cx)
            .value()
            .split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        cfg.keep_alive_secs = opt_str(&self.connection_form.keep_alive_input)
            .and_then(|s| s.parse::<u32>().ok());
        cfg.max_rows_override = opt_str(&self.connection_form.max_rows_override_input)
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|&v| v > 0);
        cfg.filter_include = self
            .connection_form
            .filter_include_input
            .read(cx)
            .value()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        cfg.filter_exclude = self
            .connection_form
            .filter_exclude_input
            .read(cx)
            .value()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        cfg.connect_timeout_secs = opt_str(&self.connection_form.connect_timeout_input)
            .and_then(|s| s.parse::<u32>().ok());
        cfg.query_timeout_secs = opt_str(&self.connection_form.query_timeout_input)
            .and_then(|s| s.parse::<u32>().ok());
        cfg.connection_type = self.connection_form.connection_type;
        cfg.is_production = self.connection_form.is_production
            || cfg.connection_type == ferrumdb_core::ConnectionType::Prod;
        let desc = self
            .connection_form
            .description_input
            .read(cx)
            .value()
            .trim()
            .to_string();
        cfg.description = if desc.is_empty() { None } else { Some(desc) };
        cfg.confirm_sql_execution = self.connection_form.confirm_sql_execution;
        cfg.confirm_data_changes = self.connection_form.confirm_data_changes;
        cfg.auto_begin_transaction = self.connection_form.auto_begin_transaction;
        cfg.ask_password = self.connection_form.ask_password;
        if cfg.ask_password {
            cfg.password = None;
        }
        cfg.ssh_tunnel = if self.connection_form.ssh_enabled {
            let ssh_host = self
                .connection_form
                .ssh_host_input
                .read(cx)
                .value()
                .trim()
                .to_string();
            let ssh_port = self
                .connection_form
                .ssh_port_input
                .read(cx)
                .value()
                .trim()
                .parse::<u16>()
                .unwrap_or(22);
            let ssh_user = self
                .connection_form
                .ssh_user_input
                .read(cx)
                .value()
                .trim()
                .to_string();
            let ssh_key = self
                .connection_form
                .ssh_key_input
                .read(cx)
                .value()
                .trim()
                .to_string();
            if ssh_host.is_empty() {
                None
            } else {
                Some(SshTunnelConfig {
                    host: ssh_host,
                    port: ssh_port,
                    username: if ssh_user.is_empty() {
                        "root".to_string()
                    } else {
                        ssh_user
                    },
                    private_key_path: if ssh_key.is_empty() {
                        None
                    } else {
                        Some(ssh_key)
                    },
                    passphrase: opt_str(&self.connection_form.ssh_passphrase_input),
                    local_port: opt_str(&self.connection_form.ssh_local_port_input)
                        .and_then(|s| s.parse::<u16>().ok()),
                })
            }
        } else {
            None
        };
        cfg.project = if self.connection_form.project.trim().is_empty()
            || self.connection_form.project == "General"
        {
            None
        } else {
            Some(self.connection_form.project.clone())
        };

        Some(cfg)
    }

    pub fn toggle_connection_expand(
        &mut self,
        id: ConnectionId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.connected_connections.contains(&id) {
            self.nav_expanded_connections.remove(&id);
            self.switch_connection(id, window, cx);
            return;
        }
        if self.nav_expanded_connections.remove(&id) {
            cx.notify();
            return;
        }
        self.nav_expanded_connections.insert(id);
        if (self.active_connection_id != id && !self.nav_cache.contains_key(&id))
            || (self.active_connection_id == id && self.tables.is_empty())
        {
            self.switch_connection(id, window, cx);
        } else {
            cx.notify();
        }
    }

    pub fn toggle_project_connection_expand(
        &mut self,
        id: ConnectionId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = format!("proj-conn:{id:?}");
        if !self.connected_connections.contains(&id) {
            self.projects_expanded.remove(&key);
            self.switch_connection(id, window, cx);
            return;
        }
        if self.projects_expanded.remove(&key) {
            cx.notify();
            return;
        }
        self.projects_expanded.insert(key);
        if (self.active_connection_id != id && !self.nav_cache.contains_key(&id))
            || (self.active_connection_id == id && self.tables.is_empty())
        {
            self.switch_connection(id, window, cx);
        } else {
            cx.notify();
        }
    }

    pub fn disconnect_connection(&mut self, id: ConnectionId, cx: &mut Context<Self>) {
        self.connected_connections.remove(&id);
        self.ssh_tunnels.remove(&id);
        self.nav_expanded_connections.remove(&id);
        self.projects_expanded.remove(&format!("proj-conn:{id:?}"));
        self.nav_cache.remove(&id);
        self.db_nav_cache.retain(|(cid, _), _| *cid != id);
        self.closed_databases.retain(|(cid, _)| *cid != id);
        self.available_databases.remove(&id);
        if self.active_connection_id == id {
            self.active_connection_id = ConnectionId::default();
            self.schemas.clear();
            self.active_schema = None;
            self.tables.clear();
            self.expanded_columns.clear();
            self.nav_objects.clear();
            self.sync_completion_catalog();
            self.status_message = ferrumdb_core::t(self.preferences.locale, "status.disconnected").to_string();
        }
        cx.notify();
    }

    pub fn set_default_connection(
        &mut self,
        id: ConnectionId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if id == ConnectionId::default() {
            return;
        }
        if let Some(pos) = self.connections.iter().position(|c| c.id == id) {
            let name = self.connections[pos].name.clone();
            if pos > 0 {
                let cfg = self.connections.remove(pos);
                self.connections.insert(0, cfg);
                let _ = self.store.save(&self.connections);
            }
            if self.active_connection_id != id || !self.connected_connections.contains(&id) {
                self.switch_connection(id, window, cx);
            }
            self.status_message = ferrumdb_core::tf(
                self.preferences.locale,
                "act_conn.default_set",
                &[("name", &name)],
            );
        }
        cx.notify();
    }

    pub fn invalidate_reconnect_connection(
        &mut self,
        id: ConnectionId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.connected_connections.remove(&id);
        self.ssh_tunnels.remove(&id);
        self.nav_cache.remove(&id);
        self.db_nav_cache.retain(|(cid, _), _| *cid != id);
        self.closed_databases.retain(|(cid, _)| *cid != id);
        self.available_databases.remove(&id);
        self.nav_expanded_connections.remove(&id);
        self.switch_connection(id, window, cx);
        self.status_message = ferrumdb_core::t(self.preferences.locale, "status.reconnected").to_string();
        cx.notify();
    }

    pub fn disconnect_all_connections(&mut self, cx: &mut Context<Self>) {
        self.connected_connections.clear();
        self.ssh_tunnels.clear();
        self.nav_expanded_connections.clear();
        self.nav_cache.clear();
        self.active_connection_id = ConnectionId::default();
        self.schemas.clear();
        self.active_schema = None;
        self.tables.clear();
        self.expanded_columns.clear();
        self.expanded_table_meta.clear();
        self.nav_objects.clear();
        self.sync_completion_catalog();
        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_conn.all_disconnected").to_string();
        cx.notify();
    }

    pub fn disconnect_other_connections(&mut self, keep_id: ConnectionId, cx: &mut Context<Self>) {
        let others: Vec<ConnectionId> = self
            .connected_connections
            .iter()
            .copied()
            .filter(|id| *id != keep_id)
            .collect();
        for id in others {
            self.disconnect_connection(id, cx);
        }
        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_conn.others_disconnected").to_string();
        cx.notify();
    }

    pub fn disconnect_active_project_connections(&mut self, cx: &mut Context<Self>) {
        let project = self.active_project.clone();
        let to_disconnect: Vec<ConnectionId> = self
            .connections
            .iter()
            .filter(|c| c.project_name() == project && self.connected_connections.contains(&c.id))
            .map(|c| c.id)
            .collect();
        for id in to_disconnect {
            self.disconnect_connection(id, cx);
        }
        self.status_message = ferrumdb_core::tf(
            self.preferences.locale,
            "act_conn.proj_disconnected",
            &[("project", &project)],
        );
        cx.notify();
    }

    pub fn toggle_active_read_only(&mut self, cx: &mut Context<Self>) {
        let active_id = self.active_connection_id;
        let Some(conn) = self.connections.iter_mut().find(|c| c.id == active_id) else {
            return;
        };
        conn.read_only = !conn.read_only;
        let is_ro = conn.read_only;
        let name = conn.name.clone();
        let _ = self.store.save(&self.connections);
        self.status_message = if is_ro {
            ferrumdb_core::tf(self.preferences.locale, "act_conn.ro_enabled", &[("name", &name)])
        } else {
            ferrumdb_core::tf(self.preferences.locale, "act_conn.ro_disabled", &[("name", &name)])
        };
        cx.notify();
    }

    pub fn collapse_all_navigator(&mut self, cx: &mut Context<Self>) {
        self.nav_expanded_connections.clear();
        self.nav_expanded.clear();
        self.nav_tree_collapsed.clear();
        self.expanded_columns.clear();
        self.expanded_table_meta.clear();
        self.nav_tables_expanded = false;
        self.nav_views_expanded = false;
        self.projects_expanded.clear();
        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_conn.nav_collapsed").to_string();
        cx.notify();
    }

    pub fn toggle_nav_link_editor(&mut self, cx: &mut Context<Self>) {
        self.nav_link_editor = !self.nav_link_editor;
        if self.nav_link_editor
            && let Some(tbl) = self
                .selected_structure
                .as_ref()
                .map(|s| s.table_name.clone())
        {
            self.nav_selected_key = Some(format!("tbl:{tbl}"));
        }
        self.status_message = if self.nav_link_editor {
            ferrumdb_core::t(self.preferences.locale, "act_conn.link_editor_on").to_string()
        } else {
            ferrumdb_core::t(self.preferences.locale, "act_conn.link_editor_off").to_string()
        };
        cx.notify();
    }

    pub fn toggle_nav_only_connected(&mut self, cx: &mut Context<Self>) {
        self.nav_only_connected = !self.nav_only_connected;
        self.status_message = if self.nav_only_connected {
            ferrumdb_core::t(self.preferences.locale, "act_conn.only_connected_on").to_string()
        } else {
            ferrumdb_core::t(self.preferences.locale, "act_conn.only_connected_off").to_string()
        };
        cx.notify();
    }

    pub fn add_nav_filter_exclude(&mut self, table_name: &str, cx: &mut Context<Self>) {
        if let Some(conn) = self
            .connections
            .iter_mut()
            .find(|c| c.id == self.active_connection_id)
        {
            if !conn.filter_exclude.iter().any(|p| p == table_name) {
                conn.filter_exclude.push(table_name.to_string());
                let _ = self.store.save(&self.connections);
            }
            self.status_message = ferrumdb_core::tf(
                self.preferences.locale,
                "act_conn.obj_hidden",
                &[("name", table_name)],
            );
        }
        cx.notify();
    }

    pub fn add_nav_filter_include(&mut self, table_name: &str, cx: &mut Context<Self>) {
        if let Some(conn) = self
            .connections
            .iter_mut()
            .find(|c| c.id == self.active_connection_id)
        {
            if !conn.filter_include.iter().any(|p| p == table_name) {
                conn.filter_include.push(table_name.to_string());
                let _ = self.store.save(&self.connections);
            }
            self.status_message = ferrumdb_core::tf(
                self.preferences.locale,
                "act_conn.obj_included",
                &[("name", table_name)],
            );
        }
        cx.notify();
    }

    pub fn clear_nav_object_filters(&mut self, cx: &mut Context<Self>) {
        if let Some(conn) = self
            .connections
            .iter_mut()
            .find(|c| c.id == self.active_connection_id)
        {
            conn.filter_include.clear();
            conn.filter_exclude.clear();
            let _ = self.store.save(&self.connections);
            self.status_message = ferrumdb_core::t(
                self.preferences.locale,
                "act_conn.obj_filters_cleared",
            ).to_string();
        }
        cx.notify();
    }

    pub fn start_rename_table(
        &mut self,
        table_name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.table_rename_target = Some(table_name.to_string());
        let current = table_name.to_string();
        self.table_rename_input.update(cx, |inp, cx| {
            inp.set_value(current, window, cx);
        });
        cx.notify();
    }

    pub fn close_rename_table(&mut self, cx: &mut Context<Self>) {
        self.table_rename_target = None;
        cx.notify();
    }

    pub fn submit_rename_table(&mut self, cx: &mut Context<Self>) {
        let Some(old_name) = self.table_rename_target.take() else {
            return;
        };
        let new_name = self.table_rename_input.read(cx).value().trim().to_string();
        if new_name.is_empty() || new_name == old_name {
            cx.notify();
            return;
        }
        let q = |ident: &str| format!("\"{}\"", ident.replace('"', "\"\""));
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        let sql = match (driver, self.active_schema.as_deref()) {
            (DriverKind::MySql | DriverKind::MariaDb, Some(s)) if !s.is_empty() && s != "main" => {
                format!("RENAME TABLE {}.{} TO {}.{};", q(s), q(&old_name), q(s), q(&new_name))
            }
            (DriverKind::MySql | DriverKind::MariaDb, _) => {
                format!("RENAME TABLE {} TO {};", q(&old_name), q(&new_name))
            }
            (_, Some(s)) if !s.is_empty() && s != "main" => {
                format!("ALTER TABLE {}.{} RENAME TO {};", q(s), q(&old_name), q(&new_name))
            }
            _ => format!("ALTER TABLE {} RENAME TO {};", q(&old_name), q(&new_name)),
        };
        match self.rt.block_on(self.session.execute(&sql)) {
            Ok(_) => {
                self.refresh_tables();
                self.status_message = format!("Tabela '{old_name}' renomeada para '{new_name}'.");
            }
            Err(err) => {
                self.status_message = format!("Erro ao renomear tabela: {err}");
            }
        }
        cx.notify();
    }

    fn save_active_to_nav_cache(&mut self) {
        let prev_id = self.active_connection_id;
        if prev_id != ConnectionId::default() && self.connected_connections.contains(&prev_id) {
            self.nav_cache.insert(
                prev_id,
                ConnectionNavCache {
                    schemas: self.schemas.clone(),
                    active_schema: self.active_schema.clone(),
                    tables: self.tables.clone(),
                    nav_objects: self.nav_objects.clone(),
                },
            );
        }
    }

    pub fn switch_connection(
        &mut self,
        id: ConnectionId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(cfg) = self.connections.iter().find(|c| c.id == id).cloned() else {
            return;
        };
        if cfg.ask_password && cfg.password.is_none() {
            self.password_prompt_target = Some((id, cfg.name.clone()));
            self.password_prompt_input.update(cx, |input, cx| {
                input.set_value(String::new(), window, cx);
                input.focus(window, cx);
            });
            cx.notify();
            return;
        }
        self.connect_with_config(cfg, cx);
    }

    pub fn close_password_prompt(&mut self, cx: &mut Context<Self>) {
        self.password_prompt_target = None;
        cx.notify();
    }

    pub fn submit_password_prompt(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, _)) = self.password_prompt_target.take() else {
            return;
        };
        let Some(mut cfg) = self.connections.iter().find(|c| c.id == id).cloned() else {
            return;
        };
        let entered = self.password_prompt_input.read(cx).value().to_string();
        cfg.password = Some(entered);
        self.connect_with_config(cfg, cx);
    }

    fn connect_with_config(&mut self, cfg: ConnectionConfig, cx: &mut Context<Self>) {
        let id = cfg.id;
        if self.active_connection_id != id {
            self.save_active_to_nav_cache();
        }

        if cfg.name == "FerrumDB Demo" && cfg.file_path.as_deref() == Some(":memory:") {
            let demo = setup_demo_session(&self.rt);
            self.session = demo.session;
            self.schemas = vec![SchemaInfo {
                name: "main".to_string(),
                catalog: None,
            }];
            self.active_schema = Some("main".to_string());
            self.tables = demo.tables;
            self.sync_completion_catalog();
            self.active_connection_id = id;
            self.connected_connections.insert(id);
            self.expanded_columns.clear();
            self.save_active_to_nav_cache();
            self.persist_workspace(cx);
            self.status_message = demo.status_message;
            cx.notify();
            return;
        }

        let target_label = if let Some(path) = cfg.file_path.as_deref() {
            path.to_string()
        } else {
            format!(
                "{}:{} / {}",
                cfg.host.as_deref().unwrap_or("localhost"),
                cfg.port.unwrap_or(match cfg.driver {
                    ferrumdb_core::DriverKind::MySql | ferrumdb_core::DriverKind::MariaDb => 3306,
                    ferrumdb_core::DriverKind::Oracle => 1521,
                    ferrumdb_core::DriverKind::Redis => 6379,
                    ferrumdb_core::DriverKind::MongoDb => 27017,
                    _ => 5432,
                }),
                cfg.database.as_deref().unwrap_or("")
            )
        };

        if self.connecting_connections.contains(&id) {
            return;
        }
        self.ssh_tunnels.remove(&id);
        self.connecting_connections.insert(id);
        self.status_message = ferrumdb_core::tf(
            self.preferences.locale,
            "status.connecting",
            &[("name", &cfg.name)],
        );
        cx.notify();

        let show_all_databases = cfg.show_all_databases;
        let conn_name = cfg.name.clone();
        let driver_name = cfg.driver.display_name().to_string();
        let driver_kind = cfg.driver.clone();
        let auto_begin = cfg.auto_begin_transaction;
        let registry = self.registry.clone();
        let (done_tx, done_rx) = tokio::sync::oneshot::channel::<
            Result<
                (
                    Option<SshTunnelGuard>,
                    std::sync::Arc<dyn ferrumdb_core::Session>,
                    Vec<SchemaInfo>,
                    Option<String>,
                    Vec<ferrumdb_core::TableInfo>,
                    Vec<String>,
                ),
                (bool, String),
            >,
        >();

        self.rt.spawn(async move {
            let outcome = async {
                let (eff_cfg, tunnel_guard) =
                    open_ssh_tunnel_if_needed(&cfg).map_err(|e| (true, e.to_string()))?;
                let auto_begin = eff_cfg.auto_begin_transaction;
                let iso_sql = eff_cfg.isolation_level.sql_statement();
                let bootstrap_qs = eff_cfg.bootstrap_queries.clone();
                let ds = registry
                    .connect(eff_cfg)
                    .await
                    .map_err(|e| (false, e.to_string()))?;
                let session = ds
                    .open_session()
                    .await
                    .map_err(|e| (false, e.to_string()))?;
                if let Some(sql) = iso_sql {
                    let _ = session.execute(sql).await;
                }
                for q in &bootstrap_qs {
                    let _ = session.execute(q).await;
                }
                if auto_begin {
                    session
                        .execute("BEGIN")
                        .await
                        .map_err(|e| (false, e.to_string()))?;
                }
                let schemas = session.list_schemas().await.unwrap_or_default();
                let default_schema = schemas.first().map(|s| s.name.clone());
                let tables = session
                    .list_tables(default_schema.as_deref())
                    .await
                    .map_err(|e| (false, e.to_string()))?;
                let all_dbs = if show_all_databases {
                    fetch_all_databases(&session, &driver_kind, &schemas).await
                } else {
                    Vec::new()
                };
                Ok((tunnel_guard, session, schemas, default_schema, tables, all_dbs))
            }
            .await;
            let _ = done_tx.send(outcome);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(result) = done_rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.connecting_connections.remove(&id);
                    match result {
                        Ok((tunnel_guard, session, schemas, default_schema, tables, all_dbs)) => {
                            if let Some(guard) = tunnel_guard {
                                app.ssh_tunnels.insert(id, guard);
                            }
                            if show_all_databases && !all_dbs.is_empty() {
                                app.available_databases.insert(id, all_dbs);
                            } else {
                                app.available_databases.remove(&id);
                            }
                            if let Some(db_n) = app
                                .connections
                                .iter()
                                .find(|c| c.id == id)
                                .and_then(|c| c.database.as_ref())
                            {
                                app.closed_databases.remove(&(id, db_n.clone()));
                            }
                            app.session = session;
                            app.schemas = schemas;
                            app.active_schema = default_schema;
                            app.tables = tables;
                            app.sync_completion_catalog();
                            app.active_connection_id = id;
                            app.connected_connections.insert(id);
                            if app.preferences.nav_auto_expand_schema {
                                app.nav_expanded_connections.insert(id);
                            }
                            app.expanded_columns.clear();
                            app.save_active_to_nav_cache();
                            app.restore_saved_tables(id, cx);
                            app.persist_workspace(cx);
                            let l = app.preferences.locale;
                            let tx_note = if auto_begin {
                                ferrumdb_core::t(l, "act_conn.open_tx_note")
                            } else {
                                ""
                            };
                            app.status_message = ferrumdb_core::tf(
                                l,
                                "act_conn.connected_summary",
                                &[
                                    ("name", &conn_name),
                                    ("count", &app.tables.len().to_string()),
                                    ("tx_note", tx_note),
                                ],
                            );
                        }
                        Err((is_ssh, details)) => {
                            let l = app.preferences.locale;
                            app.connected_connections.remove(&id);
                            app.nav_expanded_connections.remove(&id);
                            app.projects_expanded.remove(&format!("proj-conn:{id:?}"));
                            app.status_message = if is_ssh {
                                ferrumdb_core::tf(
                                    l,
                                    "act_conn.ssh_conn_fail",
                                    &[("name", &conn_name), ("details", &details)],
                                )
                            } else {
                                ferrumdb_core::tf(
                                    l,
                                    "act_conn.conn_fail",
                                    &[("name", &conn_name), ("details", &details)],
                                )
                            };
                            app.connection_error_modal =
                                Some(crate::connection_dialog::ConnectionErrorInfo {
                                    connection_id: id,
                                    connection_name: conn_name,
                                    driver: driver_name,
                                    target: target_label,
                                    summary: crate::connection_dialog::classify_connection_error(
                                        &details, is_ssh, l,
                                    )
                                    .to_string(),
                                    details,
                                });
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn duplicate_connection(&mut self, id: ConnectionId, cx: &mut Context<Self>) {
        let Some(orig) = self.connections.iter().find(|c| c.id == id).cloned() else {
            return;
        };
        let mut copy = orig;
        copy.id = ConnectionId::new();
        let l = self.preferences.locale;
        copy.name = ferrumdb_core::tf(l, "act_conn.copy_suffix", &[("name", &copy.name)]);
        self.connections.push(copy);
        self.persist_connections();
        self.status_message = ferrumdb_core::t(l, "act_conn.duplicated").to_string();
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

    pub fn switch_connection_database(
        &mut self,
        id: ConnectionId,
        db_name: String,
        cx: &mut Context<Self>,
    ) {
        let Some(idx) = self.connections.iter().position(|c| c.id == id) else {
            return;
        };
        let was_closed = self.closed_databases.remove(&(id, db_name.clone()));
        if id == self.active_connection_id
            && let Some(prev_db) = self.connections[idx].database.clone()
            && !prev_db.trim().is_empty()
            && prev_db != db_name
            && !self.closed_databases.contains(&(id, prev_db.clone()))
        {
            self.db_nav_cache.insert(
                (id, prev_db),
                crate::app::ConnectionNavCache {
                    schemas: self.schemas.clone(),
                    active_schema: self.active_schema.clone(),
                    tables: self.tables.clone(),
                    nav_objects: self.nav_objects.clone(),
                },
            );
        }
        self.nav_tree_collapsed
            .insert(format!("c:db-open:{id:?}:{db_name}"));
        self.nav_tree_collapsed
            .insert(format!("p:db-open:{id:?}:{db_name}"));
        if self.connections[idx].database.as_deref() == Some(db_name.as_str()) && !was_closed {
            cx.notify();
            return;
        }
        self.connections[idx].database = Some(db_name);
        self.persist_connections();
        let cfg = self.connections[idx].clone();
        self.connect_with_config(cfg, cx);
    }

    pub fn close_database_connection(
        &mut self,
        id: ConnectionId,
        db_name: String,
        cx: &mut Context<Self>,
    ) {
        self.db_nav_cache.remove(&(id, db_name.clone()));
        self.nav_tree_collapsed
            .remove(&format!("c:db-open:{id:?}:{db_name}"));
        self.nav_tree_collapsed
            .remove(&format!("p:db-open:{id:?}:{db_name}"));

        let Some(idx) = self.connections.iter().position(|c| c.id == id) else {
            cx.notify();
            return;
        };
        let is_current_db = self.connections[idx].database.as_deref() == Some(db_name.as_str());
        if is_current_db {
            let next_cached_key = self
                .db_nav_cache
                .keys()
                .find(|(cid, _)| *cid == id)
                .cloned();
            if let Some((cid, next_db)) = next_cached_key
                && let Some(cached) = self.db_nav_cache.remove(&(cid, next_db.clone()))
            {
                self.closed_databases.insert((id, db_name));
                self.connections[idx].database = Some(next_db);
                self.persist_connections();
                if self.active_connection_id == id {
                    self.schemas = cached.schemas;
                    self.active_schema = cached.active_schema;
                    self.tables = cached.tables;
                    self.nav_objects = cached.nav_objects;
                    self.expanded_columns.clear();
                    self.sync_completion_catalog();
                }
            } else {
                self.closed_databases.insert((id, db_name));
                if self.active_connection_id == id {
                    self.schemas.clear();
                    self.active_schema = None;
                    self.tables.clear();
                    self.nav_objects.clear();
                    self.expanded_columns.clear();
                    self.sync_completion_catalog();
                }
            }
        }
        cx.notify();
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

async fn fetch_all_databases(
    session: &std::sync::Arc<dyn ferrumdb_core::Session>,
    driver: &DriverKind,
    schemas: &[SchemaInfo],
) -> Vec<String> {
    let sql = match driver {
        DriverKind::PostgreSql => {
            "SELECT datname FROM pg_database WHERE datistemplate = false ORDER BY datname"
        }
        DriverKind::MySql | DriverKind::MariaDb => "SHOW DATABASES",
        DriverKind::Oracle => "SELECT name FROM v$database",
        DriverKind::Redis | DriverKind::MongoDb => {
            let mut names: Vec<String> = schemas.iter().map(|s| s.name.clone()).collect();
            names.sort();
            return names;
        }
        _ => return Vec::new(),
    };
    let Ok(rs) = session.query(sql, Some(500)).await else {
        return Vec::new();
    };
    rs.rows
        .into_iter()
        .filter_map(|row| row.into_iter().next())
        .map(|val| val.display_string())
        .filter(|s| !s.trim().is_empty())
        .collect()
}

pub fn render_about_modal(cx: &mut Context<FerrumDbApp>) -> impl IntoElement + use<> {
    use gpui_kit::assets::IconName;
    use gpui_kit::component::button::{Button, ButtonVariants as _};
    use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _};

    let theme = cx.theme();
    let loc = crate::app::current_locale(cx);
    let bg = theme.background;
    let border_color = theme.border;
    let subtle = theme.secondary;
    let muted = theme.muted_foreground;
    let cfg_dir = ferrumdb_core::default_config_dir().display().to_string();

    let info_row = |label: &'static str, value: String| {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .text_xs()
            .child(div().text_color(muted).child(label))
            .child(div().font_semibold().truncate().child(value))
    };

    div()
        .id("about-modal-backdrop")
        .occlude()
        .absolute()
        .inset_0()
        .bg(rgba(0x00000088))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.about_modal_open = false;
            cx.notify();
        }))
        .child(
            div()
                .id("about-modal-card")
                .w(px(460.))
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
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(Icon::new(IconName::Database).size_5().text_color(theme.primary))
                                .child(
                                    div()
                                        .text_base()
                                        .font_semibold()
                                        .child(ferrumdb_core::t(loc, "help.about.title")),
                                ),
                        )
                        .child(
                            Button::new("about-modal-close")
                                .ghost()
                                .xsmall()
                                .label("×")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.about_modal_open = false;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(ferrumdb_core::t(loc, "help.about.subtitle")),
                )
                .child(
                    div()
                        .p_3()
                        .rounded_md()
                        .bg(subtle)
                        .border_1()
                        .border_color(border_color)
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(info_row(
                            ferrumdb_core::t(loc, "help.about.version"),
                            format!("v{}", env!("CARGO_PKG_VERSION")),
                        ))
                        .child(info_row(
                            ferrumdb_core::t(loc, "help.about.engines"),
                            "PostgreSQL, MySQL, MariaDB, Oracle, Redis, SQLite".to_string(),
                        ))
                        .child(info_row(
                            ferrumdb_core::t(loc, "help.about.license"),
                            env!("CARGO_PKG_LICENSE").to_string(),
                        ))
                        .child(info_row(
                            ferrumdb_core::t(loc, "help.about.developer"),
                            env!("CARGO_PKG_AUTHORS").to_string(),
                        ))
                        .child(info_row(
                            ferrumdb_core::t(loc, "help.about.config_dir"),
                            cfg_dir,
                        )),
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
                            Button::new("about-modal-ok")
                                .primary()
                                .small()
                                .label(ferrumdb_core::t(loc, "common.close"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.about_modal_open = false;
                                    cx.notify();
                                })),
                        ),
                ),
        )
}

pub fn render_shortcuts_modal(
    custom_rows: Vec<(&'static str, String)>,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    use gpui_kit::assets::IconName;
    use gpui_kit::component::button::{Button, ButtonVariants as _};
    use gpui_kit::component::scroll::ScrollableElement as _;
    use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _};

    let theme = cx.theme();
    let loc = crate::app::current_locale(cx);
    let bg = theme.background;
    let border_color = theme.border;
    let subtle = theme.secondary;
    let muted = theme.muted_foreground;

    let builtin_rows: Vec<(&'static str, &'static str)> = vec![
        (ferrumdb_core::t(loc, "help.shortcuts.new_tab"), "Ctrl+T"),
        (ferrumdb_core::t(loc, "help.shortcuts.close_tab"), "Ctrl+W"),
        (ferrumdb_core::t(loc, "help.shortcuts.dup_tab"), "Ctrl+D"),
        (ferrumdb_core::t(loc, "help.shortcuts.save_sql"), "Ctrl+S"),
        (ferrumdb_core::t(loc, "help.shortcuts.open_sql"), "Ctrl+O"),
        (ferrumdb_core::t(loc, "help.shortcuts.find_replace"), "Ctrl+F"),
        (ferrumdb_core::t(loc, "help.shortcuts.toggle_comment"), "Ctrl+/"),
        (ferrumdb_core::t(loc, "help.shortcuts.toggle_case"), "Ctrl+Shift+U"),
        (ferrumdb_core::t(loc, "help.shortcuts.explain"), "Ctrl+Shift+E"),
        (ferrumdb_core::t(loc, "help.shortcuts.refresh"), "F5"),
        (ferrumdb_core::t(loc, "help.shortcuts.edit_cell"), "F2 / Enter"),
        (ferrumdb_core::t(loc, "help.shortcuts.copy_grid"), "Ctrl+C"),
        (ferrumdb_core::t(loc, "help.shortcuts.undo_redo"), "Ctrl+Z / Ctrl+Y"),
    ];

    let shortcut_row = |label: &'static str, keys: String| {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .py_1()
            .border_b_1()
            .border_color(border_color.opacity(0.4))
            .text_xs()
            .child(div().child(label))
            .child(
                div()
                    .px_2()
                    .py_0p5()
                    .rounded_sm()
                    .bg(bg)
                    .border_1()
                    .border_color(border_color)
                    .font_family("monospace")
                    .font_semibold()
                    .child(keys),
            )
    };

    div()
        .id("shortcuts-modal-backdrop")
        .occlude()
        .absolute()
        .inset_0()
        .bg(rgba(0x00000088))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.shortcuts_modal_open = false;
            cx.notify();
        }))
        .child(
            div()
                .id("shortcuts-modal-card")
                .w(px(540.))
                .max_h(px(620.))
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
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(Icon::new(IconName::Info).size_4().text_color(theme.primary))
                                .child(
                                    div()
                                        .text_base()
                                        .font_semibold()
                                        .child(ferrumdb_core::t(loc, "help.shortcuts.title")),
                                ),
                        )
                        .child(
                            Button::new("shortcuts-modal-close")
                                .ghost()
                                .xsmall()
                                .label("×")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.shortcuts_modal_open = false;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .id("shortcuts-modal-body")
                        .w_full()
                        .h(px(440.))
                        .overflow_y_scrollbar()
                        .p_3()
                        .rounded_md()
                        .bg(subtle)
                        .border_1()
                        .border_color(border_color)
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(muted)
                                .child(ferrumdb_core::t(loc, "help.shortcuts.custom_section")),
                        )
                        .children(custom_rows.into_iter().map(|(l, k)| shortcut_row(l, k)))
                        .child(
                            div()
                                .pt_2()
                                .text_xs()
                                .font_semibold()
                                .text_color(muted)
                                .child(ferrumdb_core::t(loc, "help.shortcuts.builtin_section")),
                        )
                        .children(
                            builtin_rows
                                .into_iter()
                                .map(|(l, k)| shortcut_row(l, k.to_string())),
                        ),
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
                            Button::new("shortcuts-modal-ok")
                                .primary()
                                .small()
                                .label(ferrumdb_core::t(loc, "common.close"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.shortcuts_modal_open = false;
                                    cx.notify();
                                })),
                        ),
                ),
        )
}

const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/marciodc/ferrumdb/releases/latest";
const GITHUB_LATEST_RELEASE_URL: &str = "https://github.com/marciodc/ferrumdb/releases/latest";

fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let cleaned = raw.trim().trim_start_matches(['v', 'V']);
    let core = cleaned.split(['-', '+']).next()?.trim();
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

fn parse_github_release_update(
    json_body: &str,
    current_version: &str,
) -> Option<crate::app::UpdateAvailableInfo> {
    let val: serde_json::Value = serde_json::from_str(json_body).ok()?;
    if val.get("draft").and_then(|v| v.as_bool()).unwrap_or(false)
        || val
            .get("prerelease")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    {
        return None;
    }
    let tag = val.get("tag_name")?.as_str()?.trim();
    if !is_newer_version(current_version, tag) {
        return None;
    }
    let latest_version = tag.trim_start_matches(['v', 'V']).to_string();
    let download_url = val
        .get("html_url")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(GITHUB_LATEST_RELEASE_URL)
        .to_string();
    Some(crate::app::UpdateAvailableInfo {
        latest_version,
        download_url,
    })
}

fn fetch_latest_github_release(current_version: &str) -> Option<crate::app::UpdateAvailableInfo> {
    #[cfg(target_os = "windows")]
    let output = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            &format!(
                "(Invoke-WebRequest -UseBasicParsing -TimeoutSec 5 -Uri '{GITHUB_LATEST_RELEASE_API}' -Headers @{{'User-Agent'='FerrumDB'}}).Content"
            ),
        ])
        .output()
        .ok()?;

    #[cfg(not(target_os = "windows"))]
    let output = std::process::Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "5",
            "-H",
            "User-Agent: FerrumDB",
            "-H",
            "Accept: application/vnd.github+json",
            GITHUB_LATEST_RELEASE_API,
        ])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }
    let body = String::from_utf8(output.stdout).ok()?;
    parse_github_release_update(&body, current_version)
}

fn open_external_url(url: &str) {
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .spawn();

    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(url).spawn();

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

impl FerrumDbApp {
    pub fn dismiss_update_modal(&mut self, cx: &mut Context<Self>) {
        if self.update_dont_remind
            && let Some(info) = &self.update_modal
        {
            self.dismissed_update_version = Some(info.latest_version.clone());
            self.persist_workspace(cx);
        }
        self.update_dont_remind = false;
        self.update_modal = None;
        cx.notify();
    }

    pub fn check_for_updates_on_startup(&self, cx: &mut Context<Self>) {
        let current_version = env!("CARGO_PKG_VERSION").to_string();
        let (tx, rx) = tokio::sync::oneshot::channel();
        std::thread::spawn(move || {
            let res = fetch_latest_github_release(&current_version);
            let _ = tx.send(res);
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Some(info)) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    if app.dismissed_update_version.as_deref()
                        == Some(info.latest_version.as_str())
                    {
                        return;
                    }
                    app.update_dont_remind = false;
                    app.update_modal = Some(info);
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

pub fn render_update_modal(
    info: &crate::app::UpdateAvailableInfo,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    use gpui_kit::assets::IconName;
    use gpui_kit::component::button::{Button, ButtonVariants as _};
    use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _};
    use gpui_kit::prelude::FluentBuilder as _;

    let theme = cx.theme();
    let loc = crate::app::current_locale(cx);
    let bg = theme.background;
    let border_color = theme.border;
    let subtle = theme.secondary;
    let muted = theme.muted_foreground;
    let download_url = info.download_url.clone();
    let current_ver = format!("v{}", env!("CARGO_PKG_VERSION"));
    let latest_ver = format!("v{}", info.latest_version);
    let dont_remind = cx.entity().read(cx).update_dont_remind;

    div()
        .id("update-modal-backdrop")
        .occlude()
        .absolute()
        .inset_0()
        .bg(rgba(0x00000088))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.dismiss_update_modal(cx);
        }))
        .child(
            div()
                .id("update-modal-card")
                .w(px(440.))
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
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    Icon::new(IconName::Download)
                                        .size_5()
                                        .text_color(rgb(0xea580c)),
                                )
                                .child(
                                    div()
                                        .text_base()
                                        .font_semibold()
                                        .child(ferrumdb_core::t(loc, "update.title")),
                                ),
                        )
                        .child(
                            Button::new("update-modal-close")
                                .ghost()
                                .xsmall()
                                .label("×")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.dismiss_update_modal(cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(ferrumdb_core::t(loc, "update.message")),
                )
                .child(
                    div()
                        .p_3()
                        .rounded_md()
                        .bg(subtle)
                        .border_1()
                        .border_color(border_color)
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_xs()
                                .child(
                                    div()
                                        .text_color(muted)
                                        .child(ferrumdb_core::t(loc, "update.current_version")),
                                )
                                .child(div().font_semibold().child(current_ver)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_xs()
                                .child(
                                    div()
                                        .text_color(muted)
                                        .child(ferrumdb_core::t(loc, "update.latest_version")),
                                )
                                .child(
                                    div()
                                        .font_semibold()
                                        .text_color(rgb(0x059669))
                                        .child(latest_ver),
                                ),
                        ),
                )
                .child(
                    div()
                        .id("update-modal-dont-remind")
                        .flex()
                        .items_center()
                        .gap_2()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.update_dont_remind = !this.update_dont_remind;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .w(px(14.))
                                .h(px(14.))
                                .rounded_sm()
                                .border_1()
                                .border_color(if dont_remind {
                                    theme.primary
                                } else {
                                    border_color
                                })
                                .bg(if dont_remind {
                                    theme.primary
                                } else {
                                    bg
                                })
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(dont_remind, |el| {
                                    el.child(
                                        Icon::new(IconName::Check)
                                            .size_3()
                                            .text_color(rgb(0xffffff)),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(ferrumdb_core::t(loc, "update.dont_remind")),
                        ),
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
                            Button::new("update-modal-later")
                                .outline()
                                .small()
                                .label(ferrumdb_core::t(loc, "update.later"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.dismiss_update_modal(cx);
                                })),
                        )
                        .child(
                            Button::new("update-modal-download")
                                .primary()
                                .small()
                                .icon(IconName::Download)
                                .label(ferrumdb_core::t(loc, "update.download"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    open_external_url(&download_url);
                                    this.dismiss_update_modal(cx);
                                })),
                        ),
                ),
        )
}

#[cfg(test)]
mod update_tests {
    use super::{is_newer_version, parse_github_release_update};

    #[test]
    fn compares_semver_versions() {
        assert!(is_newer_version("0.1.1", "v0.1.2"));
        assert!(is_newer_version("0.1.9", "0.2.0"));
        assert!(is_newer_version("0.9.9", "v1.0.0"));
        assert!(!is_newer_version("0.1.1", "v0.1.1"));
        assert!(!is_newer_version("0.2.0", "v0.1.9"));
        assert!(!is_newer_version("0.1.1", "invalid"));
    }

    #[test]
    fn parses_github_latest_release_json() {
        let json = r#"{
            "tag_name": "v0.2.0",
            "html_url": "https://github.com/marciodc/ferrumdb/releases/tag/v0.2.0",
            "draft": false,
            "prerelease": false
        }"#;
        let info = parse_github_release_update(json, "0.1.1").expect("should detect update");
        assert_eq!(info.latest_version, "0.2.0");
        assert_eq!(
            info.download_url,
            "https://github.com/marciodc/ferrumdb/releases/tag/v0.2.0"
        );
        assert!(parse_github_release_update(json, "0.2.0").is_none());

        let prerelease_json = r#"{
            "tag_name": "v0.3.0-rc1",
            "html_url": "https://github.com/marciodc/ferrumdb/releases/tag/v0.3.0-rc1",
            "draft": false,
            "prerelease": true
        }"#;
        assert!(parse_github_release_update(prerelease_json, "0.1.1").is_none());
    }
}
