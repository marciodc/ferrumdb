use ferrumdb_core::ResultSet;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::table::{Column, TableDelegate, TableState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Adapts a `ferrumdb_core::ResultSet` for rendering in `gpui_kit::component::table::DataTable`.
pub struct QueryResultDelegate {
    result: ResultSet,
    columns: Vec<Column>,
}

impl QueryResultDelegate {
    pub fn new(result: ResultSet) -> Self {
        let columns = result
            .columns
            .iter()
            .map(|col| Column::new(col.name.clone(), col.name.clone()))
            .collect();
        Self { result, columns }
    }

    pub fn set_result(&mut self, result: ResultSet) {
        self.columns = result
            .columns
            .iter()
            .map(|col| Column::new(col.name.clone(), col.name.clone()))
            .collect();
        self.result = result;
    }

    pub fn result(&self) -> &ResultSet {
        &self.result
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

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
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

        div()
            .px_2()
            .text_sm()
            .when(is_null, |el| el.text_color(cx.theme().muted_foreground))
            .child(text)
    }
}
