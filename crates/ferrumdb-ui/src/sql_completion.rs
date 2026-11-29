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
        let (qualifier, prefix) = extract_qualifier_and_prefix(text, offset);
        let prefix_lower = prefix.to_ascii_lowercase();
        let full_text = text.to_string();
        let alias_table = qualifier
            .as_deref()
            .and_then(|q| resolve_table_for_qualifier(&full_text, q));

        let mut items = Vec::new();

        if let Ok(catalog) = self.catalog.read() {
            if let Some(target_tbl) = alias_table {
                for (table, col, col_type) in &catalog.columns {
                    if table.eq_ignore_ascii_case(&target_tbl)
                        && (prefix_lower.is_empty()
                            || col.to_ascii_lowercase().starts_with(&prefix_lower))
                    {
                        items.push(CompletionItem {
                            label: col.clone(),
                            kind: Some(CompletionItemKind::FIELD),
                            detail: Some(format!("{table}.{col} ({col_type})")),
                            insert_text: Some(col.clone()),
                            ..Default::default()
                        });
                    }
                }
                return Task::ready(Ok(CompletionResponse::Array(items)));
            }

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

fn extract_qualifier_and_prefix(text: &Rope, offset: usize) -> (Option<String>, String) {
    let clamped = offset.min(text.len());
    let start = clamped.saturating_sub(96);
    let slice: String = text.slice(start..clamped).chars().collect();
    let token = slice
        .rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.'))
        .next()
        .unwrap_or("");
    if let Some((qual, col_prefix)) = token.rsplit_once('.') {
        let q = qual.trim_matches('"');
        if !q.is_empty() {
            return (Some(q.to_string()), col_prefix.to_string());
        }
    }
    (None, token.to_string())
}

fn resolve_table_for_qualifier(sql: &str, qualifier: &str) -> Option<String> {
    let tokens: Vec<&str> = sql
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')' | ';'))
        .map(|s| s.trim_matches('"'))
        .filter(|s| !s.is_empty())
        .collect();
    for i in 0..tokens.len() {
        let kw = tokens[i];
        if (kw.eq_ignore_ascii_case("FROM") || kw.eq_ignore_ascii_case("JOIN"))
            && let Some(&raw_tbl) = tokens.get(i + 1)
        {
            let tbl = raw_tbl.rsplit('.').next().unwrap_or(raw_tbl);
            if tbl.eq_ignore_ascii_case(qualifier) {
                return Some(tbl.to_string());
            }
            if let Some(&next1) = tokens.get(i + 2) {
                if next1.eq_ignore_ascii_case("AS")
                    && let Some(&alias) = tokens.get(i + 3)
                    && alias.eq_ignore_ascii_case(qualifier)
                {
                    return Some(tbl.to_string());
                } else if !matches!(
                    next1.to_ascii_uppercase().as_str(),
                    "WHERE" | "ON" | "JOIN" | "LEFT" | "RIGHT" | "INNER" | "GROUP" | "ORDER"
                        | "LIMIT" | "SET" | "VALUES"
                ) && next1.eq_ignore_ascii_case(qualifier)
                {
                    return Some(tbl.to_string());
                }
            }
        }
    }
    None
}
