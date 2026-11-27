use thiserror::Error;

#[derive(Debug, Error)]
pub enum SqlParseError {
    #[error("SQL syntax error: {0}")]
    Syntax(#[from] sqlparser::parser::ParserError),
}
