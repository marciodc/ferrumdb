use crate::datasource::QueryCursor;
use crate::error::{DbError, DbResult};
use crate::value::{DbValue, ResultSet};
use serde_json::{Map, Value};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};

/// Output format for configurable DataTransfer export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Csv,
    Tsv,
    Json,
    Sql,
    Markdown,
    Html,
    Ascii,
}

impl ExportFormat {
    pub const ALL: &'static [ExportFormat] = &[
        ExportFormat::Csv,
        ExportFormat::Tsv,
        ExportFormat::Json,
        ExportFormat::Sql,
        ExportFormat::Markdown,
        ExportFormat::Html,
        ExportFormat::Ascii,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            ExportFormat::Csv => "CSV",
            ExportFormat::Tsv => "TSV (Excel)",
            ExportFormat::Json => "JSON",
            ExportFormat::Sql => "SQL INSERT",
            ExportFormat::Markdown => "Markdown",
            ExportFormat::Html => "HTML",
            ExportFormat::Ascii => "Tabela ASCII",
        }
    }

    pub fn extension(&self) -> &'static str {
        match self {
            ExportFormat::Csv => "csv",
            ExportFormat::Tsv => "tsv",
            ExportFormat::Json => "json",
            ExportFormat::Sql => "sql",
            ExportFormat::Markdown => "md",
            ExportFormat::Html => "html",
            ExportFormat::Ascii => "txt",
        }
    }
}

/// Character encoding for exported files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportEncoding {
    Utf8,
    Utf8Bom,
    Latin1,
}

impl ExportEncoding {
    pub const ALL: &'static [ExportEncoding] = &[
        ExportEncoding::Utf8,
        ExportEncoding::Utf8Bom,
        ExportEncoding::Latin1,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            ExportEncoding::Utf8 => "UTF-8",
            ExportEncoding::Utf8Bom => "UTF-8 (BOM)",
            ExportEncoding::Latin1 => "ISO-8859-1 (Latin-1)",
        }
    }
}

/// Options for configurable CSV export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvExportOptions {
    pub delimiter: char,
    pub quote: char,
    pub null_representation: String,
    pub include_header: bool,
    pub encoding: ExportEncoding,
}

impl Default for CsvExportOptions {
    fn default() -> Self {
        Self {
            delimiter: ',',
            quote: '"',
            null_representation: String::new(),
            include_header: true,
            encoding: ExportEncoding::Utf8,
        }
    }
}

/// Encodes exported text into bytes according to `ExportEncoding`.
pub fn encode_export_bytes(text: &str, encoding: ExportEncoding) -> Vec<u8> {
    match encoding {
        ExportEncoding::Utf8 => text.as_bytes().to_vec(),
        ExportEncoding::Utf8Bom => {
            let mut out = Vec::with_capacity(3 + text.len());
            out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
            out.extend_from_slice(text.as_bytes());
            out
        }
        ExportEncoding::Latin1 => text
            .chars()
            .map(|c| {
                let code = c as u32;
                if code <= 0xFF { code as u8 } else { b'?' }
            })
            .collect(),
    }
}

/// Exports a `ResultSet` to RFC 4180-compatible CSV using default options.
pub fn export_csv(result: &ResultSet) -> String {
    export_csv_with_options(result, &CsvExportOptions::default())
}

/// Exports a `ResultSet` to CSV with configurable delimiter, quote, NULL representation, and header.
pub fn export_csv_with_options(result: &ResultSet, opts: &CsvExportOptions) -> String {
    let mut out = String::new();

    if opts.include_header {
        for (idx, col) in result.columns.iter().enumerate() {
            if idx > 0 {
                out.push(opts.delimiter);
            }
            push_csv_field_opts(&mut out, &col.name, opts.delimiter, opts.quote);
        }
        out.push('\n');
    }

    for row in &result.rows {
        for (idx, cell) in row.iter().enumerate() {
            if idx > 0 {
                out.push(opts.delimiter);
            }
            let text = match cell {
                DbValue::Null => opts.null_representation.clone(),
                other => other.display_string(),
            };
            push_csv_field_opts(&mut out, &text, opts.delimiter, opts.quote);
        }
        out.push('\n');
    }

    out
}

