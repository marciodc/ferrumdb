use crate::app::{BottomViewMode, FerrumDbApp, SqlOpenMode};
use crate::sql_completion::SqlCompletionProvider;
use crate::tabs::{QueryTab, ScriptTabSnapshot, TabKind, TableTabSnapshot};
use ferrumdb_core::{
    ConnectionType, CsvExportOptions, CsvImportOptions, DriverKind, ExportFormat,
    QueryHistoryEntry, ResultSet, SavedTab, SavedTableTab, SnippetId, SqlSnippet,
    WorkspaceSnapshot, csv_to_sql_script_with_options, encode_export_bytes, export_ascii_table,
    export_csv_with_options, export_json, export_markdown, export_sql_inserts,
    infer_csv_columns, parse_csv_with_delimiter,
};
use ferrumdb_sql::{ParsedStatement, StatementKind, parse_script};
use gpui_kit::component::input::EditorState;
use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode};
use gpui_kit::*;
use std::rc::Rc;

struct AsyncQueryProgress {
    rows_so_far: usize,
    elapsed_ms: u64,
    status_label: Option<String>,
    partial: Option<ResultSet>,
}

struct AsyncSqlOutcome {
    conn_name: String,
    sql: String,
    result_sets: Vec<(String, ResultSet)>,
    logs: Vec<String>,
    total_affected: u64,
    total_ms: u64,
    ran_ddl: bool,
    error: Option<String>,
    cancelled: bool,
    next_cursor: Option<std::sync::Arc<tokio::sync::Mutex<Box<dyn ferrumdb_core::QueryCursor>>>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingConfirmAction {
    RunSql { sql: String },
    CloseDirtyTab { tab_idx: usize },
    OverwriteExportFile,
    TruncateTable { table_name: String },
    DropTable { table_name: String },
    DropView { view_name: String },
    ClearHistory,
    ResetUserSettings,
}

#[derive(Debug, Clone)]
pub struct ActionConfirmModalState {
    pub title: String,
    pub subtitle: String,
    pub detail: String,
    pub confirm_label: String,
    pub action: PendingConfirmAction,
}

pub fn detect_sql_confirmation_reason(
    statements: &[ParsedStatement],
    is_production: bool,
    confirm_destructive_ddl: bool,
    confirm_prod_sql: bool,
    locale: ferrumdb_core::UiLocale,
) -> Option<(&'static str, &'static str)> {
    if confirm_destructive_ddl {
        for stmt in statements {
            if stmt.kind == StatementKind::Ddl {
                let first_kw = stmt
                    .sql
                    .split_whitespace()
                    .next()
                    .map(str::to_ascii_uppercase)
                    .unwrap_or_default();
                if matches!(first_kw.as_str(), "DROP" | "TRUNCATE") {
                    return Some((
                        ferrumdb_core::t(locale, "act_qry.confirm_drop_title"),
                        ferrumdb_core::t(locale, "act_qry.confirm_drop_sub"),
                    ));
                }
            }
        }
    }
    if confirm_prod_sql && is_production {
        let has_write = statements
            .iter()
            .any(|s| matches!(s.kind, StatementKind::Dml | StatementKind::Ddl));
        if has_write {
            return Some((
                ferrumdb_core::t(locale, "act_qry.confirm_prod_title"),
                ferrumdb_core::t(locale, "act_qry.confirm_prod_sub"),
            ));
        }
    }
    None
}

pub fn render_action_confirm_modal(
    state: &ActionConfirmModalState,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    use gpui_kit::component::Sizable as _;
    use gpui_kit::component::StyledExt as _;
    use gpui_kit::component::button::{Button, ButtonVariants as _};
    use gpui_kit::prelude::FluentBuilder as _;

    let theme = cx.theme();
    let bg = theme.background;
    let border_color = theme.border;
    let subtle = theme.secondary;
    let muted = theme.muted_foreground;
    let title = state.title.clone();
    let subtitle = state.subtitle.clone();
    let detail = state.detail.clone();
    let confirm_label = state.confirm_label.clone();

    div()
        .id("action-confirm-backdrop")
        .occlude()
        .absolute()
        .inset_0()
        .bg(rgba(0x00000088))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.cancel_action_modal(cx);
        }))
        .child(
            div()
                .id("action-confirm-card")
                .w(px(560.))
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
                .child(div().text_sm().font_semibold().child(title))
                .child(div().text_xs().text_color(muted).child(subtitle))
                .when(!detail.is_empty(), |el| {
                    el.child(
                        div()
                            .max_h(px(180.))
                            .overflow_hidden()
                            .p_2()
                            .rounded_sm()
                            .bg(subtle)
                            .border_1()
                            .border_color(border_color)
                            .text_xs()
                            .font_family("monospace")
                            .child(detail),
                    )
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("action-confirm-cancel")
                                .small()
                                .outline()
                                .label("Cancelar")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.cancel_action_modal(cx);
                                })),
                        )
                        .child(
                            Button::new("action-confirm-proceed")
                                .small()
                                .danger()
                                .label(confirm_label)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.confirm_action_modal(window, cx);
                                })),
                        ),
                ),
        )
}

impl FerrumDbApp {
    pub(crate) fn snapshot_active_tab(&mut self, cx: &App) {
        let Some(tab) = self.tabs.get(self.active_tab) else {
            return;
        };
        if tab.is_script() {
            let snap = ScriptTabSnapshot {
                result_sets: self.query_result_sets.clone(),
                active_result_tab: self.active_result_tab,
                output_log: self.sql_output_log.clone(),
                results_visible: self.sql_results_visible,
            };
            let slot_ref = &mut self.tabs[self.active_tab];
            slot_ref.script_state = Some(snap);
        } else if matches!(tab.kind, TabKind::Table { .. }) {
            let result = self.result_table.read(cx).delegate().result().clone();
            let snap = TableTabSnapshot {
                result,
                structure: self.selected_structure.clone(),
                bottom_view: self.bottom_view,
                filter_text: self.result_filter.read(cx).value().to_string(),
                filter_sql_active: self.grid_sql_filter_active,
                offset: self.grid_offset,
                order_by: self.grid_order_by.clone(),
            };
            if let Some(slot) = self.tabs.get_mut(self.active_tab) {
                slot.table_state = Some(snap);
            }
        }
    }

    pub fn select_tab(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        if idx >= self.tabs.len() {
            return;
        }
        if idx != self.active_tab {
            self.snapshot_active_tab(cx);
        }
        self.active_tab = idx;
        let kind = self.tabs[idx].kind.clone();
        match kind {
            TabKind::Script => {
                self.sql_editor_open = true;
                if let Some(target_cid) = self.tabs[idx].connection_id
                    && target_cid != self.active_connection_id
                    && self.connections.iter().any(|c| c.id == target_cid)
                {
                    let target_schema = self.tabs[idx].schema_name.clone();
                    self.switch_connection(target_cid, window, cx);
                    if let Some(sch) = target_schema {
                        self.select_schema(sch, cx);
                    }
                }
                if let Some(snap) = self.tabs[idx].script_state.clone() {
                    self.query_result_sets = snap.result_sets;
                    self.active_result_tab = snap.active_result_tab;
                    self.sql_output_log = snap.output_log;
                    self.sql_results_visible = snap.results_visible;
                    if let Some((_, rs)) = self.query_result_sets.get(self.active_result_tab).cloned()
                    {
                        self.result_table.update(cx, |table, cx| {
                            table.delegate_mut().set_result(rs);
                            table.refresh(cx);
                        });
                    }
                }
                cx.notify();
            }
            TabKind::Table { table_name, query } => {
                self.sql_editor_open = false;
                if let Some(snap) = self.tabs[idx].table_state.clone() {
                    self.selected_structure = snap.structure;
                    self.bottom_view = snap.bottom_view;
                    self.grid_sql_filter_active = snap.filter_sql_active;
                    self.grid_offset = snap.offset;
                    self.grid_order_by = snap.order_by;
                    self.result_filter.update(cx, |input, cx| {
                        input.set_value(snap.filter_text, window, cx);
                    });
                    let snap_rows = snap.result.row_count();
                    let has_more = snap_rows >= self.max_rows
                        && self
                            .grid_total_rows
                            .is_none_or(|t| ((self.grid_offset + snap_rows) as u64) < t);
                    self.result_table.update(cx, |table, cx| {
                        table.delegate_mut().set_row_offset(0);
                        table.delegate_mut().set_result(snap.result);
                        table.delegate_mut().set_has_more(has_more);
                        table.refresh(cx);
                    });
                    if self.bottom_view == BottomViewMode::Erd {
                        self.erd_focus_table = Some(table_name);
                        self.erd_selected_col = None;
                        if self.erd_nodes.is_empty() {
                            self.load_erd_diagram(cx);
                        }
                    }
                    cx.notify();
                } else {
                    self.pending_grid_sql.clear();
                    self.pending_new_row = None;
                    self.grid_sql_filter_active = false;
                    self.grid_offset = 0;
                    self.grid_order_by = None;
                    self.bottom_view = BottomViewMode::Data;
                    self.load_table_preview_async(table_name, query, cx);
                }
            }
            TabKind::View { mode } => {
                self.sql_editor_open = false;
                self.set_bottom_view(mode, cx);
            }
        }
    }

    pub fn open_workbench_view(
        &mut self,
        title: &str,
        mode: BottomViewMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.snapshot_active_tab(cx);
        if let Some(existing_idx) = self
            .tabs
            .iter()
            .position(|t| matches!(t.kind, TabKind::View { mode: m } if m == mode))
        {
            if let Some(tab) = self.tabs.get_mut(existing_idx) {
                tab.title = title.to_string();
            }
            self.select_tab(existing_idx, window, cx);
            return;
        }
        self.tabs.push(QueryTab::view(title, mode));
        self.active_tab = self.tabs.len() - 1;
        self.sql_editor_open = false;
        self.set_bottom_view(mode, cx);
    }

    pub fn close_other_tabs(&mut self, keep_idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        if keep_idx >= self.tabs.len() {
            return;
        }
        self.snapshot_active_tab(cx);
        let kept = self.tabs.remove(keep_idx);
        self.tabs.clear();
        self.tabs.push(kept);
        self.active_tab = 0;
        self.persist_workspace(cx);
        self.select_tab(0, window, cx);
    }

    pub fn close_tabs_to_right(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        if idx + 1 >= self.tabs.len() {
            return;
        }
        self.snapshot_active_tab(cx);
        self.tabs.truncate(idx + 1);
        let next_active = self.active_tab.min(self.tabs.len().saturating_sub(1));
        self.persist_workspace(cx);
        self.select_tab(next_active, window, cx);
    }

    pub fn close_tabs_to_left(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        if idx == 0 || idx >= self.tabs.len() {
            return;
        }
        self.snapshot_active_tab(cx);
        self.tabs.drain(0..idx);
        let next_active = self.active_tab.saturating_sub(idx);
        self.persist_workspace(cx);
        self.select_tab(next_active, window, cx);
    }

    pub fn close_all_tabs(&mut self, cx: &mut Context<Self>) {
        self.tabs.clear();
        self.active_tab = 0;
        self.sql_editor_open = false;
        self.sql_results_visible = false;
        self.selected_structure = None;
        self.bottom_view = BottomViewMode::Data;
        self.query_result_sets.clear();
        self.sql_output_log.clear();
        self.persist_workspace(cx);
        cx.notify();
    }

