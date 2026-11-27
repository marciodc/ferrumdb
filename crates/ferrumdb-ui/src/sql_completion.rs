use anyhow::Result;
use gpui_kit::component::input::{CompletionProvider, Rope};
use gpui_kit::*;
use lsp_types::{
    CompletionContext, CompletionItem, CompletionItemKind, CompletionResponse,
};
use std::sync::{Arc, RwLock};

const SQL_KEYWORDS: &[&str] = &[
    "SELECT",
    "FROM",
    "WHERE",
    "JOIN",
    "LEFT JOIN",
    "RIGHT JOIN",
    "INNER JOIN",
    "ON",
    "GROUP BY",
    "ORDER BY",
    "HAVING",
    "LIMIT",
    "OFFSET",
    "INSERT INTO",
    "VALUES",
    "UPDATE",
    "SET",
    "DELETE FROM",
    "CREATE TABLE",
    "ALTER TABLE",
    "DROP TABLE",
    "DISTINCT",
    "COUNT",
    "SUM",
    "AVG",
    "MIN",
    "MAX",
    "AND",
    "OR",
    "NOT NULL",
    "PRIMARY KEY",
];

/// Shared schema catalog used by `SqlCompletionProvider`.
#[derive(Default)]
pub struct CompletionCatalog {
    pub tables: Vec<String>,
    /// `(table_name, column_name, type_name)`
    pub columns: Vec<(String, String, String)>,
}

/// Provides SQL keyword, table name, and column name completions for `EditorState`.
pub struct SqlCompletionProvider {
    catalog: Arc<RwLock<CompletionCatalog>>,
}

impl SqlCompletionProvider {
    pub fn new(catalog: Arc<RwLock<CompletionCatalog>>) -> Self {
        Self { catalog }
    }
}

impl CompletionProvider for SqlCompletionProvider {
    fn completions(
        &self,
        text: &Rope,
        offset: usize,
        _trigger: CompletionContext,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Task<Result<CompletionResponse>> {
        let prefix = extract_prefix(text, offset);
        let prefix_lower = prefix.to_ascii_lowercase();

        let mut items = Vec::new();

        if let Ok(catalog) = self.catalog.read() {
            for table in &catalog.tables {
                if prefix_lower.is_empty() || table.to_ascii_lowercase().starts_with(&prefix_lower)
                {
                    items.push(CompletionItem {
                        label: table.clone(),
                        kind: Some(CompletionItemKind::STRUCT),
                        detail: Some("Table".to_string()),
                        insert_text: Some(table.clone()),
                        ..Default::default()
                    });
                }
            }

            for (table, col, col_type) in &catalog.columns {
                if prefix_lower.is_empty() || col.to_ascii_lowercase().starts_with(&prefix_lower) {
                    items.push(CompletionItem {
                        label: col.clone(),
                        kind: Some(CompletionItemKind::FIELD),
                        detail: Some(format!("{table}.{col} ({col_type})")),
                        insert_text: Some(col.clone()),
                        ..Default::default()
                    });
                }
            }
        }

        for &kw in SQL_KEYWORDS {
            if prefix_lower.is_empty() || kw.to_ascii_lowercase().starts_with(&prefix_lower) {
                items.push(CompletionItem {
                    label: kw.to_string(),
                    kind: Some(CompletionItemKind::KEYWORD),
                    detail: Some("SQL Keyword".to_string()),
                    insert_text: Some(kw.to_string()),
                    ..Default::default()
                });
            }
        }

        Task::ready(Ok(CompletionResponse::Array(items)))
    }

    fn is_completion_trigger(&self, _offset: usize, new_text: &str, _cx: &mut App) -> bool {
        new_text
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
    }
}

fn extract_prefix(text: &Rope, offset: usize) -> String {
    let clamped = offset.min(text.len());
    let start = clamped.saturating_sub(64);
    let slice: String = text.slice(start..clamped).chars().collect();
    slice
        .rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .next()
        .unwrap_or("")
        .to_string()
}