fn push_csv_field_opts(out: &mut String, field: &str, delimiter: char, quote: char) {
    if field.contains([delimiter, quote, '\n', '\r']) {
        out.push(quote);
        for ch in field.chars() {
            if ch == quote {
                out.push(quote);
            }
            out.push(ch);
        }
        out.push(quote);
    } else {
        out.push_str(field);
    }
}

/// Exports a `ResultSet` as a pretty-printed JSON array of objects.
pub fn export_json(result: &ResultSet) -> Result<String, serde_json::Error> {
    let objects: Vec<Value> = result
        .rows
        .iter()
        .map(|row| {
            let mut map = Map::with_capacity(result.columns.len());
            for (idx, col) in result.columns.iter().enumerate() {
                let val = row
                    .get(idx)
                    .map(db_value_to_json)
                    .unwrap_or(Value::Null);
                map.insert(col.name.clone(), val);
            }
            Value::Object(map)
        })
        .collect();

    serde_json::to_string_pretty(&objects)
}

/// Exports a `ResultSet` as SQL `INSERT INTO` statements for the given table.
pub fn export_sql_inserts(table_name: &str, result: &ResultSet) -> String {
    if result.columns.is_empty() || result.rows.is_empty() {
        return String::new();
    }

    let escaped_table = table_name.replace('"', "\"\"");
    let col_list: Vec<String> = result
        .columns
        .iter()
        .map(|c| format!("\"{}\"", c.name.replace('"', "\"\"")))
        .collect();
    let cols_joined = col_list.join(", ");

    let mut out = String::new();
    for row in &result.rows {
        let vals: Vec<String> = (0..result.columns.len())
            .map(|idx| row.get(idx).map(format_sql_literal).unwrap_or_else(|| "NULL".to_string()))
            .collect();
        out.push_str(&format!(
            "INSERT INTO \"{escaped_table}\" ({cols_joined}) VALUES ({});\n",
            vals.join(", ")
        ));
    }
    out
}

/// Exports a `ResultSet` as a GitHub-Flavored Markdown table.
pub fn export_markdown(result: &ResultSet) -> String {
    if result.columns.is_empty() {
        return String::new();
    }

    let escape_cell = |text: &str| text.replace('|', "\\|").replace('\n', " ");

    let mut out = String::new();
    out.push('|');
    for col in &result.columns {
        out.push(' ');
        out.push_str(&escape_cell(&col.name));
        out.push_str(" |");
    }
    out.push('\n');

    out.push('|');
    for _ in &result.columns {
        out.push_str(" --- |");
    }
    out.push('\n');

    for row in &result.rows {
        out.push('|');
        for idx in 0..result.columns.len() {
            let cell = row
                .get(idx)
                .map(|v| match v {
                    DbValue::Null => "NULL".to_string(),
                    other => other.display_string(),
                })
                .unwrap_or_else(|| "NULL".to_string());
            out.push(' ');
            out.push_str(&escape_cell(&cell));
            out.push_str(" |");
        }
        out.push('\n');
    }

    out
}

