use gpui_kit::base::input::{
    EditorState as BaseEditorState, FoldRange, HighlightStyleResolver, InputEdit, InputHighlighter,
    InputHighlighterFactory,
};
use gpui_kit::component::input::EditorState;
use gpui_kit::{Context, FontStyle, FontWeight, HighlightStyle, SharedString, Window, rgb};
use std::ops::Range;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SqlTokenKind {
    Keyword,
    String,
    QuotedIdent,
    Number,
    Comment,
}

#[derive(Default)]
pub struct SqlInputHighlighter {
    tokens: Vec<(Range<usize>, SqlTokenKind)>,
}

impl SqlInputHighlighter {
    fn tokenize(&mut self, src: &str) {
        self.tokens.clear();
        let bytes = src.as_bytes();
        let len = bytes.len();
        let mut i = 0;

        while i < len {
            let b = bytes[i];

            // Line comment: -- ...
            if b == b'-' && i + 1 < len && bytes[i + 1] == b'-' {
                let start = i;
                i += 2;
                while i < len && bytes[i] != b'\n' {
                    i += 1;
                }
                self.tokens.push((start..i, SqlTokenKind::Comment));
                continue;
            }

            // Block comment: /* ... */
            if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
                let start = i;
                i += 2;
                while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i = (i + 2).min(len);
                self.tokens.push((start..i, SqlTokenKind::Comment));
                continue;
            }

            // Single-quoted string literal: '...'
            if b == b'\'' {
                let start = i;
                i += 1;
                while i < len {
                    if bytes[i] == b'\'' {
                        if i + 1 < len && bytes[i + 1] == b'\'' {
                            i += 2;
                        } else {
                            i += 1;
                            break;
                        }
                    } else {
                        i += 1;
                    }
                }
                self.tokens.push((start..i, SqlTokenKind::String));
                continue;
            }

            // Double-quoted or backtick identifier: "..." or `...`
            if b == b'"' || b == b'`' {
                let quote = b;
                let start = i;
                i += 1;
                while i < len {
                    if bytes[i] == quote {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                self.tokens.push((start..i, SqlTokenKind::QuotedIdent));
                continue;
            }

            // Number literal
            if b.is_ascii_digit() {
                let start = i;
                i += 1;
                while i < len && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                    i += 1;
                }
                self.tokens.push((start..i, SqlTokenKind::Number));
                continue;
            }

            // Identifier or keyword
            if b.is_ascii_alphabetic() || b == b'_' {
                let start = i;
                i += 1;
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = &src[start..i];
                if is_sql_keyword(word) {
                    self.tokens.push((start..i, SqlTokenKind::Keyword));
                }
                continue;
            }

            // Advance by UTF-8 char length
            let ch_len = src[i..].chars().next().map_or(1, char::len_utf8);
            i += ch_len;
        }
    }
}

impl InputHighlighter for SqlInputHighlighter {
    fn language(&self) -> SharedString {
        "sql".into()
    }

    fn update(
        &mut self,
        _edit: Option<InputEdit>,
        text: &ropey::Rope,
        _folding: bool,
        _window: &mut Window,
        _cx: &mut Context<BaseEditorState>,
    ) {
        let src = text.to_string();
        self.tokenize(&src);
    }

    fn styles(
        &self,
        range: &Range<usize>,
        resolver: &dyn HighlightStyleResolver,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        let mut out = Vec::new();
        let mut cursor = range.start;

        for (tok_range, kind) in &self.tokens {
            if tok_range.end <= range.start {
                continue;
            }
            if tok_range.start >= range.end {
                break;
            }
            let start = tok_range.start.max(range.start);
            let end = tok_range.end.min(range.end);
            if start > cursor {
                out.push((cursor..start, HighlightStyle::default()));
            }
            if end > start {
                out.push((start..end, style_for_token(*kind, resolver)));
                cursor = end;
            }
        }

        if cursor < range.end {
            out.push((cursor..range.end, HighlightStyle::default()));
        }
        out
    }

    fn fold_ranges(&self, _text: &ropey::Rope) -> Vec<FoldRange> {
        Vec::new()
    }
}

