use crate::app::FerrumDbApp;
use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Icon, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkProfile {
    pub name: String,
    pub ssl_mode: String,
    pub ssl_ca_path: String,
    pub ssl_cert_path: String,
    pub ssl_key_path: String,
    pub ssh_enabled: bool,
    pub ssh_host: String,
    pub ssh_port: String,
    pub ssh_user: String,
    pub ssh_key_path: String,
    pub ssh_local_port: String,
}

impl NetworkProfile {
    pub fn from_json(v: &serde_json::Value) -> Option<Self> {
        let obj = v.as_object()?;
        let name = obj.get("name")?.as_str()?.trim().to_string();
        if name.is_empty() {
            return None;
        }
        let s = |key: &str| {
            obj.get(key)
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        let ssl_mode = obj
            .get("ssl_mode")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("Prefer")
            .to_string();
        Some(Self {
            name,
            ssl_mode,
            ssl_ca_path: s("ssl_ca_path"),
            ssl_cert_path: s("ssl_cert_path"),
            ssl_key_path: s("ssl_key_path"),
            ssh_enabled: obj
                .get("ssh_enabled")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
            ssh_host: s("ssh_host"),
            ssh_port: s("ssh_port"),
            ssh_user: s("ssh_user"),
            ssh_key_path: s("ssh_key_path"),
            ssh_local_port: s("ssh_local_port"),
        })
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "name": self.name,
            "ssl_mode": self.ssl_mode,
            "ssl_ca_path": self.ssl_ca_path,
            "ssl_cert_path": self.ssl_cert_path,
            "ssl_key_path": self.ssl_key_path,
            "ssh_enabled": self.ssh_enabled,
            "ssh_host": self.ssh_host,
            "ssh_port": self.ssh_port,
            "ssh_user": self.ssh_user,
            "ssh_key_path": self.ssh_key_path,
            "ssh_local_port": self.ssh_local_port,
        })
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn summary_label(&self) -> String {
        if self.ssh_enabled && !self.ssh_host.trim().is_empty() {
            let port = if self.ssh_port.trim().is_empty() {
                "22"
            } else {
                self.ssh_port.trim()
            };
            format!("SSL: {} • SSH: {}:{}", self.ssl_mode, self.ssh_host.trim(), port)
        } else {
            format!("SSL: {} • Sem SSH", self.ssl_mode)
        }
    }

