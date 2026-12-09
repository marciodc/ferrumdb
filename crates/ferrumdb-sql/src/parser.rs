use crate::dialect::dialect_for_driver;
use crate::error::SqlParseError;
use ferrumdb_core::DriverKind;
use sqlparser::ast::Statement;
use sqlparser::parser::Parser;

/// High-level classification of a parsed SQL statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatementKind {
    Query,
    Dml,
    Ddl,
    Transaction,
    Other,
}

/// A parsed SQL statement with its original text and classification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedStatement {
    pub sql: String,
    pub kind: StatementKind,
}

/// Parses a SQL script into individual statements with classification.
pub fn parse_script(script: &str, driver: &DriverKind) -> Result<Vec<ParsedStatement>, SqlParseError> {
    if matches!(driver, DriverKind::Redis | DriverKind::MongoDb) {
        let stmts = script
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with("--") && !l.starts_with('#'))
            .map(|l| ParsedStatement {
                sql: l.to_string(),
                kind: StatementKind::Query,
            })
            .collect();
        return Ok(stmts);
    }
    let dialect = dialect_for_driver(driver);
    let ast = Parser::parse_sql(dialect.as_ref(), script)?;

    Ok(ast
        .into_iter()
        .map(|stmt| {
            let kind = classify_statement(&stmt);
            ParsedStatement {
                sql: stmt.to_string(),
                kind,
            }
        })
        .collect())
}

fn classify_statement(stmt: &Statement) -> StatementKind {
    match stmt {
        Statement::Query(_) | Statement::Explain { .. } | Statement::ShowTables { .. } => {
            StatementKind::Query
        }
        Statement::Insert(_) | Statement::Update { .. } | Statement::Delete(_) => {
            StatementKind::Dml
        }
        Statement::CreateTable(_)
        | Statement::CreateIndex(_)
        | Statement::CreateView { .. }
        | Statement::AlterTable { .. }
        | Statement::Drop { .. } => StatementKind::Ddl,
        Statement::StartTransaction { .. }
        | Statement::Commit { .. }
        | Statement::Rollback { .. } => StatementKind::Transaction,
        _ => StatementKind::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_classifies_multi_statement_script() {
        let script = "
            CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT);
            INSERT INTO users (id, name) VALUES (1, 'Alice');
            SELECT id, name FROM users;
        ";
        let parsed = parse_script(script, &DriverKind::Sqlite).expect("valid SQL");
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].kind, StatementKind::Ddl);
        assert_eq!(parsed[1].kind, StatementKind::Dml);
        assert_eq!(parsed[2].kind, StatementKind::Query);
    }

    #[test]
    fn reports_syntax_error() {
        let res = parse_script("SELECT FROM WHERE", &DriverKind::PostgreSql);
        assert!(res.is_err());
    }
}