/// Exports a `ResultSet` as an aligned ASCII table for terminal output.
pub fn export_ascii_table(result: &ResultSet) -> String {
    if result.columns.is_empty() {
        return String::new();
    }

    let split_lines = |s: &str| -> Vec<String> {
        let normalized = s.replace("\r\n", "\n").replace('\r', "\n");
        normalized.split('\n').map(str::to_string).collect()
    };

    let header_lines: Vec<Vec<String>> = result
        .columns
        .iter()
        .map(|c| split_lines(&c.name))
        .collect();

    let mut widths: Vec<usize> = header_lines
        .iter()
        .map(|lines| {
            lines
                .iter()
                .map(|line| line.chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();

    let formatted_rows: Vec<Vec<Vec<String>>> = result
        .rows
        .iter()
        .map(|row| {
            (0..result.columns.len())
                .map(|idx| {
                    let s = row
                        .get(idx)
                        .map(|v| match v {
                            DbValue::Null => "NULL".to_string(),
                            other => other.display_string(),
                        })
                        .unwrap_or_else(|| "NULL".to_string());
                    let lines = split_lines(&s);
                    for line in &lines {
                        let w = line.chars().count();
                        if w > widths[idx] {
                            widths[idx] = w;
                        }
                    }
                    lines
                })
                .collect()
        })
        .collect();

    let border = || {
        let mut line = String::from("+");
        for w in &widths {
            line.push_str(&"-".repeat(*w + 2));
            line.push('+');
        }
        line.push('\n');
        line
    };

    let push_multiline_row = |out: &mut String, cells: &[Vec<String>]| {
        let row_height = cells.iter().map(Vec::len).max().unwrap_or(1);
        for line_idx in 0..row_height {
            out.push('|');
            for (idx, cell_lines) in cells.iter().enumerate() {
                let line = cell_lines.get(line_idx).map(String::as_str).unwrap_or("");
                out.push_str(&format!(" {:width$} |", line, width = widths[idx]));
            }
            out.push('\n');
        }
    };

    let mut out = border();
    push_multiline_row(&mut out, &header_lines);
    out.push_str(&border());

    for row in &formatted_rows {
        push_multiline_row(&mut out, row);
    }
    out.push_str(&border());
    out
}

/// Streams rows from a `QueryCursor` in batches directly to `writer` without materializing
/// the full result set in memory. Returns the number of exported rows.
pub async fn export_cursor_to_writer<W: Write>(
    cursor: &mut dyn QueryCursor,
    format: ExportFormat,
    table_name: &str,
    csv_opts: &CsvExportOptions,
    writer: &mut W,
    batch_size: usize,
    cancel: &AtomicBool,
) -> DbResult<u64> {
    let columns = cursor.columns().to_vec();
    let batch_len = batch_size.max(1);
    let mut exported_rows = 0u64;

    if csv_opts.encoding == ExportEncoding::Utf8Bom {
        writer
            .write_all(&[0xEF, 0xBB, 0xBF])
            .map_err(|e| DbError::Internal(format!("export write failed: {e}")))?;
    }

    let write_encoded = |writer: &mut W, text: &str| -> DbResult<()> {
        let bytes = match csv_opts.encoding {
            ExportEncoding::Utf8 | ExportEncoding::Utf8Bom => text.as_bytes().to_vec(),
            ExportEncoding::Latin1 => text
                .chars()
                .map(|ch| {
                    let cp = ch as u32;
                    if cp <= 0xFF { cp as u8 } else { b'?' }
                })
                .collect(),
        };
        writer
            .write_all(&bytes)
            .map_err(|e| DbError::Internal(format!("export write failed: {e}")))
    };

    match format {
        ExportFormat::Csv => {
            if csv_opts.include_header && !columns.is_empty() {
                let mut hdr = String::new();
                for (idx, col) in columns.iter().enumerate() {
                    if idx > 0 {
                        hdr.push(csv_opts.delimiter);
                    }
                    push_csv_field_opts(&mut hdr, &col.name, csv_opts.delimiter, csv_opts.quote);
                }
                hdr.push('\n');
                write_encoded(writer, &hdr)?;
            }
        }
        ExportFormat::Json => {
            write_encoded(writer, "[\n")?;
        }
        ExportFormat::Markdown => {
            if !columns.is_empty() {
                let escape_cell = |text: &str| text.replace('|', "\\|").replace('\n', " ");
                let mut hdr = String::from("|");
                for col in &columns {
                    hdr.push(' ');
                    hdr.push_str(&escape_cell(&col.name));
                    hdr.push_str(" |");
                }
                hdr.push_str("\n|");
                for _ in &columns {
                    hdr.push_str(" --- |");
                }
                hdr.push('\n');
                write_encoded(writer, &hdr)?;
            }
        }
        ExportFormat::Tsv => {
            if csv_opts.include_header && !columns.is_empty() {
                let hdr = columns
                    .iter()
                    .map(|c| c.name.replace(['\t', '\n', '\r'], " "))
                    .collect::<Vec<_>>()
                    .join("\t");
                write_encoded(writer, &format!("{hdr}\n"))?;
            }
        }
        ExportFormat::Html => {
            let mut hdr = String::from("<table><thead><tr>");
            for col in &columns {
                hdr.push_str(&format!(
                    "<th>{}</th>",
                    col.name.replace('&', "&amp;").replace('<', "&lt;")
                ));
            }
            hdr.push_str("</tr></thead><tbody>\n");
            write_encoded(writer, &hdr)?;
        }
        ExportFormat::Sql | ExportFormat::Ascii => {}
    }

    let escaped_table = table_name.replace('"', "\"\"");
    let cols_joined = columns
        .iter()
        .map(|c| format!("\"{}\"", c.name.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(", ");

    let mut first_json = true;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(DbError::Cancelled);
        }
        let batch = cursor.fetch_next(batch_len).await?;
        if batch.is_empty() {
            break;
        }

        let mut chunk = String::new();
        for row in &batch {
            match format {
                ExportFormat::Csv => {
                    for (idx, cell) in row.iter().enumerate() {
                        if idx > 0 {
                            chunk.push(csv_opts.delimiter);
                        }
                        let text = match cell {
                            DbValue::Null => csv_opts.null_representation.clone(),
                            other => other.display_string(),
                        };
                        push_csv_field_opts(&mut chunk, &text, csv_opts.delimiter, csv_opts.quote);
                    }
                    chunk.push('\n');
                }
                ExportFormat::Json => {
                    let mut map = Map::with_capacity(columns.len());
                    for (idx, col) in columns.iter().enumerate() {
                        let val = row.get(idx).map(db_value_to_json).unwrap_or(Value::Null);
                        map.insert(col.name.clone(), val);
                    }
                    if !first_json {
                        chunk.push_str(",\n");
                    }
                    first_json = false;
                    let obj_json = serde_json::to_string_pretty(&Value::Object(map))
                        .map_err(|e| DbError::Internal(format!("json encode failed: {e}")))?;
                    chunk.push_str(&obj_json);
                }
                ExportFormat::Sql => {
                    if !columns.is_empty() {
                        let vals: Vec<String> = (0..columns.len())
                            .map(|idx| {
                                row.get(idx)
                                    .map(format_sql_literal)
                                    .unwrap_or_else(|| "NULL".to_string())
                            })
                            .collect();
                        chunk.push_str(&format!(
                            "INSERT INTO \"{escaped_table}\" ({cols_joined}) VALUES ({});\n",
                            vals.join(", ")
                        ));
                    }
                }
                ExportFormat::Tsv => {
                    for (idx, cell) in row.iter().enumerate() {
                        if idx > 0 {
                            chunk.push('\t');
                        }
                        let text = match cell {
                            DbValue::Null => csv_opts.null_representation.clone(),
                            other => other.display_string().replace(['\t', '\n', '\r'], " "),
                        };
                        chunk.push_str(&text);
                    }
                    chunk.push('\n');
                }
                ExportFormat::Html => {
                    chunk.push_str("<tr>");
                    for cell in row {
                        let escaped = cell
                            .display_string()
                            .replace('&', "&amp;")
                            .replace('<', "&lt;");
                        chunk.push_str(&format!("<td>{escaped}</td>"));
                    }
                    chunk.push_str("</tr>\n");
                }
                ExportFormat::Markdown | ExportFormat::Ascii => {
                    let escape_cell = |text: &str| text.replace('|', "\\|").replace('\n', " ");
                    chunk.push('|');
                    for idx in 0..columns.len() {
                        let text = row
                            .get(idx)
                            .map(DbValue::display_string)
                            .unwrap_or_else(|| "NULL".to_string());
                        chunk.push(' ');
                        chunk.push_str(&escape_cell(&text));
                        chunk.push_str(" |");
                    }
                    chunk.push('\n');
                }
            }
            exported_rows += 1;
        }
        write_encoded(writer, &chunk)?;
    }

    if format == ExportFormat::Json {
        write_encoded(writer, "\n]\n")?;
    } else if format == ExportFormat::Html {
        write_encoded(writer, "</tbody></table>\n")?;
    }
    writer
        .flush()
        .map_err(|e| DbError::Internal(format!("export flush failed: {e}")))?;
    Ok(exported_rows)
}

fn format_sql_literal(val: &DbValue) -> String {
    match val {
        DbValue::Null => "NULL".to_string(),
        DbValue::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
        DbValue::Int(i) => i.to_string(),
        DbValue::Float(f) => f.to_string(),
        DbValue::Decimal(d) => {
            if d.parse::<f64>().is_ok() && !d.eq_ignore_ascii_case("nan") && !d.to_ascii_lowercase().contains("inf") {
                d.clone()
            } else {
                format!("'{}'", d.replace('\'', "''"))
            }
        }
        DbValue::Text(s)
        | DbValue::Date(s)
        | DbValue::Time(s)
        | DbValue::Timestamp(s)
        | DbValue::Uuid(s)
        | DbValue::Raw { value: s, .. } => format!("'{}'", s.replace('\'', "''")),
        DbValue::Bytes(b) => {
            let hex: String = b.iter().map(|byte| format!("{byte:02x}")).collect();
            format!("X'{hex}'")
        }
        DbValue::Json(v) => format!("'{}'", v.to_string().replace('\'', "''")),
        DbValue::Array(items) => {
            let parts: Vec<String> = items.iter().map(format_sql_literal).collect();
            format!("ARRAY[{}]", parts.join(", "))
        }
    }
}

fn db_value_to_json(val: &DbValue) -> Value {
    match val {
        DbValue::Null => Value::Null,
        DbValue::Bool(b) => Value::Bool(*b),
        DbValue::Int(i) => Value::Number((*i).into()),
        DbValue::Float(f) => serde_json::Number::from_f64(*f)
            .map(Value::Number)
            .unwrap_or(Value::Null),
        DbValue::Decimal(d) => Value::String(d.clone()),
        DbValue::Text(s)
        | DbValue::Date(s)
        | DbValue::Time(s)
        | DbValue::Timestamp(s)
        | DbValue::Uuid(s)
        | DbValue::Raw { value: s, .. } => Value::String(s.clone()),
        DbValue::Bytes(b) => Value::String(format!("<{} bytes>", b.len())),
        DbValue::Json(v) => v.clone(),
        DbValue::Array(items) => Value::Array(items.iter().map(db_value_to_json).collect()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::{ColumnMeta, DataType, ExecutionStats};

    fn sample_result() -> ResultSet {
        ResultSet {
            columns: vec![
                ColumnMeta {
                    name: "id".into(),
                    data_type: DataType::Integer,
                    native_type: "INTEGER".into(),
                    nullable: false,
                },
                ColumnMeta {
                    name: "note".into(),
                    data_type: DataType::Text,
                    native_type: "TEXT".into(),
                    nullable: true,
                },
            ],
            rows: vec![
                vec![DbValue::Int(1), DbValue::Text("hello, \"world\"".into())],
                vec![DbValue::Int(2), DbValue::Null],
            ],
            stats: ExecutionStats::default(),
            truncated: false,
        }
    }

    #[test]
    fn exports_csv_with_escaping() {
        let csv = export_csv(&sample_result());
        assert_eq!(csv, "id,note\n1,\"hello, \"\"world\"\"\"\n2,\n");
    }

    #[test]
    fn exports_csv_with_custom_options_and_encoding() {
        let opts = CsvExportOptions {
            delimiter: ';',
            quote: '\'',
            null_representation: "NULL".into(),
            include_header: false,
            encoding: ExportEncoding::Utf8Bom,
        };
        let csv = export_csv_with_options(&sample_result(), &opts);
        assert_eq!(csv, "1;hello, \"world\"\n2;NULL\n");
        let bytes = encode_export_bytes(&csv, opts.encoding);
        assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF]);
    }

    #[test]
    fn exports_json_array() {
        let json = export_json(&sample_result()).unwrap();
        let parsed: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed[0]["id"], 1);
        assert_eq!(parsed[0]["note"], "hello, \"world\"");
        assert_eq!(parsed[1]["note"], Value::Null);
    }

    #[test]
    fn exports_sql_inserts_with_escaping() {
        let sql = export_sql_inserts("users", &sample_result());
        assert_eq!(
            sql,
            "INSERT INTO \"users\" (\"id\", \"note\") VALUES (1, 'hello, \"world\"');\n\
             INSERT INTO \"users\" (\"id\", \"note\") VALUES (2, NULL);\n"
        );
    }

    #[test]
    fn exports_markdown_table() {
        let md = export_markdown(&sample_result());
        assert_eq!(
            md,
            "| id | note |\n| --- | --- |\n| 1 | hello, \"world\" |\n| 2 | NULL |\n"
        );
    }

    #[test]
    fn exports_ascii_table_aligned() {
        let txt = export_ascii_table(&sample_result());
        assert!(txt.contains("+----+----------------+"));
        assert!(txt.contains("| id | note           |"));
        assert!(txt.contains("| 2  | NULL           |"));
    }

    #[test]
    fn exports_ascii_table_multiline_cells_aligned() {
        let rs = ResultSet {
            columns: vec![
                ColumnMeta {
                    name: "id".into(),
                    data_type: DataType::Integer,
                    native_type: "INTEGER".into(),
                    nullable: false,
                },
                ColumnMeta {
                    name: "description".into(),
                    data_type: DataType::Text,
                    native_type: "TEXT".into(),
                    nullable: true,
                },
                ColumnMeta {
                    name: "active".into(),
                    data_type: DataType::Boolean,
                    native_type: "BOOLEAN".into(),
                    nullable: false,
                },
            ],
            rows: vec![vec![
                DbValue::Int(1),
                DbValue::Text("First line\n\nSecond line\r\nThird".to_string()),
                DbValue::Bool(true),
            ]],
            stats: ExecutionStats::default(),
            truncated: false,
        };

        let txt = export_ascii_table(&rs);
        let expected = "\
+----+-------------+--------+
| id | description | active |
+----+-------------+--------+
| 1  | First line  | true   |
|    |             |        |
|    | Second line |        |
|    | Third       |        |
+----+-------------+--------+
";
        assert_eq!(txt, expected);
    }

    #[test]
    fn streams_cursor_export_to_writer() {
        use std::future::Future;
        use std::pin::Pin;
        use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

        fn noop_waker() -> Waker {
            fn clone(_: *const ()) -> RawWaker {
                RawWaker::new(std::ptr::null(), &VTABLE)
            }
            fn noop(_: *const ()) {}
            static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
            unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) }
        }

        let mut cursor = crate::datasource::InMemoryCursor::new(sample_result());
        let mut buf = Vec::new();
        let cancel = AtomicBool::new(false);
        let csv_opts = CsvExportOptions::default();
        let count = {
            let fut = export_cursor_to_writer(
                &mut cursor,
                ExportFormat::Csv,
                "users",
                &csv_opts,
                &mut buf,
                1,
                &cancel,
            );
            let waker = noop_waker();
            let mut cx = Context::from_waker(&waker);
            let mut pinned = Box::pin(fut);
            match Pin::as_mut(&mut pinned).poll(&mut cx) {
                Poll::Ready(res) => res.unwrap(),
                Poll::Pending => panic!("InMemoryCursor should resolve immediately"),
            }
        };
        assert_eq!(count, 2);
        let csv = String::from_utf8(buf).unwrap();
        assert_eq!(csv, "id,note\n1,\"hello, \"\"world\"\"\"\n2,\n");
    }
}
