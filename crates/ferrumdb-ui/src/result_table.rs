use crate::app::FerrumDbApp;
use ferrumdb_core::{DataType, DbValue, ResultSet};
use gpui_kit::assets::IconName;
use gpui_kit::component::{ActiveTheme as _, Icon, ThemeMode};
use gpui_kit::component::Sizable as _;
use gpui_kit::component::StyledExt as _;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::table::{Column, ColumnSort, TableDelegate, TableState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::{HashMap, HashSet};

/// Adapts a `ferrumdb_core::ResultSet` for rendering in `gpui_kit::component::table::DataTable`.
pub struct QueryResultDelegate {
    result: ResultSet,
    original_rows: Vec<Vec<DbValue>>,
    filter_query: String,
    columns: Vec<Column>,
    visible_indices: Vec<Option<usize>>,
    col_order: Vec<usize>,
    zoom_pct: usize,
    hidden_cols: HashSet<String>,
    pinned_cols: HashSet<String>,
    col_widths: HashMap<String, f32>,
    editing_cell: Option<(usize, usize)>,
    edited_cells: HashSet<(usize, usize)>,
    inserted_rows: HashSet<usize>,
    undo_stack: Vec<(usize, usize, DbValue, DbValue)>,
    redo_stack: Vec<(usize, usize, DbValue, DbValue)>,
    undo_limit: usize,
    all_selected: bool,
    active_row: Option<usize>,
    active_cell: Option<(usize, usize)>,
    selection_anchor: Option<(usize, usize)>,
    selected_range: Option<((usize, usize), (usize, usize))>,
    colorize_data_types: bool,
    zebra_stripes: bool,
    show_row_numbers: bool,
    show_null_badge: bool,
    row_offset: usize,
    loading_more: bool,
    has_more_pages: bool,
    null_label: SharedString,
    cell_previews: Vec<Vec<SharedString>>,
    inline_editor: Entity<InputState>,
    app: WeakEntity<FerrumDbApp>,
}

impl QueryResultDelegate {
    pub fn new(
        result: ResultSet,
        inline_editor: Entity<InputState>,
        app: WeakEntity<FerrumDbApp>,
    ) -> Self {
        let col_order: Vec<usize> = (0..result.columns.len()).collect();
        let (columns, visible_indices) = build_columns(
            &result,
            &col_order,
            100,
            &HashSet::new(),
            &HashSet::new(),
            &HashMap::new(),
            true,
        );
        let original_rows = result.rows.clone();
        let cell_previews = build_cell_previews(&result.rows);
        Self {
            result,
            original_rows,
            filter_query: String::new(),
            columns,
            visible_indices,
            col_order,
            zoom_pct: 100,
            hidden_cols: HashSet::new(),
            pinned_cols: HashSet::new(),
            col_widths: HashMap::new(),
            editing_cell: None,
            edited_cells: HashSet::new(),
            inserted_rows: HashSet::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            undo_limit: 50,
            all_selected: false,
            active_row: None,
            active_cell: None,
            selection_anchor: None,
            selected_range: None,
            colorize_data_types: true,
            zebra_stripes: true,
            show_row_numbers: true,
            show_null_badge: true,
            row_offset: 0,
            loading_more: false,
            has_more_pages: false,
            null_label: SharedString::from("[NULL]"),
            cell_previews,
            inline_editor,
            app,
        }
    }

    pub fn set_result(&mut self, result: ResultSet) {
        self.hidden_cols.clear();
        self.pinned_cols.clear();
        self.col_widths.clear();
        self.col_order = (0..result.columns.len()).collect();
        self.original_rows = result.rows.clone();
        self.editing_cell = None;
        self.edited_cells.clear();
        self.inserted_rows.clear();
        self.all_selected = false;
        self.active_row = None;
        self.active_cell = None;
        self.selection_anchor = None;
        self.selected_range = None;
        self.loading_more = false;
        self.has_more_pages = result.truncated;
        self.result = result;
        self.rebuild_columns();
        if !self.filter_query.is_empty() {
            self.apply_filter();
        } else {
            self.rebuild_cell_previews();
        }
    }

    pub fn append_rows(&mut self, new_rows: Vec<Vec<DbValue>>, has_more: bool) {
        self.result.truncated = has_more;
        self.has_more_pages = has_more;
        if new_rows.is_empty() {
            return;
        }
        self.original_rows.extend(new_rows.iter().cloned());
        if !self.filter_query.is_empty() {
            self.apply_filter();
        } else {
            let new_previews = build_cell_previews(&new_rows);
            self.result.rows.extend(new_rows);
            self.cell_previews.extend(new_previews);
        }
    }

    pub fn active_cell(&self) -> Option<(usize, usize)> {
        self.active_cell
    }

    pub fn set_active_selection(&mut self, row: Option<usize>, cell: Option<(usize, usize)>) {
        self.active_row = row;
        self.active_cell = cell;
        self.selection_anchor = cell;
        self.selected_range = cell.map(|c| (c, c));
    }

    pub fn select_cell_with_modifiers(&mut self, row: usize, col: usize, shift: bool) {
        self.all_selected = false;
        self.active_row = Some(row);
        self.active_cell = Some((row, col));
        if shift && let Some(anchor) = self.selection_anchor {
            let r0 = anchor.0.min(row);
            let r1 = anchor.0.max(row);
            let c0 = anchor.1.min(col);
            let c1 = anchor.1.max(col);
            self.selected_range = Some(((r0, c0), (r1, c1)));
        } else {
            self.selection_anchor = Some((row, col));
            self.selected_range = Some(((row, col), (row, col)));
        }
    }

    pub fn selection_summary(&self) -> Option<SelectionSummary> {
        if self.all_selected {
            let row_count = self.result.rows.len();
            let col_count = self.result.columns.len();
            if row_count == 0 || col_count == 0 {
                return None;
            }
            return Some(compute_selection_summary(
                &self.result.rows,
                (0, 0),
                (row_count - 1, col_count - 1),
            ));
        }
        let ((r0, c0), (r1, c1)) = self.selected_range?;
        if self.result.rows.is_empty() || self.result.columns.is_empty() {
            return None;
        }
        Some(compute_selection_summary(&self.result.rows, (r0, c0), (r1, c1)))
    }

    pub fn has_more_pages(&self) -> bool {
        self.has_more_pages
    }

    pub fn is_loading_more(&self) -> bool {
        self.loading_more
    }

    pub fn set_loading_more(&mut self, loading: bool) {
        self.loading_more = loading;
    }

    pub fn set_has_more(&mut self, has_more: bool) {
        self.has_more_pages = has_more;
    }

    pub fn mark_no_more(&mut self) {
        self.result.truncated = false;
        self.has_more_pages = false;
    }

    pub fn filter_query(&self) -> &str {
        &self.filter_query
    }

    fn rebuild_cell_previews(&mut self) {
        self.cell_previews = build_cell_previews(&self.result.rows);
    }

    pub fn real_col_ix(&self, visible_col_ix: usize) -> Option<usize> {
        self.visible_indices.get(visible_col_ix).copied().flatten()
    }

    fn rebuild_columns(&mut self) {
        if self.col_order.len() != self.result.columns.len() {
            self.col_order = (0..self.result.columns.len()).collect();
        }
        let (cols, vis) = build_columns(
            &self.result,
            &self.col_order,
            self.zoom_pct,
            &self.hidden_cols,
            &self.pinned_cols,
            &self.col_widths,
            self.show_row_numbers,
        );
        self.columns = cols;
        self.visible_indices = vis;
    }

    pub fn visible_col_ix_for_real(&self, real_col_ix: usize) -> Option<usize> {
        self.visible_indices
            .iter()
            .position(|v| *v == Some(real_col_ix))
    }

    pub fn move_column_left_by_name(&mut self, col_name: &str) {
        if let Some(real_ix) = self.result.columns.iter().position(|c| c.name == col_name) {
            self.move_column_left(real_ix);
        }
    }

    pub fn move_column_right_by_name(&mut self, col_name: &str) {
        if let Some(real_ix) = self.result.columns.iter().position(|c| c.name == col_name) {
            self.move_column_right(real_ix);
        }
    }

    pub fn move_column_left(&mut self, real_col_ix: usize) {
        if let Some(pos) = self.col_order.iter().position(|&c| c == real_col_ix)
            && pos > 0
        {
            self.col_order.swap(pos, pos - 1);
            self.rebuild_columns();
        }
    }

    pub fn move_column_right(&mut self, real_col_ix: usize) {
        if let Some(pos) = self.col_order.iter().position(|&c| c == real_col_ix)
            && pos + 1 < self.col_order.len()
        {
            self.col_order.swap(pos, pos + 1);
            self.rebuild_columns();
        }
    }

    pub fn zoom_in(&mut self) -> usize {
        self.zoom_pct = (self.zoom_pct + 15).min(200);
        self.rebuild_columns();
        self.zoom_pct
    }

    pub fn zoom_out(&mut self) -> usize {
        self.zoom_pct = self.zoom_pct.saturating_sub(15).max(70);
        self.rebuild_columns();
        self.zoom_pct
    }

    pub fn reset_cell_to_original(&mut self, row_ix: usize, real_col_ix: usize) -> Option<DbValue> {
        let orig = self.original_rows.get(row_ix)?.get(real_col_ix)?.clone();
        if let Some(cell) = self.result.rows.get_mut(row_ix).and_then(|r| r.get_mut(real_col_ix)) {
            *cell = orig.clone();
        }
        if let Some(preview_cell) = self.cell_previews.get_mut(row_ix).and_then(|r| r.get_mut(real_col_ix)) {
            *preview_cell = SharedString::from(format_cell_preview(&orig));
        }
        self.edited_cells.remove(&(row_ix, real_col_ix));
        Some(orig)
    }

    pub fn toggle_pin_column(&mut self, col_name: &str) {
        if !self.pinned_cols.remove(col_name) {
            self.pinned_cols.insert(col_name.to_string());
        }
        self.rebuild_columns();
    }

    pub fn hide_column(&mut self, col_name: &str) {
        if self.visible_indices.len() > 1 {
            self.hidden_cols.insert(col_name.to_string());
            self.rebuild_columns();
        }
    }

    pub fn hide_empty_columns(&mut self) {
        for (idx, col) in self.result.columns.iter().enumerate() {
            let all_empty = self.result.rows.iter().all(|row| {
                row.get(idx)
                    .is_none_or(|v| v.is_null() || v.display_string().trim().is_empty())
            });
            if all_empty && self.visible_indices.len() > 1 {
                self.hidden_cols.insert(col.name.clone());
            }
        }
        self.rebuild_columns();
    }

    pub fn show_all_columns(&mut self) {
        self.hidden_cols.clear();
        self.rebuild_columns();
    }

    pub fn fit_columns_to_values(&mut self) {
        let paginated = self.has_more_pages || self.result.truncated;
        for (idx, col) in self.result.columns.iter().enumerate() {
            let width = compute_auto_column_width(&col.name, &self.result.rows, idx, paginated);
            self.col_widths.insert(col.name.clone(), width);
        }
        self.rebuild_columns();
    }

    pub fn fit_columns_to_screen(&mut self) {
        self.col_widths.clear();
        self.rebuild_columns();
    }

    pub fn is_all_selected(&self) -> bool {
        self.all_selected
    }

    pub fn toggle_select_all(&mut self) {
        self.all_selected = !self.all_selected;
    }

    pub fn set_all_selected(&mut self, selected: bool) {
        self.all_selected = selected;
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
        if col_ix >= self.result.columns.len() {
            return;
        }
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
            self.rebuild_cell_previews();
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
        self.rebuild_cell_previews();
    }

    pub fn result(&self) -> &ResultSet {
        &self.result
    }

    pub fn total_rows(&self) -> usize {
        self.original_rows.len()
    }

    pub fn update_cell(&mut self, row_ix: usize, col_ix: usize, val: DbValue) {
        let prev = self
            .result
            .rows
            .get(row_ix)
            .and_then(|r| r.get(col_ix))
            .cloned()
            .unwrap_or(DbValue::Null);
        if prev != val {
            if self.undo_stack.len() >= self.undo_limit.max(1) {
                self.undo_stack.remove(0);
            }
            self.undo_stack
                .push((row_ix, col_ix, prev, val.clone()));
            self.redo_stack.clear();
        }
        self.apply_cell_raw(row_ix, col_ix, val);
        self.edited_cells.insert((row_ix, col_ix));
    }

    fn apply_cell_raw(&mut self, row_ix: usize, col_ix: usize, val: DbValue) {
        if let Some(preview_cell) = self.cell_previews.get_mut(row_ix).and_then(|r| r.get_mut(col_ix)) {
            *preview_cell = SharedString::from(format_cell_preview(&val));
        }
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
    }

    pub fn set_undo_limit(&mut self, limit: usize) {
        self.undo_limit = limit.max(1);
        if self.undo_stack.len() > self.undo_limit {
            let excess = self.undo_stack.len() - self.undo_limit;
            self.undo_stack.drain(0..excess);
        }
    }

    pub fn undo_last_edit(&mut self) -> bool {
        let Some((r, c, prev, next)) = self.undo_stack.pop() else {
            return false;
        };
        self.apply_cell_raw(r, c, prev.clone());
        self.redo_stack.push((r, c, prev, next));
        true
    }

    pub fn redo_last_edit(&mut self) -> bool {
        let Some((r, c, prev, next)) = self.redo_stack.pop() else {
            return false;
        };
        self.apply_cell_raw(r, c, next.clone());
        self.undo_stack.push((r, c, prev, next));
        true
    }

    pub fn insert_blank_row_after(&mut self, after: Option<usize>) -> usize {
        let new_row = vec![DbValue::Null; self.result.columns.len()];
        let idx = match after {
            Some(pos) if pos + 1 < self.result.rows.len() => {
                let target = pos + 1;
                self.original_rows.insert(target, new_row.clone());
                self.result.rows.insert(target, new_row);
                target
            }
            _ => {
                self.original_rows.push(new_row.clone());
                self.result.rows.push(new_row);
                self.result.rows.len().saturating_sub(1)
            }
        };
        self.inserted_rows.insert(idx);
        self.rebuild_cell_previews();
        idx
    }

    pub fn insert_cloned_row(&mut self, row: Vec<DbValue>) -> usize {
        self.original_rows.push(row.clone());
        self.result.rows.push(row);
        let idx = self.result.rows.len().saturating_sub(1);
        self.inserted_rows.insert(idx);
        self.rebuild_cell_previews();
        idx
    }

    pub fn remove_row(&mut self, row_ix: usize) {
        if row_ix < self.result.rows.len() {
            self.result.rows.remove(row_ix);
        }
        if row_ix < self.original_rows.len() {
            self.original_rows.remove(row_ix);
        }
        if row_ix < self.cell_previews.len() {
            self.cell_previews.remove(row_ix);
        }
    }
}

fn build_columns(
    result: &ResultSet,
    col_order: &[usize],
    zoom_pct: usize,
    hidden_cols: &HashSet<String>,
    pinned_cols: &HashSet<String>,
    col_widths: &HashMap<String, f32>,
    show_row_numbers: bool,
) -> (Vec<Column>, Vec<Option<usize>>) {
    let mut cols = Vec::new();
    let mut vis = Vec::new();
    let scale = (zoom_pct as f32) / 100.0;
    if show_row_numbers && !result.columns.is_empty() {
        cols.push(
            Column::new("__row_num__", "")
                .width(px(54. * scale))
                .fixed_left()
                .p_0(),
        );
        vis.push(None);
    }
    let indices: Vec<usize> = if col_order.len() == result.columns.len() {
        col_order.to_vec()
    } else {
        (0..result.columns.len()).collect()
    };
    for idx in indices {
        let Some(col) = result.columns.get(idx) else {
            continue;
        };
        if hidden_cols.contains(&col.name) {
            continue;
        }
        let mut c = Column::new(col.name.clone(), col.name.clone())
            .sortable()
            .p_0();
        if pinned_cols.contains(&col.name) {
            c = c.fixed_left();
        }
        let default_w =
            compute_auto_column_width(&col.name, &result.rows, idx, result.truncated);
        if let Some(&w) = col_widths.get(&col.name) {
            c = c.width(px(w * scale));
        } else {
            c = c.width(px(default_w * scale));
        }
        cols.push(c);
        vis.push(Some(idx));
    }
    (cols, vis)
}

fn compute_auto_column_width(
    col_name: &str,
    rows: &[Vec<DbValue>],
    col_idx: usize,
    is_paginated: bool,
) -> f32 {
    let hdr_w = col_name.chars().count() as f32 * 8.5 + 76.0;
    let sample_limit = if is_paginated { rows.len() } else { 30 };
    let sample_w = rows
        .iter()
        .take(sample_limit)
        .filter_map(|r| r.get(col_idx))
        .map(|v| v.display_string().chars().count() as f32 * 8.4 + 36.0)
        .fold(0.0f32, f32::max);
    hdr_w.max(sample_w).clamp(110.0, 560.0)
}

fn data_type_badge(dt: &DataType) -> (&'static str, Rgba) {
    match dt {
        DataType::Boolean => ("[✓]", rgb(0x059669)),
        DataType::Integer | DataType::Float | DataType::Decimal => ("123", rgb(0x2563eb)),
        DataType::Date | DataType::Time | DataType::Timestamp => ("⏱", rgb(0xd97706)),
        DataType::Uuid => ("ID", rgb(0x7c3aed)),
        DataType::Json => ("{}", rgb(0xea580c)),
        DataType::Array(_) => ("[]", rgb(0x0891b2)),
        DataType::Blob => ("01", rgb(0x64748b)),
        _ => ("AZ", rgb(0x0284c7)),
    }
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
        let Some(real_ix) = self.real_col_ix(col_ix) else {
            return;
        };
        match sort {
            ColumnSort::Default => {
                self.apply_filter();
            }
            ColumnSort::Ascending => {
                self.result.rows.sort_by(|a, b| {
                    let va = a.get(real_ix).unwrap_or(&DbValue::Null);
                    let vb = b.get(real_ix).unwrap_or(&DbValue::Null);
                    va.compare_for_sort(vb)
                });
                self.rebuild_cell_previews();
            }
            ColumnSort::Descending => {
                self.result.rows.sort_by(|a, b| {
                    let va = a.get(real_ix).unwrap_or(&DbValue::Null);
                    let vb = b.get(real_ix).unwrap_or(&DbValue::Null);
                    vb.compare_for_sort(va)
                });
                self.rebuild_cell_previews();
            }
        }
        cx.notify();
    }

    fn render_th(
        &mut self,
        col_ix: usize,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some(real_ix) = self.real_col_ix(col_ix) else {
            let app_weak = self.app.clone();
            let all_sel = self.all_selected;
            return div()
                .id("grid-th-select-all")
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_xs()
                .font_bold()
                .text_color(if all_sel { rgb(0x15803d) } else { rgb(0x16a34a) })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    let _ = app_weak.update(cx, |app, cx| {
                        app.toggle_select_all_grid(cx);
                    });
                })
                .child("◎")
                .into_any_element();
        };
        let col_meta = self.result.columns.get(real_ix);
        let col_name = col_meta
            .map(|c| c.name.clone())
            .unwrap_or_else(|| self.column(col_ix, cx).name.to_string());
        let (badge, badge_color) = col_meta
            .map(|c| data_type_badge(&c.data_type))
            .unwrap_or(("AZ", rgb(0x0284c7)));
        let (is_pk, is_fk) = self
            .app
            .upgrade()
            .and_then(|app| {
                app.read(cx).selected_structure.as_ref().map(|st| {
                    let pk = st
                        .columns
                        .iter()
                        .any(|c| c.name == col_name && c.is_primary_key);
                    let fk = st
                        .foreign_keys
                        .iter()
                        .any(|f| f.columns.iter().any(|fc| fc == &col_name));
                    (pk, fk)
                })
            })
            .unwrap_or((false, false));
        let is_pinned = self.pinned_cols.contains(&col_name);
        let has_hidden = !self.hidden_cols.is_empty();
        let app_weak = self.app.clone();
        let table_entity = cx.entity().clone();
        let col_for_menu = col_name.clone();

        div()
            .id(("grid-th", col_ix))
            .size_full()
            .px_2()
            .flex()
            .items_center()
            .gap_1p5()
            .overflow_hidden()
            .child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(badge_color)
                    .child(badge),
            )
            .when(is_pk, |el| {
                el.child(div().text_xs().text_color(rgb(0xca8a04)).child("🔑"))
            })
            .when(is_fk, |el| {
                el.child(div().text_xs().text_color(rgb(0xea580c)).child("↗"))
            })
            .when(is_pinned, |el| {
                el.child(div().text_xs().text_color(rgb(0xd97706)).child("📌"))
            })
            .child(div().truncate().child(col_name))
            .context_menu(move |menu, window, cx| {
                let app_copy = app_weak.clone();
                let app_flt = app_weak.clone();
                let app_sort = app_weak.clone();
                let app_nav = app_weak.clone();
                let app_edit = app_weak.clone();
                let app_pan = app_weak.clone();
                let (sample_for_flt, distinct_vals): (Option<String>, Vec<String>) = {
                    let rows = &table_entity.read(cx).delegate().result.rows;
                    let mut seen = std::collections::HashSet::new();
                    let mut distinct = Vec::new();
                    let mut first = None;
                    for r in rows {
                        if let Some(v) = r.get(real_ix)
                            && !v.is_null()
                        {
                            let raw = v.display_string();
                            if first.is_none() {
                                first = Some(format_cell_preview(v));
                            }
                            if distinct.len() < 12 && seen.insert(raw.clone()) {
                                distinct.push(raw);
                            }
                        }
                    }
                    (first, distinct)
                };
                let app_exp = app_weak.clone();
                let app_sql = app_weak.clone();
                let app_tog = app_weak.clone();
                let app_ref = app_weak.clone();
                let tbl_pin = table_entity.clone();
                let tbl_fit_s = table_entity.clone();
                let tbl_fit_v = table_entity.clone();
                let tbl_hide_emp = table_entity.clone();
                let tbl_hide = table_entity.clone();
                let tbl_show_all = table_entity.clone();
                let c_copy = col_for_menu.clone();
                let c_pin = col_for_menu.clone();
                let c_hide = col_for_menu.clone();
                let c_flt = col_for_menu.clone();
                let c_sort = col_for_menu.clone();
                let c_sql = col_for_menu.clone();

                let mut m = menu
                    .item(
                        PopupMenuItem::new("Copiar nome da(s) coluna(s)")
                            .icon(IconName::Copy)
                            .on_click(move |_, _, cx| {
                                let name = c_copy.clone();
                                let _ = app_copy.update(cx, |app, cx| {
                                    app.copy_text_to_clipboard(
                                        name,
                                        "Nome da coluna copiado",
                                        cx,
                                    );
                                });
                            }),
                    )
                    .submenu_with_icon(
                        Some(Icon::new(IconName::ListFilter)),
                        "Filtrar (F11)",
                        window,
                        cx,
                        move |sub, sub_window, sub_cx| {
                            let ident = format!("\"{}\"", c_flt.replace('"', "\"\""));
                            let focus_app = app_flt.clone();
                            let clear_app = app_flt.clone();
                            let mut s = sub
                                .item(
                                    PopupMenuItem::new("Localizar / Filtrar (Ctrl+F)")
                                        .icon(IconName::Search)
                                        .on_click(move |_, window, cx| {
                                            let _ = focus_app.update(cx, |app, cx| {
                                                app.result_filter.update(cx, |i, cx| {
                                                    i.focus(window, cx);
                                                });
                                            });
                                        }),
                                );
                            if let Some(raw_val) = sample_for_flt.clone() {
                                let esc = raw_val.replace('\'', "''");
                                let preview: String = raw_val.chars().take(18).collect();
                                let lit = format!("'{esc}'");
                                s = s.separator();
                                for (op, label) in [
                                    ("=", format!("{c_flt} = '{preview}'")),
                                    ("<>", format!("{c_flt} <> '{preview}'")),
                                    (">", format!("{c_flt} > '{preview}'")),
                                    ("<", format!("{c_flt} < '{preview}'")),
                                ] {
                                    let a = app_flt.clone();
                                    let expr = format!("{ident} {op} {lit}");
                                    s = s.item(PopupMenuItem::new(label).on_click(
                                        move |_, window, cx| {
                                            let e = expr.clone();
                                            let _ = a.update(cx, |app, cx| {
                                                app.result_filter.update(cx, |i, cx| {
                                                    i.set_value(e, window, cx);
                                                });
                                                app.apply_grid_filter(window, cx);
                                            });
                                        },
                                    ));
                                }
                                for op in ["LIKE", "ILIKE"] {
                                    let a = app_flt.clone();
                                    let expr = format!("{ident} {op} '%{esc}%'");
                                    let label = format!("{c_flt} {op} '%{preview}%'");
                                    s = s.item(PopupMenuItem::new(label).on_click(
                                        move |_, window, cx| {
                                            let e = expr.clone();
                                            let _ = a.update(cx, |app, cx| {
                                                app.result_filter.update(cx, |i, cx| {
                                                    i.set_value(e, window, cx);
                                                });
                                                app.apply_grid_filter(window, cx);
                                            });
                                        },
                                    ));
                                }
                            }
                            s = s.separator();
                            for op in ["=", "<>", ">", "<", "LIKE", "ILIKE"] {
                                let a = app_flt.clone();
                                let prefill = format!("{ident} {op} ");
                                let label = format!("{c_flt} {op} ..");
                                s = s.item(PopupMenuItem::new(label).on_click(
                                    move |_, window, cx| {
                                        let p = prefill.clone();
                                        let _ = a.update(cx, |app, cx| {
                                            app.result_filter.update(cx, |i, cx| {
                                                i.set_value(p, window, cx);
                                                i.focus(window, cx);
                                            });
                                        });
                                    },
                                ));
                            }
                            let a_null = app_flt.clone();
                            let a_nnull = app_flt.clone();
                            let id_null = ident.clone();
                            let id_nnull = ident.clone();
                            let id_dist = ident;
                            if !distinct_vals.is_empty() {
                                let vals_for_sub = distinct_vals.clone();
                                let app_dist = app_flt.clone();
                                s = s.separator().submenu(
                                    "Filtrar por valor...",
                                    sub_window,
                                    sub_cx,
                                    move |vsub, _, _| {
                                        let mut vm = vsub;
                                        for raw_v in &vals_for_sub {
                                            let esc = raw_v.replace('\'', "''");
                                            let preview: String = raw_v.chars().take(36).collect();
                                            let expr = format!("{id_dist} = '{esc}'");
                                            let a = app_dist.clone();
                                            vm = vm.item(PopupMenuItem::new(preview).on_click(
                                                move |_, window, cx| {
                                                    let e = expr.clone();
                                                    let _ = a.update(cx, |app, cx| {
                                                        app.result_filter.update(cx, |i, cx| {
                                                            i.set_value(e, window, cx);
                                                        });
                                                        app.apply_grid_filter(window, cx);
                                                    });
                                                },
                                            ));
                                        }
                                        vm
                                    },
                                );
                            }
                            s.separator()
                                .item(PopupMenuItem::new(format!("{c_flt} IS NULL")).on_click(
                                    move |_, window, cx| {
                                        let e = format!("{id_null} IS NULL");
                                        let _ = a_null.update(cx, |app, cx| {
                                            app.result_filter.update(cx, |i, cx| {
                                                i.set_value(e, window, cx);
                                            });
                                            app.apply_grid_filter(window, cx);
                                        });
                                    },
                                ))
                                .item(PopupMenuItem::new(format!("{c_flt} IS NOT NULL")).on_click(
                                    move |_, window, cx| {
                                        let e = format!("{id_nnull} IS NOT NULL");
                                        let _ = a_nnull.update(cx, |app, cx| {
                                            app.result_filter.update(cx, |i, cx| {
                                                i.set_value(e, window, cx);
                                            });
                                            app.apply_grid_filter(window, cx);
                                        });
                                    },
                                ))
                                .separator()
                                .item(
                                    PopupMenuItem::new(ferrumdb_core::t(
                                        crate::app::current_locale(sub_cx),
                                        "grid.clear_filters_sort",
                                    ))
                                    .icon(IconName::X)
                                    .on_click({
                                        let c_app = clear_app.clone();
                                        move |_, window, cx| {
                                            let _ = c_app.update(cx, |app, cx| {
                                                app.grid_order_by = None;
                                                app.result_filter.update(cx, |i, cx| {
                                                    i.set_value(String::new(), window, cx);
                                                });
                                                app.apply_grid_filter(window, cx);
                                            });
                                        }
                                    }),
                                )
                                .separator()
                                .item(
                                    PopupMenuItem::new(ferrumdb_core::t(
                                        crate::app::current_locale(sub_cx),
                                        "grid.save_filter_preset",
                                    ))
                                    .icon(IconName::Save)
                                    .on_click({
                                        let s_app = clear_app.clone();
                                        move |_, _, cx| {
                                            let _ = s_app.update(cx, |app, cx| {
                                                app.save_grid_filter_preset(cx);
                                            });
                                        }
                                    }),
                                )
                                .item(
                                    PopupMenuItem::new(ferrumdb_core::t(
                                        crate::app::current_locale(sub_cx),
                                        "grid.reset_filter_preset",
                                    ))
                                    .on_click(move |_, window, cx| {
                                        let _ = clear_app.update(cx, |app, cx| {
                                            app.reset_grid_filter_preset(window, cx);
                                        });
                                    }),
                                )
                        },
                    )
                    .submenu_with_icon(
                        Some(Icon::new(IconName::ArrowUp)),
                        ferrumdb_core::t(crate::app::current_locale(cx), "grid.sort"),
                        window,
                        cx,
                        move |sub, _, cx| {
                            let l = crate::app::current_locale(cx);
                            let s1 = app_sort.clone();
                            let s2 = app_sort.clone();
                            let s3 = app_sort.clone();
                            let n1 = c_sort.clone();
                            let n2 = c_sort.clone();
                            sub.item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "grid.sort_asc"))
                                    .icon(IconName::ArrowUp)
                                    .on_click(move |_, _, cx| {
                                        let _ = s1.update(cx, |app, cx| {
                                            app.grid_order_by = Some((n1.clone(), true));
                                            app.refresh_grid_data(cx);
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "grid.sort_desc"))
                                    .icon(IconName::ArrowDown)
                                    .on_click(move |_, _, cx| {
                                        let _ = s2.update(cx, |app, cx| {
                                            app.grid_order_by = Some((n2.clone(), false));
                                            app.refresh_grid_data(cx);
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "grid.sort_clear"))
                                    .icon(IconName::X)
                                    .on_click(move |_, _, cx| {
                                        let _ = s3.update(cx, |app, cx| {
                                            app.grid_order_by = None;
                                            app.refresh_grid_data(cx);
                                        });
                                    }),
                            )
                        },
                    )
                    .submenu_with_icon(
                        Some(Icon::new(IconName::ChevronRight)),
                        ferrumdb_core::t(crate::app::current_locale(cx), "grid.navigate"),
                        window,
                        cx,
                        move |sub, _, cx| {
                            let l = crate::app::current_locale(cx);
                            let n0 = app_nav.clone();
                            let n1 = app_nav.clone();
                            let n2 = app_nav.clone();
                            let n3 = app_nav.clone();
                            sub.item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "grid.first_page"))
                                    .icon(IconName::ChevronsLeft)
                                    .on_click(move |_, _, cx| {
                                        let _ = n0.update(cx, |app, cx| app.grid_first_page(cx));
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "grid.prev_page"))
                                    .icon(IconName::ChevronLeft)
                                    .on_click(move |_, _, cx| {
                                        let _ = n1.update(cx, |app, cx| app.grid_prev_page(cx));
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "grid.next_page"))
                                    .icon(IconName::ChevronRight)
                                    .on_click(move |_, _, cx| {
                                        let _ = n2.update(cx, |app, cx| app.grid_next_page(cx));
                                    }),
                            )
                            .separator()
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "menu.db.er_diagram"))
                                    .icon(IconName::GitBranch)
                                    .on_click(move |_, _, cx| {
                                        let _ = n3.update(cx, |app, cx| {
                                            app.set_bottom_view(crate::app::BottomViewMode::Erd, cx);
                                        });
                                    }),
                            )
                        },
                    )
                    .submenu_with_icon(
                        Some(Icon::new(IconName::Pencil)),
                        ferrumdb_core::t(crate::app::current_locale(cx), "grid.edit_menu"),
                        window,
                        cx,
                        move |sub, _, cx| {
                            let l = crate::app::current_locale(cx);
                            let e1 = app_edit.clone();
                            let e2 = app_edit.clone();
                            let e3 = app_edit.clone();
                            let e4 = app_edit.clone();
                            sub.item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "grid.edit_value"))
                                    .icon(IconName::Pencil)
                                    .on_click(move |_, window, cx| {
                                        let _ = e1.update(cx, |app, cx| {
                                            app.start_inline_cell_edit(window, cx);
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "grid.set_cell_null"))
                                    .icon(IconName::X)
                                    .on_click(move |_, _, cx| {
                                        let _ = e2.update(cx, |app, cx| app.set_selected_cell_null(cx));
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "grid.dup_row"))
                                    .icon(IconName::Plus)
                                    .on_click(move |_, window, cx| {
                                        let _ = e3.update(cx, |app, cx| {
                                            app.duplicate_selected_grid_row(window, cx);
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "grid.del_row"))
                                    .icon(IconName::Trash)
                                    .on_click(move |_, _, cx| {
                                        let _ = e4.update(cx, |app, cx| {
                                            app.delete_selected_grid_row(cx);
                                        });
                                    }),
                            )
                        },
                    )
                    .submenu_with_icon(
                        Some(Icon::new(IconName::LayoutDashboard)),
                        ferrumdb_core::t(crate::app::current_locale(cx), "grid.panels"),
                        window,
                        cx,
                        move |sub, _, cx| {
                            let l = crate::app::current_locale(cx);
                            let p1 = app_pan.clone();
                            let p2 = app_pan.clone();
                            let p3 = app_pan.clone();
                            sub.item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "grid.panel_record"))
                                    .on_click(move |_, _, cx| {
                                        let _ = p1.update(cx, |app, cx| {
                                            app.data_display_mode = crate::app::DataDisplayMode::Record;
                                            cx.notify();
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "grid.panel_table_props"))
                                    .on_click(move |_, _, cx| {
                                        let _ = p2.update(cx, |app, cx| {
                                            app.set_bottom_view(crate::app::BottomViewMode::Structure, cx);
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "grid.panel_sql_output"))
                                    .on_click(move |_, _, cx| {
                                        let _ = p3.update(cx, |app, cx| {
                                            app.set_bottom_view(crate::app::BottomViewMode::Output, cx);
                                        });
                                    }),
                            )
                        },
                    )
                    .separator()
                    .submenu_with_icon(
                        Some(Icon::new(IconName::Upload)),
                        ferrumdb_core::t(crate::app::current_locale(cx), "grid.export_data"),
                        window,
                        cx,
                        move |sub, _, cx| {
                            let l = crate::app::current_locale(cx);
                            let e1 = app_exp.clone();
                            let e2 = app_exp.clone();
                            let e3 = app_exp.clone();
                            let e4 = app_exp.clone();
                            sub.item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "grid.export_file_cfg"))
                                    .icon(IconName::Download)
                                    .on_click(move |_, _, cx| {
                                        let _ = e4.update(cx, |app, cx| {
                                            app.open_export_modal(ferrumdb_core::ExportFormat::Csv, cx);
                                        });
                                    }),
                            )
                            .separator()
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "grid.copy_csv"))
                                    .on_click(move |_, _, cx| {
                                        let _ = e1.update(cx, |app, cx| app.export_current_csv(cx));
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "grid.copy_json"))
                                    .on_click(move |_, _, cx| {
                                        let _ = e2.update(cx, |app, cx| app.export_current_json(cx));
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "grid.copy_sql_inserts"))
                                    .on_click(move |_, _, cx| {
                                        let _ = e3.update(cx, |app, cx| app.export_current_sql(cx));
                                    }),
                            )
                        },
                    )
                    .submenu_with_icon(
                        Some(Icon::new(IconName::Code)),
                        ferrumdb_core::t(crate::app::current_locale(cx), "grid.gen_sql"),
                        window,
                        cx,
                        move |sub, _, cx| {
                            let l = crate::app::current_locale(cx);
                            let g1 = app_sql.clone();
                            let g2 = app_sql.clone();
                            let n1 = c_sql.clone();
                            let n2 = c_sql.clone();
                            sub.item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "grid.gen_select_col"))
                                    .on_click(move |_, window, cx| {
                                        let _ = g1.update(cx, |app, cx| {
                                            let tbl = app
                                                .selected_structure
                                                .as_ref()
                                                .map(|s| s.table_name.clone())
                                                .unwrap_or_else(|| "tabela".to_string());
                                            let sql = format!("SELECT \"{n1}\" FROM \"{tbl}\" LIMIT 100;");
                                            app.load_sql_into_active_tab(sql, window, cx);
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "grid.gen_select_distinct_col"))
                                    .on_click(move |_, window, cx| {
                                        let _ = g2.update(cx, |app, cx| {
                                            let tbl = app
                                                .selected_structure
                                                .as_ref()
                                                .map(|s| s.table_name.clone())
                                                .unwrap_or_else(|| "tabela".to_string());
                                            let sql = format!("SELECT DISTINCT \"{n2}\" FROM \"{tbl}\" LIMIT 100;");
                                            app.load_sql_into_active_tab(sql, window, cx);
                                        });
                                    }),
                            )
                        },
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(
                            crate::app::current_locale(cx),
                            "grid.toggle_results",
                        ))
                            .on_click(move |_, _, cx| {
                                let _ = app_tog.update(cx, |app, cx| {
                                    app.sql_results_visible = !app.sql_results_visible;
                                    cx.notify();
                                });
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(if is_pinned {
                            ferrumdb_core::tf(
                                crate::app::current_locale(cx),
                                "grid.unpin_col",
                                &[("name", c_pin.as_str())],
                            )
                        } else {
                            ferrumdb_core::tf(
                                crate::app::current_locale(cx),
                                "grid.pin_col",
                                &[("name", c_pin.as_str())],
                            )
                        })
                        .on_click(move |_, _, cx| {
                            tbl_pin.update(cx, |state, cx| {
                                state.delegate_mut().toggle_pin_column(&c_pin);
                                state.refresh(cx);
                            });
                        }),
                    )
                    .item({
                        let tbl_ml = tbl_fit_s.clone();
                        let c_ml = c_hide.clone();
                        PopupMenuItem::new(ferrumdb_core::t(
                            crate::app::current_locale(cx),
                            "grid.move_col_left",
                        ))
                            .on_click(move |_, _, cx| {
                                tbl_ml.update(cx, |state, cx| {
                                    state.delegate_mut().move_column_left_by_name(&c_ml);
                                    state.refresh(cx);
                                });
                            })
                    })
                    .item({
                        let tbl_mr = tbl_fit_s.clone();
                        let c_mr = c_hide.clone();
                        PopupMenuItem::new(ferrumdb_core::t(
                            crate::app::current_locale(cx),
                            "grid.move_col_right",
                        ))
                            .on_click(move |_, _, cx| {
                                tbl_mr.update(cx, |state, cx| {
                                    state.delegate_mut().move_column_right_by_name(&c_mr);
                                    state.refresh(cx);
                                });
                            })
                    })
                    .item({
                        let tbl_zi = tbl_fit_s.clone();
                        PopupMenuItem::new(ferrumdb_core::t(
                            crate::app::current_locale(cx),
                            "grid.zoom_in",
                        ))
                            .on_click(move |_, _, cx| {
                                tbl_zi.update(cx, |state, cx| {
                                    state.delegate_mut().zoom_in();
                                    state.refresh(cx);
                                });
                            })
                    })
                    .item({
                        let tbl_zo = tbl_fit_s.clone();
                        PopupMenuItem::new(ferrumdb_core::t(
                            crate::app::current_locale(cx),
                            "grid.zoom_out",
                        ))
                            .on_click(move |_, _, cx| {
                                tbl_zo.update(cx, |state, cx| {
                                    state.delegate_mut().zoom_out();
                                    state.refresh(cx);
                                });
                            })
                    })
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(
                            crate::app::current_locale(cx),
                            "grid.fit_screen",
                        ))
                            .on_click(move |_, _, cx| {
                                tbl_fit_s.update(cx, |state, cx| {
                                    state.delegate_mut().fit_columns_to_screen();
                                    state.refresh(cx);
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(
                            crate::app::current_locale(cx),
                            "grid.fit_values",
                        ))
                            .on_click(move |_, _, cx| {
                                tbl_fit_v.update(cx, |state, cx| {
                                    state.delegate_mut().fit_columns_to_values();
                                    state.refresh(cx);
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(
                            crate::app::current_locale(cx),
                            "grid.hide_empty_cols",
                        ))
                            .on_click(move |_, _, cx| {
                                tbl_hide_emp.update(cx, |state, cx| {
                                    state.delegate_mut().hide_empty_columns();
                                    state.refresh(cx);
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::tf(
                            crate::app::current_locale(cx),
                            "grid.hide_col",
                            &[("name", c_hide.as_str())],
                        ))
                            .on_click(move |_, _, cx| {
                                tbl_hide.update(cx, |state, cx| {
                                    state.delegate_mut().hide_column(&c_hide);
                                    state.refresh(cx);
                                });
                            }),
                    );
                if has_hidden {
                    m = m.item(
                        PopupMenuItem::new(ferrumdb_core::t(
                            crate::app::current_locale(cx),
                            "grid.show_all_cols",
                        ))
                            .on_click(move |_, _, cx| {
                                tbl_show_all.update(cx, |state, cx| {
                                    state.delegate_mut().show_all_columns();
                                    state.refresh(cx);
                                });
                            }),
                    );
                }
                m.separator().item(
                    PopupMenuItem::new(ferrumdb_core::t(
                        crate::app::current_locale(cx),
                        "grid.refresh",
                    ))
                        .icon(IconName::RefreshCw)
                        .on_click(move |_, _, cx| {
                            let _ = app_ref.update(cx, |app, cx| {
                                app.refresh_grid_data(cx);
                            });
                        }),
                )
            })
            .into_any_element()
    }

    fn render_tr(
        &mut self,
        row_ix: usize,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> Stateful<Div> {
        let mut tr = div().id(("grid-tr", row_ix));
        if self.all_selected && row_ix < self.result.rows.len() {
            tr = tr.bg(rgba(0x3b82f628));
        } else if self.active_row == Some(row_ix) {
            let is_dark = matches!(cx.theme().mode, ThemeMode::Dark);
            let sel_bg = if is_dark {
                rgba(0x3b82f634)
            } else {
                rgba(0x3b82f624)
            };
            tr = tr.bg(sel_bg);
        }
        tr
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let Some(col_ix) = self.real_col_ix(col_ix) else {
            let theme = cx.theme();
            let is_dark = matches!(theme.mode, ThemeMode::Dark);
            let muted = theme.muted_foreground;
            let border_color = theme.border;
            let app_weak = self.app.clone();
            let app_ctx = self.app.clone();
            let row_num = self.row_offset + row_ix + 1;
            let is_active_row = self.active_row == Some(row_ix);
            return div()
                .id(("grid-row-num", row_ix))
                .size_full()
                .border_r_1()
                .border_color(border_color.opacity(0.45))
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .text_color(muted)
                .when(is_active_row, |el| {
                    el.border_l_2()
                        .border_color(if is_dark {
                            rgb(0x60a5fa)
                        } else {
                            rgb(0x2563eb)
                        })
                        .text_color(if is_dark {
                            rgb(0x93c5fd)
                        } else {
                            rgb(0x1d4ed8)
                        })
                        .font_semibold()
                })
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    let _ = app_weak.update(cx, |app, cx| {
                        app.result_table.update(cx, |tbl, cx| {
                            tbl.delegate_mut().set_all_selected(false);
                            tbl.set_selected_row(row_ix, cx);
                        });
                    });
                })
                .context_menu(move |menu, _, cx| {
                    let l = crate::app::current_locale(cx);
                    let a_copy = app_ctx.clone();
                    let a_copy_row = app_ctx.clone();
                    let a_sel = app_ctx.clone();
                    let a_dup = app_ctx.clone();
                    let a_del = app_ctx.clone();
                    let a_ref = app_ctx.clone();
                    menu.item(
                        PopupMenuItem::new(ferrumdb_core::t(l, "grid.copy_row_nums"))
                            .icon(IconName::Copy)
                            .on_click(move |_, _, cx| {
                                let l = crate::app::current_locale(cx);
                                let _ = a_copy.update(cx, |app, cx| {
                                    app.copy_text_to_clipboard(
                                        row_num.to_string(),
                                        ferrumdb_core::t(l, "grid.row_num_copied"),
                                        cx,
                                    );
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(l, "grid.copy_row"))
                            .icon(IconName::Copy)
                            .on_click(move |_, _, cx| {
                                let _ = a_copy_row.update(cx, |app, cx| {
                                    app.copy_selected_grid_row(cx);
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(l, "grid.select_all"))
                            .icon(IconName::Check)
                            .on_click(move |_, _, cx| {
                                let _ = a_sel.update(cx, |app, cx| app.toggle_select_all_grid(cx));
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(l, "grid.dup_row"))
                            .icon(IconName::Plus)
                            .on_click(move |_, window, cx| {
                                let _ = a_dup.update(cx, |app, cx| {
                                    app.duplicate_selected_grid_row(window, cx);
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(l, "grid.del_row"))
                            .icon(IconName::Trash)
                            .on_click(move |_, _, cx| {
                                let _ = a_del.update(cx, |app, cx| {
                                    app.delete_selected_grid_row(cx);
                                });
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(l, "grid.refresh"))
                            .icon(IconName::RefreshCw)
                            .on_click(move |_, _, cx| {
                                let _ = a_ref.update(cx, |app, cx| app.refresh_grid_data(cx));
                            }),
                    )
                })
                .child(row_num.to_string())
                .into_any_element();
        };
        if self.editing_cell == Some((row_ix, col_ix)) {
            let theme = cx.theme();
            let bg = theme.background;
            let ring = theme.ring;
            let border_color = theme.border;
            return div()
                .id(("grid-cell-edit", row_ix * 1024 + col_ix))
                .relative()
                .w_full()
                .h_full()
                .border_r_1()
                .border_color(border_color.opacity(0.45))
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

        let val_opt = self
            .result
            .rows
            .get(row_ix)
            .and_then(|row| row.get(col_ix));
        let is_bool_col = self
            .result
            .columns
            .get(col_ix)
            .is_some_and(|c| c.data_type == DataType::Boolean);
        let is_numeric_col = self.result.columns.get(col_ix).is_some_and(|c| {
            matches!(
                c.data_type,
                DataType::Integer | DataType::Float | DataType::Decimal
            )
        });
        let is_null = val_opt.is_some_and(|val| val.is_null());
        let is_numeric = !is_null
            && (is_numeric_col
                || val_opt.is_some_and(|v| {
                    matches!(
                        v,
                        DbValue::Int(_) | DbValue::Float(_) | DbValue::Decimal(_)
                    )
                }));

        let is_inserted = self.inserted_rows.contains(&row_ix);
        let is_edited = self.edited_cells.contains(&(row_ix, col_ix));
        let theme = cx.theme();
        let border_color = theme.border;
        let bg = theme.background;
        let sidebar_bg = theme.sidebar;
        let muted = theme.muted_foreground;

        let bool_toggle = match val_opt {
            Some(DbValue::Bool(b)) => Some(Some(*b)),
            Some(DbValue::Null) if is_bool_col => Some(None),
            _ => None,
        };
        let app_weak = self.app.clone();

        let is_bool_cell = bool_toggle.is_some();
        let is_dark = matches!(theme.mode, ThemeMode::Dark);
        let type_color = if self.colorize_data_types && !is_null && !is_bool_cell {
            val_opt.and_then(|v| type_cell_text_color(v, is_dark))
        } else {
            None
        };
        let cell_content: AnyElement = match bool_toggle {
            Some(cur_bool) => {
                let next_val = match cur_bool {
                    Some(true) => DbValue::Bool(false),
                    Some(false) | None => DbValue::Bool(true),
                };
                div()
                    .id(("bool-chk", row_ix * 1024 + col_ix))
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        let val = next_val.clone();
                        let _ = app_weak.update(cx, |app, cx| {
                            app.apply_cell_value(row_ix, col_ix, val, cx);
                        });
                    })
                    .child(render_bool_checkbox(
                        cur_bool,
                        border_color,
                        bg,
                        sidebar_bg,
                        muted,
                    ))
                    .into_any_element()
            }
            None => {
                let text: SharedString = if is_null {
                    if self.show_null_badge {
                        self.null_label.clone()
                    } else {
                        SharedString::default()
                    }
                } else {
                    self.cell_previews
                        .get(row_ix)
                        .and_then(|r| r.get(col_ix))
                        .cloned()
                        .unwrap_or_default()
                };
                div()
                    .w_full()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .when(is_numeric, |el| el.text_right())
                    .child(text)
                    .into_any_element()
            }
        };

        let is_active_row = self.active_row == Some(row_ix);
        let is_active_cell = self.active_cell == Some((row_ix, col_ix));
        let is_in_range = self.selected_range.is_some_and(|((r0, c0), (r1, c1))| {
            (r0 != r1 || c0 != c1) && row_ix >= r0 && row_ix <= r1 && col_ix >= c0 && col_ix <= c1
        });

        div()
            .id(("grid-cell", row_ix * 1024 + col_ix))
            .size_full()
            .overflow_hidden()
            .border_r_1()
            .border_color(border_color.opacity(0.45))
            .flex()
            .items_center()
            .when(is_bool_cell, |el| el.justify_center())
            .when(is_numeric, |el| el.justify_end().text_right())
            .px_2()
            .text_sm()
            .when(is_inserted, |el| el.bg(rgba(0x22c55e22)))
            .when(!is_inserted && is_edited, |el| {
                el.bg(rgba(0xf59e0b2a)).font_semibold()
            })
            .when(
                !is_inserted && !is_edited && !is_active_row && self.zebra_stripes && row_ix % 2 == 1,
                |el| el.bg(sidebar_bg.opacity(0.45)),
            )
            .when(!is_inserted && !is_edited && is_in_range, |el| {
                el.bg(rgba(0x3b82f624))
            })
            .when(is_active_cell, |el| {
                el.border_1().border_color(if is_dark {
                    rgb(0x60a5fa)
                } else {
                    rgb(0x2563eb)
                })
            })
            .when(is_null, |el| el.text_color(muted))
            .when_some(type_color, |el, color| el.text_color(color))
            .on_click(cx.listener(move |table, event: &ClickEvent, window, cx| {
                table.delegate_mut().select_cell_with_modifiers(
                    row_ix,
                    col_ix,
                    event.modifiers().shift,
                );
                if event.click_count() >= 2 {
                    table.delegate_mut().start_edit(row_ix, col_ix, window, cx);
                }
                cx.notify();
            }))
            .context_menu({
                let app_weak = self.app.clone();
                move |menu, window, cx| {
                    if let Some(app_entity) = app_weak.upgrade() {
                        crate::results_panel::add_grid_row_menu_items(menu, app_entity, window, cx)
                    } else {
                        menu
                    }
                }
            })
            .child(cell_content)
            .into_any_element()
    }

    fn context_menu(
        &mut self,
        row_ix: usize,
        menu: PopupMenu,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> PopupMenu {
        let app_copy_cell = self.app.clone();
        let app_copy_row = self.app.clone();
        let app_filter = self.app.clone();
        let app_edit = self.app.clone();
        let app_null = self.app.clone();
        let app_dup = self.app.clone();
        let app_del = self.app.clone();
        let app_ref = self.app.clone();
        let app_val = self.app.clone();
        let app_fk = self.app.clone();
        let app_copy_as = self.app.clone();
        let active_col_name = self
            .active_cell
            .and_then(|(_, c)| self.result.columns.get(c))
            .map(|c| c.name.clone());
        let (is_read_only, is_nosql, fk_target) = self
            .app
            .read_with(cx, |app, _| {
                let conn = app.active_connection();
                let ro = conn.is_some_and(|c| c.read_only);
                let nosql = conn.is_some_and(|c| c.driver.is_nosql());
                let fk = active_col_name.as_deref().and_then(|col_name| {
                    app.selected_structure.as_ref().and_then(|st| {
                        st.foreign_keys.iter().find_map(|fk| {
                            fk.columns
                                .iter()
                                .any(|c| c.eq_ignore_ascii_case(col_name))
                                .then(|| fk.referenced_table.clone())
                        })
                    })
                });
                (ro, nosql, fk)
            })
            .unwrap_or((false, false, None));
        let row_num = self.row_offset + row_ix + 1;
        let app_copy_num = self.app.clone();

        let l = crate::app::current_locale(cx);
        let mut m = menu
            .item(
                PopupMenuItem::new(ferrumdb_core::t(l, "grid.copy_cell_value"))
                    .icon(IconName::Copy)
                    .on_click(move |_, _, cx| {
                        let _ = app_copy_cell.update(cx, |app, cx| {
                            app.copy_selected_grid_cell(cx);
                        });
                    }),
            )
            .item(
                PopupMenuItem::new(ferrumdb_core::t(l, "grid.copy_row"))
                    .icon(IconName::Copy)
                    .on_click(move |_, _, cx| {
                        let _ = app_copy_row.update(cx, |app, cx| {
                            app.copy_selected_grid_row(cx);
                        });
                    }),
            )
            .item(
                PopupMenuItem::new(ferrumdb_core::tf(
                    l,
                    "grid.copy_row_num",
                    &[("row", &row_num.to_string())],
                ))
                    .icon(IconName::Copy)
                    .on_click(move |_, _, cx| {
                        let l = crate::app::current_locale(cx);
                        let _ = app_copy_num.update(cx, |app, cx| {
                            app.copy_text_to_clipboard(
                                row_num.to_string(),
                                ferrumdb_core::t(l, "grid.row_num_copied"),
                                cx,
                            );
                        });
                    }),
            )
            .item({
                let c1 = app_copy_as.clone();
                PopupMenuItem::new(ferrumdb_core::t(l, "grid.copy_csv_shortcut"))
                    .icon(IconName::Copy)
                    .on_click(move |_, _, cx| {
                        let _ = c1.update(cx, |app, cx| app.export_current_csv(cx));
                    })
            })
            .item({
                let c2 = app_copy_as.clone();
                PopupMenuItem::new(ferrumdb_core::t(l, "grid.copy_json"))
                    .icon(IconName::Copy)
                    .on_click(move |_, _, cx| {
                        let _ = c2.update(cx, |app, cx| app.export_current_json(cx));
                    })
            })
            .item({
                let c3 = app_copy_as.clone();
                PopupMenuItem::new(ferrumdb_core::t(l, "grid.copy_markdown"))
                    .icon(IconName::Copy)
                    .on_click(move |_, _, cx| {
                        let _ = c3.update(cx, |app, cx| app.export_current_markdown(cx));
                    })
            })
            .when(!is_nosql, |m| {
                let c4 = app_copy_as.clone();
                m.item(
                    PopupMenuItem::new(ferrumdb_core::t(l, "grid.copy_sql_inserts"))
                        .icon(IconName::Code)
                        .on_click(move |_, _, cx| {
                            let _ = c4.update(cx, |app, cx| app.export_current_sql(cx));
                        }),
                )
            })
            .separator()
            .item(
                PopupMenuItem::new(ferrumdb_core::t(l, "grid.filter_by_value"))
                    .icon(IconName::Search)
                    .on_click(move |_, window, cx| {
                        let _ = app_filter.update(cx, |app, cx| {
                            app.filter_by_selected_grid_cell(window, cx);
                        });
                    }),
            )
            .item({
                let app_grp = self.app.clone();
                PopupMenuItem::new(ferrumdb_core::t(l, "grid.group_by_col"))
                    .icon(IconName::ListFilter)
                    .on_click(move |_, _, cx| {
                        let _ = app_grp.update(cx, |app, cx| {
                            app.analyze_by_selected_grid_column(cx);
                        });
                    })
            })
            .item(
                PopupMenuItem::new(ferrumdb_core::t(l, "grid.open_value_modal"))
                    .icon(IconName::Maximize2)
                    .on_click(move |_, window, cx| {
                        let _ = app_val.update(cx, |app, cx| {
                            app.open_selected_value_modal(window, cx);
                        });
                    }),
            )
            .when_some(fk_target, |m, ref_tbl| {
                m.item(
                    PopupMenuItem::new(ferrumdb_core::tf(
                        l,
                        "grid.goto_fk",
                        &[("table", ref_tbl.as_str())],
                    ))
                        .icon(IconName::ExternalLink)
                        .on_click(move |_, window, cx| {
                            let _ = app_fk.update(cx, |app, cx| {
                                app.navigate_to_fk_referenced_record(window, cx);
                            });
                        }),
                )
            });
        if !is_read_only && !is_nosql {
            m = m
                .separator()
                .item(
                    PopupMenuItem::new(ferrumdb_core::t(l, "grid.edit_cell"))
                        .icon(IconName::Pencil)
                        .on_click(move |_, window, cx| {
                            let _ = app_edit.update(cx, |app, cx| {
                                app.start_inline_cell_edit(window, cx);
                            });
                        }),
                )
                .item(
                    PopupMenuItem::new(ferrumdb_core::t(l, "grid.set_null"))
                        .icon(IconName::X)
                        .on_click(move |_, _, cx| {
                            let _ = app_null.update(cx, |app, cx| {
                                app.set_selected_cell_null(cx);
                            });
                        }),
                )
                .item(
                    PopupMenuItem::new(ferrumdb_core::t(l, "grid.dup_row"))
                        .icon(IconName::Plus)
                        .on_click(move |_, window, cx| {
                            let _ = app_dup.update(cx, |app, cx| {
                                app.duplicate_selected_grid_row(window, cx);
                            });
                        }),
                )
                .item(
                    PopupMenuItem::new(ferrumdb_core::t(l, "grid.del_row"))
                        .icon(IconName::Trash)
                        .on_click(move |_, _, cx| {
                            let _ = app_del.update(cx, |app, cx| {
                                app.delete_selected_grid_row(cx);
                            });
                        }),
                );
        }
        m.separator().item(
            PopupMenuItem::new(ferrumdb_core::t(l, "grid.refresh"))
                .icon(IconName::RefreshCw)
                .on_click(move |_, _, cx| {
                    let _ = app_ref.update(cx, |app, cx| {
                        app.refresh_grid_data(cx);
                    });
                }),
        )
    }

    fn visible_rows_changed(
        &mut self,
        visible_range: std::ops::Range<usize>,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) {
        if self.loading_more
            || !self.has_more_pages
            || self.result.rows.is_empty()
            || visible_range.start == 0
            || visible_range.end < self.result.rows.len().saturating_sub(5)
        {
            return;
        }
        self.loading_more = true;
        let app_weak = self.app.clone();
        cx.spawn(async move |this, cx| {
            let _ = app_weak.update(cx, |app, cx| {
                app.grid_next_page(cx);
            });
            let _ = this.update(cx, |table, _cx| {
                table.delegate_mut().loading_more = false;
            });
        })
        .detach();
    }
}

fn build_cell_previews(rows: &[Vec<DbValue>]) -> Vec<Vec<SharedString>> {
    rows.iter()
        .map(|row| {
            row.iter()
                .map(|val| SharedString::from(format_cell_preview(val)))
                .collect()
        })
        .collect()
}

/// Formats a fast, single-line, bounded preview for grid cells so large payloads
/// do not stall horizontal scrolling.
fn format_cell_preview(val: &DbValue) -> String {
    const MAX_PREVIEW_CHARS: usize = 200;
    let owned;
    let raw: &str = match val {
        DbValue::Text(s) => s.as_str(),
        _ => {
            owned = val.display_string();
            owned.as_str()
        }
    };
    let mut out = String::with_capacity(raw.len().min(MAX_PREVIEW_CHARS + 3));
    for (count, ch) in raw.chars().enumerate() {
        if count >= MAX_PREVIEW_CHARS {
            out.push('…');
            break;
        }
        if ch == '\n' || ch == '\r' || ch == '\t' {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out
}

/// Renders a DBeaver-style boolean checkbox (`Some(true)`, `Some(false)`, or `None` for NULL).
pub(crate) fn render_bool_checkbox(
    value: Option<bool>,
    border_color: Hsla,
    bg: Hsla,
    sidebar_bg: Hsla,
    muted: Hsla,
) -> AnyElement {
    let box_el = match value {
        Some(true) => div()
            .w(px(14.))
            .h(px(14.))
            .rounded_xs()
            .border_1()
            .border_color(rgb(0x2563eb))
            .bg(rgb(0x2563eb))
            .flex()
            .items_center()
            .justify_center()
            .child(Icon::new(IconName::Check).size_3().text_color(rgb(0xffffff))),
        Some(false) => div()
            .w(px(14.))
            .h(px(14.))
            .rounded_xs()
            .border_1()
            .border_color(border_color)
            .bg(bg),
        None => div()
            .w(px(14.))
            .h(px(14.))
            .rounded_xs()
            .border_1()
            .border_color(border_color)
            .bg(sidebar_bg)
            .flex()
            .items_center()
            .justify_center()
            .text_xs()
            .text_color(muted)
            .child("—"),
    };

    div()
        .flex()
        .items_center()
        .gap_1p5()
        .child(box_el)
        .when(value.is_none(), |el| {
            el.child(div().text_xs().text_color(muted).child("[NULL]"))
        })
        .into_any_element()
}

pub(crate) fn type_cell_text_color(val: &DbValue, is_dark: bool) -> Option<Hsla> {
    match val {
        DbValue::Int(_) | DbValue::Float(_) | DbValue::Decimal(_) => {
            Some(rgb(if is_dark { 0x60a5fa } else { 0x1d4ed8 }).into())
        }
        DbValue::Date(_) | DbValue::Time(_) | DbValue::Timestamp(_) => {
            Some(rgb(if is_dark { 0x2dd4bf } else { 0x0f766e }).into())
        }
        DbValue::Uuid(_) => Some(rgb(if is_dark { 0xc084fc } else { 0x7e22ce }).into()),
        DbValue::Json(_) => Some(rgb(if is_dark { 0xfbbf24 } else { 0xb45309 }).into()),
        DbValue::Bytes(_) => Some(rgb(if is_dark { 0x94a3b8 } else { 0x64748b }).into()),
        DbValue::Null | DbValue::Bool(_) | DbValue::Text(_) | DbValue::Array(_) | DbValue::Raw { .. } => None,
    }
}

impl QueryResultDelegate {
    pub fn colorize_data_types(&self) -> bool {
        self.colorize_data_types
    }

    pub fn set_colorize_data_types(&mut self, enabled: bool) {
        self.colorize_data_types = enabled;
    }

    pub fn zebra_stripes(&self) -> bool {
        self.zebra_stripes
    }

    pub fn set_zebra_stripes(&mut self, enabled: bool) {
        self.zebra_stripes = enabled;
    }

    pub fn row_offset(&self) -> usize {
        self.row_offset
    }

    pub fn set_row_offset(&mut self, offset: usize) {
        self.row_offset = offset;
    }

    pub fn set_grid_display_prefs(
        &mut self,
        show_row_numbers: bool,
        show_null_badge: bool,
        null_label: String,
    ) {
        let rebuild = self.show_row_numbers != show_row_numbers;
        self.show_row_numbers = show_row_numbers;
        self.show_null_badge = show_null_badge;
        self.null_label = if null_label.trim().is_empty() {
            SharedString::from("[NULL]")
        } else {
            SharedString::from(null_label)
        };
        if rebuild {
            self.rebuild_columns();
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SelectionSummary {
    pub total_cells: usize,
    pub non_null_cells: usize,
    pub numeric_count: usize,
    pub sum: f64,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

impl SelectionSummary {
    pub fn avg(&self) -> Option<f64> {
        if self.numeric_count == 0 {
            None
        } else {
            Some(self.sum / (self.numeric_count as f64))
        }
    }

    pub fn format_badge(&self) -> Option<String> {
        if self.total_cells <= 1 {
            return None;
        }
        if self.numeric_count > 0 {
            let avg = self.avg().unwrap_or(0.0);
            let min = self.min.unwrap_or(0.0);
            let max = self.max.unwrap_or(0.0);
            Some(format!(
                "Sel: {} | Soma: {} | Méd: {} | Mín: {} | Máx: {}",
                self.total_cells,
                format_summary_num(self.sum),
                format_summary_num(avg),
                format_summary_num(min),
                format_summary_num(max),
            ))
        } else {
            Some(format!(
                "Sel: {} ({} não nulas)",
                self.total_cells, self.non_null_cells
            ))
        }
    }
}

fn format_summary_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 && v.abs() < 1e15 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.2}")
    }
}

pub fn compute_selection_summary(
    rows: &[Vec<DbValue>],
    start: (usize, usize),
    end: (usize, usize),
) -> SelectionSummary {
    let r0 = start.0.min(end.0);
    let r1 = start.0.max(end.0).min(rows.len().saturating_sub(1));
    let c0 = start.1.min(end.1);
    let c1 = start.1.max(end.1);

    let mut summary = SelectionSummary {
        total_cells: 0,
        non_null_cells: 0,
        numeric_count: 0,
        sum: 0.0,
        min: None,
        max: None,
    };
    if rows.is_empty() || r0 >= rows.len() {
        return summary;
    }

    for row in &rows[r0..=r1] {
        for c in c0..=c1 {
            summary.total_cells += 1;
            let Some(val) = row.get(c) else {
                continue;
            };
            if matches!(val, DbValue::Null) {
                continue;
            }
            summary.non_null_cells += 1;
            let num = match val {
                DbValue::Int(i) => Some(*i as f64),
                DbValue::Float(f) if f.is_finite() => Some(*f),
                DbValue::Decimal(s) => s.trim().parse::<f64>().ok().filter(|f| f.is_finite()),
                _ => None,
            };
            if let Some(n) = num {
                summary.numeric_count += 1;
                summary.sum += n;
                summary.min = Some(summary.min.map_or(n, |m| m.min(n)));
                summary.max = Some(summary.max.map_or(n, |m| m.max(n)));
            }
        }
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::{compute_selection_summary, type_cell_text_color};
    use ferrumdb_core::DbValue;

    #[core::prelude::v1::test]
    fn maps_data_types_to_distinct_colors() {
        assert!(type_cell_text_color(&DbValue::Int(42), false).is_some());
        assert!(type_cell_text_color(&DbValue::Timestamp("2026-01-01".into()), true).is_some());
        assert!(type_cell_text_color(&DbValue::Uuid("abc".into()), false).is_some());
        assert!(type_cell_text_color(&DbValue::Json(serde_json::json!({"a": 1})), true).is_some());
        assert!(type_cell_text_color(&DbValue::Text("hello".into()), false).is_none());
        assert!(type_cell_text_color(&DbValue::Null, false).is_none());
    }

    #[core::prelude::v1::test]
    fn computes_selection_summary_for_numeric_and_null_cells() {
        let rows = vec![
            vec![DbValue::Int(10), DbValue::Text("a".into())],
            vec![DbValue::Float(20.5), DbValue::Null],
            vec![DbValue::Decimal("9.5".into()), DbValue::Text("b".into())],
        ];
        let summary = compute_selection_summary(&rows, (0, 0), (2, 1));
        assert_eq!(summary.total_cells, 6);
        assert_eq!(summary.non_null_cells, 5);
        assert_eq!(summary.numeric_count, 3);
        assert!((summary.sum - 40.0).abs() < 1e-9);
        assert_eq!(summary.min, Some(9.5));
        assert_eq!(summary.max, Some(20.5));
        let badge = summary.format_badge().unwrap();
        assert!(badge.contains("Sel: 6"));
        assert!(badge.contains("Soma: 40"));
        assert!(badge.contains("Méd: 13.33"));
    }
}