    pub fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.snapshot_active_tab(cx);
        let base_title = match self.active_connection() {
            Some(c) => format!("<{}> Script", c.name),
            None => "Script".to_string(),
        };
        let title = if self.tabs.iter().any(|t| t.title == base_title) {
            let n = self.next_tab_number;
            self.next_tab_number += 1;
            format!("{base_title}-{n}")
        } else {
            self.next_tab_number += 1;
            base_title
        };
        let completion_catalog = self.completion_catalog.clone();
        let editor = cx.new(|cx| {
            let mut ed = EditorState::new(window, cx).language("sql");
            ed.lsp_mut().completion_provider =
                Some(Rc::new(SqlCompletionProvider::new(completion_catalog)));
            ed
        });
        cx.observe(&editor, |this, _, cx| {
            this.persist_workspace(cx);
        })
        .detach();
        let proj = if self.active_project == "General" {
            None
        } else {
            Some(self.active_project.clone())
        };
        let mut tab = QueryTab::script(title, editor, proj);
        if self.active_connection_id != ferrumdb_core::ConnectionId::default() {
            tab.connection_id = Some(self.active_connection_id);
            tab.schema_name = self.active_schema.clone();
        }
        self.tabs.push(tab);
        self.active_tab = self.tabs.len() - 1;
        self.sql_editor_open = true;
        self.sql_results_visible = false;
        self.persist_workspace(cx);
        cx.notify();
    }

    pub fn new_sql_tab_with_content(
        &mut self,
        title: String,
        sql: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.new_tab(window, cx);
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            tab.title = title;
            if let Some(ed) = tab.editor.as_ref() {
                ed.update(cx, |e, cx| e.set_value(sql, window, cx));
            }
        }
        self.persist_workspace(cx);
        cx.notify();
    }

    pub fn duplicate_active_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let sql = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
            .map(|ed| ed.read(cx).value().to_string())
            .unwrap_or_default();
        self.new_tab(window, cx);
        self.load_sql_into_active_tab(sql, window, cx);
        self.status_message = "Aba duplicada.".to_string();
        cx.notify();
    }

    pub fn close_tab(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        if idx >= self.tabs.len() {
            return;
        }
        if self.tabs[idx].pinned {
            self.status_message = "Aba fixada: desafixe antes de fechar.".to_string();
            cx.notify();
            return;
        }
        if self.preferences.confirm_close_dirty_tab
            && self.tabs[idx].is_script()
            && let Some(ed) = self.tabs[idx].editor.as_ref()
        {
            let sql = ed.read(cx).value().to_string();
            if !sql.trim().is_empty() {
                let title = self.tabs[idx].title.clone();
                let preview: String = sql.lines().take(6).collect::<Vec<_>>().join("\n");
                let l = self.preferences.locale;
                self.action_confirm_modal = Some(ActionConfirmModalState {
                    title: ferrumdb_core::t(l, "act_qry.close_tab_title").to_string(),
                    subtitle: ferrumdb_core::tf(l, "act_qry.close_tab_sub", &[("title", &title)]),
                    detail: preview,
                    confirm_label: "Fechar aba".to_string(),
                    action: PendingConfirmAction::CloseDirtyTab { tab_idx: idx },
                });
                cx.notify();
                return;
            }
        }
        if self.preferences.confirm_close_dirty_tab
            && !self.tabs[idx].is_script()
            && idx == self.active_tab
            && (!self.pending_grid_sql.is_empty() || self.pending_new_row.is_some())
        {
            let title = self.tabs[idx].title.clone();
            let count = self.pending_grid_sql.len() + usize::from(self.pending_new_row.is_some());
            let preview: String = self
                .pending_grid_sql
                .iter()
                .take(6)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n");
            let l = self.preferences.locale;
            self.action_confirm_modal = Some(ActionConfirmModalState {
                title: ferrumdb_core::t(l, "act_qry.close_grid_title").to_string(),
                subtitle: ferrumdb_core::tf(
                    l,
                    "act_qry.close_grid_sub",
                    &[("title", &title), ("count", &count.to_string())],
                ),
                detail: preview,
                confirm_label: "Descartar e fechar".to_string(),
                action: PendingConfirmAction::CloseDirtyTab { tab_idx: idx },
            });
            cx.notify();
            return;
        }
        self.close_tab_confirmed(idx, window, cx);
    }

    pub fn close_tab_confirmed(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        if idx >= self.tabs.len() {
            return;
        }
        if self.tabs[idx].pinned {
            self.status_message = "Aba fixada: desafixe antes de fechar.".to_string();
            cx.notify();
            return;
        }
        if let Some(ed) = self.tabs[idx].editor.as_ref() {
            let title = self.tabs[idx].title.clone();
            let sql = ed.read(cx).value().to_string();
            let project = self.tabs[idx].project.clone();
            self.closed_tabs_history.push((title, sql, project));
            if self.closed_tabs_history.len() > 20 {
                self.closed_tabs_history.remove(0);
            }
        }
        self.tabs.remove(idx);
        if self.tabs.is_empty() {
            self.active_tab = 0;
            self.sql_editor_open = false;
            self.sql_results_visible = false;
            self.selected_structure = None;
            self.bottom_view = BottomViewMode::Data;
            self.query_result_sets.clear();
            self.sql_output_log.clear();
            self.persist_workspace(cx);
            cx.notify();
            return;
        }
        if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        }
        self.persist_workspace(cx);
        let new_active = self.active_tab;
        self.select_tab(new_active, window, cx);
    }

    pub fn toggle_pin_tab(&mut self, idx: usize, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(idx) {
            tab.pinned = !tab.pinned;
            self.status_message = if tab.pinned {
                format!("Aba '{}' fixada.", tab.title)
            } else {
                format!("Aba '{}' desafixada.", tab.title)
            };
            cx.notify();
        }
    }

    pub fn start_rename_tab(&mut self, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(idx) else {
            return;
        };
        let title = tab.title.clone();
        self.tab_rename_target = Some(idx);
        self.tab_rename_input.update(cx, |inp, cx| {
            inp.set_value(title, window, cx);
        });
        cx.notify();
    }

    pub fn close_rename_tab(&mut self, cx: &mut Context<Self>) {
        self.tab_rename_target = None;
        cx.notify();
    }

    pub fn submit_rename_tab(&mut self, cx: &mut Context<Self>) {
        let Some(idx) = self.tab_rename_target.take() else {
            return;
        };
        let new_title = self.tab_rename_input.read(cx).value().trim().to_string();
        if !new_title.is_empty()
            && let Some(tab) = self.tabs.get_mut(idx)
        {
            tab.title = new_title.clone();
            self.persist_workspace(cx);
            self.status_message = format!("Script renomeado para '{new_title}'.");
        }
        cx.notify();
    }

    pub fn count_active_sql_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
        else {
            return;
        };
        let stmt = statement_at_cursor(ed.read(cx))
            .trim()
            .trim_end_matches(';')
            .trim()
            .to_string();
        if stmt.is_empty() {
            return;
        }
        let count_sql = format!("SELECT COUNT(*) AS total_linhas FROM ({stmt}) AS _ferrum_cnt;");
        self.execute_sql_text(count_sql, window, cx);
    }

    pub fn run_sql_script_separate_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
        else {
            return;
        };
        let full = active_sql_or_selection(ed.read(cx));
        let stmts: Vec<String> = sql_statement_spans(&full)
            .into_iter()
            .map(|(_, _, s)| s)
            .collect();
        if stmts.is_empty() {
            return;
        }
        for sql in stmts {
            self.new_tab(window, cx);
            self.load_sql_into_active_tab(sql.clone(), window, cx);
        }
        self.run_sql(window, cx);
        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_qry.opened_sep_tabs").to_string();
        cx.notify();
    }

    fn transform_active_sql(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        f: impl FnOnce(&str) -> String,
        ok_msg: &str,
    ) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
            .cloned()
        else {
            return;
        };
        let selected = ed.read(cx).selected_text().to_string();
        if !selected.is_empty() {
            let transformed = f(&selected);
            let full = ed.read(cx).value().to_string();
            let updated = full.replacen(&selected, &transformed, 1);
            ed.update(cx, |state, cx| {
                state.set_value(updated, window, cx);
            });
        } else {
            let full = ed.read(cx).value().to_string();
            let updated = f(&full);
            ed.update(cx, |state, cx| {
                state.set_value(updated, window, cx);
            });
        }
        self.status_message = ok_msg.to_string();
        cx.notify();
    }

    pub fn morph_sql_delimited_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.transform_active_sql(
            window,
            cx,
            morph_delimited_list_sql,
            "Texto convertido em lista SQL delimitada.",
        );
    }

    pub fn trim_sql_whitespace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.transform_active_sql(
            window,
            cx,
            trim_sql_lines,
            ferrumdb_core::t(self.preferences.locale, "act_qry.trimmed_ws"),
        );
    }

    pub fn toggle_block_comment_active_sql(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.transform_active_sql(
            window,
            cx,
            toggle_block_comments,
            ferrumdb_core::t(self.preferences.locale, "act_qry.toggled_block_comment"),
        );
    }

    pub fn toggle_editor_word_wrap(&mut self, cx: &mut Context<Self>) {
        self.sql_word_wrap = !self.sql_word_wrap;
        self.status_message = if self.sql_word_wrap {
            "Quebra de linha no editor ativada.".to_string()
        } else {
            "Quebra de linha no editor desativada.".to_string()
        };
        cx.notify();
    }

    pub fn search_sql_on_web(&mut self, cx: &mut Context<Self>) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
        else {
            return;
        };
        let query = active_sql_or_selection(ed.read(cx));
        let snippet: String = query.split_whitespace().take(12).collect::<Vec<_>>().join("+");
        if snippet.is_empty() {
            return;
        }
        let url = format!("https://www.google.com/search?q={snippet}");
        let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
        self.status_message = "Pesquisa aberta no navegador.".to_string();
        cx.notify();
    }

    pub fn bind_active_script_to_current_connection(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(self.active_tab) else {
            return;
        };
        if !tab.is_script() {
            return;
        }
        if self.active_connection_id != ferrumdb_core::ConnectionId::default() {
            tab.connection_id = Some(self.active_connection_id);
            tab.schema_name = self.active_schema.clone();
            let conn_name = self
                .active_connection()
                .map(|c| c.name.clone())
                .unwrap_or_default();
            self.status_message = ferrumdb_core::tf(
                self.preferences.locale,
                "act_qry.script_bound",
                &[("name", &conn_name)],
            );
        }
        cx.notify();
    }

    pub fn load_sql_into_active_tab(
        &mut self,
        sql: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .tabs
            .get(self.active_tab)
            .is_some_and(|t| !t.is_script())
        {
            if let Some(script_idx) = self.tabs.iter().position(|t| t.is_script()) {
                self.active_tab = script_idx;
            } else {
                self.new_tab(window, cx);
            }
        }
        if let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|tab| tab.editor.as_ref())
            .cloned()
        {
            if !sql.is_empty() {
                self.sql_editor_open = true;
                self.sql_results_visible = false;
            }
            ed.update(cx, |editor, cx| {
                editor.set_value(sql, window, cx);
            });
            self.persist_workspace(cx);
            cx.notify();
        }
    }

    pub fn clear_active_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.load_sql_into_active_tab(String::new(), window, cx);
        self.status_message = "Editor limpo.".to_string();
        cx.notify();
    }

    pub fn insert_sql_template_into_active_tab(
        &mut self,
        template: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
            .cloned()
        else {
            return;
        };
        ed.update(cx, |state, cx| {
            let cur = state.value().to_string();
            let next = if cur.trim().is_empty() {
                template.to_string()
            } else if cur.ends_with('\n') {
                format!("{cur}\n{template}")
            } else {
                format!("{cur}\n\n{template}")
            };
            state.set_value(next, window, cx);
        });
        self.status_message = "Template SQL inserido no editor.".to_string();
        cx.notify();
    }

    pub fn explain_active_sql(&mut self, cx: &mut Context<Self>) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
        else {
            return;
        };
        let editor_ref = ed.read(cx);
        let sql = active_sql_or_selection(editor_ref);
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);

        let parsed = match parse_script(&sql, &driver) {
            Ok(stmts) => stmts,
            Err(err) => {
                self.status_message = format!("Erro de sintaxe: {err}");
                cx.notify();
                return;
            }
        };

        let Some(query_stmt) = parsed.into_iter().find(|s| s.kind == StatementKind::Query) else {
            self.status_message = "Nenhuma consulta SELECT encontrada para Explain.".to_string();
            cx.notify();
            return;
        };

        let explain_sql = ferrumdb_core::explain_sql_for_driver(&driver, &query_stmt.sql);
        let session = self.session.clone();
        self.background_loading_label = Some("Gerando Explain Plan...".to_string());
        cx.notify();

        let (tx, rx) = tokio::sync::oneshot::channel();
        self.rt.spawn(async move {
            let res = session.query(&explain_sql, Some(500)).await;
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.background_loading_label = None;
                    match res {
                        Ok(rs) => {
                            let nodes = ferrumdb_core::parse_explain_plan(&driver, &rs);
                            let total_nodes: usize =
                                nodes.iter().map(ferrumdb_core::ExplainPlanNode::count_nodes).sum();
                            let structured = ferrumdb_sql::structure_explain_result(&rs);
                            let rows = structured.row_count();
                            let ms = structured.stats.elapsed_ms;
                            app.explain_nodes = nodes;
                            app.result_table.update(cx, |table, cx| {
                                table.delegate_mut().set_result(structured);
                                table.refresh(cx);
                            });
                            app.sql_results_visible = true;
                            app.bottom_view = if app.explain_nodes.is_empty() {
                                crate::app::BottomViewMode::Data
                            } else {
                                crate::app::BottomViewMode::Explain
                            };
                            app.status_message = format!(
                                "Explain Plan: {} passos ({ms} ms)",
                                total_nodes.max(rows)
                            );
                        }
                        Err(err) => {
                            app.status_message = format!("Erro ao gerar Explain: {err}");
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn format_active_sql(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
            .cloned()
        else {
            return;
        };
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::PostgreSql);
        let raw = ed.read(cx).value().to_string();
        let formatted = ferrumdb_sql::format_sql_with_options(
            &raw,
            &driver,
            self.preferences.sql_uppercase_keywords,
        );
        ed.update(cx, |editor, cx| {
            editor.set_value(formatted, window, cx);
        });
        self.status_message = "SQL formatado.".to_string();
        cx.notify();
    }

    pub fn validate_active_sql_diagnostics(&mut self, cx: &mut Context<Self>) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
        else {
            return;
        };
        let sql = ed.read(cx).value().to_string();
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        self.sql_output_log.clear();
        match parse_script(&sql, &driver) {
            Ok(stmts) => {
                let msg = ferrumdb_core::tf(
                    self.preferences.locale,
                    "act_qry.syntax_valid",
                    &[("count", &stmts.len().to_string())],
                );
                self.sql_output_log.push(format!("[OK] {msg}"));
                self.status_message = msg;
            }
            Err(err) => {
                let msg = ferrumdb_core::tf(
                    self.preferences.locale,
                    "act_qry.sql_diag",
                    &[("err", &err.to_string())],
                );
                self.sql_output_log.push(format!("[ERRO] {msg}"));
                self.sql_results_visible = true;
                self.bottom_view = crate::app::BottomViewMode::Output;
                self.status_message = msg;
            }
        }
        cx.notify();
    }

    pub fn go_to_sql_object_definition(&mut self, cx: &mut Context<Self>) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
        else {
            return;
        };
        let state = ed.read(cx);
        let selected = state.selected_text().to_string();
        let full = state.value().to_string();
        let candidate = if !selected.trim().is_empty() {
            selected.trim().trim_matches('"').to_string()
        } else {
            extract_last_referenced_table(&full).unwrap_or_default()
        };
        let target_name = candidate.rsplit('.').next().unwrap_or(&candidate).trim();
        if let Some(tbl) = self
            .tables
            .iter()
            .find(|t| t.name.eq_ignore_ascii_case(target_name))
            .map(|t| t.name.clone())
        {
            self.load_table_structure(&tbl);
            self.sql_results_visible = true;
            self.bottom_view = crate::app::BottomViewMode::Structure;
            self.status_message = ferrumdb_core::tf(
                self.preferences.locale,
                "act_qry.def_opened",
                &[("table", &tbl)],
            );
        } else {
            self.status_message =
                ferrumdb_core::t(self.preferences.locale, "act_qry.select_table_for_def").to_string();
        }
        cx.notify();
    }
}

fn extract_last_referenced_table(sql: &str) -> Option<String> {
    let tokens: Vec<&str> = sql
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')' | ';'))
        .map(|s| s.trim_matches('"'))
        .filter(|s| !s.is_empty())
        .collect();
    let mut last = None;
    for i in 0..tokens.len() {
        let kw = tokens[i];
        if (kw.eq_ignore_ascii_case("FROM")
            || kw.eq_ignore_ascii_case("JOIN")
            || kw.eq_ignore_ascii_case("INTO")
            || kw.eq_ignore_ascii_case("UPDATE")
            || kw.eq_ignore_ascii_case("TABLE"))
            && let Some(&tbl) = tokens.get(i + 1)
        {
            last = Some(tbl.to_string());
        }
    }
    last
}

impl FerrumDbApp {

    pub fn open_sql_find(&mut self, replace: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.sql_find_open = true;
        self.sql_find_replace_open = replace;
        self.sql_find_match_index = 0;
        self.sql_find_input.update(cx, |input, cx| {
            input.focus(window, cx);
        });
        cx.notify();
    }

    pub fn close_sql_find(&mut self, cx: &mut Context<Self>) {
        self.sql_find_open = false;
        self.sql_find_replace_open = false;
        cx.notify();
    }