fn style_for_token(kind: SqlTokenKind, resolver: &dyn HighlightStyleResolver) -> HighlightStyle {
    let semantic = match kind {
        SqlTokenKind::Keyword => "keyword",
        SqlTokenKind::String => "string",
        SqlTokenKind::QuotedIdent => "property",
        SqlTokenKind::Number => "number",
        SqlTokenKind::Comment => "comment",
    };
    if let Some(style) = resolver.style(semantic) {
        return style;
    }
    match kind {
        SqlTokenKind::Keyword => HighlightStyle {
            color: Some(rgb(0x7c3aed).into()),
            font_weight: Some(FontWeight::BOLD),
            ..Default::default()
        },
        SqlTokenKind::String => HighlightStyle {
            color: Some(rgb(0x15803d).into()),
            ..Default::default()
        },
        SqlTokenKind::QuotedIdent => HighlightStyle {
            color: Some(rgb(0x0369a1).into()),
            ..Default::default()
        },
        SqlTokenKind::Number => HighlightStyle {
            color: Some(rgb(0xc2410c).into()),
            ..Default::default()
        },
        SqlTokenKind::Comment => HighlightStyle {
            color: Some(rgb(0x6b7280).into()),
            font_style: Some(FontStyle::Italic),
            ..Default::default()
        },
    }
}

fn is_sql_keyword(word: &str) -> bool {
    matches!(
        word.to_ascii_uppercase().as_str(),
        "SELECT"
            | "FROM"
            | "WHERE"
            | "INSERT"
            | "INTO"
            | "VALUES"
            | "UPDATE"
            | "SET"
            | "DELETE"
            | "CREATE"
            | "ALTER"
            | "DROP"
            | "TABLE"
            | "VIEW"
            | "INDEX"
            | "PRIMARY"
            | "KEY"
            | "FOREIGN"
            | "REFERENCES"
            | "CONSTRAINT"
            | "ADD"
            | "COLUMN"
            | "JOIN"
            | "INNER"
            | "LEFT"
            | "RIGHT"
            | "FULL"
            | "OUTER"
            | "CROSS"
            | "ON"
            | "AS"
            | "AND"
            | "OR"
            | "NOT"
            | "IN"
            | "IS"
            | "NULL"
            | "TRUE"
            | "FALSE"
            | "LIKE"
            | "ILIKE"
            | "BETWEEN"
            | "EXISTS"
            | "CASE"
            | "WHEN"
            | "THEN"
            | "ELSE"
            | "END"
            | "GROUP"
            | "BY"
            | "HAVING"
            | "ORDER"
            | "ASC"
            | "DESC"
            | "LIMIT"
            | "OFFSET"
            | "DISTINCT"
            | "UNION"
            | "ALL"
            | "COUNT"
            | "SUM"
            | "AVG"
            | "MIN"
            | "MAX"
            | "DEFAULT"
            | "BEGIN"
            | "COMMIT"
            | "ROLLBACK"
            | "TRANSACTION"
            | "WITH"
            | "RETURNING"
            | "EXPLAIN"
            | "ANALYZE"
            | "PRAGMA"
            | "ONLY"
            | "UNIQUE"
            | "CHECK"
            | "CASCADE"
            | "UUID"
            | "VARCHAR"
            | "CHARACTER"
            | "VARYING"
            | "INTEGER"
            | "INT"
            | "BIGINT"
            | "SMALLINT"
            | "NUMERIC"
            | "DECIMAL"
            | "BOOLEAN"
            | "BOOL"
            | "TEXT"
            | "TIMESTAMP"
            | "DATE"
            | "WITHOUT"
            | "TIME"
            | "ZONE"
            | "JSON"
            | "JSONB"
    )
}

pub fn install_sql_highlighter(ed: &mut EditorState, cx: &mut Context<EditorState>) {
    let factory: InputHighlighterFactory = Rc::new(|lang| {
        if lang.eq_ignore_ascii_case("sql") {
            Some(Box::new(SqlInputHighlighter::default()))
        } else {
            None
        }
    });
    ed.set_highlighter_factory(factory, cx);
}
