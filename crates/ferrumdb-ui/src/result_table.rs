use ferrumdb_core::{DbValue, ResultSet};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::StyledExt as _;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::table::{Column, ColumnSort, TableDelegate, TableState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashSet;

/// Adapts a `ferrumdb_core::ResultSet` for rendering in `gpui_kit::component::table::DataTable`.
pub struct QueryResultDelegate {
    result: ResultSet,
    original_rows: Vec<Vec<DbValue>>,
    filter_query: String,
    columns: Vec<Column>,
    editing_cell: Option<(usize, usize)>,
    edited_cells: HashSet<(usize, usize)>,
    inserted_rows: HashSet<usize>,
    inline_editor: Entity<InputState>,
}

impl QueryResultDelegate {
    pub fn new(result: ResultSet, inline_editor: Entity<InputState>) -> Self {
        let columns = build_columns(&result);
        let original_rows = result.rows.clone();
        Self {
            result,
            original_rows,
            filter_query: String::new(),
            columns,
            editing_cell: None,
            edited_cells: HashSet::new(),
            inserted_rows: HashSet::new(),
            inline_editor,
        }
    }

    pub fn set_result(&mut self, result: ResultSet) {
        self.columns = build_columns(&result);
        self.original_rows = result.rows.clone();
        self.editing_cell = None;
        self.edited_cells.clear();
        self.inserted_rows.clear();
        self.result = result;
        if !self.filter_query.is_empty() {
            self.apply_filter();
        }
    }

    pub fn editing_cell(&self) -> Option<(usize, usize)> {
        self.editing_cell
    }

    pub fn start_edit(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        window: &mut Window,
        cx: &mut App,
    ) {
        let current = self
            .result
            .rows
            .get(row_ix)
            .and_then(|r| r.get(col_ix))
            .map(|v| {
                if v.is_null() {
                    String::new()
                } else {
                    v.display_string()
                }
            })
            .unwrap_or_default();
        self.editing_cell = Some((row_ix, col_ix));
        self.inline_editor.update(cx, |input, cx| {
            input.set_value(current, window, cx);
        });
        let handle = self.inline_editor.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
    }

    pub fn cancel_edit(&mut self) {
        self.editing_cell = None;
    }

    pub fn set_filter(&mut self, query: &str) {
        if self.filter_query == query {
            return;
        }
        self.filter_query = query.to_string();
        self.apply_filter();
    }

    fn apply_filter(&mut self) {
        let needle = self.filter_query.trim().to_ascii_lowercase();
        if needle.is_empty() {
            self.result.rows = self.original_rows.clone();
            return;
        }
        self.result.rows = self
            .original_rows
            .iter()
            .filter(|row| {
                row.iter()
                    .any(|cell| cell.display_string().to_ascii_lowercase().contains(&needle))
            })
            .cloned()
            .collect();
    }

    pub fn result(&self) -> &ResultSet {
        &self.result
    }

    pub fn total_rows(&self) -> usize {
        self.original_rows.len()
    }

    pub fn update_cell(&mut self, row_ix: usize, col_ix: usize, val: DbValue) {
        if let Some(row) = self.result.rows.get_mut(row_ix)
            && let Some(cell) = row.get_mut(col_ix)
        {
            *cell = val.clone();
        }
        if let Some(row) = self.original_rows.get_mut(row_ix)
            && let Some(cell) = row.get_mut(col_ix)
        {
            *cell = val;
        }
        self.edited_cells.insert((row_ix, col_ix));
    }

    pub fn insert_blank_row(&mut self) -> usize {
        let new_row = vec![DbValue::Null; self.result.columns.len()];
        self.original_rows.push(new_row.clone());
        self.result.rows.push(new_row);
        let idx = self.result.rows.len().saturating_sub(1);
        self.inserted_rows.insert(idx);
        idx
    }

    pub fn insert_cloned_row(&mut self, row: Vec<DbValue>) -> usize {
        self.original_rows.push(row.clone());
        self.result.rows.push(row);
        let idx = self.result.rows.len().saturating_sub(1);
        self.inserted_rows.insert(idx);
        idx
    }

    pub fn remove_row(&mut self, row_ix: usize) {
        if row_ix < self.result.rows.len() {
            self.result.rows.remove(row_ix);
        }
        if row_ix < self.original_rows.len() {
            self.original_rows.remove(row_ix);
        }
    }
}

fn build_columns(result: &ResultSet) -> Vec<Column> {
    result
        .columns
        .iter()
        .map(|col| Column::new(col.name.clone(), col.name.clone()).sortable())
        .collect()
}

impl TableDelegate for QueryResultDelegate {
    fn columns_count(&self, _cx: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _cx: &App) -> usize {
        self.result.rows.len()
    }

    fn column(&self, col_ix: usize, _cx: &App) -> Column {
        self.columns
            .get(col_ix)
            .cloned()
            .unwrap_or_else(|| Column::new("col", ""))
    }

    fn perform_sort(
        &mut self,
        col_ix: usize,
        sort: ColumnSort,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) {
        match sort {
            ColumnSort::Default => {
                self.apply_filter();
            }
            ColumnSort::Ascending => {
                self.result.rows.sort_by(|a, b| {
                    let va = a.get(col_ix).unwrap_or(&DbValue::Null);
                    let vb = b.get(col_ix).unwrap_or(&DbValue::Null);
                    va.compare_for_sort(vb)
                });
            }
            ColumnSort::Descending => {
                self.result.rows.sort_by(|a, b| {
                    let va = a.get(col_ix).unwrap_or(&DbValue::Null);
                    let vb = b.get(col_ix).unwrap_or(&DbValue::Null);
                    vb.compare_for_sort(va)
                });
            }
        }
        cx.notify();
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        if self.editing_cell == Some((row_ix, col_ix)) {
            let theme = cx.theme();
            let bg = theme.background;
            let ring = theme.ring;
            return div()
                .id(("grid-cell-edit", row_ix * 1024 + col_ix))
                .relative()
                .w_full()
                .h_full()
                .child(
                    deferred(
                        div()
                            .w_full()
                            .px_2()
                            .py_0p5()
                            .bg(bg)
                            .border_1()
                            .border_color(ring)
                            .rounded_xs()
                            .shadow_sm()
                            .child(
                                Input::new(&self.inline_editor)
                                    .appearance(false)
                                    .bordered(false)
                                    .focus_bordered(false)
                                    .xsmall()
                                    .p_0(),
                            ),
                    )
                    .with_priority(10),
                )
                .into_any_element();
        }

        let text = self
            .result
            .rows
            .get(row_ix)
            .and_then(|row| row.get(col_ix))
            .map(|val| val.display_string())
            .unwrap_or_default();

        let is_null = self
            .result
            .rows
            .get(row_ix)
            .and_then(|row| row.get(col_ix))
            .is_some_and(|val| val.is_null());

        let is_inserted = self.inserted_rows.contains(&row_ix);
        let is_edited = self.edited_cells.contains(&(row_ix, col_ix));

        div()
            .id(("grid-cell", row_ix * 1024 + col_ix))
            .px_2()
            .text_sm()
            .when(is_inserted, |el| el.bg(rgba(0x22c55e22)))
            .when(!is_inserted && is_edited, |el| {
                el.bg(rgba(0xf59e0b2a)).font_semibold()
            })
            .when(is_null, |el| el.text_color(cx.theme().muted_foreground))
            .on_click(cx.listener(move |table, event: &ClickEvent, window, cx| {
                if event.click_count() >= 2 {
                    table.delegate_mut().start_edit(row_ix, col_ix, window, cx);
                    cx.notify();
                }
            }))
            .child(text)
            .into_any_element()
    }
}