    pub fn sql_find_next(&mut self, cx: &mut Context<Self>) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
            .cloned()
        else {
            return;
        };
        let query = self.sql_find_input.read(cx).value().to_string();
        if query.is_empty() {
            return;
        }
        let text = ed.read(cx).value().to_string();
        let q_lower = query.to_lowercase();
        let count = text.to_lowercase().match_indices(&q_lower).count();
        let l = self.preferences.locale;
        if count == 0 {
            self.status_message = ferrumdb_core::tf(l, "act_qry.find_none", &[("query", &query)]);
        } else {
            self.sql_find_match_index = (self.sql_find_match_index + 1) % count;
            self.status_message = ferrumdb_core::tf(
                l,
                "act_qry.find_match",
                &[
                    ("current", &(self.sql_find_match_index + 1).to_string()),
                    ("total", &count.to_string()),
                    ("query", &query),
                ],
            );
        }
        cx.notify();
    }

    pub fn sql_replace_one(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
            .cloned()
        else {
            return;
        };
        let query = self.sql_find_input.read(cx).value().to_string();
        if query.is_empty() {
            return;
        }
        let replacement = self.sql_replace_input.read(cx).value().to_string();
        let text = ed.read(cx).value().to_string();
        if let Some((updated, next_idx)) =
            replace_nth_case_insensitive(&text, &query, &replacement, self.sql_find_match_index)
        {
            self.sql_find_match_index = next_idx;
            ed.update(cx, |editor, cx| {
                editor.set_value(updated, window, cx);
            });
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_qry.replace_one").to_string();
        } else {
            self.status_message = ferrumdb_core::tf(self.preferences.locale, "act_qry.find_none", &[("query", &query)]);
        }
        cx.notify();
    }

    pub fn sql_replace_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
            .cloned()
        else {
            return;
        };
        let query = self.sql_find_input.read(cx).value().to_string();
        if query.is_empty() {
            return;
        }
        let replacement = self.sql_replace_input.read(cx).value().to_string();
        let text = ed.read(cx).value().to_string();
        let (updated, count) = replace_all_case_insensitive(&text, &query, &replacement);
        if count > 0 {
            self.sql_find_match_index = 0;
            ed.update(cx, |editor, cx| {
                editor.set_value(updated, window, cx);
            });
            self.status_message = ferrumdb_core::tf(
                self.preferences.locale,
                "act_qry.replace_many",
                &[("count", &count.to_string())],
            );
        } else {
            self.status_message = ferrumdb_core::tf(self.preferences.locale, "act_qry.find_none", &[("query", &query)]);
        }
        cx.notify();
    }

    pub fn toggle_comment_active_sql(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
            .cloned()
        else {
            return;
        };
        let raw = ed.read(cx).value().to_string();
        let updated = toggle_sql_comments(&raw);
        ed.update(cx, |editor, cx| {
            editor.set_value(updated, window, cx);
        });
        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_qry.toggled_comments").to_string();
        cx.notify();
    }

    pub fn toggle_case_active_sql(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
            .cloned()
        else {
            return;
        };
        let raw = ed.read(cx).value().to_string();
        let updated = toggle_sql_case(&raw);
        ed.update(cx, |editor, cx| {
            editor.set_value(updated, window, cx);
        });
        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_qry.toggled_case").to_string();
        cx.notify();
    }

    pub fn set_max_rows_with_input(
        &mut self,
        max_rows: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let clamped = max_rows.max(1);
        self.max_rows = clamped;
        self.max_rows_input.update(cx, |input, cx| {
            input.set_value(clamped.to_string(), window, cx);
        });
        if self.selected_structure.is_some() {
            self.refresh_grid_data(cx);
        } else {
            self.status_message = format!("Limite de linhas ajustado para {clamped}.");
            cx.notify();
        }
    }

    pub fn apply_max_rows_from_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.max_rows_input.read(cx).value().trim().to_string();
        if let Ok(parsed) = raw.parse::<usize>()
            && parsed >= 1
        {
            if parsed != self.max_rows {
                self.set_max_rows_with_input(parsed, window, cx);
            }
        } else {
            let current = self.max_rows.to_string();
            self.max_rows_input.update(cx, |input, cx| {
                input.set_value(current, window, cx);
            });
            cx.notify();
        }
    }

    #[allow(dead_code)]
    pub fn set_result_filter(
        &mut self,
        filter_value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.result_filter.update(cx, |input, cx| {
            input.set_value(filter_value.clone(), window, cx);
        });
        self.status_message = format!("Filtro da grade: '{filter_value}'.");
        cx.notify();
    }

    pub fn run_sql(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
        else {
            return;
        };
        let sql = statement_at_cursor(ed.read(cx));
        self.execute_sql_text(sql, window, cx);
    }

    pub fn run_sql_script(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
        else {
            return;
        };
        let sql = active_sql_or_selection(ed.read(cx));
        self.execute_sql_text(sql, window, cx);
    }

    pub fn run_sql_in_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
        else {
            return;
        };
        let sql = statement_at_cursor(ed.read(cx));
        if sql.trim().is_empty() {
            return;
        }
        self.new_tab(window, cx);
        self.load_sql_into_active_tab(sql.clone(), window, cx);
        self.execute_sql_text(sql, window, cx);
    }

    pub fn run_sql_from_cursor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
        else {
            return;
        };
        let full = ed.read(cx).value().to_string();
        let cursor = ed.read(cx).cursor().min(full.len());
        let tail = full[cursor..].trim().to_string();
        if tail.is_empty() {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_qry.no_sql_after_cursor").to_string();
            cx.notify();
            return;
        }
        self.execute_sql_text(tail, window, cx);
    }

    pub fn jump_to_next_statement(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
            .cloned()
        else {
            return;
        };
        let full = ed.read(cx).value().to_string();
        let cursor = ed.read(cx).cursor().min(full.len());
        let spans = sql_statement_spans(&full);
        if let Some((start, _, _)) = spans.into_iter().find(|(start, _, _)| *start > cursor) {
            self.jump_editor_to_offset(start, window, cx);
        } else {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_qry.at_last_stmt").to_string();
            cx.notify();
        }
    }

    pub fn jump_to_prev_statement(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
            .cloned()
        else {
            return;
        };
        let full = ed.read(cx).value().to_string();
        let cursor = ed.read(cx).cursor().min(full.len());
        let spans = sql_statement_spans(&full);
        if let Some((start, _, _)) = spans.into_iter().rev().find(|(start, _, _)| *start < cursor) {
            self.jump_editor_to_offset(start, window, cx);
        } else {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_qry.at_first_stmt").to_string();
            cx.notify();
        }
    }

    pub fn jump_editor_to_offset(
        &mut self,
        offset: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
            .cloned()
        else {
            return;
        };
        let text = ed.read(cx).value().to_string();
        let (line, character) = byte_offset_to_line_col(&text, offset);
        ed.update(cx, |state, cx| {
            state.set_cursor_position(
                gpui_kit::component::input::Position { line, character },
                window,
                cx,
            );
        });
        cx.notify();
    }

    pub fn toggle_stop_on_error(&mut self, cx: &mut Context<Self>) {
        self.stop_on_error = !self.stop_on_error;
        self.status_message = if self.stop_on_error {
            ferrumdb_core::t(self.preferences.locale, "act_qry.stop_on_error_on").to_string()
        } else {
            ferrumdb_core::t(self.preferences.locale, "act_qry.stop_on_error_off").to_string()
        };
        cx.notify();
    }

    pub fn toggle_editor_side_panel(
        &mut self,
        panel: crate::app::EditorSidePanel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.editor_side_panel == panel {
            self.editor_side_panel = crate::app::EditorSidePanel::None;
        } else {
            self.editor_side_panel = panel;
            if panel == crate::app::EditorSidePanel::Variables {
                self.refresh_editor_var_inputs(window, cx);
            }
        }
        cx.notify();
    }

    pub fn refresh_editor_var_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::component::input::InputState;
        let sql = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
            .map(|ed| ed.read(cx).value().to_string())
            .unwrap_or_default();
        let mut names = crate::param_dialog::extract_sql_parameters(&sql);
        for k in self.param_last_values.keys() {
            if !names.contains(k) {
                names.push(k.clone());
            }
        }
        names.sort();
        self.editor_var_inputs = names
            .into_iter()
            .map(|name| {
                let val = self.param_last_values.get(&name).cloned().unwrap_or_default();
                let st = cx.new(|cx| {
                    let mut input = InputState::new(window, cx).placeholder("Valor ou NULL...");
                    if !val.is_empty() {
                        input.set_value(val, window, cx);
                    }
                    input
                });
                (name, st)
            })
            .collect();
    }

    pub fn apply_editor_variables(&mut self, cx: &mut Context<Self>) {
        for (name, input) in &self.editor_var_inputs {
            let val = input.read(cx).value().to_string();
            if val.is_empty() {
                self.param_last_values.remove(name);
            } else {
                self.param_last_values.insert(name.clone(), val);
            }
        }
        self.status_message = ferrumdb_core::tf(
            self.preferences.locale,
            "act_qry.vars_updated",
            &[("count", &self.param_last_values.len().to_string())],
        );
        cx.notify();
    }

    pub fn clear_editor_variables(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.param_last_values.clear();
        self.refresh_editor_var_inputs(window, cx);
        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_qry.vars_cleared").to_string();
        cx.notify();
    }

    fn execute_sql_text(&mut self, sql: String, window: &mut Window, cx: &mut Context<Self>) {
        let params = crate::param_dialog::extract_sql_parameters(&sql);
        if !params.is_empty() {
            use gpui_kit::Focusable as _;
            use gpui_kit::component::input::InputState;
            let mut inputs = Vec::with_capacity(params.len());
            for name in params {
                let prev = self.param_last_values.get(&name).cloned().unwrap_or_default();
                let state = cx.new(|cx| {
                    let mut st = InputState::new(window, cx).placeholder("Valor ou NULL...");
                    if !prev.is_empty() {
                        st.set_value(prev, window, cx);
                    }
                    st
                });
                inputs.push((name, state));
            }
            if let Some((_, first)) = inputs.first() {
                let handle = first.read(cx).focus_handle(cx);
                window.focus(&handle, cx);
            }
            self.param_pending_sql = sql;
            self.param_inputs = inputs;
            self.param_modal_open = true;
            cx.notify();
            return;
        }
        self.execute_sql_resolved(sql, cx);
    }

    pub fn close_param_modal(&mut self, cx: &mut Context<Self>) {
        self.param_modal_open = false;
        self.param_pending_sql.clear();
        self.param_inputs.clear();
        cx.notify();
    }

    pub fn submit_param_modal(&mut self, cx: &mut Context<Self>) {
        for (name, input) in &self.param_inputs {
            let val = input.read(cx).value().to_string();
            self.param_last_values.insert(name.clone(), val);
        }
        let resolved = crate::param_dialog::substitute_sql_parameters(
            &self.param_pending_sql,
            &self.param_last_values,
        );
        self.param_modal_open = false;
        self.param_pending_sql.clear();
        self.param_inputs.clear();
        self.execute_sql_resolved(resolved, cx);
    }

    pub fn cancel_running_query(&mut self, cx: &mut Context<Self>) {
        if let Some(cursor) = self.active_query_cursor.take() {
            self.rt.spawn(async move {
                let mut guard = cursor.lock().await;
                let _ = guard.close().await;
            });
        }
        if let Some(tx) = self.query_cancel_tx.take() {
            let _ = tx.send(());
            let session = self.session.clone();
            self.rt.spawn(async move {
                let _ = session.cancel_query().await;
            });
            self.query_running = false;
            self.status_message = "Cancelando consulta...".to_string();
            cx.notify();
        }
    }

    fn execute_sql_resolved(&mut self, sql: String, cx: &mut Context<Self>) {
        if self.query_running {
            self.status_message =
                ferrumdb_core::t(self.preferences.locale, "act_qry.query_already_running").to_string();
            cx.notify();
            return;
        }
        let conn_name = self
            .active_connection()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Unknown".to_string());
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        let is_read_only = self.active_connection().is_some_and(|c| c.read_only);
        let block_ddl = self.active_connection().is_some_and(|c| c.block_ddl);
        let block_dml = self.active_connection().is_some_and(|c| c.block_dml);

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

        for stmt in &parsed {
            if is_read_only && matches!(stmt.kind, StatementKind::Dml | StatementKind::Ddl) {
                let msg =
                    ferrumdb_core::t(self.preferences.locale, "act_qry.ro_blocked").to_string();
                self.sql_output_log.clear();
                self.sql_output_log.push(format!("[BLOQUEADO] {msg}"));
                self.status_message = msg;
                cx.notify();
                return;
            }
            if block_ddl && matches!(stmt.kind, StatementKind::Ddl) {
                let msg = ferrumdb_core::t(self.preferences.locale, "act_qry.ddl_blocked").to_string();
                self.sql_output_log.clear();
                self.sql_output_log.push(format!("[BLOQUEADO] {msg}"));
                self.status_message = msg;
                cx.notify();
                return;
            }
            if block_dml && matches!(stmt.kind, StatementKind::Dml) {
                let msg = ferrumdb_core::t(self.preferences.locale, "act_qry.dml_blocked").to_string();
                self.sql_output_log.clear();
                self.sql_output_log.push(format!("[BLOQUEADO] {msg}"));
                self.status_message = msg;
                cx.notify();
                return;
            }
        }

        let is_production = self
            .active_connection()
            .is_some_and(|c| c.connection_type == ConnectionType::Prod);
        if let Some((title, subtitle)) = detect_sql_confirmation_reason(
            &parsed,
            is_production,
            self.preferences.confirm_destructive_ddl,
            self.preferences.confirm_prod_sql,
            self.preferences.locale,
        ) {
            let l = self.preferences.locale;
            let preview: String = sql.chars().take(600).collect();
            self.action_confirm_modal = Some(ActionConfirmModalState {
                title: title.to_string(),
                subtitle: ferrumdb_core::tf(
                    l,
                    "act_qry.confirm_conn_suffix",
                    &[("subtitle", subtitle), ("name", &conn_name)],
                ),
                detail: preview,
                confirm_label: "Executar mesmo assim".to_string(),
                action: PendingConfirmAction::RunSql { sql },
            });
            cx.notify();
            return;
        }

        self.execute_sql_resolved_unchecked(sql, parsed, cx);
    }

    pub fn confirm_action_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(modal) = self.action_confirm_modal.take() else {
            return;
        };
        match modal.action {
            PendingConfirmAction::RunSql { sql } => {
                let driver = self
                    .active_connection()
                    .map(|c| c.driver.clone())
                    .unwrap_or(DriverKind::Sqlite);
                if let Ok(parsed) = parse_script(&sql, &driver) {
                    self.execute_sql_resolved_unchecked(sql, parsed, cx);
                }
            }
            PendingConfirmAction::CloseDirtyTab { tab_idx } => {
                self.close_tab_confirmed(tab_idx, window, cx);
            }
            PendingConfirmAction::OverwriteExportFile => {
                self.execute_export_modal_save_file(window, cx);
            }
            PendingConfirmAction::TruncateTable { table_name } => {
                self.truncate_table_confirmed(&table_name, cx);
            }
            PendingConfirmAction::DropTable { table_name } => {
                self.drop_table_confirmed(&table_name, cx);
            }
            PendingConfirmAction::DropView { view_name } => {
                self.drop_view_confirmed(&view_name, cx);
            }
            PendingConfirmAction::ClearHistory => {
                self.clear_history(cx);
            }
            PendingConfirmAction::ResetUserSettings => {
                self.reset_user_settings(window, cx);
            }
        }
    }

    pub fn cancel_action_modal(&mut self, cx: &mut Context<Self>) {
        self.action_confirm_modal = None;
        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_qry.op_cancelled").to_string();
        cx.notify();
    }

    fn execute_sql_resolved_unchecked(
        &mut self,
        sql: String,
        parsed: Vec<ParsedStatement>,
        cx: &mut Context<Self>,
    ) {
        let conn_name = self
            .active_connection()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "Unknown".to_string());
        if let Some(prev_cursor) = self.active_query_cursor.take() {
            self.rt.spawn(async move {
                let mut guard = prev_cursor.lock().await;
                let _ = guard.close().await;
            });
        }
        let session = self.session.clone();
        let limit = self.max_rows.max(1);
        let stop_on_error = self.stop_on_error;
        let exec_locale = self.preferences.locale;
        let (cancel_tx, mut cancel_rx) = tokio::sync::oneshot::channel::<()>();
        let (progress_tx, mut progress_rx) =
            tokio::sync::mpsc::unbounded_channel::<AsyncQueryProgress>();
        let (done_tx, mut done_rx) = tokio::sync::oneshot::channel::<AsyncSqlOutcome>();

        self.query_running = true;
        self.query_cancel_tx = Some(cancel_tx);
        self.sql_output_log.clear();
        self.status_message = "Executando SQL...".to_string();
        cx.notify();

        let sql_for_history = sql.clone();
        self.rt.spawn(async move {
            let work = async move {
                let mut result_sets: Vec<(String, ResultSet)> = Vec::new();
                let mut logs: Vec<String> = Vec::new();
                let mut total_affected = 0u64;
                let mut total_ms = 0u64;
                let mut ran_ddl = false;
                let mut first_error: Option<String> = None;
                let mut next_cursor = None;

                let total_stmts = parsed.len();
                for (stmt_idx, stmt) in parsed.into_iter().enumerate() {
                    if total_stmts > 1 {
                        let _ = progress_tx.send(AsyncQueryProgress {
                            rows_so_far: 0,
                            elapsed_ms: total_ms,
                            status_label: Some(ferrumdb_core::tf(
                                exec_locale,
                                "act_qry.exec_progress",
                                &[
                                    ("current", &(stmt_idx + 1).to_string()),
                                    ("total", &total_stmts.to_string()),
                                ],
                            )),
                            partial: None,
                        });
                    }
                    if stmt.kind == StatementKind::Ddl {
                        ran_ddl = true;
                    }
                    match stmt.kind {
                        StatementKind::Query => {
                            let started = std::time::Instant::now();
                            match session.open_cursor(&stmt.sql, 200).await {
                                Ok(mut cursor) => {
                                    let columns = cursor.columns().to_vec();
                                    let mut rows = Vec::new();
                                    let mut truncated = false;
                                    let mut stream_err = None;

                                    loop {
                                        let remaining = limit.saturating_sub(rows.len());
                                        if remaining == 0 {
                                            truncated = true;
                                            break;
                                        }
                                        let batch_req = remaining.min(200);
                                        match cursor.fetch_next(batch_req).await {
                                            Ok(batch) if batch.is_empty() => break,
                                            Ok(batch) => {
                                                rows.extend(batch);
                                                let elapsed_ms = started.elapsed().as_millis() as u64;
                                                let _ = progress_tx.send(AsyncQueryProgress {
                                                    rows_so_far: rows.len(),
                                                    elapsed_ms,
                                                    status_label: None,
                                                    partial: Some(ResultSet {
                                                        columns: columns.clone(),
                                                        rows: rows.clone(),
                                                        stats: ferrumdb_core::ExecutionStats {
                                                            rows_affected: 0,
                                                            elapsed_ms,
                                                        },
                                                        truncated: rows.len() >= limit,
                                                    }),
                                                });
                                            }
                                            Err(err) => {
                                                stream_err = Some(err);
                                                break;
                                            }
                                        }
                                    }

                                    if let Some(err) = stream_err {
                                        let _ = cursor.close().await;
                                        logs.push(format!("[ERRO] {err}"));
                                        if stop_on_error {
                                            return AsyncSqlOutcome {
                                                conn_name,
                                                sql: sql_for_history,
                                                result_sets,
                                                logs,
                                                total_affected,
                                                total_ms,
                                                ran_ddl,
                                                error: Some(format!("Erro na consulta: {err}")),
                                                cancelled: false,
                                                next_cursor: None,
                                            };
                                        }
                                        if first_error.is_none() {
                                            first_error = Some(format!("Erro na consulta: {err}"));
                                        }
                                    } else {
                                        let ms = started.elapsed().as_millis() as u64;
                                        total_ms += ms;
                                        let row_count = rows.len();
                                        let idx = result_sets.len() + 1;
                                        logs.push(format!(
                                            "[OK] Consulta #{idx}: {row_count} linha(s) em {ms} ms — {}",
                                            stmt.sql.lines().next().unwrap_or("")
                                        ));
                                        result_sets.push((
                                            format!("Resultado {idx}"),
                                            ResultSet {
                                                columns,
                                                rows,
                                                stats: ferrumdb_core::ExecutionStats {
                                                    rows_affected: 0,
                                                    elapsed_ms: ms,
                                                },
                                                truncated,
                                            },
                                        ));
                                        if truncated {
                                            next_cursor = Some(std::sync::Arc::new(
                                                tokio::sync::Mutex::new(cursor),
                                            ));
                                        } else {
                                            let _ = cursor.close().await;
                                        }
                                    }
                                }
                                Err(err) => {
                                    logs.push(format!("[ERRO] {err}"));
                                    if stop_on_error {
                                        return AsyncSqlOutcome {
                                            conn_name,
                                            sql: sql_for_history,
                                            result_sets,
                                            logs,
                                            total_affected,
                                            total_ms,
                                            ran_ddl,
                                            error: Some(format!("Erro na consulta: {err}")),
                                            cancelled: false,
                                            next_cursor: None,
                                        };
                                    }
                                    if first_error.is_none() {
                                        first_error = Some(format!("Erro na consulta: {err}"));
                                    }
                                }
                            }
                        }
                        _ => match session.execute(&stmt.sql).await {
                            Ok(stats) => {
                                total_affected += stats.rows_affected;
                                total_ms += stats.elapsed_ms;
                                logs.push(format!(
                                    "[OK] {} linha(s) afetada(s) em {} ms — {}",
                                    stats.rows_affected,
                                    stats.elapsed_ms,
                                    stmt.sql.lines().next().unwrap_or("")
                                ));
                            }
                            Err(err) => {
                                logs.push(format!("[ERRO] {err}"));
                                if stop_on_error {
                                    return AsyncSqlOutcome {
                                        conn_name,
                                        sql: sql_for_history,
                                        result_sets,
                                        logs,
                                        total_affected,
                                        total_ms,
                                        ran_ddl,
                                        error: Some(format!("Erro ao executar: {err}")),
                                        cancelled: false,
                                        next_cursor: None,
                                    };
                                }
                                if first_error.is_none() {
                                    first_error = Some(format!("Erro ao executar: {err}"));
                                }
                            }
                        },
                    }
                }

                let no_results = result_sets.is_empty();
                AsyncSqlOutcome {
                    conn_name,
                    sql: sql_for_history,
                    result_sets,
                    logs,
                    total_affected,
                    total_ms,
                    ran_ddl,
                    error: if no_results {
                        first_error
                    } else {
                        None
                    },
                    cancelled: false,
                    next_cursor,
                }
            };

            let outcome = tokio::select! {
                _ = &mut cancel_rx => AsyncSqlOutcome {
                    conn_name: String::new(),
                    sql: String::new(),
                    result_sets: Vec::new(),
                    logs: vec![
                        ferrumdb_core::t(exec_locale, "act_qry.log_cancelled").to_string(),
                    ],
                    total_affected: 0,
                    total_ms: 0,
                    ran_ddl: false,
                    error: None,
                    cancelled: true,
                    next_cursor: None,
                },
                res = work => res,
            };
            let _ = done_tx.send(outcome);
        });

        cx.spawn(async move |this, cx| {
            loop {
                tokio::select! {
                    maybe_prog = progress_rx.recv() => {
                        if let Some(prog) = maybe_prog {
                            let _ = this.update(cx, |app, cx| {
                                if app.query_running {
                                    app.status_message = prog.status_label.unwrap_or_else(|| {
                                        format!(
                                            "Executando... {} linha(s) ({} ms)",
                                            prog.rows_so_far, prog.elapsed_ms
                                        )
                                    });
                                    if let Some(partial_rs) = prog.partial {
                                        app.sql_results_visible = true;
                                        app.bottom_view = crate::app::BottomViewMode::Data;
                                        app.result_table.update(cx, |table, cx| {
                                            table.delegate_mut().set_result(partial_rs);
                                            table.refresh(cx);
                                        });
                                    }
                                    cx.notify();
                                }
                            });
                        }
                    }
                    res = &mut done_rx => {
                        if let Ok(outcome) = res {
                            let _ = this.update(cx, |app, cx| {
                                app.finish_async_sql(outcome, cx);
                            });
                        }
                        break;
                    }
                }
            }
        })
        .detach();
    }

    fn finish_async_sql(&mut self, mut outcome: AsyncSqlOutcome, cx: &mut Context<Self>) {
        self.query_running = false;
        self.query_cancel_tx = None;
        self.active_query_cursor = outcome.next_cursor.take();
        self.sql_output_log = outcome.logs;

        if outcome.cancelled {
            self.sql_stats = Some(crate::app::QueryExecutionStats {
                conn_name: outcome.conn_name,
                result_sets: 0,
                rows_returned: 0,
                rows_affected: 0,
                elapsed_ms: outcome.total_ms,
                status: "Cancelado".to_string(),
            });
            if self.preferences.sql_open_output_on_msg {
                self.sql_results_visible = true;
                self.bottom_view = crate::app::BottomViewMode::Output;
            }
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_qry.status_cancelled").to_string();
            cx.notify();
            return;
        }

        if let Some(err_msg) = outcome.error {
            self.sql_stats = Some(crate::app::QueryExecutionStats {
                conn_name: outcome.conn_name.clone(),
                result_sets: 0,
                rows_returned: 0,
                rows_affected: 0,
                elapsed_ms: outcome.total_ms,
                status: format!("Erro: {err_msg}"),
            });
            self.record_history(
                &outcome.conn_name,
                &outcome.sql,
                outcome.total_ms,
                0,
                false,
                Some(err_msg.clone()),
            );
            if self.preferences.sql_open_output_on_msg {
                self.sql_results_visible = true;
                self.bottom_view = crate::app::BottomViewMode::Output;
            }
            self.status_message = err_msg;
            cx.notify();
            return;
        }

        let total_rows_returned: usize = outcome
            .result_sets
            .iter()
            .map(|(_, rs)| rs.row_count())
            .sum();
        self.sql_stats = Some(crate::app::QueryExecutionStats {
            conn_name: outcome.conn_name.clone(),
            result_sets: outcome.result_sets.len(),
            rows_returned: total_rows_returned,
            rows_affected: outcome.total_affected,
            elapsed_ms: outcome.total_ms,
            status: "Sucesso".to_string(),
        });

        if self
            .active_connection()
            .is_some_and(|c| c.auto_begin_transaction)
            && (outcome.total_affected > 0 || outcome.ran_ddl)
        {
            self.tx_pending_count += 1;
            let preview = outcome.sql.lines().next().unwrap_or("").trim();
            self.tx_log.push(format!(
                "[PENDENTE #{}] {} linha(s) afetada(s) — {preview}",
                self.tx_pending_count, outcome.total_affected
            ));
        }

        let max_result_tabs = self.preferences.sql_max_result_tabs.max(1);
        let first_new_rs = if self.preferences.sql_replace_active_result_tab
            || self.query_result_sets.is_empty()
            || outcome.result_sets.is_empty()
        {
            if !outcome.result_sets.is_empty() {
                self.query_result_sets = outcome.result_sets;
                if self.query_result_sets.len() > max_result_tabs {
                    self.query_result_sets.truncate(max_result_tabs);
                }
                self.active_result_tab = 0;
            }
            self.query_result_sets
                .get(self.active_result_tab)
                .map(|(_, rs)| rs.clone())
        } else {
            let new_start = self.query_result_sets.len();
            self.query_result_sets.extend(outcome.result_sets);
            self.active_result_tab = new_start;
            if self.query_result_sets.len() > max_result_tabs {
                let excess = self.query_result_sets.len() - max_result_tabs;
                self.query_result_sets.drain(0..excess);
                self.active_result_tab = self.active_result_tab.saturating_sub(excess);
            }
            self.query_result_sets
                .get(self.active_result_tab)
                .map(|(_, rs)| rs.clone())
        };

        if let Some(first_rs) = first_new_rs.filter(|_| total_rows_returned > 0 || self.sql_stats.as_ref().is_some_and(|s| s.result_sets > 0)) {
            let rows = first_rs.row_count();
            let truncated_note = if first_rs.truncated {
                format!(" (limitado a {})", self.max_rows)
            } else {
                String::new()
            };
            self.record_history(
                &outcome.conn_name,
                &outcome.sql,
                outcome.total_ms,
                rows,
                true,
                None,
            );
            let has_more = first_rs.truncated || self.active_query_cursor.is_some();
            self.result_table.update(cx, |table, cx| {
                table.delegate_mut().set_row_offset(0);
                table.delegate_mut().set_result(first_rs);
                table.delegate_mut().set_has_more(has_more);
                table.refresh(cx);
            });
            self.sql_results_visible = true;
            self.bottom_view = crate::app::BottomViewMode::Data;
            self.status_message = format!(
                "{rows} linhas retornadas em {} ms{truncated_note}",
                outcome.total_ms
            );
        } else {
            self.record_history(
                &outcome.conn_name,
                &outcome.sql,
                outcome.total_ms,
                outcome.total_affected as usize,
                true,
                None,
            );
            if self.preferences.sql_open_output_on_msg {
                self.sql_results_visible = true;
                self.bottom_view = crate::app::BottomViewMode::Output;
            }
            self.status_message = format!(
                "{} linhas afetadas em {} ms",
                outcome.total_affected, outcome.total_ms
            );
        }

        self.refresh_tables();
        if outcome.ran_ddl && self.bottom_view == crate::app::BottomViewMode::Erd {
            self.load_erd_diagram(cx);
        }
        self.persist_workspace(cx);
        cx.notify();
    }

    pub fn reopen_last_closed_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((title, sql, project)) = self.closed_tabs_history.pop() else {
            self.status_message = "Nenhuma aba fechada recentemente para reabrir.".to_string();
            cx.notify();
            return;
        };
        self.new_tab(window, cx);
        let idx = self.active_tab;
        if let Some(tab) = self.tabs.get_mut(idx) {
            tab.title = title.clone();
            tab.project = project;
            if let Some(ed) = tab.editor.as_ref() {
                ed.update(cx, |editor, cx| editor.set_value(sql, window, cx));
            }
        }
        self.persist_workspace(cx);
        self.status_message = format!("Aba '{title}' reaberta.");
        cx.notify();
    }

    pub fn request_clear_history(&mut self, cx: &mut Context<Self>) {
        let loc = self.preferences.locale;
        let count_str = self.history.entries().len().to_string();
        self.action_confirm_modal = Some(ActionConfirmModalState {
            title: ferrumdb_core::t(loc, "help.clear_hist.title").to_string(),
            subtitle: ferrumdb_core::t(loc, "help.clear_hist.sub").to_string(),
            detail: ferrumdb_core::tf(loc, "help.clear_hist.detail", &[("count", &count_str)]),
            confirm_label: ferrumdb_core::t(loc, "help.clear_hist.confirm").to_string(),
            action: PendingConfirmAction::ClearHistory,
        });
        cx.notify();
    }

    pub fn request_reset_user_settings(&mut self, cx: &mut Context<Self>) {
        let loc = self.preferences.locale;
        self.action_confirm_modal = Some(ActionConfirmModalState {
            title: ferrumdb_core::t(loc, "help.reset.title").to_string(),
            subtitle: ferrumdb_core::t(loc, "help.reset.sub").to_string(),
            detail: ferrumdb_core::t(loc, "help.reset.detail").to_string(),
            confirm_label: ferrumdb_core::t(loc, "help.reset.confirm").to_string(),
            action: PendingConfirmAction::ResetUserSettings,
        });
        cx.notify();
    }

    pub fn clear_history(&mut self, cx: &mut Context<Self>) {
        self.history.clear();
        let _ = self.history.save_to_path(&self.history_path);
        self.status_message = ferrumdb_core::t(self.preferences.locale, "status.history_cleared").to_string();
        cx.notify();
    }

    pub fn commit_transaction(&mut self, cx: &mut Context<Self>) {
        let ok_msg = ferrumdb_core::t(self.preferences.locale, "status.tx_committed").to_string();
        self.run_tx_command("COMMIT", &ok_msg, cx);
    }

    pub fn rollback_transaction(&mut self, cx: &mut Context<Self>) {
        let ok_msg = ferrumdb_core::t(self.preferences.locale, "status.tx_rolled_back").to_string();
        self.run_tx_command("ROLLBACK", &ok_msg, cx);
        self.refresh_tables();
    }

    pub fn toggle_auto_commit(&mut self, cx: &mut Context<Self>) {
        let Some(conn) = self
            .connections
            .iter_mut()
            .find(|c| c.id == self.active_connection_id)
        else {
            return;
        };
        let conn_name = conn.name.clone();
        conn.auto_begin_transaction = !conn.auto_begin_transaction;
        let manual = conn.auto_begin_transaction;
        let _ = self.store.save(&self.connections);
        if manual {
            let _ = self.rt.block_on(self.session.execute("BEGIN"));
            if self.preferences.qm_log_transactions {
                self.tx_log.push("[TX] BEGIN (modo manual ativado)".to_string());
                self.record_history(&conn_name, "BEGIN", 0, 0, true, None);
            }
            self.status_message = ferrumdb_core::t(self.preferences.locale, "status.tx_manual_on").to_string();
        } else {
            let _ = self.rt.block_on(self.session.execute("COMMIT"));
            self.tx_pending_count = 0;
            if self.preferences.qm_log_transactions {
                self.tx_log.push("[TX] COMMIT (auto-commit ativado)".to_string());
                self.record_history(&conn_name, "COMMIT", 0, 0, true, None);
            }
            self.status_message = ferrumdb_core::t(self.preferences.locale, "status.tx_auto_on").to_string();
        }
        cx.notify();
    }

    fn run_tx_command(&mut self, sql: &str, ok_msg: &str, cx: &mut Context<Self>) {
        let (conn_name, auto_begin) = self
            .active_connection()
            .map(|c| (c.name.clone(), c.auto_begin_transaction))
            .unwrap_or_else(|| ("default".to_string(), false));
        match self.rt.block_on(self.session.execute(sql)) {
            Ok(_) => {
                self.tx_pending_count = 0;
                if self.preferences.qm_log_transactions {
                    self.tx_log.push(format!("[TX] {sql} — {ok_msg}"));
                    self.record_history(&conn_name, sql, 0, 0, true, None);
                }
                if auto_begin {
                    let _ = self.rt.block_on(self.session.execute("BEGIN"));
                    if self.preferences.qm_log_transactions {
                        self.tx_log.push(
                            ferrumdb_core::t(self.preferences.locale, "act_qry.tx_begin").to_string(),
                        );
                        self.record_history(&conn_name, "BEGIN", 0, 0, true, None);
                    }
                    self.status_message = ferrumdb_core::tf(
                        self.preferences.locale,
                        "act_qry.tx_started_suffix",
                        &[("ok_msg", ok_msg)],
                    );
                } else {
                    self.status_message = ok_msg.to_string();
                }
            }
            Err(err) => {
                let err_msg = err.to_string();
                self.tx_log.push(format!("[TX ERRO] {sql}: {err_msg}"));
                if self.preferences.qm_log_transactions {
                    self.record_history(&conn_name, sql, 0, 0, false, Some(err_msg.clone()));
                }
                self.status_message = format!("Erro em {sql}: {err_msg}");
            }
        }
        cx.notify();
    }

    pub fn persist_workspace(&self, cx: &App) {
        let tabs: Vec<SavedTab> = self
            .tabs
            .iter()
            .filter_map(|t| {
                t.editor.as_ref().map(|ed| SavedTab {
                    title: t.title.clone(),
                    sql: ed.read(cx).value().to_string(),
                    project: t.project.clone(),
                })
            })
            .collect();
        let mut open_tables: Vec<SavedTableTab> = self
            .tabs
            .iter()
            .filter_map(|t| match &t.kind {
                crate::tabs::TabKind::Table { table_name, query } => Some(SavedTableTab {
                    table_name: table_name.clone(),
                    query: query.clone(),
                    connection_id: Some(
                        t.connection_id
                            .unwrap_or(self.active_connection_id)
                            .0
                            .to_string(),
                    ),
                    schema_name: t
                        .schema_name
                        .clone()
                        .or_else(|| self.active_schema.clone()),
                }),
                _ => None,
            })
            .collect();
        for pending in &self.pending_restore_tables {
            if !open_tables
                .iter()
                .any(|t| t.table_name == pending.table_name && t.connection_id == pending.connection_id)
            {
                open_tables.push(pending.clone());
            }
        }
        let mut project_erd_diagrams = self.project_erd_diagrams.clone();
        project_erd_diagrams.insert(self.active_project.clone(), self.erd_positions.clone());
        let snap = WorkspaceSnapshot {
            tabs,
            open_tables,
            active_tab: self.active_tab,
            projects: self.projects.clone(),
            active_project: Some(self.active_project.clone()),
            last_connection_id: (self.active_connection_id != ferrumdb_core::ConnectionId::default())
                .then(|| self.active_connection_id.0.to_string()),
            erd_positions: self.erd_positions.clone(),
            project_erd_diagrams,
            dashboard_widgets: self.dashboard_widgets.clone(),
            dashboard_refresh_secs: self.dashboard_refresh_secs,
            layout_preset: self.layout_preset,
            sidebar_open: None,
            sql_editor_open: Some(self.sql_editor_open),
            sql_results_visible: Some(self.sql_results_visible),
            main_sidebar_width: Some(self.main_sidebar_width),
            left_drawer_height: Some(self.left_drawer_height),
            sql_editor_height: Some(self.sql_editor_height),
            value_panel_width: Some(self.value_panel_width),
            dismissed_update_version: self.dismissed_update_version.clone(),
        };
        let scripts_root = ferrumdb_core::default_scripts_dir();
        for tab in &snap.tabs {
            let proj = tab.project.as_deref().unwrap_or("General");
            let proj_dir = scripts_root.join(ferrumdb_core::sanitize_script_filename(proj));
            if std::fs::create_dir_all(&proj_dir).is_ok() {
                let fname = format!("{}.sql", ferrumdb_core::sanitize_script_filename(&tab.title));
                let _ = std::fs::write(proj_dir.join(fname), &tab.sql);
            }
        }
        let _ = self.workspace_store.save(&snap);
    }

    pub fn toggle_history_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = ferrumdb_core::t(self.preferences.locale, "act_qry.exec_log_title");
        self.open_workbench_view(title, BottomViewMode::ExecutionLog, window, cx);
    }

    pub fn copy_text_to_clipboard(&mut self, text: String, label: &str, cx: &mut Context<Self>) {
        let bytes = text.len();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.status_message = format!("{label} ({bytes} bytes)");
        cx.notify();
    }

    pub fn export_current_csv(&mut self, cx: &mut Context<Self>) {
        let result = self.result_table.read(cx).delegate().result().clone();
        let opts = CsvExportOptions {
            delimiter: if self.preferences.csv_delimiter_comma { ',' } else { ';' },
            ..Default::default()
        };
        let csv_text = export_csv_with_options(&result, &opts);
        let msg = ferrumdb_core::t(self.preferences.locale, "act_qry.csv_copied");
        self.copy_text_to_clipboard(csv_text, msg, cx);
    }

    pub fn save_current_csv(&mut self, cx: &mut Context<Self>) {
        self.open_export_modal(ExportFormat::Csv, cx);
    }

    pub fn save_current_json(&mut self, cx: &mut Context<Self>) {
        self.open_export_modal(ExportFormat::Json, cx);
    }

    pub fn save_current_markdown(&mut self, cx: &mut Context<Self>) {
        self.open_export_modal(ExportFormat::Markdown, cx);
    }

    pub fn open_export_modal(&mut self, format: ExportFormat, cx: &mut Context<Self>) {
        if self.active_connection().is_some_and(|c| c.block_export) {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_qry.export_blocked").to_string();
            cx.notify();
            return;
        }
        let table_name = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.clone())
            .unwrap_or_else(|| "exported_table".to_string());
        self.export_modal.format = format;
        self.export_modal.delimiter = if self.preferences.csv_delimiter_comma { ',' } else { ';' };
        self.export_modal.table_name = table_name;
        self.export_modal.open = true;
        cx.notify();
    }

    pub fn close_export_modal(&mut self, cx: &mut Context<Self>) {
        self.export_modal.open = false;
        cx.notify();
    }

    pub fn set_export_format(&mut self, format: ExportFormat, cx: &mut Context<Self>) {
        self.export_modal.format = format;
        if let Some(ref mut path) = self.export_modal.target_path {
            path.set_extension(format.extension());
        }
        cx.notify();
    }

    pub fn choose_export_target_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let start_dir = self
            .export_modal
            .target_path
            .as_ref()
            .and_then(|p| p.parent())
            .map(std::path::Path::to_path_buf)
            .or_else(|| {
                std::env::var("HOME")
                    .ok()
                    .map(|h| std::path::PathBuf::from(h).join("Downloads"))
            })
            .unwrap_or_else(std::env::temp_dir);
        let default_name = format!(
            "{}.{}",
            self.export_modal.table_name,
            self.export_modal.format.extension()
        );
        let rx = cx.prompt_for_new_path(&start_dir, Some(&default_name));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(path))) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.export_modal.target_path = Some(path);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn build_export_payload(&self, cx: &App) -> Result<String, String> {
        let result = self.result_table.read(cx).delegate().result();
        match self.export_modal.format {
            ExportFormat::Csv => {
                let opts = CsvExportOptions {
                    delimiter: self.export_modal.delimiter,
                    quote: self.export_modal.quote,
                    null_representation: self.export_modal.null_input.read(cx).value().to_string(),
                    include_header: self.export_modal.include_header,
                    encoding: self.export_modal.encoding,
                };
                Ok(export_csv_with_options(result, &opts))
            }
            ExportFormat::Json => export_json(result).map_err(|e| format!("Erro JSON: {e}")),
            ExportFormat::Sql => Ok(export_sql_inserts(&self.export_modal.table_name, result)),
            ExportFormat::Markdown => Ok(export_markdown(result)),
            ExportFormat::Ascii => Ok(export_ascii_table(result)),
            ExportFormat::Tsv => Ok({
                let mut out = result
                    .columns
                    .iter()
                    .map(|c| c.name.replace(['\t', '\n', '\r'], " "))
                    .collect::<Vec<_>>()
                    .join("\t");
                out.push('\n');
                for row in &result.rows {
                    let line = row
                        .iter()
                        .map(|v| v.display_string().replace(['\t', '\n', '\r'], " "))
                        .collect::<Vec<_>>()
                        .join("\t");
                    out.push_str(&line);
                    out.push('\n');
                }
                out
            }),
            ExportFormat::Html => Ok({
                let mut out = String::from("<table><thead><tr>");
                for c in &result.columns {
                    out.push_str(&format!("<th>{}</th>", c.name.replace('&', "&amp;").replace('<', "&lt;")));
                }
                out.push_str("</tr></thead><tbody>\n");
                for row in &result.rows {
                    out.push_str("<tr>");
                    for cell in row {
                        out.push_str(&format!(
                            "<td>{}</td>",
                            cell.display_string().replace('&', "&amp;").replace('<', "&lt;")
                        ));
                    }
                    out.push_str("</tr>\n");
                }
                out.push_str("</tbody></table>\n");
                out
            }),
        }
    }

    pub fn export_modal_copy_clipboard(&mut self, cx: &mut Context<Self>) {
        if self.active_connection().is_some_and(|c| c.block_export) {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_qry.export_blocked").to_string();
            cx.notify();
            return;
        }
        match self.build_export_payload(cx) {
            Ok(text) if text.is_empty() => {
                self.status_message = "Nenhum dado para exportar.".to_string();
            }
            Ok(text) => {
                self.export_modal.open = false;
                let label = ferrumdb_core::tf(
                    self.preferences.locale,
                    "act_qry.fmt_copied",
                    &[("format", self.export_modal.format.label())],
                );
                self.copy_text_to_clipboard(text, &label, cx);
                return;
            }
            Err(err) => {
                self.status_message = err;
            }
        }
        cx.notify();
    }

    fn start_stream_export_async(
        &mut self,
        out_path: std::path::PathBuf,
        cx: &mut Context<Self>,
    ) {
        let query_sql = if let Some(structure) = self.selected_structure.as_ref() {
            format!("SELECT * FROM {}", self.qualified_table_ident(&structure.table_name))
        } else {
            let tab_sql = self
                .tabs
                .get(self.active_tab)
                .and_then(|t| t.editor.as_ref())
                .map(|ed| ed.read(cx).value().to_string())
                .unwrap_or_default();
            let trimmed = tab_sql.trim().trim_end_matches(';').trim().to_string();
            if trimmed.is_empty() {
                self.status_message =
                    "Nenhuma tabela selecionada ou consulta SQL ativa para exportar.".to_string();
                cx.notify();
                return;
            }
            trimmed
        };
        if let Some(parent) = out_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let file = match std::fs::File::create(&out_path) {
            Ok(f) => f,
            Err(e) => {
                self.status_message = format!("Erro ao criar arquivo {}: {e}", out_path.display());
                cx.notify();
                return;
            }
        };
        let mut writer = std::io::BufWriter::new(file);
        let csv_opts = ferrumdb_core::CsvExportOptions {
            delimiter: self.export_modal.delimiter,
            quote: self.export_modal.quote,
            null_representation: self.export_modal.null_input.read(cx).value().to_string(),
            include_header: self.export_modal.include_header,
            encoding: self.export_modal.encoding,
        };
        let format = self.export_modal.format;
        let label = format.label();
        let table_name = self.export_modal.table_name.clone();
        let session = self.session.clone();
        let cancel = self.task_cancel_flag.clone();
        cancel.store(false, std::sync::atomic::Ordering::Relaxed);

        self.export_modal.open = false;
        self.background_loading_label = Some(format!("Exportando {label} via stream..."));
        self.status_message = format!("Exportando {label} para {}...", out_path.display());
        cx.notify();

        let (tx, rx) = tokio::sync::oneshot::channel::<Result<u64, String>>();
        self.rt.spawn(async move {
            let res = async {
                let mut cursor = session
                    .open_cursor(&query_sql, 500)
                    .await
                    .map_err(|e| e.to_string())?;
                ferrumdb_core::export_cursor_to_writer(
                    cursor.as_mut(),
                    format,
                    &table_name,
                    &csv_opts,
                    &mut writer,
                    500,
                    &cancel,
                )
                .await
                .map_err(|e| e.to_string())
            }
            .await;
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(result) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.background_loading_label = None;
                    match result {
                        Ok(rows) => {
                            app.status_message = format!(
                                "{label} exportado via stream ({rows} linhas) em {}",
                                out_path.display()
                            );
                        }
                        Err(err) => {
                            app.status_message = format!("Erro ao exportar {label}: {err}");
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn export_modal_save_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_connection().is_some_and(|c| c.block_export) {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_qry.export_blocked").to_string();
            cx.notify();
            return;
        }
        if let Some(out_path) = self.export_modal.target_path.as_ref()
            && out_path.exists()
        {
            self.action_confirm_modal = Some(ActionConfirmModalState {
                title: "Substituir arquivo existente?".to_string(),
                subtitle: ferrumdb_core::t(self.preferences.locale, "act_qry.overwrite_sub")
                    .to_string(),
                detail: out_path.display().to_string(),
                confirm_label: "Substituir arquivo".to_string(),
                action: PendingConfirmAction::OverwriteExportFile,
            });
            cx.notify();
            return;
        }
        self.execute_export_modal_save_file(window, cx);
    }

    fn execute_export_modal_save_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_connection().is_some_and(|c| c.block_export) {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_qry.export_blocked").to_string();
            cx.notify();
            return;
        }
        if self.export_modal.stream_from_db {
            let Some(out_path) = self.export_modal.target_path.clone() else {
                self.status_message = "Escolha o arquivo de destino antes de exportar em stream.".to_string();
                cx.notify();
                return;
            };
            self.start_stream_export_async(out_path, cx);
            return;
        }
        let text = match self.build_export_payload(cx) {
            Ok(t) if t.is_empty() => {
                self.status_message = "Nenhum dado para exportar.".to_string();
                cx.notify();
                return;
            }
            Ok(t) => t,
            Err(err) => {
                self.status_message = err;
                cx.notify();
                return;
            }
        };
        let encoding = self.export_modal.encoding;
        let label = self.export_modal.format.label();
        if let Some(out_path) = self.export_modal.target_path.clone() {
            let bytes = encode_export_bytes(&text, encoding);
            if let Some(parent) = out_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            match std::fs::write(&out_path, bytes) {
                Ok(()) => {
                    self.export_modal.open = false;
                    self.status_message = format!("{label} salvo em {}", out_path.display());
                }
                Err(err) => {
                    self.status_message = format!("Erro ao salvar {label}: {err}");
                }
            }
            cx.notify();
            return;
        }

        let start_dir = std::env::var("HOME")
            .ok()
            .map(|h| std::path::PathBuf::from(h).join("Downloads"))
            .unwrap_or_else(std::env::temp_dir);
        let default_name = format!(
            "{}.{}",
            self.export_modal.table_name,
            self.export_modal.format.extension()
        );
        let rx = cx.prompt_for_new_path(&start_dir, Some(&default_name));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(out_path))) = rx.await {
                let bytes = encode_export_bytes(&text, encoding);
                if let Some(parent) = out_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let res = std::fs::write(&out_path, bytes);
                let _ = this.update(cx, |app, cx| {
                    match res {
                        Ok(()) => {
                            app.export_modal.target_path = Some(out_path.clone());
                            app.export_modal.open = false;
                            app.status_message = format!("{label} salvo em {}", out_path.display());
                        }
                        Err(err) => {
                            app.status_message = format!("Erro ao salvar {label}: {err}");
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn export_current_json(&mut self, cx: &mut Context<Self>) {
        let result = self.result_table.read(cx).delegate().result().clone();
        match export_json(&result) {
            Ok(json_text) => {
                self.copy_text_to_clipboard(
                    json_text,
                    ferrumdb_core::t(self.preferences.locale, "act_qry.json_copied"),
                    cx,
                );
            }
            Err(err) => {
                self.status_message = format!("Erro ao serializar JSON: {err}");
                cx.notify();
            }
        }
    }

    pub fn export_current_sql(&mut self, cx: &mut Context<Self>) {
        let result = self.result_table.read(cx).delegate().result().clone();
        let table_name = self
            .selected_structure
            .as_ref()
            .map(|s| s.table_name.as_str())
            .unwrap_or("exported_table");
        let sql_text = export_sql_inserts(table_name, &result);
        if sql_text.is_empty() {
            self.status_message = "Nenhum dado para exportar como SQL.".to_string();
            cx.notify();
        } else {
            self.copy_text_to_clipboard(
                sql_text,
                ferrumdb_core::t(self.preferences.locale, "act_qry.sql_inserts_copied"),
                cx,
            );
        }
    }

    pub fn export_current_markdown(&mut self, cx: &mut Context<Self>) {
        let result = self.result_table.read(cx).delegate().result().clone();
        let md_text = export_markdown(&result);
        if md_text.is_empty() {
            self.status_message = "Nenhum dado para exportar como Markdown.".to_string();
            cx.notify();
        } else {
            self.copy_text_to_clipboard(
                md_text,
                ferrumdb_core::t(self.preferences.locale, "act_qry.md_copied"),
                cx,
            );
        }
    }

    pub fn export_current_ascii_table(&mut self, cx: &mut Context<Self>) {
        let result = self.result_table.read(cx).delegate().result().clone();
        let txt = export_ascii_table(&result);
        if txt.is_empty() {
            self.status_message = "Nenhum dado para exportar como tabela ASCII.".to_string();
            cx.notify();
        } else {
            self.copy_text_to_clipboard(
                txt,
                ferrumdb_core::t(self.preferences.locale, "act_qry.ascii_copied"),
                cx,
            );
        }
    }

    pub fn import_csv_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Importar arquivo CSV".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(path) = paths.into_iter().next()
                && let Ok(csv_text) = std::fs::read_to_string(&path)
            {
                let table_name = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("imported_csv")
                    .to_string();
                let _ = this.update_in(cx, |app, window, cx| {
                    app.open_import_modal(table_name, csv_text, window, cx);
                });
            }
        })
        .detach();
    }

    pub fn import_csv_from_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_qry.clipboard_empty").to_string();
            cx.notify();
            return;
        };
        let Some(csv_text) = item.text() else {
            self.status_message = ferrumdb_core::t(self.preferences.locale, "act_qry.clipboard_no_text").to_string();
            cx.notify();
            return;
        };
        self.open_import_modal("imported_csv".to_string(), csv_text.to_string(), window, cx);
    }

    pub fn open_import_modal(
        &mut self,
        table_name: String,
        csv_text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.import_modal.raw_csv = csv_text;
        self.import_modal.delimiter = if self.preferences.csv_delimiter_comma { ',' } else { ';' };
        self.import_modal.has_header = true;
        self.import_modal.create_table = true;
        self.import_modal.use_transaction = self.preferences.transfer_use_transaction;
        self.import_modal.table_input.update(cx, |st, cx| {
            st.set_value(table_name, window, cx);
        });
        self.reparse_import_modal(window, cx);
        self.import_modal.open = true;
        cx.notify();
    }

    pub fn close_import_modal(&mut self, cx: &mut Context<Self>) {
        self.import_modal.open = false;
        cx.notify();
    }

    pub fn set_import_delimiter(
        &mut self,
        delimiter: char,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.import_modal.delimiter = delimiter;
        self.reparse_import_modal(window, cx);
        cx.notify();
    }

    pub fn toggle_import_has_header(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.import_modal.has_header = !self.import_modal.has_header;
        self.reparse_import_modal(window, cx);
        cx.notify();
    }

    fn reparse_import_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::component::input::InputState;
        match parse_csv_with_delimiter(&self.import_modal.raw_csv, self.import_modal.delimiter) {
            Ok(rows) if rows.is_empty() => {
                self.import_modal.parsed_rows.clear();
                self.import_modal.columns.clear();
                self.import_modal.col_target_inputs.clear();
                self.import_modal.parse_error = Some("CSV vazio.".to_string());
            }
            Ok(rows) => {
                let cols = infer_csv_columns(&rows, self.import_modal.has_header);
                let inputs = cols
                    .iter()
                    .map(|col| {
                        let target = col.target_name.clone();
                        cx.new(|cx| {
                            let mut st = InputState::new(window, cx).placeholder("coluna");
                            st.set_value(target, window, cx);
                            st
                        })
                    })
                    .collect();
                self.import_modal.parsed_rows = rows;
                self.import_modal.columns = cols;
                self.import_modal.col_target_inputs = inputs;
                self.import_modal.parse_error = None;
            }
            Err(err) => {
                self.import_modal.parsed_rows.clear();
                self.import_modal.columns.clear();
                self.import_modal.col_target_inputs.clear();
                self.import_modal.parse_error = Some(format!("Erro ao ler CSV: {err}"));
            }
        }
    }

    pub fn submit_import_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let table_name = self.import_modal.table_input.read(cx).value().to_string();
        let mut columns = self.import_modal.columns.clone();
        for (i, col) in columns.iter_mut().enumerate() {
            if let Some(inp) = self.import_modal.col_target_inputs.get(i) {
                let v = inp.read(cx).value().trim().to_string();
                if !v.is_empty() {
                    col.target_name = v;
                }
            }
        }
        let opts = CsvImportOptions {
            table_name,
            delimiter: self.import_modal.delimiter,
            has_header: self.import_modal.has_header,
            create_table: self.import_modal.create_table,
            columns,
        };
        match csv_to_sql_script_with_options(&self.import_modal.parsed_rows, &opts) {
            Ok(sql) => {
                self.import_modal.open = false;
                self.new_tab(window, cx);
                self.load_sql_into_active_tab(sql, window, cx);
                self.status_message =
                    ferrumdb_core::t(self.preferences.locale, "act_qry.import_sql_generated").to_string();
            }
            Err(err) => {
                self.import_modal.parse_error = Some(format!("Falha ao gerar SQL: {err}"));
            }
        }
        cx.notify();
    }

    pub fn execute_import_batches_modal(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.active_connection().is_some_and(|c| {
            c.read_only || c.block_dml || (self.import_modal.create_table && c.block_ddl)
        }) {
            self.import_modal.parse_error = Some(
                ferrumdb_core::t(self.preferences.locale, "act_qry.write_blocked").to_string(),
            );
            cx.notify();
            return;
        }

        let table_name = self.import_modal.table_input.read(cx).value().to_string();
        let mut columns = self.import_modal.columns.clone();
        for (i, col) in columns.iter_mut().enumerate() {
            if let Some(inp) = self.import_modal.col_target_inputs.get(i) {
                let v = inp.read(cx).value().trim().to_string();
                if !v.is_empty() {
                    col.target_name = v;
                }
            }
        }
        let batch_opts = ferrumdb_core::CsvBatchImportOptions {
            options: CsvImportOptions {
                table_name,
                delimiter: self.import_modal.delimiter,
                has_header: self.import_modal.has_header,
                create_table: self.import_modal.create_table,
                columns,
            },
            batch_size: self.preferences.transfer_batch_size.max(1),
            null_marker: "NULL".to_string(),
            use_transaction: self.import_modal.use_transaction,
            stop_on_error: self.import_modal.stop_on_error,
        };
        let raw_bytes = self.import_modal.raw_csv.as_bytes().to_vec();
        let session = self.session.clone();
        let cancel = self.task_cancel_flag.clone();
        cancel.store(false, std::sync::atomic::Ordering::Relaxed);

        self.background_loading_label = Some("Importando CSV em lotes...".to_string());
        self.status_message = "Importando CSV em lotes em segundo plano...".to_string();
        cx.notify();

        let (tx, rx) = tokio::sync::oneshot::channel();
        self.rt.spawn(async move {
            let res = ferrumdb_core::import_csv_reader_in_batches(
                session.as_ref(),
                std::io::Cursor::new(raw_bytes),
                &batch_opts,
                &cancel,
                |_, _| {},
            )
            .await;
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.background_loading_label = None;
                    match res {
                        Ok(report) => {
                            app.import_modal.parse_error = None;
                            let l = app.preferences.locale;
                            app.status_message = ferrumdb_core::tf(
                                l,
                                "act_qry.batch_import_done",
                                &[
                                    ("imported", &report.imported_rows.to_string()),
                                    ("skipped", &report.skipped_rows.to_string()),
                                    ("errors", &report.error_rows.to_string()),
                                ],
                            );
                            app.import_modal.last_report = Some(report);
                            app.refresh_tables();
                        }
                        Err(err) => {
                            app.import_modal.parse_error = Some(ferrumdb_core::tf(
                                app.preferences.locale,
                                "act_qry.batch_import_err",
                                &[("err", &err.to_string())],
                            ));
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn open_transfer_modal_for_table(
        &mut self,
        table_name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_transfer_modal(window, cx);
        if self
            .selected_structure
            .as_ref()
            .is_none_or(|s| s.table_name != table_name)
        {
            let q = format!("SELECT * FROM {}", self.qualified_table_ident(table_name));
            let target_tbl = format!("{table_name}_copy");
            let schema = self.active_schema.clone();
            if let Ok(cols) = self
                .rt
                .block_on(self.session.list_columns(schema.as_deref(), table_name))
            {
                self.transfer_modal.columns = cols
                    .into_iter()
                    .map(|c| ferrumdb_core::TransferColumnMapping {
                        source_name: c.name.clone(),
                        target_name: c.name,
                        target_type: c.type_name,
                        include: true,
                        is_key: c.is_primary_key,
                    })
                    .collect();
            }
            self.transfer_modal.source_query_input.update(cx, |i, cx| {
                i.set_value(q, window, cx);
            });
            self.transfer_modal.target_table_input.update(cx, |i, cx| {
                i.set_value(target_tbl, window, cx);
            });
            cx.notify();
        }
    }

    pub fn open_transfer_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.transfer_modal.use_transaction = self.preferences.transfer_use_transaction;
        let (default_query, default_target, cols) = if let Some(st) = self.selected_structure.as_ref()
        {
            let q = format!("SELECT * FROM {}", self.qualified_table_ident(&st.table_name));
            let mappings = st
                .columns
                .iter()
                .map(|c| ferrumdb_core::TransferColumnMapping {
                    source_name: c.name.clone(),
                    target_name: c.name.clone(),
                    target_type: c.type_name.clone(),
                    include: true,
                    is_key: c.is_primary_key,
                })
                .collect();
            (q, format!("{}_copy", st.table_name), mappings)
        } else {
            let rs = self.result_table.read(cx).delegate().result();
            let mappings = rs
                .columns
                .iter()
                .map(|c| ferrumdb_core::TransferColumnMapping {
                    source_name: c.name.clone(),
                    target_name: c.name.clone(),
                    target_type: c.native_type.clone(),
                    include: true,
                    is_key: false,
                })
                .collect();
            let tab_sql = self
                .tabs
                .get(self.active_tab)
                .and_then(|t| t.editor.as_ref())
                .map(|ed| ed.read(cx).value().to_string())
                .unwrap_or_default();
            (tab_sql, "transferred_table".to_string(), mappings)
        };

        self.transfer_modal.source_query_input.update(cx, |inp, cx| {
            inp.set_value(default_query, window, cx);
        });
        self.transfer_modal.target_table_input.update(cx, |inp, cx| {
            inp.set_value(default_target, window, cx);
        });
        self.transfer_modal.columns = cols;
        if self.transfer_modal.target_connection_id.is_none() {
            self.transfer_modal.target_connection_id = self
                .connections
                .iter()
                .find(|c| c.id != self.active_connection_id)
                .or_else(|| self.connections.first())
                .map(|c| c.id);
        }
        self.transfer_modal.preview_sql = None;
        self.transfer_modal.error = None;
        self.transfer_modal.report = None;
        self.transfer_modal.open = true;
        cx.notify();
    }

    pub fn close_transfer_modal(&mut self, cx: &mut Context<Self>) {
        self.transfer_modal.open = false;
        cx.notify();
    }

    fn build_transfer_plan(&self, cx: &App) -> Result<(ferrumdb_core::ConnectionConfig, ferrumdb_core::DataTransferPlan), String> {
        let Some(target_id) = self.transfer_modal.target_connection_id else {
            return Err(ferrumdb_core::t(self.preferences.locale, "act_qry.select_target_conn").to_string());
        };
        let Some(target_cfg) = self.connections.iter().find(|c| c.id == target_id).cloned() else {
            return Err(ferrumdb_core::t(self.preferences.locale, "act_qry.target_conn_not_found").to_string());
        };
        if target_cfg.read_only
            || target_cfg.block_dml
            || (self.transfer_modal.mode == ferrumdb_core::TransferMode::CreateAndInsert
                && target_cfg.block_ddl)
        {
            return Err(ferrumdb_core::t(self.preferences.locale, "act_qry.target_write_blocked").to_string());
        }
        let source_query = self
            .transfer_modal
            .source_query_input
            .read(cx)
            .value()
            .trim()
            .trim_end_matches(';')
            .trim()
            .to_string();
        if source_query.is_empty() {
            return Err("Informe a consulta ou tabela de origem.".to_string());
        }
        let target_table = self
            .transfer_modal
            .target_table_input
            .read(cx)
            .value()
            .trim()
            .to_string();

        let plan = ferrumdb_core::DataTransferPlan {
            source_query,
            target_table,
            target_schema: None,
            target_driver: target_cfg.driver.clone(),
            mode: self.transfer_modal.mode,
            batch_size: self.preferences.transfer_batch_size.max(1),
            use_transaction: self.transfer_modal.use_transaction,
            stop_on_error: true,
            columns: self.transfer_modal.columns.clone(),
        };
        Ok((target_cfg, plan))
    }

    pub fn preview_transfer_modal(&mut self, cx: &mut Context<Self>) {
        match self.build_transfer_plan(cx) {
            Ok((_, plan)) => match ferrumdb_core::preview_transfer_sql(&plan) {
                Ok(stmts) => {
                    self.transfer_modal.preview_sql = Some(stmts.join("\n\n"));
                    self.transfer_modal.error = None;
                }
                Err(err) => {
                    self.transfer_modal.error = Some(err.to_string());
                }
            },
            Err(err) => {
                self.transfer_modal.error = Some(err);
            }
        }
        cx.notify();
    }

    pub fn execute_transfer_modal(&mut self, cx: &mut Context<Self>) {
        let (target_cfg, plan) = match self.build_transfer_plan(cx) {
            Ok(pair) => pair,
            Err(err) => {
                self.transfer_modal.error = Some(err);
                cx.notify();
                return;
            }
        };

        let same_conn = target_cfg.id == self.active_connection_id;
        let active_session = self.session.clone();
        let registry = self.registry.clone();
        let cancel = self.task_cancel_flag.clone();
        cancel.store(false, std::sync::atomic::Ordering::Relaxed);

        self.background_loading_label = Some("Transferindo dados...".to_string());
        self.status_message = ferrumdb_core::t(self.preferences.locale, "act_qry.transfer_in_progress").to_string();
        self.transfer_modal.error = None;
        cx.notify();

        let tr_locale = self.preferences.locale;
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.rt.spawn(async move {
            let res: Result<ferrumdb_core::DataTransferReport, String> = async {
                let (_guard, target_session) = if same_conn {
                    (None, active_session.clone())
                } else {
                    let (eff_cfg, guard) = ferrumdb_core::open_ssh_tunnel_if_needed(&target_cfg)?;
                    let ds = registry.connect(eff_cfg).await.map_err(|e| format!("Falha ao conectar no destino: {e}"))?;
                    let sess = ds.open_session().await.map_err(|e| format!("Falha ao conectar no destino: {e}"))?;
                    (guard, sess)
                };
                ferrumdb_core::execute_data_transfer(
                    active_session.as_ref(),
                    target_session.as_ref(),
                    &plan,
                    &cancel,
                    |_| {},
                )
                .await
                .map_err(|e| ferrumdb_core::tf(tr_locale, "act_qry.transfer_err", &[("err", &e.to_string())]))
            }
            .await;
            let _ = tx.send(res);
        });

        cx.spawn(async move |this, cx| {
            if let Ok(res) = rx.await {
                let _ = this.update(cx, |app, cx| {
                    app.background_loading_label = None;
                    match res {
                        Ok(report) => {
                            app.transfer_modal.error = None;
                            app.status_message = ferrumdb_core::tf(
                                app.preferences.locale,
                                "act_qry.transfer_done",
                                &[
                                    ("transferred", &report.transferred_rows.to_string()),
                                    ("total", &report.total_rows.to_string()),
                                    ("ms", &report.elapsed_ms.to_string()),
                                ],
                            );
                            app.transfer_modal.report = Some(report);
                            if same_conn {
                                app.refresh_tables();
                            }
                        }
                        Err(err) => {
                            app.transfer_modal.error = Some(err);
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn open_sql_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Abrir script SQL".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(path) = paths.into_iter().next()
                && let Ok(contents) = std::fs::read_to_string(&path)
            {
                let _ = this.update_in(cx, |app, window, cx| {
                    app.new_tab(window, cx);
                    app.load_sql_into_active_tab(contents, window, cx);
                    app.status_message = format!("Script carregado: {}", path.display());
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn save_sql_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active_tab) else {
            return;
        };
        let Some(ed) = tab.editor.as_ref() else {
            return;
        };
        let sql = ed.read(cx).value().to_string();
        let proj = tab.project.as_deref().unwrap_or("General");
        let start_dir = ferrumdb_core::default_scripts_dir()
            .join(ferrumdb_core::sanitize_script_filename(proj));
        let _ = std::fs::create_dir_all(&start_dir);
        let default_name = format!(
            "{}.sql",
            ferrumdb_core::sanitize_script_filename(&tab.title)
        );
        let rx = cx.prompt_for_new_path(&start_dir, Some(&default_name));
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(path))) = rx.await {
                let msg = match std::fs::write(&path, sql) {
                    Ok(()) => format!("Script salvo em {}", path.display()),
                    Err(err) => format!("Erro ao salvar script: {err}"),
                };
                let _ = this.update_in(cx, |app, _window, cx| {
                    app.status_message = msg;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        let next_mode = if cx.theme().mode.is_dark() {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        };
        Theme::change(next_mode, None, cx);
        self.status_message = match next_mode {
            ThemeMode::Dark => "Tema alterado para Escuro.".to_string(),
            ThemeMode::Light => "Tema alterado para Claro.".to_string(),
        };
        cx.notify();
    }

    pub fn toggle_snippets_panel(&mut self, cx: &mut Context<Self>) {
        self.snippets_open = !self.snippets_open;
        if self.snippets_open {
            self.history_open = false;
        }
        cx.notify();
    }

    pub fn open_sql_script(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_sql_file(window, cx);
    }

    pub fn open_recent_sql_script(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .tabs
            .get(self.active_tab)
            .is_none_or(|t| !t.is_script())
        {
            if let Some(script_idx) = self.tabs.iter().position(|t| t.is_script()) {
                self.active_tab = script_idx;
            } else {
                self.new_tab(window, cx);
            }
        }
        self.sql_editor_open = true;
        self.sql_results_visible = false;
        if let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
        {
            let is_empty = ed.read(cx).value().trim().is_empty();
            if is_empty
                && let Some(last) = self.history.entries().iter().find(|entry| {
                    let t = entry.sql.trim();
                    !(t.starts_with("SELECT * FROM \"")
                        && t.ends_with(" LIMIT 100;")
                        && !t.contains('\n'))
                })
            {
                let sql = last.sql.clone();
                self.load_sql_into_active_tab(sql, window, cx);
            }
        }
        self.status_message = "Script SQL recente exibido no editor.".to_string();
        cx.notify();
    }

    pub fn new_sql_script(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.new_tab(window, cx);
        self.status_message = "Novo script SQL criado.".to_string();
        cx.notify();
    }

    pub fn open_sql_console(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let completion_catalog = self.completion_catalog.clone();
        let editor = cx.new(|cx| {
            let mut ed = EditorState::new(window, cx).language("sql");
            ed.lsp_mut().completion_provider =
                Some(Rc::new(SqlCompletionProvider::new(completion_catalog)));
            ed
        });
        let console_num = self.next_tab_number;
        self.next_tab_number += 1;
        cx.observe(&editor, |this, _, cx| {
            this.persist_workspace(cx);
        })
        .detach();
        let proj = if self.active_project == "General" {
            None
        } else {
            Some(self.active_project.clone())
        };
        self.tabs.push(QueryTab::script(
            format!("Console {console_num}"),
            editor,
            proj,
        ));
        self.active_tab = self.tabs.len() - 1;
        self.sql_editor_open = true;
        self.sql_results_visible = false;
        self.persist_workspace(cx);
        self.status_message = "Console SQL aberto.".to_string();
        cx.notify();
    }

    pub fn set_default_sql_command(&mut self, mode: SqlOpenMode, cx: &mut Context<Self>) {
        self.default_sql_command = mode;
        cx.notify();
    }

    pub fn run_default_sql_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.default_sql_command {
            SqlOpenMode::OpenScript => self.open_sql_script(window, cx),
            SqlOpenMode::RecentScript => self.open_recent_sql_script(window, cx),
            SqlOpenMode::NewScript => self.new_sql_script(window, cx),
            SqlOpenMode::Console => self.open_sql_console(window, cx),
        }
    }

    pub fn open_quick_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::Focusable as _;
        for kind in [
            crate::app::NavObjectKind::Indexes,
            crate::app::NavObjectKind::Sequences,
            crate::app::NavObjectKind::Functions,
            crate::app::NavObjectKind::Triggers,
            crate::app::NavObjectKind::Types,
            crate::app::NavObjectKind::Roles,
        ] {
            if !self.nav_objects.contains_key(&kind) {
                self.load_nav_object_folder(kind);
            }
        }
        self.quick_search_open = true;
        self.quick_search_input.update(cx, |input, cx| {
            input.set_value(String::new(), window, cx);
        });
        let handle = self.quick_search_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    pub fn close_quick_search(&mut self, cx: &mut Context<Self>) {
        self.quick_search_open = false;
        cx.notify();
    }

    pub fn activate_quick_search_target(
        &mut self,
        target: &crate::quick_search::QuickSearchTarget,
        active_schema: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::quick_search::QuickSearchTarget;
        self.quick_search_open = false;
        match target {
            QuickSearchTarget::Table(tbl) => {
                let query = match active_schema {
                    Some(s) if s != "main" => {
                        format!(
                            "SELECT * FROM \"{}\".\"{}\" LIMIT {};",
                            s.replace('"', "\"\""),
                            tbl.replace('"', "\"\""),
                            self.max_rows
                        )
                    }
                    _ => format!(
                        "SELECT * FROM \"{}\" LIMIT {};",
                        tbl.replace('"', "\"\""),
                        self.max_rows
                    ),
                };
                self.open_table_preview(tbl.clone(), query, window, cx);
            }
            QuickSearchTarget::Connection(cid) => {
                self.switch_connection(*cid, window, cx);
            }
            QuickSearchTarget::NavObject(name) => {
                self.copy_text_to_clipboard(name.clone(), "Nome do objeto copiado", cx);
            }
            QuickSearchTarget::Snippet(sql) => {
                self.new_tab(window, cx);
                self.load_sql_into_active_tab(sql.clone(), window, cx);
                self.status_message = "Snippet carregado em nova aba.".to_string();
            }
            QuickSearchTarget::Command(cmd) => {
                use crate::quick_search::QuickCommand;
                match cmd {
                    QuickCommand::NewSqlTab => self.new_tab(window, cx),
                    QuickCommand::OpenPreferences => self.open_preferences_modal(window, cx),
                    QuickCommand::OpenTransfer => self.open_transfer_modal(window, cx),
                    QuickCommand::OpenCompare => {
                        self.bottom_view = crate::app::BottomViewMode::Compare;
                        self.sql_results_visible = true;
                    }
                    QuickCommand::ExportData => {
                        self.open_export_modal(ferrumdb_core::ExportFormat::Csv, cx);
                    }
                    QuickCommand::ImportCsv => self.import_csv_file(window, cx),
                    QuickCommand::ToggleTheme => self.toggle_theme(cx),
                }
            }
        }
        cx.notify();
    }

    pub fn search_data_across_tables(
        &mut self,
        needle: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let trimmed = needle.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(ferrumdb_core::DriverKind::PostgreSql);
        let schema = self.active_schema.clone();
        let tables: Vec<_> = self
            .tables
            .iter()
            .filter(|t| !t.is_view)
            .take(100)
            .cloned()
            .collect();
        let qualified_tables: Vec<(String, String)> = tables
            .iter()
            .map(|t| (t.name.clone(), self.qualified_table_ident(&t.name)))
            .collect();
        let session = self.session.clone();
        let locale = self.preferences.locale;

        self.background_loading_label = Some(format!("Pesquisando \"{trimmed}\"..."));
        cx.notify();

        let (tx, rx) = tokio::sync::oneshot::channel();
        let needle_bg = trimmed.clone();
        self.rt.spawn(async move {
            let mut hits: Vec<crate::app::DataSearchHit> = Vec::new();
            let mut scanned = 0usize;
            for (table_name, qtbl) in qualified_tables {
                scanned += 1;
                let Ok(cols) = session.list_columns(schema.as_deref(), &table_name).await else {
                    continue;
                };
                if cols.is_empty() {
                    continue;
                }
                let predicates: Vec<String> = cols
                    .iter()
                    .map(|c| {
                        ferrumdb_core::build_column_search_predicate(
                            &driver,
                            &c.name,
                            &needle_bg,
                            false,
                        )
                    })
                    .collect();
                let where_clause = predicates.join(" OR ");
                let sql = ferrumdb_core::build_table_search_sql(&driver, &qtbl, &where_clause, 20);
                if let Ok(rs) = session.query(&sql, Some(20)).await
                    && !rs.rows.is_empty()
                {
                    let preview = rs.rows[0]
                        .iter()
                        .take(3)
                        .map(ferrumdb_core::DbValue::display_string)
                        .collect::<Vec<_>>()
                        .join(" | ");
                    hits.push(crate::app::DataSearchHit {
                        table_name,
                        match_count: rs.row_count(),
                        preview,
                        where_clause,
                    });
                }
            }
            let _ = tx.send((hits, scanned));
        });

        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            if let Ok((hits, scanned)) = rx.await {
                let _ = cx.update_window(window_handle, |_, window, cx| {
                    let _ = this.update(cx, |app, cx| {
                        let found_tables = hits.len();
                        app.background_loading_label = None;
                        app.data_search_query = trimmed.clone();
                        app.data_search_scanned = scanned;
                        app.data_search_hits = hits;
                        app.open_workbench_view(
                            &format!("Pesquisa: {trimmed}"),
                            crate::app::BottomViewMode::SearchResults,
                            window,
                            cx,
                        );
                        app.status_message = ferrumdb_core::tf(
                            locale,
                            "act_qry.search_done",
                            &[
                                ("query", trimmed.as_str()),
                                ("found", &found_tables.to_string()),
                                ("scanned", &scanned.to_string()),
                            ],
                        );
                        cx.notify();
                    });
                });
            }
        })
        .detach();
    }

    pub fn open_search_hit_table(
        &mut self,
        table_name: String,
        where_clause: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let already_open = self.tabs.iter().any(|t| {
            matches!(&t.kind, crate::tabs::TabKind::Table { table_name: n, .. } if n == &table_name)
        });
        let qtbl = self.qualified_table_ident(&table_name);
        let limit = self.max_rows.max(1);
        let filtered_sql = format!("SELECT * FROM {qtbl} WHERE {where_clause} LIMIT {limit};");
        self.open_table_preview(table_name, filtered_sql, window, cx);
        self.result_filter.update(cx, |input, cx| {
            input.set_value(where_clause, window, cx);
        });
        self.result_table.update(cx, |table, _cx| {
            table.delegate_mut().set_filter("");
        });
        if already_open {
            self.apply_grid_filter(window, cx);
        } else {
            self.grid_sql_filter_active = true;
            cx.notify();
        }
    }

    pub fn save_active_sql_as_snippet(&mut self, cx: &mut Context<Self>) {
        let Some(ed) = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
        else {
            return;
        };
        let sql = active_sql_or_selection(ed.read(cx));
        let trimmed = sql.trim();
        if trimmed.is_empty() {
            self.status_message = "SQL vazio: nada para salvar como snippet.".to_string();
            cx.notify();
            return;
        }
        let first_line: String = trimmed
            .lines()
            .next()
            .unwrap_or("Snippet")
            .chars()
            .take(28)
            .collect();
        let title = if first_line.is_empty() {
            format!("Snippet {}", self.snippets.len() + 1)
        } else {
            first_line
        };
        let mut snippet = SqlSnippet::new(title.clone(), trimmed);
        if self.active_project != "General" {
            snippet.project = Some(self.active_project.clone());
        }
        self.snippets.insert(0, snippet);
        let _ = self.snippet_store.save(&self.snippets);
        self.snippets_open = true;
        self.history_open = false;
        self.status_message = format!("Snippet '{title}' salvo.");
        cx.notify();
    }

    pub fn delete_snippet(&mut self, id: SnippetId, cx: &mut Context<Self>) {
        self.snippets.retain(|s| s.id != id);
        let _ = self.snippet_store.save(&self.snippets);
        self.status_message = "Snippet removido.".to_string();
        cx.notify();
    }

    fn save_bookmarks_to_disk(&self) {
        if let Some(parent) = self.bookmarks_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&self.bookmarks) {
            let _ = std::fs::write(&self.bookmarks_path, json);
        }
    }

    pub fn add_table_bookmark(&mut self, table_name: &str, cx: &mut Context<Self>) {
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(self.bookmarks.len() as u64 + 1);
        let bm = ferrumdb_core::ProjectBookmark {
            id,
            title: table_name.to_string(),
            project: self.active_project.clone(),
            connection_id: Some(self.active_connection_id),
            schema: self.active_schema.clone(),
            table_name: Some(table_name.to_string()),
            sql: None,
        };
        self.bookmarks.insert(0, bm);
        self.save_bookmarks_to_disk();
        self.status_message = format!("Bookmark '{table_name}' adicionado ao projeto '{}'.", self.active_project);
        cx.notify();
    }

    pub fn add_sql_bookmark(&mut self, project: String, cx: &mut Context<Self>) {
        let sql = self
            .tabs
            .get(self.active_tab)
            .and_then(|t| t.editor.as_ref())
            .map(|ed| active_sql_or_selection(ed.read(cx)))
            .unwrap_or_default();
        if sql.trim().is_empty() {
            self.status_message = "Editor SQL vazio: nada para adicionar aos Bookmarks.".to_string();
            cx.notify();
            return;
        }
        let title: String = sql.trim().lines().next().unwrap_or("Bookmark SQL").chars().take(32).collect();
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(self.bookmarks.len() as u64 + 1);
        let bm = ferrumdb_core::ProjectBookmark {
            id,
            title: title.clone(),
            project: project.clone(),
            connection_id: Some(self.active_connection_id),
            schema: self.active_schema.clone(),
            table_name: None,
            sql: Some(sql),
        };
        self.bookmarks.insert(0, bm);
        self.save_bookmarks_to_disk();
        self.status_message = format!("Bookmark '{title}' adicionado ao projeto '{project}'.");
        cx.notify();
    }

    pub fn open_bookmark(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bm) = self.bookmarks.iter().find(|b| b.id == id).cloned() else {
            return;
        };
        if let Some(cid) = bm.connection_id
            && cid != self.active_connection_id
        {
            self.switch_connection(cid, window, cx);
        }
        if let Some(tbl) = bm.table_name {
            let query = match bm.schema.as_deref() {
                Some(s) if s != "main" => {
                    format!("SELECT * FROM \"{s}\".\"{tbl}\" LIMIT {};", self.max_rows)
                }
                _ => format!("SELECT * FROM \"{tbl}\" LIMIT {};", self.max_rows),
            };
            self.open_table_preview(tbl, query, window, cx);
        } else if let Some(sql) = bm.sql {
            self.new_tab(window, cx);
            self.load_sql_into_active_tab(sql, window, cx);
        }
        cx.notify();
    }

    pub fn start_rename_bookmark(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bm) = self.bookmarks.iter().find(|b| b.id == id) else {
            return;
        };
        let title = bm.title.clone();
        self.bookmark_rename_target = Some(id);
        self.bookmark_name_input.update(cx, |inp, cx| {
            inp.set_value(title, window, cx);
        });
        cx.notify();
    }

    pub fn close_bookmark_rename(&mut self, cx: &mut Context<Self>) {
        self.bookmark_rename_target = None;
        cx.notify();
    }

    pub fn submit_bookmark_rename(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.bookmark_rename_target.take() else {
            return;
        };
        let new_name = self.bookmark_name_input.read(cx).value().trim().to_string();
        if !new_name.is_empty()
            && let Some(bm) = self.bookmarks.iter_mut().find(|b| b.id == id)
        {
            bm.title = new_name.clone();
            self.save_bookmarks_to_disk();
            self.status_message = format!("Bookmark renomeado para '{new_name}'.");
        }
        cx.notify();
    }

    pub fn delete_bookmark(&mut self, id: u64, cx: &mut Context<Self>) {
        self.bookmarks.retain(|b| b.id != id);
        self.save_bookmarks_to_disk();
        self.status_message = "Bookmark removido.".to_string();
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
        if !self.preferences.qm_log_selects && success {
            let first_kw = sql
                .split_whitespace()
                .next()
                .map(str::to_ascii_uppercase)
                .unwrap_or_default();
            if matches!(first_kw.as_str(), "SELECT" | "WITH") {
                return;
            }
        }
        let executed_at_epoch_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.history.push(QueryHistoryEntry {
            connection_name: connection_name.to_string(),
            sql: sql.to_string(),
            elapsed_ms,
            rows_count,
            success,
            error,
            executed_at_epoch_secs,
        });
        let _ = self.history.save_to_path(&self.history_path);
    }
}

fn active_sql_or_selection(editor: &EditorState) -> String {
    let selected = editor.selected_text().to_string();
    if selected.trim().is_empty() {
        editor.value().to_string()
    } else {
        selected
    }
}

fn statement_at_cursor(editor: &EditorState) -> String {
    let selected = editor.selected_text().to_string();
    if !selected.trim().is_empty() {
        return selected;
    }
    let full = editor.value().to_string();
    let cursor = editor.cursor().min(full.len());
    let bytes = full.as_bytes();
    let mut start = 0usize;
    let mut i = 0usize;
    let mut in_single = false;
    let mut in_double = false;
    let mut in_line_comment = false;

    while i < bytes.len() {
        let b = bytes[i];
        if in_line_comment {
            if b == b'\n' {
                in_line_comment = false;
            }
            i += 1;
            continue;
        }
        if in_single {
            if b == b'\'' {
                if i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                    i += 2;
                    continue;
                }
                in_single = false;
            }
            i += 1;
            continue;
        }
        if in_double {
            if b == b'"' {
                in_double = false;
            }
            i += 1;
            continue;
        }
        if b == b'-' && i + 1 < bytes.len() && bytes[i + 1] == b'-' {
            in_line_comment = true;
            i += 2;
            continue;
        }
        if b == b'\'' {
            in_single = true;
        } else if b == b'"' {
            in_double = true;
        } else if b == b';' {
            let end = i + 1;
            if cursor <= end {
                let seg = full[start..end].trim();
                if !seg.is_empty() {
                    return seg.to_string();
                }
            }
            start = end;
        }
        i += 1;
    }

    let tail = full[start..].trim();
    if !tail.is_empty() {
        tail.to_string()
    } else {
        full
    }
}

/// Splits a SQL script into `(start_byte, end_byte, trimmed_sql)` spans.
pub fn sql_statement_spans(full: &str) -> Vec<(usize, usize, String)> {
    let bytes = full.as_bytes();
    let mut spans = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;
    let mut in_single = false;
    let mut in_double = false;
    let mut in_line_comment = false;

    while i < bytes.len() {
        let b = bytes[i];
        if in_line_comment {
            if b == b'\n' {
                in_line_comment = false;
            }
            i += 1;
            continue;
        }
        if in_single {
            if b == b'\'' {
                if i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                    i += 2;
                    continue;
                }
                in_single = false;
            }
            i += 1;
            continue;
        }
        if in_double {
            if b == b'"' {
                in_double = false;
            }
            i += 1;
            continue;
        }
        if b == b'-' && i + 1 < bytes.len() && bytes[i + 1] == b'-' {
            in_line_comment = true;
            i += 2;
            continue;
        }
        if b == b'\'' {
            in_single = true;
        } else if b == b'"' {
            in_double = true;
        } else if b == b';' {
            let end = i + 1;
            let raw = &full[start..end];
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                let lead = raw.len() - raw.trim_start().len();
                spans.push((start + lead, end, trimmed.to_string()));
            }
            start = end;
        }
        i += 1;
    }

    let raw = &full[start..];
    let trimmed = raw.trim();
    if !trimmed.is_empty() {
        let lead = raw.len() - raw.trim_start().len();
        spans.push((start + lead, full.len(), trimmed.to_string()));
    }
    spans
}

pub fn byte_offset_to_line_col(text: &str, offset: usize) -> (u32, u32) {
    let clamped = offset.min(text.len());
    let prefix = &text[..clamped];
    let line = prefix.bytes().filter(|&b| b == b'\n').count() as u32;
    let col = prefix
        .rsplit('\n')
        .next()
        .map(|s| s.chars().count() as u32)
        .unwrap_or(0);
    (line, col)
}

pub fn morph_delimited_list_sql(input: &str) -> String {
    let items: Vec<String> = input
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|item| format!("'{}'", item.replace('\'', "''")))
        .collect();
    if items.is_empty() {
        input.to_string()
    } else {
        format!("({})", items.join(", "))
    }
}

pub fn trim_sql_lines(input: &str) -> String {
    let lines: Vec<String> = input.lines().map(|l| l.trim().to_string()).collect();
    let mut out = lines.join("\n");
    if input.ends_with('\n') {
        out.push('\n');
    }
    out
}

pub fn toggle_block_comments(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.starts_with("/*") && trimmed.ends_with("*/") && trimmed.len() >= 4 {
        trimmed[2..trimmed.len() - 2].trim().to_string()
    } else {
        format!("/*\n{trimmed}\n*/")
    }
}

pub fn toggle_sql_comments(sql: &str) -> String {
    let lines: Vec<&str> = sql.lines().collect();
    let non_empty: Vec<&&str> = lines.iter().filter(|l| !l.trim().is_empty()).collect();
    if non_empty.is_empty() {
        return sql.to_string();
    }
    let all_commented = non_empty
        .iter()
        .all(|l| l.trim_start().starts_with("--"));
    let out: Vec<String> = lines
        .into_iter()
        .map(|line| {
            if line.trim().is_empty() {
                line.to_string()
            } else if all_commented {
                let leading_ws_len = line.len() - line.trim_start().len();
                let prefix = &line[..leading_ws_len];
                let rest = &line[leading_ws_len..];
                let stripped = rest
                    .strip_prefix("-- ")
                    .or_else(|| rest.strip_prefix("--"))
                    .unwrap_or(rest);
                format!("{prefix}{stripped}")
            } else {
                format!("-- {line}")
            }
        })
        .collect();
    let mut res = out.join("\n");
    if sql.ends_with('\n') {
        res.push('\n');
    }
    res
}

pub fn toggle_sql_case(sql: &str) -> String {
    let has_lower = sql.chars().any(|c| c.is_lowercase());
    if has_lower {
        sql.to_uppercase()
    } else {
        sql.to_lowercase()
    }
}

pub fn replace_nth_case_insensitive(
    haystack: &str,
    needle: &str,
    replacement: &str,
    nth: usize,
) -> Option<(String, usize)> {
    if needle.is_empty() {
        return None;
    }
    let h_lower = haystack.to_lowercase();
    let n_lower = needle.to_lowercase();
    let matches: Vec<(usize, &str)> = h_lower.match_indices(&n_lower).collect();
    if matches.is_empty() {
        return None;
    }
    let idx = nth % matches.len();
    let (byte_start, matched_lower) = matches[idx];
    let byte_end = (byte_start + matched_lower.len()).min(haystack.len());
    if !haystack.is_char_boundary(byte_start) || !haystack.is_char_boundary(byte_end) {
        return None;
    }
    let mut out = String::with_capacity(haystack.len() + replacement.len());
    out.push_str(&haystack[..byte_start]);
    out.push_str(replacement);
    out.push_str(&haystack[byte_end..]);
    let remaining = matches.len().saturating_sub(1);
    let next_idx = if remaining == 0 { 0 } else { idx % remaining };
    Some((out, next_idx))
}

pub fn replace_all_case_insensitive(
    haystack: &str,
    needle: &str,
    replacement: &str,
) -> (String, usize) {
    if needle.is_empty() {
        return (haystack.to_string(), 0);
    }
    let h_lower = haystack.to_lowercase();
    let n_lower = needle.to_lowercase();
    let mut out = String::with_capacity(haystack.len());
    let mut last = 0;
    let mut count = 0;
    for (start, m) in h_lower.match_indices(&n_lower) {
        let end = start + m.len();
        if start >= last
            && end <= haystack.len()
            && haystack.is_char_boundary(start)
            && haystack.is_char_boundary(end)
        {
            out.push_str(&haystack[last..start]);
            out.push_str(replacement);
            last = end;
            count += 1;
        }
    }
    out.push_str(&haystack[last..]);
    (out, count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn toggles_sql_comments_and_case() {
        let sql = "select id from users;\nselect name from users;";
        let commented = toggle_sql_comments(sql);
        assert_eq!(commented, "-- select id from users;\n-- select name from users;");
        assert_eq!(toggle_sql_comments(&commented), sql);

        let upper = toggle_sql_case("select id");
        assert_eq!(upper, "SELECT ID");
        assert_eq!(toggle_sql_case(&upper), "select id");
    }

    #[::core::prelude::v1::test]
    fn replaces_case_insensitively() {
        let (out, count) = replace_all_case_insensitive("SELECT a, A FROM t", "a", "b");
        assert_eq!(count, 2);
        assert_eq!(out, "SELECT b, b FROM t");
    }

    #[::core::prelude::v1::test]
    fn detects_destructive_ddl_and_production_writes() {
        let l = ferrumdb_core::UiLocale::PtBr;
        let drop_stmt = parse_script("DROP TABLE users;", &DriverKind::Sqlite).unwrap();
        let reason = detect_sql_confirmation_reason(&drop_stmt, false, true, true, l);
        assert!(reason.is_some());
        assert!(reason.unwrap().0.contains("DROP / TRUNCATE"));

        let update_stmt = parse_script("UPDATE users SET active = false;", &DriverKind::Sqlite).unwrap();
        assert!(detect_sql_confirmation_reason(&update_stmt, false, true, true, l).is_none());
        let prod_reason = detect_sql_confirmation_reason(&update_stmt, true, true, true, l);
        assert!(prod_reason.is_some());
        assert!(prod_reason.unwrap().0.contains("Produção"));

        let select_stmt = parse_script("SELECT * FROM users;", &DriverKind::Sqlite).unwrap();
        assert!(detect_sql_confirmation_reason(&select_stmt, true, true, true, l).is_none());
    }
}