    pub fn summary_label_i18n(&self, locale: ferrumdb_core::UiLocale) -> String {
        if self.ssh_enabled && !self.ssh_host.trim().is_empty() {
            let port = if self.ssh_port.trim().is_empty() {
                "22"
            } else {
                self.ssh_port.trim()
            };
            format!("SSL: {} • SSH: {}:{}", self.ssl_mode, self.ssh_host.trim(), port)
        } else {
            ferrumdb_core::tf(locale, "pref.ssl_no_ssh", &[("mode", &self.ssl_mode)])
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreferencesSection {
    #[default]
    General,
    Accessibility,
    Confirmations,
    ErrorLogs,
    Workspace,
    Safety,
    Shortcuts,
    Connections,
    ClientIdentification,
    ConnectionTypes,
    Drivers,
    Network,
    ErrorsTimeouts,
    Metadata,
    Navigator,
    SqlEditor,
    ErdEditor,
    QueryManager,
    DataTransfer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GridConfigTab {
    #[default]
    DataEditor,
    ToolbarCustomization,
    PresentationGrid,
    PresentationText,
    Dictionaries,
    BinaryEditor,
    DataFormats,
    SqlEditor,
    SqlCodeEditor,
    SqlFormatting,
    SqlTemplates,
    SqlCodeCompletion,
    SqlProcessing,
    SqlScripts,
    SqlTerminal,
    ErrorsTimeouts,
    Metadata,
    DataTransfer,
}

#[derive(Debug, Clone, Copy)]
pub struct GridToolbarVisibility {
    pub apply_changes: bool,
    pub reject_changes: bool,
    pub undo: bool,
    pub redo: bool,
    pub edit_cell: bool,
    pub add_row: bool,
    pub dup_row: bool,
    pub del_row: bool,
    pub first_row: bool,
    pub prev_row: bool,
    pub next_row: bool,
    pub last_row: bool,
    pub fetch_next_page: bool,
    pub fetch_all: bool,
    pub goto_row: bool,
    pub goto_col: bool,
    pub zoom_out: bool,
    pub zoom_in: bool,
    pub export_data: bool,
    pub limit_selector: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PreferenceValues {
    max_rows: usize,
    editor_font_size: usize,
    grid_font_size: usize,
    default_auto_commit: bool,
    confirm_prod_sql: bool,
    confirm_prod_data: bool,
    disable_edit_if_key_missing: bool,
    use_all_columns_as_key: bool,
    confirm_before_save: bool,
    refresh_after_update: bool,
    automatic_row_count: bool,
    show_errors_in_dialog: bool,
    csv_delimiter_comma: bool,
    cancel_timeout_secs: usize,
    locale: ferrumdb_core::UiLocale,
    max_rows_use_sql: bool,
    auto_fetch_next_segment: bool,
    reread_on_scrolling: bool,
    ordering_strategy_server: bool,
    force_subselect_for_filters: bool,
    insert_new_rows_after_current: bool,
    mark_cell_value_occurrences: bool,
    edit_undo_level: usize,
    ordering_policy_default_asc: bool,
    ignore_column_label: bool,
    use_fetch_size: bool,
    keep_statement_open: bool,
    use_navigator_filters: bool,
    use_datetime_editor: bool,
    image_browser_renderer: bool,
    preferred_ip_stack: String,
    ssl_debug_logging: bool,
    network_profiles: Vec<NetworkProfile>,
    confirm_close_dirty_tab: bool,
    history_retention: usize,
    default_isolation: String,
    connect_timeout_secs: usize,
    auto_reconnect: bool,
    script_stop_on_error: bool,
    nav_show_table_sizes: bool,
    nav_sort_alphabetical: bool,
    nav_auto_expand_schema: bool,
    sql_autocomplete: bool,
    sql_uppercase_keywords: bool,
    confirm_destructive_ddl: bool,
    diag_log_level: String,
    tb_show_save_cancel: bool,
    tb_show_row_ops: bool,
    tb_show_pagination: bool,
    tb_show_export: bool,
    tb_show_limit: bool,
    grid_show_row_numbers: bool,
    grid_show_null_badge: bool,
    grid_zebra_stripes: bool,
    grid_auto_resize_cols: bool,
    text_max_col_width: usize,
    text_show_null_as_empty: bool,
    binary_format: String,
    binary_max_preview_bytes: usize,
    format_null_label: String,
    sql_auto_save_on_close: bool,
    sql_replace_active_result_tab: bool,
    sql_open_output_on_msg: bool,
    sql_max_result_tabs: usize,
    transfer_batch_size: usize,
    transfer_use_transaction: bool,
    preferred_ip_addr: String,
    ui_high_contrast: bool,
    ui_font_size: usize,
    notify_task_completion: bool,
    ws_auto_save: bool,
    ws_reopen_tabs: bool,
    client_app_name: String,
    client_send_os_user: bool,
    default_conn_type: String,
    prod_block_ddl_default: bool,
    ssh_keepalive_secs: usize,
    meta_cache_enabled: bool,
    qm_log_selects: bool,
    qm_log_transactions: bool,
    erd_show_types: bool,
    erd_show_grid: bool,
    erd_orthogonal_lines: bool,
    tb_apply_changes: bool,
    tb_reject_changes: bool,
    tb_undo: bool,
    tb_redo: bool,
    tb_edit_cell: bool,
    tb_add_row: bool,
    tb_dup_row: bool,
    tb_del_row: bool,
    tb_first_row: bool,
    tb_prev_row: bool,
    tb_next_row: bool,
    tb_last_row: bool,
    tb_fetch_next_page: bool,
    tb_fetch_all: bool,
    tb_goto_row: bool,
    tb_goto_col: bool,
    tb_zoom_out: bool,
    tb_zoom_in: bool,
    tb_sql_show_output: bool,
    tb_sql_show_log: bool,
    tb_sql_show_vars: bool,
    tb_sql_show_structure: bool,
    dict_resolve_fk_labels: bool,
    sql_auto_close_brackets: bool,
    sql_highlight_current_line: bool,
    sql_qualify_schema: bool,
    sql_auto_insert_single_proposal: bool,
    sql_scripts_confirm_delete: bool,
    sql_terminal_show_output: bool,
}

impl PreferenceValues {
    fn defaults(max_rows: usize) -> Self {
        Self {
            max_rows,
            editor_font_size: 13,
            grid_font_size: 12,
            default_auto_commit: true,
            confirm_prod_sql: true,
            confirm_prod_data: true,
            disable_edit_if_key_missing: false,
            use_all_columns_as_key: true,
            confirm_before_save: false,
            refresh_after_update: true,
            automatic_row_count: true,
            show_errors_in_dialog: false,
            csv_delimiter_comma: true,
            cancel_timeout_secs: 30,
            locale: ferrumdb_core::UiLocale::System,
            max_rows_use_sql: true,
            auto_fetch_next_segment: false,
            reread_on_scrolling: false,
            ordering_strategy_server: true,
            force_subselect_for_filters: false,
            insert_new_rows_after_current: false,
            mark_cell_value_occurrences: true,
            edit_undo_level: 50,
            ordering_policy_default_asc: true,
            ignore_column_label: false,
            use_fetch_size: true,
            keep_statement_open: false,
            use_navigator_filters: false,
            use_datetime_editor: true,
            image_browser_renderer: false,
            preferred_ip_stack: "Auto".to_string(),
            ssl_debug_logging: false,
            network_profiles: Vec::new(),
            confirm_close_dirty_tab: true,
            history_retention: 500,
            default_isolation: "Read Committed".to_string(),
            connect_timeout_secs: 15,
            auto_reconnect: true,
            script_stop_on_error: true,
            nav_show_table_sizes: true,
            nav_sort_alphabetical: true,
            nav_auto_expand_schema: true,
            sql_autocomplete: true,
            sql_uppercase_keywords: true,
            confirm_destructive_ddl: true,
            diag_log_level: "Info".to_string(),
            tb_show_save_cancel: true,
            tb_show_row_ops: true,
            tb_show_pagination: true,
            tb_show_export: true,
            tb_show_limit: true,
            grid_show_row_numbers: true,
            grid_show_null_badge: true,
            grid_zebra_stripes: true,
            grid_auto_resize_cols: true,
            text_max_col_width: 80,
            text_show_null_as_empty: false,
            binary_format: "Hex".to_string(),
            binary_max_preview_bytes: 4096,
            format_null_label: "[NULL]".to_string(),
            sql_auto_save_on_close: true,
            sql_replace_active_result_tab: true,
            sql_open_output_on_msg: true,
            sql_max_result_tabs: 20,
            transfer_batch_size: 1000,
            transfer_use_transaction: true,
            preferred_ip_addr: "Auto".to_string(),
            ui_high_contrast: false,
            ui_font_size: 13,
            notify_task_completion: true,
            ws_auto_save: true,
            ws_reopen_tabs: true,
            client_app_name: "FerrumDB".to_string(),
            client_send_os_user: true,
            default_conn_type: "Desenvolvimento".to_string(),
            prod_block_ddl_default: false,
            ssh_keepalive_secs: 30,
            meta_cache_enabled: true,
            qm_log_selects: true,
            qm_log_transactions: true,
            erd_show_types: true,
            erd_show_grid: true,
            erd_orthogonal_lines: false,
            tb_apply_changes: true,
            tb_reject_changes: true,
            tb_undo: false,
            tb_redo: false,
            tb_edit_cell: true,
            tb_add_row: true,
            tb_dup_row: true,
            tb_del_row: true,
            tb_first_row: true,
            tb_prev_row: true,
            tb_next_row: true,
            tb_last_row: true,
            tb_fetch_next_page: true,
            tb_fetch_all: true,
            tb_goto_row: true,
            tb_goto_col: true,
            tb_zoom_out: true,
            tb_zoom_in: true,
            tb_sql_show_output: true,
            tb_sql_show_log: true,
            tb_sql_show_vars: true,
            tb_sql_show_structure: true,
            dict_resolve_fk_labels: true,
            sql_auto_close_brackets: true,
            sql_highlight_current_line: true,
            sql_qualify_schema: false,
            sql_auto_insert_single_proposal: true,
            sql_scripts_confirm_delete: true,
            sql_terminal_show_output: true,
        }
    }

    fn from_json(raw: &str, defaults: Self) -> Option<Self> {
        let value: serde_json::Value = serde_json::from_str(raw).ok()?;
        let number = |key: &str, fallback: usize, min: usize, max: usize| {
            value.get(key).and_then(serde_json::Value::as_u64)
                .and_then(|n| usize::try_from(n).ok())
                .filter(|n| (*n >= min) && (*n <= max))
                .unwrap_or(fallback)
        };
        let flag = |key: &str, fallback: bool| {
            value.get(key).and_then(serde_json::Value::as_bool).unwrap_or(fallback)
        };
        let text = |key: &str, fallback: &str| {
            value
                .get(key)
                .and_then(serde_json::Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| fallback.to_string())
        };
        Some(Self {
            max_rows: number("max_rows", defaults.max_rows, 1, 1_000_000),
            editor_font_size: number("editor_font_size", defaults.editor_font_size, 10, 22),
            grid_font_size: number("grid_font_size", defaults.grid_font_size, 10, 20),
            default_auto_commit: flag("default_auto_commit", defaults.default_auto_commit),
            confirm_prod_sql: flag("confirm_prod_sql", defaults.confirm_prod_sql),
            confirm_prod_data: flag("confirm_prod_data", defaults.confirm_prod_data),
            disable_edit_if_key_missing: flag(
                "disable_edit_if_key_missing",
                defaults.disable_edit_if_key_missing,
            ),
            use_all_columns_as_key: flag(
                "use_all_columns_as_key",
                defaults.use_all_columns_as_key,
            ),
            confirm_before_save: flag("confirm_before_save", defaults.confirm_before_save),
            refresh_after_update: flag("refresh_after_update", defaults.refresh_after_update),
            automatic_row_count: flag("automatic_row_count", defaults.automatic_row_count),
            show_errors_in_dialog: flag("show_errors_in_dialog", defaults.show_errors_in_dialog),
            csv_delimiter_comma: flag("csv_delimiter_comma", defaults.csv_delimiter_comma),
            cancel_timeout_secs: number("cancel_timeout_secs", defaults.cancel_timeout_secs, 1, 3600),
            locale: value
                .get("locale")
                .and_then(serde_json::Value::as_str)
                .map(ferrumdb_core::UiLocale::from_code)
                .unwrap_or(defaults.locale),
            max_rows_use_sql: flag("max_rows_use_sql", defaults.max_rows_use_sql),
            auto_fetch_next_segment: flag("auto_fetch_next_segment", defaults.auto_fetch_next_segment),
            reread_on_scrolling: flag("reread_on_scrolling", defaults.reread_on_scrolling),
            ordering_strategy_server: flag("ordering_strategy_server", defaults.ordering_strategy_server),
            force_subselect_for_filters: flag("force_subselect_for_filters", defaults.force_subselect_for_filters),
            insert_new_rows_after_current: flag("insert_new_rows_after_current", defaults.insert_new_rows_after_current),
            mark_cell_value_occurrences: flag("mark_cell_value_occurrences", defaults.mark_cell_value_occurrences),
            edit_undo_level: number("edit_undo_level", defaults.edit_undo_level, 1, 500),
            ordering_policy_default_asc: flag("ordering_policy_default_asc", defaults.ordering_policy_default_asc),
            ignore_column_label: flag("ignore_column_label", defaults.ignore_column_label),
            use_fetch_size: flag("use_fetch_size", defaults.use_fetch_size),
            keep_statement_open: flag("keep_statement_open", defaults.keep_statement_open),
            use_navigator_filters: flag("use_navigator_filters", defaults.use_navigator_filters),
            use_datetime_editor: flag("use_datetime_editor", defaults.use_datetime_editor),
            image_browser_renderer: flag("image_browser_renderer", defaults.image_browser_renderer),
            preferred_ip_stack: text("preferred_ip_stack", &defaults.preferred_ip_stack),
            ssl_debug_logging: flag("ssl_debug_logging", defaults.ssl_debug_logging),
            network_profiles: value
                .get("network_profiles")
                .and_then(serde_json::Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(NetworkProfile::from_json)
                        .collect()
                })
                .unwrap_or_default(),
            confirm_close_dirty_tab: flag("confirm_close_dirty_tab", defaults.confirm_close_dirty_tab),
            history_retention: number("history_retention", defaults.history_retention, 50, 5000),
            default_isolation: text("default_isolation", &defaults.default_isolation),
            connect_timeout_secs: number("connect_timeout_secs", defaults.connect_timeout_secs, 3, 300),
            auto_reconnect: flag("auto_reconnect", defaults.auto_reconnect),
            script_stop_on_error: flag("script_stop_on_error", defaults.script_stop_on_error),
            nav_show_table_sizes: flag("nav_show_table_sizes", defaults.nav_show_table_sizes),
            nav_sort_alphabetical: flag("nav_sort_alphabetical", defaults.nav_sort_alphabetical),
            nav_auto_expand_schema: flag("nav_auto_expand_schema", defaults.nav_auto_expand_schema),
            sql_autocomplete: flag("sql_autocomplete", defaults.sql_autocomplete),
            sql_uppercase_keywords: flag("sql_uppercase_keywords", defaults.sql_uppercase_keywords),
            confirm_destructive_ddl: flag("confirm_destructive_ddl", defaults.confirm_destructive_ddl),
            diag_log_level: text("diag_log_level", &defaults.diag_log_level),
            tb_show_save_cancel: flag("tb_show_save_cancel", defaults.tb_show_save_cancel),
            tb_show_row_ops: flag("tb_show_row_ops", defaults.tb_show_row_ops),
            tb_show_pagination: flag("tb_show_pagination", defaults.tb_show_pagination),
            tb_show_export: flag("tb_show_export", defaults.tb_show_export),
            tb_show_limit: flag("tb_show_limit", defaults.tb_show_limit),
            grid_show_row_numbers: flag("grid_show_row_numbers", defaults.grid_show_row_numbers),
            grid_show_null_badge: flag("grid_show_null_badge", defaults.grid_show_null_badge),
            grid_zebra_stripes: flag("grid_zebra_stripes", defaults.grid_zebra_stripes),
            grid_auto_resize_cols: flag("grid_auto_resize_cols", defaults.grid_auto_resize_cols),
            text_max_col_width: number("text_max_col_width", defaults.text_max_col_width, 20, 500),
            text_show_null_as_empty: flag("text_show_null_as_empty", defaults.text_show_null_as_empty),
            binary_format: text("binary_format", &defaults.binary_format),
            binary_max_preview_bytes: number("binary_max_preview_bytes", defaults.binary_max_preview_bytes, 256, 65536),
            format_null_label: text("format_null_label", &defaults.format_null_label),
            sql_auto_save_on_close: flag("sql_auto_save_on_close", defaults.sql_auto_save_on_close),
            sql_replace_active_result_tab: flag("sql_replace_active_result_tab", defaults.sql_replace_active_result_tab),
            sql_open_output_on_msg: flag("sql_open_output_on_msg", defaults.sql_open_output_on_msg),
            sql_max_result_tabs: number("sql_max_result_tabs", defaults.sql_max_result_tabs, 1, 100),
            transfer_batch_size: number("transfer_batch_size", defaults.transfer_batch_size, 50, 50000),
            transfer_use_transaction: flag("transfer_use_transaction", defaults.transfer_use_transaction),
            preferred_ip_addr: text("preferred_ip_addr", &defaults.preferred_ip_addr),
            ui_high_contrast: flag("ui_high_contrast", defaults.ui_high_contrast),
            ui_font_size: number("ui_font_size", defaults.ui_font_size, 11, 18),
            notify_task_completion: flag("notify_task_completion", defaults.notify_task_completion),
            ws_auto_save: flag("ws_auto_save", defaults.ws_auto_save),
            ws_reopen_tabs: flag("ws_reopen_tabs", defaults.ws_reopen_tabs),
            client_app_name: text("client_app_name", &defaults.client_app_name),
            client_send_os_user: flag("client_send_os_user", defaults.client_send_os_user),
            default_conn_type: text("default_conn_type", &defaults.default_conn_type),
            prod_block_ddl_default: flag("prod_block_ddl_default", defaults.prod_block_ddl_default),
            ssh_keepalive_secs: number("ssh_keepalive_secs", defaults.ssh_keepalive_secs, 0, 300),
            meta_cache_enabled: flag("meta_cache_enabled", defaults.meta_cache_enabled),
            qm_log_selects: flag("qm_log_selects", defaults.qm_log_selects),
            qm_log_transactions: flag("qm_log_transactions", defaults.qm_log_transactions),
            erd_show_types: flag("erd_show_types", defaults.erd_show_types),
            erd_show_grid: flag("erd_show_grid", defaults.erd_show_grid),
            erd_orthogonal_lines: flag("erd_orthogonal_lines", defaults.erd_orthogonal_lines),
            tb_apply_changes: flag("tb_apply_changes", defaults.tb_apply_changes),
            tb_reject_changes: flag("tb_reject_changes", defaults.tb_reject_changes),
            tb_undo: flag("tb_undo", defaults.tb_undo),
            tb_redo: flag("tb_redo", defaults.tb_redo),
            tb_edit_cell: flag("tb_edit_cell", defaults.tb_edit_cell),
            tb_add_row: flag("tb_add_row", defaults.tb_add_row),
            tb_dup_row: flag("tb_dup_row", defaults.tb_dup_row),
            tb_del_row: flag("tb_del_row", defaults.tb_del_row),
            tb_first_row: flag("tb_first_row", defaults.tb_first_row),
            tb_prev_row: flag("tb_prev_row", defaults.tb_prev_row),
            tb_next_row: flag("tb_next_row", defaults.tb_next_row),
            tb_last_row: flag("tb_last_row", defaults.tb_last_row),
            tb_fetch_next_page: flag("tb_fetch_next_page", defaults.tb_fetch_next_page),
            tb_fetch_all: flag("tb_fetch_all", defaults.tb_fetch_all),
            tb_goto_row: flag("tb_goto_row", defaults.tb_goto_row),
            tb_goto_col: flag("tb_goto_col", defaults.tb_goto_col),
            tb_zoom_out: flag("tb_zoom_out", defaults.tb_zoom_out),
            tb_zoom_in: flag("tb_zoom_in", defaults.tb_zoom_in),
            tb_sql_show_output: flag("tb_sql_show_output", defaults.tb_sql_show_output),
            tb_sql_show_log: flag("tb_sql_show_log", defaults.tb_sql_show_log),
            tb_sql_show_vars: flag("tb_sql_show_vars", defaults.tb_sql_show_vars),
            tb_sql_show_structure: flag("tb_sql_show_structure", defaults.tb_sql_show_structure),
            dict_resolve_fk_labels: flag("dict_resolve_fk_labels", defaults.dict_resolve_fk_labels),
            sql_auto_close_brackets: flag("sql_auto_close_brackets", defaults.sql_auto_close_brackets),
            sql_highlight_current_line: flag("sql_highlight_current_line", defaults.sql_highlight_current_line),
            sql_qualify_schema: flag("sql_qualify_schema", defaults.sql_qualify_schema),
            sql_auto_insert_single_proposal: flag("sql_auto_insert_single_proposal", defaults.sql_auto_insert_single_proposal),
            sql_scripts_confirm_delete: flag("sql_scripts_confirm_delete", defaults.sql_scripts_confirm_delete),
            sql_terminal_show_output: flag("sql_terminal_show_output", defaults.sql_terminal_show_output),
        })
    }
}

#[derive(Debug, Clone)]
struct PreferenceSnapshot {
    editor_font_size: usize,
    grid_font_size: usize,
    default_auto_commit: bool,
    confirm_prod_sql: bool,
    confirm_prod_data: bool,
    disable_edit_if_key_missing: bool,
    use_all_columns_as_key: bool,
    confirm_before_save: bool,
    refresh_after_update: bool,
    automatic_row_count: bool,
    show_errors_in_dialog: bool,
    csv_delimiter_comma: bool,
    cancel_timeout_secs: usize,
    locale: ferrumdb_core::UiLocale,
    max_rows_use_sql: bool,
    auto_fetch_next_segment: bool,
    reread_on_scrolling: bool,
    ordering_strategy_server: bool,
    force_subselect_for_filters: bool,
    insert_new_rows_after_current: bool,
    mark_cell_value_occurrences: bool,
    edit_undo_level: usize,
    ordering_policy_default_asc: bool,
    ignore_column_label: bool,
    use_fetch_size: bool,
    keep_statement_open: bool,
    use_navigator_filters: bool,
    use_datetime_editor: bool,
    image_browser_renderer: bool,
    preferred_ip_stack: String,
    ssl_debug_logging: bool,
    network_profiles: Vec<NetworkProfile>,
    confirm_close_dirty_tab: bool,
    history_retention: usize,
    default_isolation: String,
    connect_timeout_secs: usize,
    auto_reconnect: bool,
    script_stop_on_error: bool,
    nav_show_table_sizes: bool,
    nav_sort_alphabetical: bool,
    nav_auto_expand_schema: bool,
    sql_autocomplete: bool,
    sql_uppercase_keywords: bool,
    confirm_destructive_ddl: bool,
    diag_log_level: String,
    tb_show_save_cancel: bool,
    tb_show_row_ops: bool,
    tb_show_pagination: bool,
    tb_show_export: bool,
    tb_show_limit: bool,
    grid_show_row_numbers: bool,
    grid_show_null_badge: bool,
    grid_zebra_stripes: bool,
    grid_auto_resize_cols: bool,
    text_max_col_width: usize,
    text_show_null_as_empty: bool,
    binary_format: String,
    binary_max_preview_bytes: usize,
    format_null_label: String,
    sql_auto_save_on_close: bool,
    sql_replace_active_result_tab: bool,
    sql_open_output_on_msg: bool,
    sql_max_result_tabs: usize,
    transfer_batch_size: usize,
    transfer_use_transaction: bool,
    preferred_ip_addr: String,
    ui_high_contrast: bool,
    ui_font_size: usize,
    notify_task_completion: bool,
    ws_auto_save: bool,
    ws_reopen_tabs: bool,
    client_app_name: String,
    client_send_os_user: bool,
    default_conn_type: String,
    prod_block_ddl_default: bool,
    ssh_keepalive_secs: usize,
    meta_cache_enabled: bool,
    qm_log_selects: bool,
    qm_log_transactions: bool,
    erd_show_types: bool,
    erd_show_grid: bool,
    erd_orthogonal_lines: bool,
    tb_apply_changes: bool,
    tb_reject_changes: bool,
    tb_undo: bool,
    tb_redo: bool,
    tb_edit_cell: bool,
    tb_add_row: bool,
    tb_dup_row: bool,
    tb_del_row: bool,
    tb_first_row: bool,
    tb_prev_row: bool,
    tb_next_row: bool,
    tb_last_row: bool,
    tb_fetch_next_page: bool,
    tb_fetch_all: bool,
    tb_goto_row: bool,
    tb_goto_col: bool,
    tb_zoom_out: bool,
    tb_zoom_in: bool,
    tb_sql_show_output: bool,
    tb_sql_show_log: bool,
    tb_sql_show_vars: bool,
    tb_sql_show_structure: bool,
    dict_resolve_fk_labels: bool,
    sql_auto_close_brackets: bool,
    sql_highlight_current_line: bool,
    sql_qualify_schema: bool,
    sql_auto_insert_single_proposal: bool,
    sql_scripts_confirm_delete: bool,
    sql_terminal_show_output: bool,
}

/// Global Workbench preferences modal state (`Editar -> Preferências...`) and Grid settings state.
pub struct PreferencesState {
    pub open: bool,
    pub section: PreferencesSection,
    pub grid_modal_open: bool,
    pub grid_tab: GridConfigTab,
    pub save_error: Option<String>,
    pub search_input: Entity<InputState>,
    pub max_rows_input: Entity<InputState>,
    pub editor_font_size: usize,
    pub grid_font_size: usize,
    pub default_auto_commit: bool,
    pub confirm_prod_sql: bool,
    pub confirm_prod_data: bool,
    pub disable_edit_if_key_missing: bool,
    pub use_all_columns_as_key: bool,
    pub confirm_before_save: bool,
    pub refresh_after_update: bool,
    pub automatic_row_count: bool,
    pub show_errors_in_dialog: bool,
    pub csv_delimiter_comma: bool,
    pub cancel_timeout_secs: usize,
    pub locale: ferrumdb_core::UiLocale,
    pub max_rows_use_sql: bool,
    pub auto_fetch_next_segment: bool,
    pub reread_on_scrolling: bool,
    pub ordering_strategy_server: bool,
    pub force_subselect_for_filters: bool,
    pub insert_new_rows_after_current: bool,
    pub mark_cell_value_occurrences: bool,
    pub edit_undo_level: usize,
    pub ordering_policy_default_asc: bool,
    pub ignore_column_label: bool,
    pub use_fetch_size: bool,
    pub keep_statement_open: bool,
    pub use_navigator_filters: bool,
    pub use_datetime_editor: bool,
    pub image_browser_renderer: bool,
    pub preferred_ip_stack: String,
    pub ssl_debug_logging: bool,
    pub network_profiles: Vec<NetworkProfile>,
    pub np_editing_idx: Option<usize>,
    pub np_name_input: Entity<InputState>,
    pub np_ssl_mode: String,
    pub np_ssl_ca_input: Entity<InputState>,
    pub np_ssl_cert_input: Entity<InputState>,
    pub np_ssl_key_input: Entity<InputState>,
    pub np_ssh_enabled: bool,
    pub np_ssh_host_input: Entity<InputState>,
    pub np_ssh_port_input: Entity<InputState>,
    pub np_ssh_user_input: Entity<InputState>,
    pub np_ssh_key_input: Entity<InputState>,
    pub np_ssh_local_port_input: Entity<InputState>,
    pub confirm_close_dirty_tab: bool,
    pub history_retention: usize,
    pub default_isolation: String,
    pub connect_timeout_secs: usize,
    pub auto_reconnect: bool,
    pub script_stop_on_error: bool,
    pub nav_show_table_sizes: bool,
    pub nav_sort_alphabetical: bool,
    pub nav_auto_expand_schema: bool,
    pub sql_autocomplete: bool,
    pub sql_uppercase_keywords: bool,
    pub confirm_destructive_ddl: bool,
    pub diag_log_level: String,
    pub tb_show_save_cancel: bool,
    pub tb_show_row_ops: bool,
    pub tb_show_pagination: bool,
    pub tb_show_export: bool,
    pub tb_show_limit: bool,
    pub grid_show_row_numbers: bool,
    pub grid_show_null_badge: bool,
    pub grid_zebra_stripes: bool,
    pub grid_auto_resize_cols: bool,
    pub text_max_col_width: usize,
    pub text_show_null_as_empty: bool,
    pub binary_format: String,
    pub binary_max_preview_bytes: usize,
    pub format_null_label: String,
    pub sql_auto_save_on_close: bool,
    pub sql_replace_active_result_tab: bool,
    pub sql_open_output_on_msg: bool,
    pub sql_max_result_tabs: usize,
    pub transfer_batch_size: usize,
    pub transfer_use_transaction: bool,
    pub preferred_ip_addr: String,
    pub ui_high_contrast: bool,
    pub ui_font_size: usize,
    pub notify_task_completion: bool,
    pub ws_auto_save: bool,
    pub ws_reopen_tabs: bool,
    pub client_app_name: String,
    pub client_send_os_user: bool,
    pub default_conn_type: String,
    pub prod_block_ddl_default: bool,
    pub ssh_keepalive_secs: usize,
    pub meta_cache_enabled: bool,
    pub qm_log_selects: bool,
    pub qm_log_transactions: bool,
    pub erd_show_types: bool,
    pub erd_show_grid: bool,
    pub erd_orthogonal_lines: bool,
    pub tb_apply_changes: bool,
    pub tb_reject_changes: bool,
    pub tb_undo: bool,
    pub tb_redo: bool,
    pub tb_edit_cell: bool,
    pub tb_add_row: bool,
    pub tb_dup_row: bool,
    pub tb_del_row: bool,
    pub tb_first_row: bool,
    pub tb_prev_row: bool,
    pub tb_next_row: bool,
    pub tb_last_row: bool,
    pub tb_fetch_next_page: bool,
    pub tb_fetch_all: bool,
    pub tb_goto_row: bool,
    pub tb_goto_col: bool,
    pub tb_zoom_out: bool,
    pub tb_zoom_in: bool,
    pub tb_sql_show_output: bool,
    pub tb_sql_show_log: bool,
    pub tb_sql_show_vars: bool,
    pub tb_sql_show_structure: bool,
    pub dict_resolve_fk_labels: bool,
    pub sql_auto_close_brackets: bool,
    pub sql_highlight_current_line: bool,
    pub sql_qualify_schema: bool,
    pub sql_auto_insert_single_proposal: bool,
    pub sql_scripts_confirm_delete: bool,
    pub sql_terminal_show_output: bool,
    pub shortcut_inputs: Vec<(String, &'static str, Entity<InputState>)>,
    snapshot: Option<PreferenceSnapshot>,
}

impl PreferencesState {
    pub fn new(max_rows: usize, window: &mut Window, cx: &mut Context<FerrumDbApp>) -> Self {
        let defaults = PreferenceValues::defaults(max_rows);
        let raw_prefs = std::fs::read_to_string(
            ferrumdb_core::default_config_dir().join("preferences.json"),
        )
        .ok();
        let values = raw_prefs
            .as_deref()
            .and_then(|raw| PreferenceValues::from_json(raw, defaults.clone()))
            .unwrap_or(defaults);
        let saved_shortcuts: serde_json::Value = raw_prefs
            .as_deref()
            .and_then(|raw| serde_json::from_str(raw).ok())
            .and_then(|v: serde_json::Value| v.get("shortcuts").cloned())
            .unwrap_or(serde_json::Value::Null);
        let init_loc = values.locale;
        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder(ferrumdb_core::t(init_loc, "pref.search_ph")));
        let max_rows_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx).placeholder("100");
            st.set_value(values.max_rows.to_string(), window, cx);
            st
        });
        let shortcut_defs = [
            ("execute_sql", "Executar instrução SQL", "Ctrl+Enter"),
            ("execute_script", "Executar script completo", "Alt+X"),
            ("format_sql", "Formatar SQL", "Ctrl+Shift+F"),
            ("quick_search", "Busca rápida de objetos", "Ctrl+K"),
            ("history", "Histórico / Query Manager", "Ctrl+H"),
            ("snippets", "Snippets / Bookmarks", "Ctrl+B"),
        ];
        let shortcut_inputs = shortcut_defs
            .into_iter()
            .map(|(key, label, def_val)| {
                let val = saved_shortcuts
                    .get(key)
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or(def_val)
                    .to_string();
                let inp = cx.new(|cx| {
                    let mut st = InputState::new(window, cx).placeholder(def_val);
                    st.set_value(val, window, cx);
                    st
                });
                (key.to_string(), label, inp)
            })
            .collect();
        Self {
            open: false,
            section: PreferencesSection::General,
            grid_modal_open: false,
            grid_tab: GridConfigTab::DataEditor,
            save_error: None,
            search_input,
            max_rows_input,
            editor_font_size: values.editor_font_size,
            grid_font_size: values.grid_font_size,
            default_auto_commit: values.default_auto_commit,
            confirm_prod_sql: values.confirm_prod_sql,
            confirm_prod_data: values.confirm_prod_data,
            disable_edit_if_key_missing: values.disable_edit_if_key_missing,
            use_all_columns_as_key: values.use_all_columns_as_key,
            confirm_before_save: values.confirm_before_save,
            refresh_after_update: values.refresh_after_update,
            automatic_row_count: values.automatic_row_count,
            show_errors_in_dialog: values.show_errors_in_dialog,
            csv_delimiter_comma: values.csv_delimiter_comma,
            cancel_timeout_secs: values.cancel_timeout_secs,
            locale: values.locale,
            max_rows_use_sql: values.max_rows_use_sql,
            auto_fetch_next_segment: values.auto_fetch_next_segment,
            reread_on_scrolling: values.reread_on_scrolling,
            ordering_strategy_server: values.ordering_strategy_server,
            force_subselect_for_filters: values.force_subselect_for_filters,
            insert_new_rows_after_current: values.insert_new_rows_after_current,
            mark_cell_value_occurrences: values.mark_cell_value_occurrences,
            edit_undo_level: values.edit_undo_level,
            ordering_policy_default_asc: values.ordering_policy_default_asc,
            ignore_column_label: values.ignore_column_label,
            use_fetch_size: values.use_fetch_size,
            keep_statement_open: values.keep_statement_open,
            use_navigator_filters: values.use_navigator_filters,
            use_datetime_editor: values.use_datetime_editor,
            image_browser_renderer: values.image_browser_renderer,
            preferred_ip_stack: values.preferred_ip_stack,
            ssl_debug_logging: values.ssl_debug_logging,
            network_profiles: values.network_profiles,
            np_editing_idx: None,
            np_name_input: cx.new(|cx| InputState::new(window, cx).placeholder(ferrumdb_core::t(init_loc, "pref.np.name_ph"))),
            np_ssl_mode: "Prefer".to_string(),
            np_ssl_ca_input: cx.new(|cx| InputState::new(window, cx).placeholder(ferrumdb_core::t(init_loc, "pref.np.ca_ph"))),
            np_ssl_cert_input: cx.new(|cx| InputState::new(window, cx).placeholder(ferrumdb_core::t(init_loc, "pref.np.cert_ph"))),
            np_ssl_key_input: cx.new(|cx| InputState::new(window, cx).placeholder(ferrumdb_core::t(init_loc, "pref.np.key_ph"))),
            np_ssh_enabled: false,
            np_ssh_host_input: cx.new(|cx| InputState::new(window, cx).placeholder(ferrumdb_core::t(init_loc, "pref.np.ssh_host_ph"))),
            np_ssh_port_input: cx.new(|cx| InputState::new(window, cx).placeholder("22")),
            np_ssh_user_input: cx.new(|cx| InputState::new(window, cx).placeholder(ferrumdb_core::t(init_loc, "pref.np.ssh_user_ph"))),
            np_ssh_key_input: cx.new(|cx| InputState::new(window, cx).placeholder(ferrumdb_core::t(init_loc, "pref.np.ssh_key_ph"))),
            np_ssh_local_port_input: cx.new(|cx| InputState::new(window, cx).placeholder(ferrumdb_core::t(init_loc, "pref.np.ssh_local_port_ph"))),
            confirm_close_dirty_tab: values.confirm_close_dirty_tab,
            history_retention: values.history_retention,
            default_isolation: values.default_isolation,
            connect_timeout_secs: values.connect_timeout_secs,
            auto_reconnect: values.auto_reconnect,
            script_stop_on_error: values.script_stop_on_error,
            nav_show_table_sizes: values.nav_show_table_sizes,
            nav_sort_alphabetical: values.nav_sort_alphabetical,
            nav_auto_expand_schema: values.nav_auto_expand_schema,
            sql_autocomplete: values.sql_autocomplete,
            sql_uppercase_keywords: values.sql_uppercase_keywords,
            confirm_destructive_ddl: values.confirm_destructive_ddl,
            diag_log_level: values.diag_log_level,
            tb_show_save_cancel: values.tb_show_save_cancel,
            tb_show_row_ops: values.tb_show_row_ops,
            tb_show_pagination: values.tb_show_pagination,
            tb_show_export: values.tb_show_export,
            tb_show_limit: values.tb_show_limit,
            grid_show_row_numbers: values.grid_show_row_numbers,
            grid_show_null_badge: values.grid_show_null_badge,
            grid_zebra_stripes: values.grid_zebra_stripes,
            grid_auto_resize_cols: values.grid_auto_resize_cols,
            text_max_col_width: values.text_max_col_width,
            text_show_null_as_empty: values.text_show_null_as_empty,
            binary_format: values.binary_format,
            binary_max_preview_bytes: values.binary_max_preview_bytes,
            format_null_label: values.format_null_label,
            sql_auto_save_on_close: values.sql_auto_save_on_close,
            sql_replace_active_result_tab: values.sql_replace_active_result_tab,
            sql_open_output_on_msg: values.sql_open_output_on_msg,
            sql_max_result_tabs: values.sql_max_result_tabs,
            transfer_batch_size: values.transfer_batch_size,
            transfer_use_transaction: values.transfer_use_transaction,
            preferred_ip_addr: values.preferred_ip_addr,
            ui_high_contrast: values.ui_high_contrast,
            ui_font_size: values.ui_font_size,
            notify_task_completion: values.notify_task_completion,
            ws_auto_save: values.ws_auto_save,
            ws_reopen_tabs: values.ws_reopen_tabs,
            client_app_name: values.client_app_name,
            client_send_os_user: values.client_send_os_user,
            default_conn_type: values.default_conn_type,
            prod_block_ddl_default: values.prod_block_ddl_default,
            ssh_keepalive_secs: values.ssh_keepalive_secs,
            meta_cache_enabled: values.meta_cache_enabled,
            qm_log_selects: values.qm_log_selects,
            qm_log_transactions: values.qm_log_transactions,
            erd_show_types: values.erd_show_types,
            erd_show_grid: values.erd_show_grid,
            erd_orthogonal_lines: values.erd_orthogonal_lines,
            tb_apply_changes: values.tb_apply_changes,
            tb_reject_changes: values.tb_reject_changes,
            tb_undo: values.tb_undo,
            tb_redo: values.tb_redo,
            tb_edit_cell: values.tb_edit_cell,
            tb_add_row: values.tb_add_row,
            tb_dup_row: values.tb_dup_row,
            tb_del_row: values.tb_del_row,
            tb_first_row: values.tb_first_row,
            tb_prev_row: values.tb_prev_row,
            tb_next_row: values.tb_next_row,
            tb_last_row: values.tb_last_row,
            tb_fetch_next_page: values.tb_fetch_next_page,
            tb_fetch_all: values.tb_fetch_all,
            tb_goto_row: values.tb_goto_row,
            tb_goto_col: values.tb_goto_col,
            tb_zoom_out: values.tb_zoom_out,
            tb_zoom_in: values.tb_zoom_in,
            tb_sql_show_output: values.tb_sql_show_output,
            tb_sql_show_log: values.tb_sql_show_log,
            tb_sql_show_vars: values.tb_sql_show_vars,
            tb_sql_show_structure: values.tb_sql_show_structure,
            dict_resolve_fk_labels: values.dict_resolve_fk_labels,
            sql_auto_close_brackets: values.sql_auto_close_brackets,
            sql_highlight_current_line: values.sql_highlight_current_line,
            sql_qualify_schema: values.sql_qualify_schema,
            sql_auto_insert_single_proposal: values.sql_auto_insert_single_proposal,
            sql_scripts_confirm_delete: values.sql_scripts_confirm_delete,
            sql_terminal_show_output: values.sql_terminal_show_output,
            shortcut_inputs,
            snapshot: None,
        }
    }

    pub fn loaded_max_rows(&self, cx: &App) -> usize {
        self.max_rows_input.read(cx).value().parse().unwrap_or(100)
    }

    pub fn begin_edit(&mut self) {
        self.section = PreferencesSection::General;
        self.save_error = None;
        self.snapshot = Some(PreferenceSnapshot {
            editor_font_size: self.editor_font_size,
            grid_font_size: self.grid_font_size,
            default_auto_commit: self.default_auto_commit,
            confirm_prod_sql: self.confirm_prod_sql,
            confirm_prod_data: self.confirm_prod_data,
            disable_edit_if_key_missing: self.disable_edit_if_key_missing,
            use_all_columns_as_key: self.use_all_columns_as_key,
            confirm_before_save: self.confirm_before_save,
            refresh_after_update: self.refresh_after_update,
            automatic_row_count: self.automatic_row_count,
            show_errors_in_dialog: self.show_errors_in_dialog,
            csv_delimiter_comma: self.csv_delimiter_comma,
            cancel_timeout_secs: self.cancel_timeout_secs,
            locale: self.locale,
            max_rows_use_sql: self.max_rows_use_sql,
            auto_fetch_next_segment: self.auto_fetch_next_segment,
            reread_on_scrolling: self.reread_on_scrolling,
            ordering_strategy_server: self.ordering_strategy_server,
            force_subselect_for_filters: self.force_subselect_for_filters,
            insert_new_rows_after_current: self.insert_new_rows_after_current,
            mark_cell_value_occurrences: self.mark_cell_value_occurrences,
            edit_undo_level: self.edit_undo_level,
            ordering_policy_default_asc: self.ordering_policy_default_asc,
            ignore_column_label: self.ignore_column_label,
            use_fetch_size: self.use_fetch_size,
            keep_statement_open: self.keep_statement_open,
            use_navigator_filters: self.use_navigator_filters,
            use_datetime_editor: self.use_datetime_editor,
            image_browser_renderer: self.image_browser_renderer,
            preferred_ip_stack: self.preferred_ip_stack.clone(),
            ssl_debug_logging: self.ssl_debug_logging,
            network_profiles: self.network_profiles.clone(),
            confirm_close_dirty_tab: self.confirm_close_dirty_tab,
            history_retention: self.history_retention,
            default_isolation: self.default_isolation.clone(),
            connect_timeout_secs: self.connect_timeout_secs,
            auto_reconnect: self.auto_reconnect,
            script_stop_on_error: self.script_stop_on_error,
            nav_show_table_sizes: self.nav_show_table_sizes,
            nav_sort_alphabetical: self.nav_sort_alphabetical,
            nav_auto_expand_schema: self.nav_auto_expand_schema,
            sql_autocomplete: self.sql_autocomplete,
            sql_uppercase_keywords: self.sql_uppercase_keywords,
            confirm_destructive_ddl: self.confirm_destructive_ddl,
            diag_log_level: self.diag_log_level.clone(),
            tb_show_save_cancel: self.tb_show_save_cancel,
            tb_show_row_ops: self.tb_show_row_ops,
            tb_show_pagination: self.tb_show_pagination,
            tb_show_export: self.tb_show_export,
            tb_show_limit: self.tb_show_limit,
            grid_show_row_numbers: self.grid_show_row_numbers,
            grid_show_null_badge: self.grid_show_null_badge,
            grid_zebra_stripes: self.grid_zebra_stripes,
            grid_auto_resize_cols: self.grid_auto_resize_cols,
            text_max_col_width: self.text_max_col_width,
            text_show_null_as_empty: self.text_show_null_as_empty,
            binary_format: self.binary_format.clone(),
            binary_max_preview_bytes: self.binary_max_preview_bytes,
            format_null_label: self.format_null_label.clone(),
            sql_auto_save_on_close: self.sql_auto_save_on_close,
            sql_replace_active_result_tab: self.sql_replace_active_result_tab,
            sql_open_output_on_msg: self.sql_open_output_on_msg,
            sql_max_result_tabs: self.sql_max_result_tabs,
            transfer_batch_size: self.transfer_batch_size,
            transfer_use_transaction: self.transfer_use_transaction,
            preferred_ip_addr: self.preferred_ip_addr.clone(),
            ui_high_contrast: self.ui_high_contrast,
            ui_font_size: self.ui_font_size,
            notify_task_completion: self.notify_task_completion,
            ws_auto_save: self.ws_auto_save,
            ws_reopen_tabs: self.ws_reopen_tabs,
            client_app_name: self.client_app_name.clone(),
            client_send_os_user: self.client_send_os_user,
            default_conn_type: self.default_conn_type.clone(),
            prod_block_ddl_default: self.prod_block_ddl_default,
            ssh_keepalive_secs: self.ssh_keepalive_secs,
            meta_cache_enabled: self.meta_cache_enabled,
            qm_log_selects: self.qm_log_selects,
            qm_log_transactions: self.qm_log_transactions,
            erd_show_types: self.erd_show_types,
            erd_show_grid: self.erd_show_grid,
            erd_orthogonal_lines: self.erd_orthogonal_lines,
            tb_apply_changes: self.tb_apply_changes,
            tb_reject_changes: self.tb_reject_changes,
            tb_undo: self.tb_undo,
            tb_redo: self.tb_redo,
            tb_edit_cell: self.tb_edit_cell,
            tb_add_row: self.tb_add_row,
            tb_dup_row: self.tb_dup_row,
            tb_del_row: self.tb_del_row,
            tb_first_row: self.tb_first_row,
            tb_prev_row: self.tb_prev_row,
            tb_next_row: self.tb_next_row,
            tb_last_row: self.tb_last_row,
            tb_fetch_next_page: self.tb_fetch_next_page,
            tb_fetch_all: self.tb_fetch_all,
            tb_goto_row: self.tb_goto_row,
            tb_goto_col: self.tb_goto_col,
            tb_zoom_out: self.tb_zoom_out,
            tb_zoom_in: self.tb_zoom_in,
            tb_sql_show_output: self.tb_sql_show_output,
            tb_sql_show_log: self.tb_sql_show_log,
            tb_sql_show_vars: self.tb_sql_show_vars,
            tb_sql_show_structure: self.tb_sql_show_structure,
            dict_resolve_fk_labels: self.dict_resolve_fk_labels,
            sql_auto_close_brackets: self.sql_auto_close_brackets,
            sql_highlight_current_line: self.sql_highlight_current_line,
            sql_qualify_schema: self.sql_qualify_schema,
            sql_auto_insert_single_proposal: self.sql_auto_insert_single_proposal,
            sql_scripts_confirm_delete: self.sql_scripts_confirm_delete,
            sql_terminal_show_output: self.sql_terminal_show_output,
        });
        self.open = true;
    }

    pub fn begin_grid_edit(&mut self) {
        self.begin_edit();
        self.open = false;
        self.grid_tab = GridConfigTab::DataEditor;
        self.grid_modal_open = true;
    }

    pub fn cancel_grid_edit(&mut self) {
        self.cancel_edit();
        self.grid_modal_open = false;
    }

    pub fn cancel_edit(&mut self) {
        self.save_error = None;
        if let Some(saved) = self.snapshot.take() {
            self.editor_font_size = saved.editor_font_size;
            self.grid_font_size = saved.grid_font_size;
            self.default_auto_commit = saved.default_auto_commit;
            self.confirm_prod_sql = saved.confirm_prod_sql;
            self.confirm_prod_data = saved.confirm_prod_data;
            self.disable_edit_if_key_missing = saved.disable_edit_if_key_missing;
            self.use_all_columns_as_key = saved.use_all_columns_as_key;
            self.confirm_before_save = saved.confirm_before_save;
            self.refresh_after_update = saved.refresh_after_update;
            self.automatic_row_count = saved.automatic_row_count;
            self.show_errors_in_dialog = saved.show_errors_in_dialog;
            self.csv_delimiter_comma = saved.csv_delimiter_comma;
            self.cancel_timeout_secs = saved.cancel_timeout_secs;
            self.locale = saved.locale;
            self.max_rows_use_sql = saved.max_rows_use_sql;
            self.auto_fetch_next_segment = saved.auto_fetch_next_segment;
            self.reread_on_scrolling = saved.reread_on_scrolling;
            self.ordering_strategy_server = saved.ordering_strategy_server;
            self.force_subselect_for_filters = saved.force_subselect_for_filters;
            self.insert_new_rows_after_current = saved.insert_new_rows_after_current;
            self.mark_cell_value_occurrences = saved.mark_cell_value_occurrences;
            self.edit_undo_level = saved.edit_undo_level;
            self.ordering_policy_default_asc = saved.ordering_policy_default_asc;
            self.ignore_column_label = saved.ignore_column_label;
            self.use_fetch_size = saved.use_fetch_size;
            self.keep_statement_open = saved.keep_statement_open;
            self.use_navigator_filters = saved.use_navigator_filters;
            self.use_datetime_editor = saved.use_datetime_editor;
            self.image_browser_renderer = saved.image_browser_renderer;
            self.preferred_ip_stack = saved.preferred_ip_stack;
            self.ssl_debug_logging = saved.ssl_debug_logging;
            self.network_profiles = saved.network_profiles;
            self.confirm_close_dirty_tab = saved.confirm_close_dirty_tab;
            self.history_retention = saved.history_retention;
            self.default_isolation = saved.default_isolation;
            self.connect_timeout_secs = saved.connect_timeout_secs;
            self.auto_reconnect = saved.auto_reconnect;
            self.script_stop_on_error = saved.script_stop_on_error;
            self.nav_show_table_sizes = saved.nav_show_table_sizes;
            self.nav_sort_alphabetical = saved.nav_sort_alphabetical;
            self.nav_auto_expand_schema = saved.nav_auto_expand_schema;
            self.sql_autocomplete = saved.sql_autocomplete;
            self.sql_uppercase_keywords = saved.sql_uppercase_keywords;
            self.confirm_destructive_ddl = saved.confirm_destructive_ddl;
            self.diag_log_level = saved.diag_log_level;
            self.tb_show_save_cancel = saved.tb_show_save_cancel;
            self.tb_show_row_ops = saved.tb_show_row_ops;
            self.tb_show_pagination = saved.tb_show_pagination;
            self.tb_show_export = saved.tb_show_export;
            self.tb_show_limit = saved.tb_show_limit;
            self.grid_show_row_numbers = saved.grid_show_row_numbers;
            self.grid_show_null_badge = saved.grid_show_null_badge;
            self.grid_zebra_stripes = saved.grid_zebra_stripes;
            self.grid_auto_resize_cols = saved.grid_auto_resize_cols;
            self.text_max_col_width = saved.text_max_col_width;
            self.text_show_null_as_empty = saved.text_show_null_as_empty;
            self.binary_format = saved.binary_format;
            self.binary_max_preview_bytes = saved.binary_max_preview_bytes;
            self.format_null_label = saved.format_null_label;
            self.sql_auto_save_on_close = saved.sql_auto_save_on_close;
            self.sql_replace_active_result_tab = saved.sql_replace_active_result_tab;
            self.sql_open_output_on_msg = saved.sql_open_output_on_msg;
            self.sql_max_result_tabs = saved.sql_max_result_tabs;
            self.transfer_batch_size = saved.transfer_batch_size;
            self.transfer_use_transaction = saved.transfer_use_transaction;
            self.preferred_ip_addr = saved.preferred_ip_addr;
            self.ui_high_contrast = saved.ui_high_contrast;
            self.ui_font_size = saved.ui_font_size;
            self.notify_task_completion = saved.notify_task_completion;
            self.ws_auto_save = saved.ws_auto_save;
            self.ws_reopen_tabs = saved.ws_reopen_tabs;
            self.client_app_name = saved.client_app_name;
            self.client_send_os_user = saved.client_send_os_user;
            self.default_conn_type = saved.default_conn_type;
            self.prod_block_ddl_default = saved.prod_block_ddl_default;
            self.ssh_keepalive_secs = saved.ssh_keepalive_secs;
            self.meta_cache_enabled = saved.meta_cache_enabled;
            self.qm_log_selects = saved.qm_log_selects;
            self.qm_log_transactions = saved.qm_log_transactions;
            self.erd_show_types = saved.erd_show_types;
            self.erd_show_grid = saved.erd_show_grid;
            self.erd_orthogonal_lines = saved.erd_orthogonal_lines;
            self.tb_apply_changes = saved.tb_apply_changes;
            self.tb_reject_changes = saved.tb_reject_changes;
            self.tb_undo = saved.tb_undo;
            self.tb_redo = saved.tb_redo;
            self.tb_edit_cell = saved.tb_edit_cell;
            self.tb_add_row = saved.tb_add_row;
            self.tb_dup_row = saved.tb_dup_row;
            self.tb_del_row = saved.tb_del_row;
            self.tb_first_row = saved.tb_first_row;
            self.tb_prev_row = saved.tb_prev_row;
            self.tb_next_row = saved.tb_next_row;
            self.tb_last_row = saved.tb_last_row;
            self.tb_fetch_next_page = saved.tb_fetch_next_page;
            self.tb_fetch_all = saved.tb_fetch_all;
            self.tb_goto_row = saved.tb_goto_row;
            self.tb_goto_col = saved.tb_goto_col;
            self.tb_zoom_out = saved.tb_zoom_out;
            self.tb_zoom_in = saved.tb_zoom_in;
            self.tb_sql_show_output = saved.tb_sql_show_output;
            self.tb_sql_show_log = saved.tb_sql_show_log;
            self.tb_sql_show_vars = saved.tb_sql_show_vars;
            self.tb_sql_show_structure = saved.tb_sql_show_structure;
            self.dict_resolve_fk_labels = saved.dict_resolve_fk_labels;
            self.sql_auto_close_brackets = saved.sql_auto_close_brackets;
            self.sql_highlight_current_line = saved.sql_highlight_current_line;
            self.sql_qualify_schema = saved.sql_qualify_schema;
            self.sql_auto_insert_single_proposal = saved.sql_auto_insert_single_proposal;
            self.sql_scripts_confirm_delete = saved.sql_scripts_confirm_delete;
            self.sql_terminal_show_output = saved.sql_terminal_show_output;
        }
        self.open = false;
    }

    pub fn shortcut_spec(&self, action_key: &str, cx: &App) -> Option<String> {
        self.shortcut_inputs
            .iter()
            .find(|(k, _, _)| k == action_key)
            .map(|(_, _, inp)| inp.read(cx).value().trim().to_string())
            .filter(|s| !s.is_empty())
    }

    pub fn grid_toolbar_visibility(&self) -> GridToolbarVisibility {
        GridToolbarVisibility {
            apply_changes: self.tb_apply_changes,
            reject_changes: self.tb_reject_changes,
            undo: self.tb_undo,
            redo: self.tb_redo,
            edit_cell: self.tb_edit_cell,
            add_row: self.tb_add_row,
            dup_row: self.tb_dup_row,
            del_row: self.tb_del_row,
            first_row: self.tb_first_row,
            prev_row: self.tb_prev_row,
            next_row: self.tb_next_row,
            last_row: self.tb_last_row,
            fetch_next_page: self.tb_fetch_next_page,
            fetch_all: self.tb_fetch_all,
            goto_row: self.tb_goto_row,
            goto_col: self.tb_goto_col,
            zoom_out: self.tb_zoom_out,
            zoom_in: self.tb_zoom_in,
            export_data: self.tb_show_export,
            limit_selector: self.tb_show_limit,
        }
    }

    pub fn finish_edit(&mut self) {
        self.save_error = None;
        self.snapshot = None;
        self.open = false;
        self.grid_modal_open = false;
    }
}

fn pref_toggle_btn(
    id: &'static str,
    active: bool,
    label_on: &'static str,
    label_off: &'static str,
) -> Button {
    let b = Button::new(id)
        .xsmall()
        .label(if active { label_on } else { label_off });
    if active { b.primary() } else { b.outline() }
}

fn pref_check_row(
    id: &'static str,
    checked: bool,
    label: &'static str,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let fg = theme.foreground;
    let border_color = theme.border;
    let primary = theme.primary;
    let primary_fg = theme.primary_foreground;
    let bg = theme.background;
    div()
        .id(id)
        .min_w_0()
        .flex()
        .items_center()
        .gap_2()
        .py_0p5()
        .cursor_pointer()
        .hover(move |s| s.text_color(fg))
        .child(
            div()
                .w(px(14.))
                .h(px(14.))
                .flex_shrink_0()
                .rounded(px(3.))
                .border_1()
                .border_color(if checked { primary } else { border_color })
                .bg(if checked { primary } else { bg })
                .flex()
                .items_center()
                .justify_center()
                .when(checked, |el| {
                    el.child(
                        Icon::new(IconName::Check)
                            .size(px(10.))
                            .text_color(primary_fg),
                    )
                }),
        )
        .child(div().flex_1().min_w_0().text_xs().child(label))
}

fn pref_group_header(title: &'static str, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .text_xs()
        .font_semibold()
        .text_color(theme.foreground)
        .pb_1()
        .border_b_1()
        .border_color(theme.border)
        .child(title)
}

pub fn render_preferences_modal(
    state: &PreferencesState,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let bg = theme.background;
    let sidebar_bg = theme.sidebar;
    let border_color = theme.border;
    let hover_bg = theme.accent;
    let fg = theme.foreground;
    let muted = theme.muted_foreground;
    let primary = theme.primary;
    let section = state.section;

    let search_q = state.search_input.read(cx).value().trim().to_ascii_lowercase();
    let loc = state.locale;
    let categories: &[(&str, &str, PreferencesSection, bool, &str)] = &[
        ("prefs-general", ferrumdb_core::t(loc, "prefs.sec.general"), PreferencesSection::General, false, "geral general idioma language historico ip ssl tls rede avancado"),
        ("prefs-access", ferrumdb_core::t(loc, "pref.sec.accessibility"), PreferencesSection::Accessibility, false, "acessibilidade accessibility contraste fonte teclado"),
        ("prefs-confirm", ferrumdb_core::t(loc, "pref.sec.confirmations"), PreferencesSection::Confirmations, false, "confirmacoes confirmations fechar aba drop truncate producao"),
        ("prefs-errlogs", ferrumdb_core::t(loc, "prefs.sec.error_logs"), PreferencesSection::ErrorLogs, false, "logs erros errors notificacoes debug"),
        ("prefs-workspace", ferrumdb_core::t(loc, "pref.sec.workspace"), PreferencesSection::Workspace, false, "workspace area trabalho auto save abas"),
        ("prefs-safety", ferrumdb_core::t(loc, "prefs.sec.safety"), PreferencesSection::Safety, false, "segurança safety producao confirmar drop truncate"),
        ("prefs-shortcuts", ferrumdb_core::t(loc, "prefs.sec.shortcuts"), PreferencesSection::Shortcuts, false, "atalhos shortcuts teclado ctrl alt"),
        ("prefs-connections", ferrumdb_core::t(loc, "prefs.sec.connections"), PreferencesSection::Connections, true, "conexoes connections transacoes auto-commit isolamento timeout reconexao csv"),
        ("prefs-client-id", ferrumdb_core::t(loc, "pref.sec.client_id"), PreferencesSection::ClientIdentification, true, "cliente client aplicacao usuario os"),
        ("prefs-conn-types", ferrumdb_core::t(loc, "pref.sec.conn_types"), PreferencesSection::ConnectionTypes, true, "tipos conexao connection types desenvolvimento teste producao"),
        ("prefs-drivers", ferrumdb_core::t(loc, "prefs.sec.drivers"), PreferencesSection::Drivers, true, "drivers postgres mysql sqlite capacidades"),
        ("prefs-network", ferrumdb_core::t(loc, "prefs.sec.network"), PreferencesSection::Network, true, "rede network ssl tls ssh proxy ip keepalive"),
        ("prefs-err-timeout", ferrumdb_core::t(loc, "pref.sec.err_timeouts"), PreferencesSection::ErrorsTimeouts, true, "erros errors timeouts conexao cancelamento reconexao"),
        ("prefs-metadata", ferrumdb_core::t(loc, "pref.sec.metadata"), PreferencesSection::Metadata, true, "metadados metadata cache schema"),
        ("prefs-navigator", ferrumdb_core::t(loc, "prefs.sec.navigator"), PreferencesSection::Navigator, true, "navegador navigator arvore tamanho ordenacao schema"),
        ("prefs-editor", ferrumdb_core::t(loc, "prefs.sec.sql_editor"), PreferencesSection::SqlEditor, true, "editor sql fonte autocomplete formatar"),
        ("prefs-erd", ferrumdb_core::t(loc, "pref.sec.erd_editor"), PreferencesSection::ErdEditor, true, "diagrama erd entidades tipos grade linhas"),
        ("prefs-qm", ferrumdb_core::t(loc, "prefs.sec.query_manager"), PreferencesSection::QueryManager, true, "gerenciador consulta query manager historico log diagnostico select"),
        ("prefs-transfer", ferrumdb_core::t(loc, "pref.sec.data_transfer"), PreferencesSection::DataTransfer, true, "transferencia transfer dados batch lote transacao csv"),
    ];
    let matches_filter = |label: &str, target: PreferencesSection, keywords: &str| {
        search_q.is_empty()
            || section == target
            || label.to_ascii_lowercase().contains(&search_q)
            || keywords.contains(&search_q)
    };
    let show_db_group = categories
        .iter()
        .any(|(_, label, target, under_db, kw)| *under_db && matches_filter(label, *target, kw));

    let nav_item = |id: &'static str, label: &'static str, target: PreferencesSection, indented: bool| {
        let active = section == target;
        div()
            .id(id)
            .relative()
            .flex()
            .items_center()
            .gap_1p5()
            .px_2p5()
            .py_1()
            .when(indented, |el| el.pl_5())
            .text_xs()
            .rounded_sm()
            .cursor_pointer()
            .bg(if active { bg } else { sidebar_bg })
            .when(active, |el| {
                el.font_semibold().text_color(fg).border_l_2().border_color(primary)
            })
            .when(!active, |el| el.text_color(muted))
            .hover(move |s| s.bg(hover_bg))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.preferences.section = target;
                cx.notify();
            }))
            .child(label)
    };

    let mut sidebar_items: Vec<AnyElement> = Vec::new();
    for (id, label, target, under_db, kw) in categories {
        if !under_db && matches_filter(label, *target, kw) {
            sidebar_items.push(nav_item(id, label, *target, false).into_any_element());
        }
    }
    if show_db_group {
        sidebar_items.push(
            div()
                .px_2p5()
                .pt_2()
                .pb_0p5()
                .text_xs()
                .font_semibold()
                .text_color(muted)
                .child(ferrumdb_core::t(loc, "pref.sec.database_group"))
                .into_any_element(),
        );
        for (id, label, target, under_db, kw) in categories {
            if *under_db && matches_filter(label, *target, kw) {
                sidebar_items.push(nav_item(id, label, *target, true).into_any_element());
            }
        }
    }

    let section_title = match section {
        PreferencesSection::General => ferrumdb_core::t(loc, "pref.title.general"),
        PreferencesSection::Accessibility => ferrumdb_core::t(loc, "pref.title.accessibility"),
        PreferencesSection::Confirmations => ferrumdb_core::t(loc, "pref.title.confirmations"),
        PreferencesSection::ErrorLogs => ferrumdb_core::t(loc, "pref.title.error_logs"),
        PreferencesSection::Workspace => ferrumdb_core::t(loc, "pref.title.workspace"),
        PreferencesSection::Safety => ferrumdb_core::t(loc, "pref.title.safety"),
        PreferencesSection::Shortcuts => ferrumdb_core::t(loc, "pref.title.shortcuts"),
        PreferencesSection::Connections => ferrumdb_core::t(loc, "pref.title.connections"),
        PreferencesSection::ClientIdentification => ferrumdb_core::t(loc, "pref.title.client_id"),
        PreferencesSection::ConnectionTypes => ferrumdb_core::t(loc, "pref.title.conn_types"),
        PreferencesSection::Drivers => ferrumdb_core::t(loc, "pref.title.drivers"),
        PreferencesSection::Network => ferrumdb_core::t(loc, "pref.title.network"),
        PreferencesSection::ErrorsTimeouts => ferrumdb_core::t(loc, "pref.title.err_timeouts"),
        PreferencesSection::Metadata => ferrumdb_core::t(loc, "pref.title.metadata"),
        PreferencesSection::Navigator => ferrumdb_core::t(loc, "pref.title.navigator"),
        PreferencesSection::SqlEditor => ferrumdb_core::t(loc, "pref.title.sql_editor"),
        PreferencesSection::ErdEditor => ferrumdb_core::t(loc, "pref.title.erd_editor"),
        PreferencesSection::QueryManager => ferrumdb_core::t(loc, "pref.title.query_manager"),
        PreferencesSection::DataTransfer => ferrumdb_core::t(loc, "pref.title.data_transfer"),
    };

    div()
        .id("prefs-modal-backdrop")
        .occlude()
        .absolute()
        .inset_0()
        .bg(rgba(0x00000088))
        .flex()
        .items_center()
        .justify_center()
        .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_preferences_modal(cx);
        }))
        .child(
            div()
                .id("prefs-modal-card")
                .w(px(860.))
                .h(px(620.))
                .bg(bg)
                .border_1()
                .border_color(border_color)
                .rounded_lg()
                .shadow_lg()
                .flex()
                .flex_col()
                .overflow_hidden()
                .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_4()
                        .py_2p5()
                        .border_b_1()
                        .border_color(border_color)
                        .bg(sidebar_bg)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(Icon::new(IconName::Settings).size_4())
                                .child(div().text_sm().font_semibold().child(ferrumdb_core::t(loc, "prefs.title"))),
                        )
                        .child(
                            Button::new("prefs-close")
                                .ghost()
                                .xsmall()
                                .label("×")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_preferences_modal(cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .overflow_hidden()
                        .child(
                            div()
                                .w(px(225.))
                                .h_full()
                                .flex_shrink_0()
                                .bg(sidebar_bg)
                                .border_r_1()
                                .border_color(border_color)
                                .p_2()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(Input::new(&state.search_input).small())
                                .child(
                                    div()
                                        .id("prefs-sidebar-scroll")
                                        .flex_1()
                                        .min_h_0()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .overflow_y_scrollbar()
                                        .children(sidebar_items),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .px_4()
                                        .py_2p5()
                                        .border_b_1()
                                        .border_color(border_color)
                                        .text_sm()
                                        .font_semibold()
                                        .child(section_title),
                                )
                                .child(
                                    div()
                                        .id("prefs-content-scroll")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scrollbar()
                                        .p_4()
                                        .flex()
                                        .flex_col()
                                        .gap_3()
                                        .when(section == PreferencesSection::General, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.ui_workspace"), cx))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .flex_col()
                                                                .child(div().text_xs().child(ferrumdb_core::t(loc, "prefs.language")))
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .text_color(muted)
                                                                        .child(ferrumdb_core::t(loc, "prefs.language_hint")),
                                                                ),
                                                        )
                                                        .child({
                                                            let app_loc = cx.entity().clone();
                                                            let current_locale = state.locale;
                                                            Button::new("pref-ui-locale")
                                                                .outline()
                                                                .xsmall()
                                                                .label(current_locale.label())
                                                                .icon(IconName::ChevronDown)
                                                                .dropdown_menu(move |mut menu, _, _| {
                                                                    for &opt in ferrumdb_core::UiLocale::ALL {
                                                                        let is_cur = current_locale == opt;
                                                                        let app_set = app_loc.clone();
                                                                        menu = menu.item(
                                                                            PopupMenuItem::new(opt.label())
                                                                                .checked(is_cur)
                                                                                .on_click(move |_, _, cx| {
                                                                                    app_set.update(cx, |app, cx| {
                                                                                        app.preferences.locale = opt;
                                                                                        cx.notify();
                                                                                    });
                                                                                }),
                                                                        );
                                                                    }
                                                                    menu
                                                                })
                                                        }),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-confirm-close-tab",
                                                        state.confirm_close_dirty_tab,
                                                        ferrumdb_core::t(loc, "pref.confirm_close_dirty"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.confirm_close_dirty_tab = !this.preferences.confirm_close_dirty_tab;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.history_retention")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .child(
                                                                    Button::new("pref-hist-dec")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("-")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.history_retention =
                                                                                this.preferences.history_retention.saturating_sub(100).max(50);
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(div().w(px(56.)).text_center().text_xs().child(format!("{}", state.history_retention)))
                                                                .child(
                                                                    Button::new("pref-hist-inc")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("+")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.history_retention =
                                                                                (this.preferences.history_retention + 100).min(5000);
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        ),
                                                )
                                                .child(div().pt_2().child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.adv_network"), cx)))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.ip_stack")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .children(["Auto", "IPv4", "IPv6"].into_iter().enumerate().map(|(ix, opt)| {
                                                                    let active = state.preferred_ip_stack == opt;
                                                                    let b = Button::new(("pref-ip-stack", ix)).xsmall().label(opt).on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.preferences.preferred_ip_stack = opt.to_string();
                                                                        cx.notify();
                                                                    }));
                                                                    if active { b.primary() } else { b.outline() }
                                                                })),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.ip_addrs")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .children(["Auto", "IPv4", "IPv6"].into_iter().enumerate().map(|(ix, opt)| {
                                                                    let active = state.preferred_ip_addr == opt;
                                                                    let b = Button::new(("pref-ip-addr", ix)).xsmall().label(opt).on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.preferences.preferred_ip_addr = opt.to_string();
                                                                        cx.notify();
                                                                    }));
                                                                    if active { b.primary() } else { b.outline() }
                                                                })),
                                                        ),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-ssl-debug",
                                                        state.ssl_debug_logging,
                                                        ferrumdb_core::t(loc, "pref.ssl_debug"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.ssl_debug_logging = !this.preferences.ssl_debug_logging;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(section == PreferencesSection::Connections, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.tx_isolation"), cx))
                                                .child(
                                                    pref_check_row(
                                                        "pref-autocommit",
                                                        state.default_auto_commit,
                                                        ferrumdb_core::t(loc, "pref.default_autocommit"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.default_auto_commit = !this.preferences.default_auto_commit;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.default_isolation")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .children(["Read Committed", "Repeatable Read", "Serializable"].into_iter().enumerate().map(|(ix, iso)| {
                                                                    let active = state.default_isolation == iso;
                                                                    let b = Button::new(("pref-iso", ix)).xsmall().label(iso).on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.preferences.default_isolation = iso.to_string();
                                                                        cx.notify();
                                                                    }));
                                                                    if active { b.primary() } else { b.outline() }
                                                                })),
                                                        ),
                                                )
                                                .child(div().pt_2().child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.timeouts_err"), cx)))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.connect_timeout")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .child(
                                                                    Button::new("pref-conn-to-dec")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("-")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.connect_timeout_secs =
                                                                                this.preferences.connect_timeout_secs.saturating_sub(5).max(5);
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(div().w_12().text_center().text_xs().child(format!("{}s", state.connect_timeout_secs)))
                                                                .child(
                                                                    Button::new("pref-conn-to-inc")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("+")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.connect_timeout_secs =
                                                                                (this.preferences.connect_timeout_secs + 5).min(300);
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.cancel_timeout")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .child(
                                                                    Button::new("pref-timeout-dec")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("-")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.cancel_timeout_secs =
                                                                                this.preferences.cancel_timeout_secs.saturating_sub(5).max(5);
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(div().w_12().text_center().text_xs().child(format!("{}s", state.cancel_timeout_secs)))
                                                                .child(
                                                                    Button::new("pref-timeout-inc")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("+")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.cancel_timeout_secs =
                                                                                (this.preferences.cancel_timeout_secs + 5).min(600);
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-auto-reconn",
                                                        state.auto_reconnect,
                                                        ferrumdb_core::t(loc, "pref.auto_reconnect"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.auto_reconnect = !this.preferences.auto_reconnect;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-script-stop",
                                                        state.script_stop_on_error,
                                                        ferrumdb_core::t(loc, "pref.stop_on_error"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.script_stop_on_error = !this.preferences.script_stop_on_error;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.csv_delim_formats")))
                                                        .child(
                                                            pref_toggle_btn("pref-csv-delim", state.csv_delimiter_comma, ferrumdb_core::t(loc, "pref.csv_comma"), ferrumdb_core::t(loc, "pref.csv_semicolon"))
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.preferences.csv_delimiter_comma = !this.preferences.csv_delimiter_comma;
                                                                    cx.notify();
                                                                })),
                                                        ),
                                                )
                                        })
                                        .when(section == PreferencesSection::Network, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.net_defaults"), cx))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.ip_stack")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .children(["Auto", "IPv4", "IPv6"].into_iter().enumerate().map(|(ix, opt)| {
                                                                    let active = state.preferred_ip_stack == opt;
                                                                    let b = Button::new(("pref-net-ip", ix)).xsmall().label(opt).on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.preferences.preferred_ip_stack = opt.to_string();
                                                                        cx.notify();
                                                                    }));
                                                                    if active { b.primary() } else { b.outline() }
                                                                })),
                                                        ),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-net-ssl-dbg",
                                                        state.ssl_debug_logging,
                                                        ferrumdb_core::t(loc, "pref.ssl_debug"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.ssl_debug_logging = !this.preferences.ssl_debug_logging;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.net_profiles"), cx))
                                                .when(state.network_profiles.is_empty(), |c| {
                                                    c.child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(muted)
                                                            .child(ferrumdb_core::t(loc, "pref.np.empty")),
                                                    )
                                                })
                                                .when(!state.network_profiles.is_empty(), |c| {
                                                    c.child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .gap_1p5()
                                                            .children(state.network_profiles.iter().enumerate().map(|(idx, profile)| {
                                                                let summary = profile.summary_label_i18n(loc);
                                                                let editing = state.np_editing_idx == Some(idx);
                                                                div()
                                                                    .id(("pref-net-profile-row", idx))
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_between()
                                                                    .gap_2()
                                                                    .px_2p5()
                                                                    .py_1p5()
                                                                    .rounded_sm()
                                                                    .border_1()
                                                                    .border_color(if editing { primary } else { border_color })
                                                                    .bg(if editing { hover_bg } else { sidebar_bg })
                                                                    .child(
                                                                        div()
                                                                            .flex()
                                                                            .flex_col()
                                                                            .min_w_0()
                                                                            .child(div().text_xs().font_semibold().truncate().child(profile.name.clone()))
                                                                            .child(div().text_xs().text_color(muted).truncate().child(summary)),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .flex()
                                                                            .items_center()
                                                                            .gap_1()
                                                                            .child(
                                                                                Button::new(("pref-np-edit", idx))
                                                                                    .xsmall()
                                                                                    .outline()
                                                                                    .label(ferrumdb_core::t(loc, "pref.np.edit"))
                                                                                    .on_click(cx.listener(move |this, _, window, cx| {
                                                                                        this.load_network_profile_into_prefs_editor(idx, window, cx);
                                                                                    })),
                                                                            )
                                                                            .child(
                                                                                Button::new(("pref-np-del", idx))
                                                                                    .xsmall()
                                                                                    .outline()
                                                                                    .label(ferrumdb_core::t(loc, "common.delete"))
                                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                                        this.delete_network_profile(idx, cx);
                                                                                    })),
                                                                            ),
                                                                    )
                                                            })),
                                                    )
                                                })
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_2()
                                                        .p_2p5()
                                                        .rounded_sm()
                                                        .border_1()
                                                        .border_color(border_color)
                                                        .bg(sidebar_bg)
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_semibold()
                                                                .child(if state.np_editing_idx.is_some() {
                                                                    ferrumdb_core::t(loc, "pref.np.edit_title")
                                                                } else {
                                                                    ferrumdb_core::t(loc, "pref.np.new_title")
                                                                }),
                                                        )
                                                        .child(Input::new(&state.np_name_input).small())
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .justify_between()
                                                                .gap_2()
                                                                .child(div().text_xs().text_color(muted).child(ferrumdb_core::t(loc, "pref.np.ssl_mode")))
                                                                .child(
                                                                    div()
                                                                        .flex()
                                                                        .flex_wrap()
                                                                        .items_center()
                                                                        .gap_1()
                                                                        .children(
                                                                            ["Disable", "Prefer", "Require", "VerifyCa", "VerifyFull"]
                                                                                .into_iter()
                                                                                .enumerate()
                                                                                .map(|(ix, mode)| {
                                                                                    let active = state.np_ssl_mode == mode;
                                                                                    let b = Button::new(("pref-np-ssl", ix)).xsmall().label(mode).on_click(cx.listener(move |this, _, _, cx| {
                                                                                        this.preferences.np_ssl_mode = mode.to_string();
                                                                                        cx.notify();
                                                                                    }));
                                                                                    if active { b.primary() } else { b.outline() }
                                                                                }),
                                                                        ),
                                                                ),
                                                        )
                                                        .child(Input::new(&state.np_ssl_ca_input).small())
                                                        .child(Input::new(&state.np_ssl_cert_input).small())
                                                        .child(Input::new(&state.np_ssl_key_input).small())
                                                        .child(
                                                            pref_check_row(
                                                                "pref-np-ssh-toggle",
                                                                state.np_ssh_enabled,
                                                                ferrumdb_core::t(loc, "pref.np.include_ssh"),
                                                                cx,
                                                            )
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.preferences.np_ssh_enabled = !this.preferences.np_ssh_enabled;
                                                                cx.notify();
                                                            })),
                                                        )
                                                        .when(state.np_ssh_enabled, |box_el| {
                                                            box_el
                                                                .child(Input::new(&state.np_ssh_host_input).small())
                                                                .child(
                                                                    div()
                                                                        .flex()
                                                                        .gap_2()
                                                                        .child(div().flex_1().child(Input::new(&state.np_ssh_port_input).small()))
                                                                        .child(div().flex_1().child(Input::new(&state.np_ssh_local_port_input).small())),
                                                                )
                                                                .child(Input::new(&state.np_ssh_user_input).small())
                                                                .child(Input::new(&state.np_ssh_key_input).small())
                                                        })
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .justify_end()
                                                                .gap_1p5()
                                                                .child(
                                                                    Button::new("pref-np-reset")
                                                                        .xsmall()
                                                                        .outline()
                                                                        .label(ferrumdb_core::t(loc, "pref.np.clear"))
                                                                        .on_click(cx.listener(|this, _, window, cx| {
                                                                            this.reset_network_profile_editor(window, cx);
                                                                        })),
                                                                )
                                                                .child(
                                                                    Button::new("pref-np-save")
                                                                        .xsmall()
                                                                        .primary()
                                                                        .label(if state.np_editing_idx.is_some() {
                                                                            ferrumdb_core::t(loc, "pref.np.update")
                                                                        } else {
                                                                            ferrumdb_core::t(loc, "pref.np.add")
                                                                        })
                                                                        .on_click(cx.listener(|this, _, window, cx| {
                                                                            this.save_network_profile_from_prefs(window, cx);
                                                                        })),
                                                                ),
                                                        ),
                                                )
                                        })
                                        .when(section == PreferencesSection::Navigator, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.nav_tree"), cx))
                                                .child(
                                                    pref_check_row(
                                                        "pref-nav-sizes",
                                                        state.nav_show_table_sizes,
                                                        ferrumdb_core::t(loc, "pref.nav_table_sizes"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.nav_show_table_sizes = !this.preferences.nav_show_table_sizes;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-nav-alpha",
                                                        state.nav_sort_alphabetical,
                                                        ferrumdb_core::t(loc, "pref.nav_sort_alpha"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.nav_sort_alphabetical = !this.preferences.nav_sort_alphabetical;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-nav-expand",
                                                        state.nav_auto_expand_schema,
                                                        ferrumdb_core::t(loc, "pref.nav_auto_expand"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.nav_auto_expand_schema = !this.preferences.nav_auto_expand_schema;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(section == PreferencesSection::SqlEditor, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.appearance_font"), cx))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.editor_font_size")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .child(
                                                                    Button::new("pref-ed-font-minus")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("-")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.editor_font_size =
                                                                                this.preferences.editor_font_size.saturating_sub(1).max(10);
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(div().w_12().text_center().text_xs().child(format!("{} px", state.editor_font_size)))
                                                                .child(
                                                                    Button::new("pref-ed-font-plus")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("+")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.editor_font_size =
                                                                                (this.preferences.editor_font_size + 1).min(22);
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        ),
                                                )
                                                .child(div().pt_2().child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.autocomplete_fmt"), cx)))
                                                .child(
                                                    pref_check_row(
                                                        "pref-sql-ac",
                                                        state.sql_autocomplete,
                                                        ferrumdb_core::t(loc, "pref.enable_autocomplete"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.sql_autocomplete = !this.preferences.sql_autocomplete;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-sql-upper",
                                                        state.sql_uppercase_keywords,
                                                        ferrumdb_core::t(loc, "pref.uppercase_kw"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.sql_uppercase_keywords = !this.preferences.sql_uppercase_keywords;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(section == PreferencesSection::Accessibility, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.accessibility"), cx))
                                                .child(
                                                    pref_check_row(
                                                        "pref-acc-contrast",
                                                        state.ui_high_contrast,
                                                        ferrumdb_core::t(loc, "pref.high_contrast"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.ui_high_contrast = !this.preferences.ui_high_contrast;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.ui_font_size")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .child(
                                                                    Button::new("pref-uifont-dec")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("-")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.ui_font_size =
                                                                                this.preferences.ui_font_size.saturating_sub(1).max(11);
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(div().w(px(50.)).text_center().text_xs().child(format!("{} px", state.ui_font_size)))
                                                                .child(
                                                                    Button::new("pref-uifont-inc")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("+")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.ui_font_size =
                                                                                (this.preferences.ui_font_size + 1).min(18);
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        ),
                                                )
                                        })
                                        .when(section == PreferencesSection::Confirmations, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.confirmations"), cx))
                                                .child(
                                                    pref_check_row(
                                                        "pref-conf-close-tab",
                                                        state.confirm_close_dirty_tab,
                                                        ferrumdb_core::t(loc, "pref.confirm_close_dirty"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.confirm_close_dirty_tab = !this.preferences.confirm_close_dirty_tab;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-conf-ddl",
                                                        state.confirm_destructive_ddl,
                                                        ferrumdb_core::t(loc, "pref.confirm_destructive"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.confirm_destructive_ddl = !this.preferences.confirm_destructive_ddl;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-conf-save-grid",
                                                        state.confirm_before_save,
                                                        ferrumdb_core::t(loc, "pref.confirm_grid_sql"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.confirm_before_save = !this.preferences.confirm_before_save;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(section == PreferencesSection::ErrorLogs, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.err_notif"), cx))
                                                .child(
                                                    pref_check_row(
                                                        "pref-err-notify-task",
                                                        state.notify_task_completion,
                                                        ferrumdb_core::t(loc, "pref.notify_bg_tasks"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.notify_task_completion = !this.preferences.notify_task_completion;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-err-dialog",
                                                        state.show_errors_in_dialog,
                                                        ferrumdb_core::t(loc, "pref.show_err_dialog"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.show_errors_in_dialog = !this.preferences.show_errors_in_dialog;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(section == PreferencesSection::Workspace, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.workspace"), cx))
                                                .child(
                                                    pref_check_row(
                                                        "pref-ws-autosave",
                                                        state.ws_auto_save,
                                                        ferrumdb_core::t(loc, "pref.auto_save_ws"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.ws_auto_save = !this.preferences.ws_auto_save;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-ws-reopen",
                                                        state.ws_reopen_tabs,
                                                        ferrumdb_core::t(loc, "pref.reopen_tabs"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.ws_reopen_tabs = !this.preferences.ws_reopen_tabs;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(section == PreferencesSection::ClientIdentification, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.client_id"), cx))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.app_name")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .children(["FerrumDB", "FerrumDB Studio", ferrumdb_core::t(loc, "pref.custom")].into_iter().enumerate().map(|(ix, name)| {
                                                                    let active = state.client_app_name == name;
                                                                    let b = Button::new(("pref-client-app", ix)).xsmall().label(name).on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.preferences.client_app_name = name.to_string();
                                                                        cx.notify();
                                                                    }));
                                                                    if active { b.primary() } else { b.outline() }
                                                                })),
                                                        ),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-client-os-user",
                                                        state.client_send_os_user,
                                                        ferrumdb_core::t(loc, "pref.send_os_user"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.client_send_os_user = !this.preferences.client_send_os_user;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(section == PreferencesSection::ConnectionTypes, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.conn_types"), cx))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.default_conn_type")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .children([("Desenvolvimento", "pref.conn_type.dev"), ("Teste", "pref.conn_type.test"), ("Produção", "pref.conn_type.prod")].into_iter().enumerate().map(|(ix, (tp, k))| {
                                                                    let active = state.default_conn_type == tp;
                                                                    let b = Button::new(("pref-conn-type", ix)).xsmall().label(ferrumdb_core::t(loc, k)).on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.preferences.default_conn_type = tp.to_string();
                                                                        cx.notify();
                                                                    }));
                                                                    if active { b.primary() } else { b.outline() }
                                                                })),
                                                        ),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-type-prod-ddl",
                                                        state.prod_block_ddl_default,
                                                        ferrumdb_core::t(loc, "pref.prod_block_ddl"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.prod_block_ddl_default = !this.preferences.prod_block_ddl_default;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(section == PreferencesSection::ErrorsTimeouts, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.global_err"), cx))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.connect_timeout")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .child(
                                                                    Button::new("pref-et-conn-dec")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("-")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.connect_timeout_secs =
                                                                                this.preferences.connect_timeout_secs.saturating_sub(5).max(5);
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(div().w_12().text_center().text_xs().child(format!("{}s", state.connect_timeout_secs)))
                                                                .child(
                                                                    Button::new("pref-et-conn-inc")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("+")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.connect_timeout_secs =
                                                                                (this.preferences.connect_timeout_secs + 5).min(300);
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.cancel_timeout")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .child(
                                                                    Button::new("pref-et-q-dec")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("-")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.cancel_timeout_secs =
                                                                                this.preferences.cancel_timeout_secs.saturating_sub(5).max(5);
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(div().w_12().text_center().text_xs().child(format!("{}s", state.cancel_timeout_secs)))
                                                                .child(
                                                                    Button::new("pref-et-q-inc")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("+")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.cancel_timeout_secs =
                                                                                (this.preferences.cancel_timeout_secs + 5).min(600);
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-et-reconn",
                                                        state.auto_reconnect,
                                                        ferrumdb_core::t(loc, "pref.auto_reconnect_drop"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.auto_reconnect = !this.preferences.auto_reconnect;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(section == PreferencesSection::Metadata, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.meta_cache"), cx))
                                                .child(
                                                    pref_check_row(
                                                        "pref-meta-cache",
                                                        state.meta_cache_enabled,
                                                        ferrumdb_core::t(loc, "pref.meta_cache"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.meta_cache_enabled = !this.preferences.meta_cache_enabled;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-meta-expand",
                                                        state.nav_auto_expand_schema,
                                                        ferrumdb_core::t(loc, "pref.meta_auto_expand"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.nav_auto_expand_schema = !this.preferences.nav_auto_expand_schema;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(section == PreferencesSection::ErdEditor, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.erd"), cx))
                                                .child(
                                                    pref_check_row(
                                                        "pref-erd-types",
                                                        state.erd_show_types,
                                                        ferrumdb_core::t(loc, "pref.erd_types"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.erd_show_types = !this.preferences.erd_show_types;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-erd-grid",
                                                        state.erd_show_grid,
                                                        ferrumdb_core::t(loc, "pref.erd_grid"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.erd_show_grid = !this.preferences.erd_show_grid;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-erd-ortho",
                                                        state.erd_orthogonal_lines,
                                                        ferrumdb_core::t(loc, "pref.erd_ortho"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.erd_orthogonal_lines = !this.preferences.erd_orthogonal_lines;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(section == PreferencesSection::DataTransfer, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.sec.data_transfer"), cx))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.batch_size")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .child(
                                                                    Button::new("pref-tr-dec")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("-")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.transfer_batch_size =
                                                                                this.preferences.transfer_batch_size.saturating_sub(250).max(50);
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(div().w_12().text_center().text_xs().child(format!("{}", state.transfer_batch_size)))
                                                                .child(
                                                                    Button::new("pref-tr-inc")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("+")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.transfer_batch_size =
                                                                                (this.preferences.transfer_batch_size + 250).min(50000);
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-tr-tx",
                                                        state.transfer_use_transaction,
                                                        ferrumdb_core::t(loc, "pref.transfer_single_tx"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.transfer_use_transaction = !this.preferences.transfer_use_transaction;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(section == PreferencesSection::QueryManager, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.qm"), cx))
                                                .child(
                                                    pref_check_row(
                                                        "pref-qm-selects",
                                                        state.qm_log_selects,
                                                        ferrumdb_core::t(loc, "pref.qm_log_select"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.qm_log_selects = !this.preferences.qm_log_selects;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-qm-tx",
                                                        state.qm_log_transactions,
                                                        ferrumdb_core::t(loc, "pref.qm_log_tx"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.qm_log_transactions = !this.preferences.qm_log_transactions;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.diag_level")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .children(["Error", "Warn", "Info", "Debug"].into_iter().enumerate().map(|(ix, lvl)| {
                                                                    let active = state.diag_log_level == lvl;
                                                                    let b = Button::new(("pref-log-lvl", ix)).xsmall().label(lvl).on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.preferences.diag_log_level = lvl.to_string();
                                                                        cx.notify();
                                                                    }));
                                                                    if active { b.primary() } else { b.outline() }
                                                                })),
                                                        ),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-qm-ssl-dbg",
                                                        state.ssl_debug_logging,
                                                        ferrumdb_core::t(loc, "pref.log_ssl_handshake"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.ssl_debug_logging = !this.preferences.ssl_debug_logging;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(section == PreferencesSection::Safety, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.prod_safety"), cx))
                                                .child(
                                                    pref_check_row(
                                                        "pref-confirm-sql",
                                                        state.confirm_prod_sql,
                                                        ferrumdb_core::t(loc, "pref.confirm_prod_sql"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.confirm_prod_sql = !this.preferences.confirm_prod_sql;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-confirm-data",
                                                        state.confirm_prod_data,
                                                        ferrumdb_core::t(loc, "pref.confirm_prod_data"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.confirm_prod_data = !this.preferences.confirm_prod_data;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "pref-confirm-ddl",
                                                        state.confirm_destructive_ddl,
                                                        ferrumdb_core::t(loc, "pref.confirm_drop_truncate"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.confirm_destructive_ddl = !this.preferences.confirm_destructive_ddl;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(section == PreferencesSection::Drivers, |content| {
                                            let cap_rows = ferrumdb_core::DriverKind::CONNECTABLE.iter().map(|drv| {
                                                let caps = drv.capabilities();
                                                let yes_no = |label: &str, ok: bool| {
                                                    if ok { format!("✓ {label}") } else { format!("— {label}") }
                                                };
                                                let summary = [
                                                    yes_no(ferrumdb_core::t(loc, "pref.cap.schemas"), caps.supports_schemas),
                                                    yes_no(ferrumdb_core::t(loc, "pref.cap.ddl"), caps.supports_ddl),
                                                    yes_no(ferrumdb_core::t(loc, "pref.cap.pagination"), caps.supports_pagination),
                                                    yes_no(ferrumdb_core::t(loc, "pref.cap.cancel"), caps.supports_cancel),
                                                    yes_no(ferrumdb_core::t(loc, "pref.cap.tx"), caps.supports_transactions),
                                                    yes_no(ferrumdb_core::t(loc, "pref.cap.edit"), caps.supports_grid_edit),
                                                    yes_no(ferrumdb_core::t(loc, "pref.cap.ssl"), caps.supports_ssl),
                                                    yes_no(ferrumdb_core::t(loc, "pref.cap.ssh"), caps.supports_ssh),
                                                    yes_no(ferrumdb_core::t(loc, "pref.cap.sessions"), caps.supports_sessions_view),
                                                ]
                                                .join(" · ");
                                                div()
                                                    .p_2p5()
                                                    .rounded_sm()
                                                    .border_1()
                                                    .border_color(border_color)
                                                    .flex()
                                                    .flex_col()
                                                    .gap_0p5()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_semibold()
                                                            .child(format!("{} ({})", drv.display_name(), drv.id())),
                                                    )
                                                    .child(div().text_xs().text_color(muted).child(summary))
                                            });
                                            let planned = ferrumdb_core::DriverKind::PLANNED
                                                .iter()
                                                .map(|d| d.display_name())
                                                .collect::<Vec<_>>()
                                                .join(", ");
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.drivers_caps"), cx))
                                                .children(cap_rows)
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(muted)
                                                        .child(ferrumdb_core::tf(loc, "pref.drivers_planned", &[("planned", &planned)])),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(muted)
                                                        .child({
                                                            let modules = ferrumdb_core::OPTIONAL_P3_MODULES
                                                                .iter()
                                                                .map(|m| m.name)
                                                                .collect::<Vec<_>>()
                                                                .join(", ");
                                                            ferrumdb_core::tf(loc, "pref.drivers_p3", &[("modules", &modules)])
                                                        }),
                                                )
                                        })
                                        .when(section == PreferencesSection::Shortcuts, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.shortcuts"), cx))
                                                .children(state.shortcut_inputs.iter().map(|(key, label, inp)| {
                                                    let lbl = match key.as_str() {
                                                        "execute_sql" => ferrumdb_core::t(loc, "pref.sc.execute_sql"),
                                                        "execute_script" => ferrumdb_core::t(loc, "pref.sc.execute_script"),
                                                        "format_sql" => ferrumdb_core::t(loc, "pref.sc.format_sql"),
                                                        "quick_search" => ferrumdb_core::t(loc, "pref.sc.quick_search"),
                                                        "history" => ferrumdb_core::t(loc, "pref.sc.history"),
                                                        "snippets" => ferrumdb_core::t(loc, "pref.sc.snippets"),
                                                        _ => *label,
                                                    };
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap_2()
                                                        .child(div().text_xs().child(lbl))
                                                        .child(div().w(px(160.)).child(Input::new(inp).small()))
                                                }))
                                        }),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .px_4()
                        .py_2p5()
                        .border_t_1()
                        .border_color(border_color)
                        .bg(sidebar_bg)
                        .when_some(state.save_error.clone(), |footer, error| {
                            footer.child(div().flex_1().text_xs().text_color(theme.danger).child(error))
                        })
                        .child(
                            Button::new("prefs-defaults")
                                .outline()
                                .small()
                                .label(ferrumdb_core::t(loc, "prefs.reset_defaults"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.restore_preferences_defaults(window, cx);
                                })),
                        )
                        .child(
                            Button::new("prefs-cancel")
                                .outline()
                                .small()
                                .label(ferrumdb_core::t(loc, "prefs.cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_preferences_modal(cx);
                                })),
                        )
                        .child(
                            Button::new("prefs-save")
                                .primary()
                                .small()
                                .label(ferrumdb_core::t(loc, "prefs.save"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save_preferences_modal(window, cx);
                                })),
                        ),
                ),
        )
}

pub fn render_grid_config_modal(
    state: &PreferencesState,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let bg = theme.background;
    let sidebar_bg = theme.sidebar;
    let border_color = theme.border;
    let hover_bg = theme.accent;
    let fg = theme.foreground;
    let muted = theme.muted_foreground;
    let primary = theme.primary;
    let active_tab = state.grid_tab;

    let tab_item = |id: &'static str, label: &'static str, tab: GridConfigTab, indent: u8| {
        let active = active_tab == tab;
        div()
            .id(id)
            .relative()
            .flex()
            .items_center()
            .px_2p5()
            .py_1()
            .when(indent == 1, |el| el.pl_5())
            .when(indent == 2, |el| el.pl(px(30.)))
            .when(indent == 3, |el| el.pl(px(42.)))
            .text_xs()
            .rounded_sm()
            .cursor_pointer()
            .bg(if active { bg } else { sidebar_bg })
            .when(active, |el| {
                el.font_semibold().text_color(fg).border_l_2().border_color(primary)
            })
            .when(!active, |el| el.text_color(muted))
            .hover(move |s| s.bg(hover_bg))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.preferences.grid_tab = tab;
                cx.notify();
            }))
            .child(label)
    };

    let group_lbl = |label: &'static str, indent: u8| {
        div()
            .px_2p5()
            .pt_1p5()
            .pb_0p5()
            .when(indent == 1, |el| el.pl_5())
            .when(indent == 2, |el| el.pl(px(30.)))
            .text_xs()
            .font_semibold()
            .text_color(muted)
            .child(label)
    };

    let loc = state.locale;
    let page_title = match active_tab {
        GridConfigTab::ToolbarCustomization => ferrumdb_core::t(loc, "pref.grid.pt.toolbar"),
        GridConfigTab::DataEditor => ferrumdb_core::t(loc, "pref.grid.pt.data_editor"),
        GridConfigTab::PresentationGrid => ferrumdb_core::t(loc, "pref.grid.pt.pres_grid"),
        GridConfigTab::PresentationText => ferrumdb_core::t(loc, "pref.grid.pt.pres_text"),
        GridConfigTab::Dictionaries => ferrumdb_core::t(loc, "pref.grid.pt.dict"),
        GridConfigTab::BinaryEditor => ferrumdb_core::t(loc, "pref.grid.pt.binary"),
        GridConfigTab::DataFormats => ferrumdb_core::t(loc, "pref.grid.pt.formats"),
        GridConfigTab::SqlEditor => ferrumdb_core::t(loc, "pref.grid.pt.sql_editor"),
        GridConfigTab::SqlCodeEditor => ferrumdb_core::t(loc, "pref.grid.pt.sql_code"),
        GridConfigTab::SqlFormatting => ferrumdb_core::t(loc, "pref.grid.pt.sql_fmt"),
        GridConfigTab::SqlTemplates => ferrumdb_core::t(loc, "pref.grid.pt.sql_tpl"),
        GridConfigTab::SqlCodeCompletion => ferrumdb_core::t(loc, "pref.grid.pt.sql_comp"),
        GridConfigTab::SqlProcessing => ferrumdb_core::t(loc, "pref.grid.pt.sql_proc"),
        GridConfigTab::SqlScripts => ferrumdb_core::t(loc, "pref.grid.pt.sql_scripts"),
        GridConfigTab::SqlTerminal => ferrumdb_core::t(loc, "pref.grid.pt.sql_term"),
        GridConfigTab::ErrorsTimeouts => ferrumdb_core::t(loc, "pref.sec.err_timeouts"),
        GridConfigTab::Metadata => ferrumdb_core::t(loc, "pref.sec.metadata"),
        GridConfigTab::DataTransfer => ferrumdb_core::t(loc, "pref.sec.data_transfer"),
    };

    div()
        .id("grid-cfg-backdrop")
        .occlude()
        .absolute()
        .inset_0()
        .bg(rgba(0x00000088))
        .flex()
        .items_center()
        .justify_center()
        .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_grid_config_modal(cx);
        }))
        .child(
            div()
                .id("grid-cfg-card")
                .w(px(960.))
                .h(px(640.))
                .bg(bg)
                .border_1()
                .border_color(border_color)
                .rounded_lg()
                .shadow_lg()
                .flex()
                .flex_col()
                .overflow_hidden()
                .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_4()
                        .py_2p5()
                        .border_b_1()
                        .border_color(border_color)
                        .bg(sidebar_bg)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(Icon::new(IconName::Settings).size_4())
                                .child(div().text_sm().font_semibold().child(ferrumdb_core::t(loc, "pref.grid.title"))),
                        )
                        .child(
                            Button::new("grid-cfg-close")
                                .ghost()
                                .xsmall()
                                .label("×")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_grid_config_modal(cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .overflow_hidden()
                        .child(
                            div()
                                .id("grid-cfg-sidebar-scroll")
                                .w(px(240.))
                                .h_full()
                                .flex_shrink_0()
                                .bg(sidebar_bg)
                                .border_r_1()
                                .border_color(border_color)
                                .p_2()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .overflow_y_scrollbar()
                                .child(tab_item(
                                    "grid-cfg-tab-toolbar",
                                    ferrumdb_core::t(loc, "pref.grid.tab.toolbar"),
                                    GridConfigTab::ToolbarCustomization,
                                    0,
                                ))
                                .child(group_lbl(ferrumdb_core::t(loc, "pref.grid.tab.editors"), 0))
                                .child(tab_item(
                                    "grid-cfg-tab-editor",
                                    ferrumdb_core::t(loc, "pref.grid.tab.data_editor"),
                                    GridConfigTab::DataEditor,
                                    1,
                                ))
                                .child(group_lbl(ferrumdb_core::t(loc, "pref.grid.tab.pres"), 2))
                                .child(tab_item(
                                    "grid-cfg-tab-pres-grid",
                                    ferrumdb_core::t(loc, "pref.grid.tab.grid"),
                                    GridConfigTab::PresentationGrid,
                                    3,
                                ))
                                .child(tab_item(
                                    "grid-cfg-tab-pres-text",
                                    ferrumdb_core::t(loc, "pref.grid.tab.text"),
                                    GridConfigTab::PresentationText,
                                    3,
                                ))
                                .child(tab_item(
                                    "grid-cfg-tab-dict",
                                    ferrumdb_core::t(loc, "pref.grid.tab.dict"),
                                    GridConfigTab::Dictionaries,
                                    2,
                                ))
                                .child(tab_item(
                                    "grid-cfg-tab-bin",
                                    ferrumdb_core::t(loc, "pref.grid.tab.binary"),
                                    GridConfigTab::BinaryEditor,
                                    2,
                                ))
                                .child(tab_item(
                                    "grid-cfg-tab-formats",
                                    ferrumdb_core::t(loc, "pref.grid.tab.formats"),
                                    GridConfigTab::DataFormats,
                                    2,
                                ))
                                .child(tab_item(
                                    "grid-cfg-tab-sql",
                                    ferrumdb_core::t(loc, "pref.grid.tab.sql_editor"),
                                    GridConfigTab::SqlEditor,
                                    1,
                                ))
                                .child(tab_item(
                                    "grid-cfg-tab-sql-code",
                                    ferrumdb_core::t(loc, "pref.grid.tab.sql_code"),
                                    GridConfigTab::SqlCodeEditor,
                                    2,
                                ))
                                .child(tab_item(
                                    "grid-cfg-tab-sql-fmt",
                                    ferrumdb_core::t(loc, "pref.grid.tab.sql_fmt"),
                                    GridConfigTab::SqlFormatting,
                                    2,
                                ))
                                .child(tab_item(
                                    "grid-cfg-tab-sql-tpl",
                                    ferrumdb_core::t(loc, "pref.grid.tab.sql_tpl"),
                                    GridConfigTab::SqlTemplates,
                                    2,
                                ))
                                .child(tab_item(
                                    "grid-cfg-tab-sql-comp",
                                    ferrumdb_core::t(loc, "pref.grid.tab.sql_comp"),
                                    GridConfigTab::SqlCodeCompletion,
                                    2,
                                ))
                                .child(tab_item(
                                    "grid-cfg-tab-sql-proc",
                                    ferrumdb_core::t(loc, "pref.grp.sql_proc"),
                                    GridConfigTab::SqlProcessing,
                                    2,
                                ))
                                .child(tab_item(
                                    "grid-cfg-tab-sql-scripts",
                                    ferrumdb_core::t(loc, "pref.grid.tab.sql_scripts"),
                                    GridConfigTab::SqlScripts,
                                    2,
                                ))
                                .child(tab_item(
                                    "grid-cfg-tab-sql-term",
                                    ferrumdb_core::t(loc, "pref.grid.tab.sql_term"),
                                    GridConfigTab::SqlTerminal,
                                    2,
                                ))
                                .child(tab_item(
                                    "grid-cfg-tab-err",
                                    ferrumdb_core::t(loc, "pref.grid.tab.err"),
                                    GridConfigTab::ErrorsTimeouts,
                                    0,
                                ))
                                .child(tab_item(
                                    "grid-cfg-tab-meta",
                                    ferrumdb_core::t(loc, "pref.sec.metadata"),
                                    GridConfigTab::Metadata,
                                    0,
                                ))
                                .child(tab_item(
                                    "grid-cfg-tab-transfer",
                                    ferrumdb_core::t(loc, "pref.grid.tab.transfer"),
                                    GridConfigTab::DataTransfer,
                                    0,
                                )),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .px_4()
                                        .py_2p5()
                                        .border_b_1()
                                        .border_color(border_color)
                                        .text_sm()
                                        .font_semibold()
                                        .child(page_title),
                                )
                                .child(
                                    div()
                                        .id("grid-cfg-content-scroll")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scrollbar()
                                        .p_4()
                                        .flex()
                                        .flex_col()
                                        .gap_3()
                                        .when(active_tab == GridConfigTab::DataEditor, |content| {
                                            content.child(
                                                div()
                                                    .flex()
                                                    .gap_6()
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .flex()
                                                            .flex_col()
                                                            .gap_3()
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap_1p5()
                                                                    .child(pref_group_header(ferrumdb_core::t(loc, "pref.grid.grp.queries"), cx))
                                                                    .child(
                                                                        div()
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_between()
                                                                            .gap_2()
                                                                            .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.grid.result_size")))
                                                                            .child(div().w(px(88.)).child(Input::new(&state.max_rows_input).xsmall())),
                                                                    )
                                                                    .child(
                                                                        pref_check_row(
                                                                            "grid-rs-autofetch",
                                                                            state.auto_fetch_next_segment,
                                                                            ferrumdb_core::t(loc, "pref.grid.auto_fetch"),
                                                                            cx,
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.auto_fetch_next_segment = !this.preferences.auto_fetch_next_segment;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        pref_check_row(
                                                                            "grid-rs-reread",
                                                                            state.reread_on_scrolling,
                                                                            ferrumdb_core::t(loc, "pref.grid.reread_scroll"),
                                                                            cx,
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.reread_on_scrolling = !this.preferences.reread_on_scrolling;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        pref_check_row(
                                                                            "grid-rs-max-sql",
                                                                            state.max_rows_use_sql,
                                                                            ferrumdb_core::t(loc, "pref.grid.use_sql_limit"),
                                                                            cx,
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.max_rows_use_sql = !this.preferences.max_rows_use_sql;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_between()
                                                                            .gap_2()
                                                                            .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.grid.sort_mode")))
                                                                            .child(
                                                                                pref_toggle_btn("grid-rs-order-srv", state.ordering_strategy_server, ferrumdb_core::t(loc, "pref.grid.server"), ferrumdb_core::t(loc, "pref.grid.local"))
                                                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                                                        this.preferences.ordering_strategy_server = !this.preferences.ordering_strategy_server;
                                                                                        cx.notify();
                                                                                    })),
                                                                            ),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_between()
                                                                            .gap_2()
                                                                            .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.grid.default_sort")))
                                                                            .child(
                                                                                pref_toggle_btn("grid-rs-order-asc", state.ordering_policy_default_asc, "ASC", "DESC")
                                                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                                                        this.preferences.ordering_policy_default_asc = !this.preferences.ordering_policy_default_asc;
                                                                                        cx.notify();
                                                                                    })),
                                                                            ),
                                                                    ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap_1p5()
                                                                    .child(pref_group_header(ferrumdb_core::t(loc, "pref.grid.missing_key_action"), cx))
                                                                    .child(
                                                                        pref_check_row(
                                                                            "grid-rs-use-all-cols",
                                                                            state.use_all_columns_as_key,
                                                                            ferrumdb_core::t(loc, "pref.grid.use_all_cols_key"),
                                                                            cx,
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.use_all_columns_as_key = !this.preferences.use_all_columns_as_key;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        pref_check_row(
                                                                            "grid-rs-disable-no-key",
                                                                            state.disable_edit_if_key_missing,
                                                                            ferrumdb_core::t(loc, "pref.grid.disable_edit"),
                                                                            cx,
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.disable_edit_if_key_missing = !this.preferences.disable_edit_if_key_missing;
                                                                            cx.notify();
                                                                        })),
                                                                    ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap_1p5()
                                                                    .child(pref_group_header(ferrumdb_core::t(loc, "pref.grid.grp.history"), cx))
                                                                    .child(
                                                                        div()
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_between()
                                                                            .gap_2()
                                                                            .child(div().flex_1().min_w_0().text_xs().child(ferrumdb_core::t(loc, "pref.grid.undo_size")))
                                                                            .child(
                                                                                div()
                                                                                    .flex()
                                                                                    .items_center()
                                                                                    .gap_1()
                                                                                    .child(
                                                                                        Button::new("grid-undo-minus")
                                                                                            .outline()
                                                                                            .xsmall()
                                                                                            .label("-")
                                                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                                                this.preferences.edit_undo_level =
                                                                                                    this.preferences.edit_undo_level.saturating_sub(50);
                                                                                                cx.notify();
                                                                                            })),
                                                                                    )
                                                                                    .child(div().w_10().text_center().text_xs().child(format!("{}", state.edit_undo_level)))
                                                                                    .child(
                                                                                        Button::new("grid-undo-plus")
                                                                                            .outline()
                                                                                            .xsmall()
                                                                                            .label("+")
                                                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                                                this.preferences.edit_undo_level =
                                                                                                    (this.preferences.edit_undo_level + 50).min(1000);
                                                                                                cx.notify();
                                                                                            })),
                                                                                    ),
                                                                            ),
                                                                    ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap_1p5()
                                                                    .child(pref_group_header(ferrumdb_core::t(loc, "pref.grid.grp.advanced"), cx))
                                                                    .child(
                                                                        pref_check_row(
                                                                            "grid-rs-subselect",
                                                                            state.force_subselect_for_filters,
                                                                            ferrumdb_core::t(loc, "pref.grid.subselect_filters"),
                                                                            cx,
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.force_subselect_for_filters = !this.preferences.force_subselect_for_filters;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        pref_check_row(
                                                                            "grid-rs-ignore-lbl",
                                                                            state.ignore_column_label,
                                                                            ferrumdb_core::t(loc, "pref.grid.col_names_not_labels"),
                                                                            cx,
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.ignore_column_label = !this.preferences.ignore_column_label;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        pref_check_row(
                                                                            "grid-rs-fetch-size",
                                                                            state.use_fetch_size,
                                                                            ferrumdb_core::t(loc, "pref.grid.use_fetch_size"),
                                                                            cx,
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.use_fetch_size = !this.preferences.use_fetch_size;
                                                                            cx.notify();
                                                                        })),
                                                                    ),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .flex()
                                                            .flex_col()
                                                            .gap_3()
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap_1p5()
                                                                    .child(pref_group_header(ferrumdb_core::t(loc, "pref.grid.grp.misc"), cx))
                                                                    .child(
                                                                        pref_check_row(
                                                                            "grid-rs-keep-open",
                                                                            state.keep_statement_open,
                                                                            ferrumdb_core::t(loc, "pref.grid.keep_cursors"),
                                                                            cx,
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.keep_statement_open = !this.preferences.keep_statement_open;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        pref_check_row(
                                                                            "grid-rs-insert-after",
                                                                            state.insert_new_rows_after_current,
                                                                            ferrumdb_core::t(loc, "pref.grid.insert_after_current"),
                                                                            cx,
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.insert_new_rows_after_current = !this.preferences.insert_new_rows_after_current;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        pref_check_row(
                                                                            "grid-rs-refresh-after",
                                                                            state.refresh_after_update,
                                                                            ferrumdb_core::t(loc, "pref.grid.refresh_after_update"),
                                                                            cx,
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.refresh_after_update = !this.preferences.refresh_after_update;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        pref_check_row(
                                                                            "grid-rs-nav-filters",
                                                                            state.use_navigator_filters,
                                                                            ferrumdb_core::t(loc, "pref.grid.use_nav_filters"),
                                                                            cx,
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.use_navigator_filters = !this.preferences.use_navigator_filters;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        pref_check_row(
                                                                            "grid-rs-dt-editor",
                                                                            state.use_datetime_editor,
                                                                            ferrumdb_core::t(loc, "pref.grid.adv_datetime"),
                                                                            cx,
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.use_datetime_editor = !this.preferences.use_datetime_editor;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        pref_check_row(
                                                                            "grid-rs-auto-count",
                                                                            state.automatic_row_count,
                                                                            ferrumdb_core::t(loc, "pref.grid.auto_row_count"),
                                                                            cx,
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.automatic_row_count = !this.preferences.automatic_row_count;
                                                                            cx.notify();
                                                                        })),
                                                                    ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap_1p5()
                                                                    .child(pref_group_header(ferrumdb_core::t(loc, "pref.grid.grp.ui"), cx))
                                                                    .child(
                                                                        pref_check_row(
                                                                            "grid-rs-confirm-save",
                                                                            state.confirm_before_save,
                                                                            ferrumdb_core::t(loc, "pref.grid.show_confirm_save"),
                                                                            cx,
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.confirm_before_save = !this.preferences.confirm_before_save;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        pref_check_row(
                                                                            "grid-rs-error-dialog",
                                                                            state.show_errors_in_dialog,
                                                                            ferrumdb_core::t(loc, "pref.grid.show_err_window"),
                                                                            cx,
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.show_errors_in_dialog = !this.preferences.show_errors_in_dialog;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        pref_check_row(
                                                                            "grid-rs-mark-occ",
                                                                            state.mark_cell_value_occurrences,
                                                                            ferrumdb_core::t(loc, "pref.grid.mark_cell_occ"),
                                                                            cx,
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.mark_cell_value_occurrences = !this.preferences.mark_cell_value_occurrences;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        pref_check_row(
                                                                            "grid-rs-img-browser",
                                                                            state.image_browser_renderer,
                                                                            ferrumdb_core::t(loc, "pref.grid.img_browser"),
                                                                            cx,
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.image_browser_renderer = !this.preferences.image_browser_renderer;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_between()
                                                                            .gap_2()
                                                                            .pt_1()
                                                                            .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.grid.font_size")))
                                                                            .child(
                                                                                div()
                                                                                    .flex()
                                                                                    .items_center()
                                                                                    .gap_1()
                                                                                    .child(
                                                                                        Button::new("grid-font-minus")
                                                                                            .outline()
                                                                                            .xsmall()
                                                                                            .label("-")
                                                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                                                this.preferences.grid_font_size =
                                                                                                    this.preferences.grid_font_size.saturating_sub(1).max(10);
                                                                                                cx.notify();
                                                                                            })),
                                                                                    )
                                                                                    .child(div().w_12().text_center().text_xs().child(format!("{} px", state.grid_font_size)))
                                                                                    .child(
                                                                                        Button::new("grid-font-plus")
                                                                                            .outline()
                                                                                            .xsmall()
                                                                                            .label("+")
                                                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                                                this.preferences.grid_font_size =
                                                                                                    (this.preferences.grid_font_size + 1).min(20);
                                                                                                cx.notify();
                                                                                            })),
                                                                                    ),
                                                                            ),
                                                                    ),
                                                            ),
                                                    ),
                                            )
                                        })
                                        .when(active_tab == GridConfigTab::ToolbarCustomization, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.tb.bottom_bar"), cx))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .gap_6()
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .flex()
                                                                .flex_col()
                                                                .gap_1()
                                                                .child(
                                                                    pref_check_row("tb-apply", state.tb_apply_changes, ferrumdb_core::t(loc, "pref.tb.apply"), cx)
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.tb_apply_changes = !this.preferences.tb_apply_changes;
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    pref_check_row("tb-reject", state.tb_reject_changes, ferrumdb_core::t(loc, "pref.tb.reject"), cx)
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.tb_reject_changes = !this.preferences.tb_reject_changes;
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    pref_check_row("tb-undo", state.tb_undo, ferrumdb_core::t(loc, "pref.tb.undo"), cx)
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.tb_undo = !this.preferences.tb_undo;
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    pref_check_row("tb-redo", state.tb_redo, ferrumdb_core::t(loc, "pref.tb.redo"), cx)
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.tb_redo = !this.preferences.tb_redo;
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    pref_check_row("tb-edit-cell", state.tb_edit_cell, ferrumdb_core::t(loc, "pref.tb.edit_cell"), cx)
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.tb_edit_cell = !this.preferences.tb_edit_cell;
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    pref_check_row("tb-add-row", state.tb_add_row, ferrumdb_core::t(loc, "pref.tb.add_row"), cx)
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.tb_add_row = !this.preferences.tb_add_row;
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    pref_check_row("tb-dup-row", state.tb_dup_row, ferrumdb_core::t(loc, "pref.tb.dup_row"), cx)
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.tb_dup_row = !this.preferences.tb_dup_row;
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    pref_check_row("tb-del-row", state.tb_del_row, ferrumdb_core::t(loc, "pref.tb.del_row"), cx)
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.tb_del_row = !this.preferences.tb_del_row;
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .flex()
                                                                .flex_col()
                                                                .gap_1()
                                                                .child(
                                                                    pref_check_row("tb-first-row", state.tb_first_row, ferrumdb_core::t(loc, "pref.tb.first_row"), cx)
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.tb_first_row = !this.preferences.tb_first_row;
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    pref_check_row("tb-prev-row", state.tb_prev_row, ferrumdb_core::t(loc, "pref.tb.prev_row"), cx)
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.tb_prev_row = !this.preferences.tb_prev_row;
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    pref_check_row("tb-next-row", state.tb_next_row, ferrumdb_core::t(loc, "pref.tb.next_row"), cx)
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.tb_next_row = !this.preferences.tb_next_row;
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    pref_check_row("tb-last-row", state.tb_last_row, ferrumdb_core::t(loc, "pref.tb.last_row"), cx)
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.tb_last_row = !this.preferences.tb_last_row;
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    pref_check_row("tb-fetch-next", state.tb_fetch_next_page, ferrumdb_core::t(loc, "pref.tb.fetch_next"), cx)
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.tb_fetch_next_page = !this.preferences.tb_fetch_next_page;
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    pref_check_row("tb-fetch-all", state.tb_fetch_all, ferrumdb_core::t(loc, "pref.tb.fetch_all"), cx)
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.tb_fetch_all = !this.preferences.tb_fetch_all;
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    pref_check_row("tb-goto-row", state.tb_goto_row, ferrumdb_core::t(loc, "pref.tb.goto_row"), cx)
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.tb_goto_row = !this.preferences.tb_goto_row;
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    pref_check_row("tb-goto-col", state.tb_goto_col, ferrumdb_core::t(loc, "pref.tb.goto_col"), cx)
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.tb_goto_col = !this.preferences.tb_goto_col;
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    pref_check_row("tb-zoom-out", state.tb_zoom_out, ferrumdb_core::t(loc, "pref.tb.font_dec"), cx)
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.tb_zoom_out = !this.preferences.tb_zoom_out;
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    pref_check_row("tb-zoom-in", state.tb_zoom_in, ferrumdb_core::t(loc, "pref.tb.font_inc"), cx)
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.tb_zoom_in = !this.preferences.tb_zoom_in;
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    pref_check_row("tb-show-export", state.tb_show_export, ferrumdb_core::t(loc, "pref.tb.export"), cx)
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.tb_show_export = !this.preferences.tb_show_export;
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(
                                                                    pref_check_row("tb-show-limit", state.tb_show_limit, ferrumdb_core::t(loc, "pref.tb.row_limit"), cx)
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.tb_show_limit = !this.preferences.tb_show_limit;
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        ),
                                                )
                                                .child(div().pt_2().child(pref_group_header(ferrumdb_core::t(loc, "pref.tb.sql_bottom_bar"), cx)))
                                                .child(
                                                    pref_check_row("tb-sql-out", state.tb_sql_show_output, ferrumdb_core::t(loc, "pref.tb.show_output"), cx)
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.preferences.tb_sql_show_output = !this.preferences.tb_sql_show_output;
                                                            cx.notify();
                                                        })),
                                                )
                                                .child(
                                                    pref_check_row("tb-sql-log", state.tb_sql_show_log, ferrumdb_core::t(loc, "pref.tb.show_log"), cx)
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.preferences.tb_sql_show_log = !this.preferences.tb_sql_show_log;
                                                            cx.notify();
                                                        })),
                                                )
                                                .child(
                                                    pref_check_row("tb-sql-vars", state.tb_sql_show_vars, ferrumdb_core::t(loc, "pref.tb.show_vars"), cx)
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.preferences.tb_sql_show_vars = !this.preferences.tb_sql_show_vars;
                                                            cx.notify();
                                                        })),
                                                )
                                                .child(
                                                    pref_check_row("tb-sql-struct", state.tb_sql_show_structure, ferrumdb_core::t(loc, "pref.tb.show_struct"), cx)
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.preferences.tb_sql_show_structure = !this.preferences.tb_sql_show_structure;
                                                            cx.notify();
                                                        })),
                                                )
                                        })
                                        .when(active_tab == GridConfigTab::Dictionaries, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.fk_dicts"), cx))
                                                .child(
                                                    pref_check_row(
                                                        "grid-dict-fk",
                                                        state.dict_resolve_fk_labels,
                                                        ferrumdb_core::t(loc, "pref.fk_resolve"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.dict_resolve_fk_labels = !this.preferences.dict_resolve_fk_labels;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(active_tab == GridConfigTab::SqlCodeEditor, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.sql_code"), cx))
                                                .child(
                                                    pref_check_row(
                                                        "grid-sql-brackets",
                                                        state.sql_auto_close_brackets,
                                                        ferrumdb_core::t(loc, "pref.auto_close_pairs"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.sql_auto_close_brackets = !this.preferences.sql_auto_close_brackets;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "grid-sql-curline",
                                                        state.sql_highlight_current_line,
                                                        ferrumdb_core::t(loc, "pref.highlight_curr_line"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.sql_highlight_current_line = !this.preferences.sql_highlight_current_line;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(active_tab == GridConfigTab::SqlTemplates, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.sql_tpl"), cx))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(muted)
                                                        .child(ferrumdb_core::t(loc, "pref.sql_tpl_desc")),
                                                )
                                        })
                                        .when(active_tab == GridConfigTab::SqlCodeCompletion, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.code_comp"), cx))
                                                .child(
                                                    pref_check_row(
                                                        "grid-comp-ac",
                                                        state.sql_autocomplete,
                                                        ferrumdb_core::t(loc, "pref.auto_suggest"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.sql_autocomplete = !this.preferences.sql_autocomplete;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "grid-comp-qual",
                                                        state.sql_qualify_schema,
                                                        ferrumdb_core::t(loc, "pref.qualify_schema"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.sql_qualify_schema = !this.preferences.sql_qualify_schema;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "grid-comp-single",
                                                        state.sql_auto_insert_single_proposal,
                                                        ferrumdb_core::t(loc, "pref.auto_insert_single"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.sql_auto_insert_single_proposal = !this.preferences.sql_auto_insert_single_proposal;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(active_tab == GridConfigTab::SqlScripts, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.sql_scripts"), cx))
                                                .child(
                                                    pref_check_row(
                                                        "grid-scripts-del",
                                                        state.sql_scripts_confirm_delete,
                                                        ferrumdb_core::t(loc, "pref.confirm_del_script"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.sql_scripts_confirm_delete = !this.preferences.sql_scripts_confirm_delete;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "grid-scripts-save-close",
                                                        state.sql_auto_save_on_close,
                                                        ferrumdb_core::t(loc, "pref.auto_save_scripts"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.sql_auto_save_on_close = !this.preferences.sql_auto_save_on_close;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(active_tab == GridConfigTab::SqlTerminal, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.sql_term"), cx))
                                                .child(
                                                    pref_check_row(
                                                        "grid-term-out",
                                                        state.sql_terminal_show_output,
                                                        ferrumdb_core::t(loc, "pref.verbose_term"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.sql_terminal_show_output = !this.preferences.sql_terminal_show_output;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(active_tab == GridConfigTab::PresentationGrid, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.pres_grid"), cx))
                                                .child(
                                                    pref_check_row(
                                                        "grid-pres-rownum",
                                                        state.grid_show_row_numbers,
                                                        ferrumdb_core::t(loc, "pref.show_row_nums"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.grid_show_row_numbers = !this.preferences.grid_show_row_numbers;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "grid-pres-null",
                                                        state.grid_show_null_badge,
                                                        ferrumdb_core::t(loc, "pref.highlight_nulls"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.grid_show_null_badge = !this.preferences.grid_show_null_badge;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "grid-pres-zebra",
                                                        state.grid_zebra_stripes,
                                                        ferrumdb_core::t(loc, "pref.zebra_rows"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.grid_zebra_stripes = !this.preferences.grid_zebra_stripes;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "grid-pres-autoresize",
                                                        state.grid_auto_resize_cols,
                                                        ferrumdb_core::t(loc, "pref.auto_fit_cols"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.grid_auto_resize_cols = !this.preferences.grid_auto_resize_cols;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(active_tab == GridConfigTab::PresentationText, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.pres_text"), cx))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.max_col_width_text")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .child(
                                                                    Button::new("grid-txt-w-dec")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("-")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.text_max_col_width =
                                                                                this.preferences.text_max_col_width.saturating_sub(10).max(20);
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(div().w_12().text_center().text_xs().child(format!("{}", state.text_max_col_width)))
                                                                .child(
                                                                    Button::new("grid-txt-w-inc")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("+")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.text_max_col_width =
                                                                                (this.preferences.text_max_col_width + 10).min(500);
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "grid-txt-null-empty",
                                                        state.text_show_null_as_empty,
                                                        ferrumdb_core::t(loc, "pref.null_as_empty"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.text_show_null_as_empty = !this.preferences.text_show_null_as_empty;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(active_tab == GridConfigTab::BinaryEditor, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.binary"), cx))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.bin_view_fmt")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .children(["Hex", "Base64", "Texto"].into_iter().enumerate().map(|(ix, fmt)| {
                                                                    let active = state.binary_format == fmt;
                                                                    let b = Button::new(("grid-bin-fmt", ix)).xsmall().label(fmt).on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.preferences.binary_format = fmt.to_string();
                                                                        cx.notify();
                                                                    }));
                                                                    if active { b.primary() } else { b.outline() }
                                                                })),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.bin_preview_limit")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .child(
                                                                    Button::new("grid-bin-dec")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("-")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.binary_max_preview_bytes =
                                                                                this.preferences.binary_max_preview_bytes.saturating_sub(1024).max(256);
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(div().w(px(56.)).text_center().text_xs().child(format!("{} B", state.binary_max_preview_bytes)))
                                                                .child(
                                                                    Button::new("grid-bin-inc")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("+")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.binary_max_preview_bytes =
                                                                                (this.preferences.binary_max_preview_bytes + 1024).min(65536);
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        ),
                                                )
                                        })
                                        .when(active_tab == GridConfigTab::DataFormats, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.formats"), cx))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.null_label")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .children(["[NULL]", "NULL", "(null)"].into_iter().enumerate().map(|(ix, lbl)| {
                                                                    let active = state.format_null_label == lbl;
                                                                    let b = Button::new(("grid-null-lbl", ix)).xsmall().label(lbl).on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.preferences.format_null_label = lbl.to_string();
                                                                        cx.notify();
                                                                    }));
                                                                    if active { b.primary() } else { b.outline() }
                                                                })),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.csv_delim")))
                                                        .child(
                                                            pref_toggle_btn("grid-fmt-csv", state.csv_delimiter_comma, ferrumdb_core::t(loc, "pref.csv_comma"), ferrumdb_core::t(loc, "pref.csv_semicolon"))
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.preferences.csv_delimiter_comma = !this.preferences.csv_delimiter_comma;
                                                                    cx.notify();
                                                                })),
                                                        ),
                                                )
                                        })
                                        .when(active_tab == GridConfigTab::SqlEditor, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.autosave_res"), cx))
                                                .child(
                                                    pref_check_row(
                                                        "grid-sql-save-close",
                                                        state.sql_auto_save_on_close,
                                                        ferrumdb_core::t(loc, "pref.autosave_close"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.sql_auto_save_on_close = !this.preferences.sql_auto_save_on_close;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "grid-sql-replace-tab",
                                                        state.sql_replace_active_result_tab,
                                                        ferrumdb_core::t(loc, "pref.replace_res_tab"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.sql_replace_active_result_tab = !this.preferences.sql_replace_active_result_tab;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "grid-sql-open-out",
                                                        state.sql_open_output_on_msg,
                                                        ferrumdb_core::t(loc, "pref.open_output_msgs"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.sql_open_output_on_msg = !this.preferences.sql_open_output_on_msg;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.max_res_tabs")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .child(
                                                                    Button::new("grid-sql-maxtabs-dec")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("-")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.sql_max_result_tabs =
                                                                                this.preferences.sql_max_result_tabs.saturating_sub(5).max(1);
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(div().w_10().text_center().text_xs().child(format!("{}", state.sql_max_result_tabs)))
                                                                .child(
                                                                    Button::new("grid-sql-maxtabs-inc")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("+")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.sql_max_result_tabs =
                                                                                (this.preferences.sql_max_result_tabs + 5).min(100);
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        ),
                                                )
                                        })
                                        .when(active_tab == GridConfigTab::SqlFormatting, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.sql_fmt_comp"), cx))
                                                .child(
                                                    pref_check_row(
                                                        "grid-sql-upper",
                                                        state.sql_uppercase_keywords,
                                                        ferrumdb_core::t(loc, "pref.uppercase_kw"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.sql_uppercase_keywords = !this.preferences.sql_uppercase_keywords;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "grid-sql-ac",
                                                        state.sql_autocomplete,
                                                        ferrumdb_core::t(loc, "pref.enable_autocomplete"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.sql_autocomplete = !this.preferences.sql_autocomplete;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(active_tab == GridConfigTab::SqlProcessing, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.sql_proc"), cx))
                                                .child(
                                                    pref_check_row(
                                                        "grid-proc-stop-err",
                                                        state.script_stop_on_error,
                                                        ferrumdb_core::t(loc, "pref.stop_on_error"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.script_stop_on_error = !this.preferences.script_stop_on_error;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "grid-proc-keep-open",
                                                        state.keep_statement_open,
                                                        ferrumdb_core::t(loc, "pref.keep_cursors_after"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.keep_statement_open = !this.preferences.keep_statement_open;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(active_tab == GridConfigTab::ErrorsTimeouts, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.sec.err_timeouts"), cx))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.connect_timeout")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .child(
                                                                    Button::new("grid-err-conn-dec")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("-")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.connect_timeout_secs =
                                                                                this.preferences.connect_timeout_secs.saturating_sub(5).max(5);
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(div().w_12().text_center().text_xs().child(format!("{}s", state.connect_timeout_secs)))
                                                                .child(
                                                                    Button::new("grid-err-conn-inc")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("+")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.connect_timeout_secs =
                                                                                (this.preferences.connect_timeout_secs + 5).min(300);
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.cancel_timeout")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .child(
                                                                    Button::new("grid-err-q-dec")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("-")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.cancel_timeout_secs =
                                                                                this.preferences.cancel_timeout_secs.saturating_sub(5).max(5);
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(div().w_12().text_center().text_xs().child(format!("{}s", state.cancel_timeout_secs)))
                                                                .child(
                                                                    Button::new("grid-err-q-inc")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("+")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.cancel_timeout_secs =
                                                                                (this.preferences.cancel_timeout_secs + 5).min(600);
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "grid-err-reconn",
                                                        state.auto_reconnect,
                                                        ferrumdb_core::t(loc, "pref.auto_reconnect_drop"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.auto_reconnect = !this.preferences.auto_reconnect;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(active_tab == GridConfigTab::Metadata, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.grp.meta_nav"), cx))
                                                .child(
                                                    pref_check_row(
                                                        "grid-meta-sizes",
                                                        state.nav_show_table_sizes,
                                                        "Exibir tamanho estimado das tabelas",
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.nav_show_table_sizes = !this.preferences.nav_show_table_sizes;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "grid-meta-alpha",
                                                        state.nav_sort_alphabetical,
                                                        ferrumdb_core::t(loc, "pref.nav_sort_alpha"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.nav_sort_alphabetical = !this.preferences.nav_sort_alphabetical;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "grid-meta-expand",
                                                        state.nav_auto_expand_schema,
                                                        ferrumdb_core::t(loc, "pref.meta_auto_expand"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.nav_auto_expand_schema = !this.preferences.nav_auto_expand_schema;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
                                        .when(active_tab == GridConfigTab::DataTransfer, |content| {
                                            content
                                                .child(pref_group_header(ferrumdb_core::t(loc, "pref.sec.data_transfer"), cx))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .child(div().text_xs().child(ferrumdb_core::t(loc, "pref.batch_size")))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap_1()
                                                                .child(
                                                                    Button::new("grid-tr-dec")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("-")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.transfer_batch_size =
                                                                                this.preferences.transfer_batch_size.saturating_sub(250).max(50);
                                                                            cx.notify();
                                                                        })),
                                                                )
                                                                .child(div().w_12().text_center().text_xs().child(format!("{}", state.transfer_batch_size)))
                                                                .child(
                                                                    Button::new("grid-tr-inc")
                                                                        .outline()
                                                                        .xsmall()
                                                                        .label("+")
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.transfer_batch_size =
                                                                                (this.preferences.transfer_batch_size + 250).min(50000);
                                                                            cx.notify();
                                                                        })),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    pref_check_row(
                                                        "grid-tr-tx",
                                                        state.transfer_use_transaction,
                                                        ferrumdb_core::t(loc, "pref.transfer_single_tx"),
                                                        cx,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.transfer_use_transaction = !this.preferences.transfer_use_transaction;
                                                        cx.notify();
                                                    })),
                                                )
                                        }),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .px_4()
                        .py_2p5()
                        .border_t_1()
                        .border_color(border_color)
                        .bg(sidebar_bg)
                        .when_some(state.save_error.clone(), |footer, error| {
                            footer.child(div().flex_1().text_xs().text_color(theme.danger).child(error))
                        })
                        .child(
                            Button::new("grid-cfg-defaults")
                                .outline()
                                .small()
                                .label(ferrumdb_core::t(loc, "prefs.reset_defaults"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.restore_preferences_defaults(window, cx);
                                })),
                        )
                        .child(
                            Button::new("grid-cfg-cancel")
                                .outline()
                                .small()
                                .label(ferrumdb_core::t(loc, "prefs.cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_grid_config_modal(cx);
                                })),
                        )
                        .child(
                            Button::new("grid-cfg-save")
                                .primary()
                                .small()
                                .label(ferrumdb_core::t(loc, "pref.apply_close"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save_grid_config_modal(window, cx);
                                })),
                        ),
                ),
        )
}

pub fn keystroke_matches_shortcut(keystroke: &Keystroke, spec: &str) -> bool {
    let mut need_ctrl = false;
    let mut need_alt = false;
    let mut need_shift = false;
    let mut target_key: Option<&str> = None;

    for raw_part in spec.split('+') {
        let part = raw_part.trim();
        if part.is_empty() {
            continue;
        }
        if part.eq_ignore_ascii_case("ctrl")
            || part.eq_ignore_ascii_case("control")
            || part.eq_ignore_ascii_case("cmd")
            || part.eq_ignore_ascii_case("super")
        {
            need_ctrl = true;
        } else if part.eq_ignore_ascii_case("alt") || part.eq_ignore_ascii_case("option") {
            need_alt = true;
        } else if part.eq_ignore_ascii_case("shift") {
            need_shift = true;
        } else {
            target_key = Some(part);
        }
    }

    let Some(key) = target_key else {
        return false;
    };
    let has_ctrl = keystroke.modifiers.control || keystroke.modifiers.platform;
    has_ctrl == need_ctrl
        && keystroke.modifiers.alt == need_alt
        && keystroke.modifiers.shift == need_shift
        && keystroke.key.eq_ignore_ascii_case(key)
}

#[cfg(test)]
mod tests {
    use super::PreferenceValues;

    #[test]
    fn loads_saved_preferences_and_ignores_invalid_fields() {
        let defaults = PreferenceValues::defaults(1000);
        let values = PreferenceValues::from_json(
            r#"{"max_rows":500,"editor_font_size":18,"grid_font_size":999,"default_auto_commit":false,"confirm_prod_sql":false}"#,
            defaults.clone(),
        )
        .unwrap();
        assert_eq!(values.max_rows, 500);
        assert_eq!(values.editor_font_size, 18);
        assert_eq!(values.grid_font_size, defaults.grid_font_size);
        assert!(!values.default_auto_commit);
        assert!(!values.confirm_prod_sql);
        assert_eq!(values.confirm_prod_data, defaults.confirm_prod_data);
        assert!(PreferenceValues::from_json("broken", defaults).is_none());
    }

    #[test]
    fn loads_and_summarizes_network_profiles() {
        let defaults = PreferenceValues::defaults(100);
        let values = PreferenceValues::from_json(
            r#"{
                "network_profiles": [
                    {
                        "name": "Prod Bastion",
                        "ssl_mode": "VerifyFull",
                        "ssl_ca_path": "/etc/ssl/ca.pem",
                        "ssh_enabled": true,
                        "ssh_host": "bastion.prod.internal",
                        "ssh_port": "2222",
                        "ssh_user": "deploy"
                    },
                    {
                        "name": "Homolog SSL",
                        "ssl_mode": "Require"
                    }
                ]
            }"#,
            defaults,
        )
        .unwrap();
        assert_eq!(values.network_profiles.len(), 2);
        assert_eq!(values.network_profiles[0].name, "Prod Bastion");
        assert_eq!(
            values.network_profiles[0].summary_label(),
            "SSL: VerifyFull • SSH: bastion.prod.internal:2222"
        );
        assert_eq!(
            values.network_profiles[1].summary_label(),
            "SSL: Require • Sem SSH"
        );
    }

    #[test]
    fn matches_custom_shortcut_specs() {
        use super::keystroke_matches_shortcut;
        use gpui_kit::{Keystroke, Modifiers};

        let ctrl_enter = Keystroke {
            modifiers: Modifiers {
                control: true,
                ..Default::default()
            },
            key: "enter".to_string(),
            key_char: None,
        };
        assert!(keystroke_matches_shortcut(&ctrl_enter, "Ctrl+Enter"));
        assert!(!keystroke_matches_shortcut(&ctrl_enter, "Ctrl+Shift+Enter"));

        let alt_x = Keystroke {
            modifiers: Modifiers {
                alt: true,
                ..Default::default()
            },
            key: "x".to_string(),
            key_char: None,
        };
        assert!(keystroke_matches_shortcut(&alt_x, "Alt+X"));
    }
}
