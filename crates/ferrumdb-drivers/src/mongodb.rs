use async_trait::async_trait;
use ferrumdb_core::{
    ColumnInfo, ColumnMeta, ConnectionConfig, DataSource, DataType, DbError, DbResult, DbValue,
    DriverFactory, DriverKind, ExecutionStats, ResultSet, SchemaInfo, Session, SslMode, TableInfo,
};
use futures_util::TryStreamExt;
use mongodb::bson::{self, Bson, Document, doc};
use mongodb::Client;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

pub struct MongoDbDriverFactory;

#[async_trait]
impl DriverFactory for MongoDbDriverFactory {
    fn kind(&self) -> DriverKind {
        DriverKind::MongoDb
    }

    async fn connect(&self, config: ConnectionConfig) -> DbResult<Arc<dyn DataSource>> {
        let uri = build_mongodb_uri(&config)?;
        let default_db = config
            .database
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("admin")
            .to_string();
        let client = crate::with_connect_timeout(async {
            let client = Client::with_uri_str(&uri)
                .await
                .map_err(|e| DbError::ConnectionFailed(format!("Invalid MongoDB URI: {e}")))?;
            client
                .database(&default_db)
                .run_command(doc! { "ping": 1 })
                .await
                .map_err(|e| DbError::ConnectionFailed(e.to_string()))?;
            Ok(client)
        })
        .await?;
        Ok(Arc::new(MongoDbDataSource {
            config,
            client,
            default_db,
        }))
    }
}

pub fn build_mongodb_uri(cfg: &ConnectionConfig) -> DbResult<String> {
    if let Some(raw_host) = cfg.host.as_deref().map(str::trim)
        && (raw_host.starts_with("mongodb://") || raw_host.starts_with("mongodb+srv://"))
    {
        return Ok(raw_host.to_string());
    }

    let host = cfg
        .host
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("localhost");
    let port = cfg.port.unwrap_or(27017);
    let db_name = cfg
        .database
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("admin");

    let user = cfg
        .username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let pass = cfg.password.as_deref().filter(|s| !s.is_empty());

    let auth = match (user, pass) {
        (Some(u), Some(p)) => format!("{u}:{p}@"),
        (Some(u), None) => format!("{u}@"),
        (None, Some(p)) => format!(":{p}@"),
        (None, None) => String::new(),
    };

    let tls_query = match cfg.ssl_mode {
        SslMode::Disable | SslMode::Prefer => "",
        SslMode::Require | SslMode::VerifyCa | SslMode::VerifyFull => "?tls=true",
    };

    Ok(format!("mongodb://{auth}{host}:{port}/{db_name}{tls_query}"))
}

pub struct MongoDbDataSource {
    config: ConnectionConfig,
    client: Client,
    default_db: String,
}

#[async_trait]
impl DataSource for MongoDbDataSource {
    fn config(&self) -> &ConnectionConfig {
        &self.config
    }

    async fn open_session(&self) -> DbResult<Arc<dyn Session>> {
        Ok(Arc::new(MongoDbSession {
            client: self.client.clone(),
            default_db: self.default_db.clone(),
        }))
    }
}

pub struct MongoDbSession {
    client: Client,
    default_db: String,
}

impl MongoDbSession {
    fn target_db(&self, schema: Option<&str>) -> String {
        schema
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.default_db)
            .to_string()
    }

    async fn find_documents(
        &self,
        db_name: &str,
        collection_name: &str,
        filter: Document,
        limit: Option<usize>,
        start: Instant,
    ) -> DbResult<ResultSet> {
        let cap = limit.unwrap_or(100).clamp(1, 5000);
        let coll = self
            .client
            .database(db_name)
            .collection::<Document>(collection_name);
        let mut cursor = coll
            .find(filter)
            .limit((cap + 1) as i64)
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?;

        let mut docs = Vec::new();
        while let Some(doc) = cursor
            .try_next()
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?
        {
            docs.push(doc);
            if docs.len() > cap {
                break;
            }
        }
        let truncated = docs.len() > cap;
        if truncated {
            docs.truncate(cap);
        }
        Ok(documents_to_result_set(
            docs,
            truncated,
            start.elapsed().as_millis() as u64,
        ))
    }
}

#[async_trait]
impl Session for MongoDbSession {
    async fn query(&self, sql: &str, limit: Option<usize>) -> DbResult<ResultSet> {
        let start = Instant::now();
        let trimmed = sql.trim();
        if trimmed.is_empty() {
            return Ok(ResultSet::default());
        }

        if let Some((schema_opt, collection)) = parse_select_collection_from_sql(trimmed) {
            let db_name = self.target_db(schema_opt.as_deref());
            return self
                .find_documents(&db_name, &collection, doc! {}, limit, start)
                .await;
        }

        if let Some((collection, filter)) = parse_mongo_find_command(trimmed)? {
            return self
                .find_documents(&self.default_db, &collection, filter, limit, start)
                .await;
        }

        if let Some((collection, filter)) = parse_mongo_count_command(trimmed)? {
            let count = self
                .client
                .database(&self.default_db)
                .collection::<Document>(&collection)
                .count_documents(filter)
                .await
                .map_err(|e| DbError::QueryError(e.to_string()))?;
            return Ok(ResultSet {
                columns: vec![ColumnMeta {
                    name: "count".to_string(),
                    data_type: DataType::Integer,
                    native_type: "int64".to_string(),
                    nullable: false,
                }],
                rows: vec![vec![DbValue::Int(count as i64)]],
                stats: ExecutionStats {
                    rows_affected: 1,
                    elapsed_ms: start.elapsed().as_millis() as u64,
                },
                truncated: false,
            });
        }

        let cmd_doc = parse_json_to_document(trimmed)?;
        let res = self
            .client
            .database(&self.default_db)
            .run_command(cmd_doc)
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?;
        Ok(documents_to_result_set(
            vec![res],
            false,
            start.elapsed().as_millis() as u64,
        ))
    }

    async fn execute(&self, sql: &str) -> DbResult<ExecutionStats> {
        let start = Instant::now();
        let trimmed = sql.trim();
        if trimmed.is_empty() {
            return Ok(ExecutionStats::default());
        }
        if let Some(cmd) = parse_mongo_mutation_command(trimmed)? {
            let db = self.client.database(&self.default_db);
            let rows_affected = match cmd {
                MongoMutation::InsertOne { collection, doc } => {
                    db.collection::<Document>(&collection)
                        .insert_one(doc)
                        .await
                        .map_err(|e| DbError::QueryError(e.to_string()))?;
                    1
                }
                MongoMutation::UpdateOne {
                    collection,
                    filter,
                    update,
                } => {
                    let res = db
                        .collection::<Document>(&collection)
                        .update_one(filter, update)
                        .await
                        .map_err(|e| DbError::QueryError(e.to_string()))?;
                    res.modified_count
                }
                MongoMutation::DeleteOne { collection, filter } => {
                    let res = db
                        .collection::<Document>(&collection)
                        .delete_one(filter)
                        .await
                        .map_err(|e| DbError::QueryError(e.to_string()))?;
                    res.deleted_count
                }
                MongoMutation::DeleteMany { collection, filter } => {
                    let res = db
                        .collection::<Document>(&collection)
                        .delete_many(filter)
                        .await
                        .map_err(|e| DbError::QueryError(e.to_string()))?;
                    res.deleted_count
                }
            };
            return Ok(ExecutionStats {
                rows_affected,
                elapsed_ms: start.elapsed().as_millis() as u64,
            });
        }
        let cmd_doc = parse_json_to_document(trimmed)?;
        self.client
            .database(&self.default_db)
            .run_command(cmd_doc)
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?;
        Ok(ExecutionStats {
            rows_affected: 1,
            elapsed_ms: start.elapsed().as_millis() as u64,
        })
    }

    async fn list_schemas(&self) -> DbResult<Vec<SchemaInfo>> {
        let mut names = self
            .client
            .list_database_names()
            .await
            .unwrap_or_else(|_| vec![self.default_db.clone()]);
        if !names.iter().any(|n| n == &self.default_db) {
            names.insert(0, self.default_db.clone());
        } else if let Some(pos) = names.iter().position(|n| n == &self.default_db)
            && pos > 0
        {
            let def = names.remove(pos);
            names.insert(0, def);
        }
        Ok(names
            .into_iter()
            .map(|name| SchemaInfo {
                name,
                catalog: None,
            })
            .collect())
    }

    async fn list_tables(&self, schema: Option<&str>) -> DbResult<Vec<TableInfo>> {
        let db_name = self.target_db(schema);
        let mut names = self
            .client
            .database(&db_name)
            .list_collection_names()
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?;
        names.sort();
        Ok(names
            .into_iter()
            .map(|name| TableInfo {
                name,
                schema: Some(db_name.clone()),
                is_view: false,
                row_estimate: None,
                size_bytes: None,
                comment: None,
            })
            .collect())
    }

    async fn list_columns(&self, schema: Option<&str>, table: &str) -> DbResult<Vec<ColumnInfo>> {
        let db_name = self.target_db(schema);
        let mut cursor = self
            .client
            .database(&db_name)
            .collection::<Document>(table)
            .find(doc! {})
            .limit(10)
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?;

        let mut field_types: Vec<(String, &'static str)> = Vec::new();
        while let Some(doc) = cursor
            .try_next()
            .await
            .map_err(|e| DbError::QueryError(e.to_string()))?
        {
            for (k, v) in doc {
                if !field_types.iter().any(|(name, _)| name == &k) {
                    field_types.push((k, bson_type_name(&v)));
                }
            }
        }

        if field_types.is_empty() {
            field_types.push(("_id".to_string(), "objectId"));
        }

        Ok(field_types
            .into_iter()
            .enumerate()
            .map(|(i, (name, ty))| ColumnInfo {
                ordinal_position: (i + 1) as u32,
                is_primary_key: name == "_id",
                name,
                type_name: ty.to_string(),
                nullable: true,
                default_value: None,
                comment: None,
            })
            .collect())
    }

    async fn ping(&self) -> DbResult<()> {
        self.client
            .database(&self.default_db)
            .run_command(doc! { "ping": 1 })
            .await
            .map_err(|e| DbError::ConnectionFailed(e.to_string()))?;
        Ok(())
    }
}

fn documents_to_result_set(
    docs: Vec<Document>,
    truncated: bool,
    elapsed_ms: u64,
) -> ResultSet {
    if docs.is_empty() {
        return ResultSet {
            columns: Vec::new(),
            rows: Vec::new(),
            stats: ExecutionStats {
                rows_affected: 0,
                elapsed_ms,
            },
            truncated: false,
        };
    }

    let mut keys = BTreeSet::new();
    let mut has_id = false;
    for d in &docs {
        for k in d.keys() {
            if k == "_id" {
                has_id = true;
            } else {
                keys.insert(k.clone());
            }
        }
    }

    let mut ordered_keys = Vec::with_capacity(keys.len() + usize::from(has_id));
    if has_id {
        ordered_keys.push("_id".to_string());
    }
    ordered_keys.extend(keys);

    let columns: Vec<ColumnMeta> = ordered_keys
        .iter()
        .map(|name| {
            let sample = docs.iter().find_map(|d| d.get(name));
            let (data_type, native_type) = match sample {
                Some(b) => (bson_to_data_type(b), bson_type_name(b).to_string()),
                None => (DataType::Text, "bson".to_string()),
            };
            ColumnMeta {
                name: name.clone(),
                data_type,
                native_type,
                nullable: name != "_id",
            }
        })
        .collect();

    let rows: Vec<Vec<DbValue>> = docs
        .into_iter()
        .map(|d| {
            ordered_keys
                .iter()
                .map(|k| match d.get(k) {
                    Some(v) => bson_to_db_value(v),
                    None => DbValue::Null,
                })
                .collect()
        })
        .collect();

    let count = rows.len() as u64;
    ResultSet {
        columns,
        rows,
        stats: ExecutionStats {
            rows_affected: count,
            elapsed_ms,
        },
        truncated,
    }
}

fn bson_type_name(val: &Bson) -> &'static str {
    match val {
        Bson::Double(_) => "double",
        Bson::String(_) => "string",
        Bson::Array(_) => "array",
        Bson::Document(_) => "object",
        Bson::Boolean(_) => "bool",
        Bson::Null => "null",
        Bson::Int32(_) => "int",
        Bson::Int64(_) => "long",
        Bson::ObjectId(_) => "objectId",
        Bson::DateTime(_) => "date",
        Bson::Decimal128(_) => "decimal",
        _ => "bson",
    }
}

fn bson_to_data_type(val: &Bson) -> DataType {
    match val {
        Bson::Int32(_) | Bson::Int64(_) => DataType::Integer,
        Bson::Double(_) | Bson::Decimal128(_) => DataType::Float,
        Bson::Boolean(_) => DataType::Boolean,
        Bson::DateTime(_) => DataType::Timestamp,
        Bson::Document(_) | Bson::Array(_) => DataType::Json,
        _ => DataType::Text,
    }
}

fn bson_to_db_value(val: &Bson) -> DbValue {
    match val {
        Bson::Null | Bson::Undefined => DbValue::Null,
        Bson::Boolean(b) => DbValue::Bool(*b),
        Bson::Int32(i) => DbValue::Int(i64::from(*i)),
        Bson::Int64(i) => DbValue::Int(*i),
        Bson::Double(f) => DbValue::Float(*f),
        Bson::String(s) => DbValue::Text(s.clone()),
        Bson::ObjectId(oid) => DbValue::Text(oid.to_hex()),
        Bson::DateTime(dt) => DbValue::Text(dt.try_to_rfc3339_string().unwrap_or_else(|_| dt.to_string())),
        Bson::Document(_) | Bson::Array(_) => match serde_json::to_value(val) {
            Ok(json) => DbValue::Json(json),
            Err(_) => DbValue::Text(val.to_string()),
        },
        other => DbValue::Text(other.to_string()),
    }
}

fn parse_select_collection_from_sql(sql: &str) -> Option<(Option<String>, String)> {
    let trimmed = sql.trim().trim_end_matches(';').trim();
    let upper = trimmed.to_ascii_uppercase();
    if !upper.starts_with("SELECT * FROM ") {
        return None;
    }
    let after_from = trimmed["SELECT * FROM ".len()..].trim();
    let table_part = after_from.split_whitespace().next()?;
    let unquote = |s: &str| s.trim_matches('"').trim_matches('`').to_string();
    if let Some((sch, tbl)) = table_part.split_once('.') {
        Some((Some(unquote(sch)), unquote(tbl)))
    } else {
        Some((None, unquote(table_part)))
    }
}

fn parse_mongo_find_command(input: &str) -> DbResult<Option<(String, Document)>> {
    let trimmed = input.trim().trim_end_matches(';').trim();
    let Some(rest) = trimmed.strip_prefix("db.") else {
        return Ok(None);
    };
    let Some((coll, method)) = rest.split_once(".find(") else {
        return Ok(None);
    };
    let Some(arg_str) = method.strip_suffix(')') else {
        return Err(DbError::QueryError("Missing closing ')' in find(...)".into()));
    };
    let filter = if arg_str.trim().is_empty() {
        doc! {}
    } else {
        parse_json_to_document(arg_str)?
    };
    Ok(Some((coll.trim().to_string(), filter)))
}

fn parse_mongo_count_command(input: &str) -> DbResult<Option<(String, Document)>> {
    let trimmed = input.trim().trim_end_matches(';').trim();
    let Some(rest) = trimmed.strip_prefix("db.") else {
        return Ok(None);
    };
    let (coll, method) = if let Some(pair) = rest.split_once(".countDocuments(") {
        pair
    } else if let Some(pair) = rest.split_once(".count(") {
        pair
    } else {
        return Ok(None);
    };
    let Some(arg_str) = method.strip_suffix(')') else {
        return Err(DbError::QueryError("Missing closing ')' in count(...)".into()));
    };
    let filter = if arg_str.trim().is_empty() {
        doc! {}
    } else {
        parse_json_to_document(arg_str)?
    };
    Ok(Some((coll.trim().to_string(), filter)))
}

#[derive(Debug, PartialEq)]
enum MongoMutation {
    InsertOne {
        collection: String,
        doc: Document,
    },
    UpdateOne {
        collection: String,
        filter: Document,
        update: Document,
    },
    DeleteOne {
        collection: String,
        filter: Document,
    },
    DeleteMany {
        collection: String,
        filter: Document,
    },
}

fn parse_mongo_mutation_command(input: &str) -> DbResult<Option<MongoMutation>> {
    let trimmed = input.trim().trim_end_matches(';').trim();
    let Some(rest) = trimmed.strip_prefix("db.") else {
        return Ok(None);
    };
    if let Some((coll, args)) = rest.split_once(".insertOne(") {
        let body = args
            .strip_suffix(')')
            .ok_or_else(|| DbError::QueryError("Missing closing ')' in insertOne(...)".into()))?;
        let doc = parse_json_to_document(body)?;
        return Ok(Some(MongoMutation::InsertOne {
            collection: coll.trim().to_string(),
            doc,
        }));
    }
    if let Some((coll, args)) = rest.split_once(".updateOne(") {
        let body = args
            .strip_suffix(')')
            .ok_or_else(|| DbError::QueryError("Missing closing ')' in updateOne(...)".into()))?;
        let (filter_raw, update_raw) = split_top_level_comma(body).ok_or_else(|| {
            DbError::QueryError("updateOne requires (filter, update) JSON objects".into())
        })?;
        return Ok(Some(MongoMutation::UpdateOne {
            collection: coll.trim().to_string(),
            filter: parse_json_to_document(filter_raw)?,
            update: parse_json_to_document(update_raw)?,
        }));
    }
    if let Some((coll, args)) = rest.split_once(".deleteOne(") {
        let body = args
            .strip_suffix(')')
            .ok_or_else(|| DbError::QueryError("Missing closing ')' in deleteOne(...)".into()))?;
        return Ok(Some(MongoMutation::DeleteOne {
            collection: coll.trim().to_string(),
            filter: parse_json_to_document(body)?,
        }));
    }
    if let Some((coll, args)) = rest.split_once(".deleteMany(") {
        let body = args
            .strip_suffix(')')
            .ok_or_else(|| DbError::QueryError("Missing closing ')' in deleteMany(...)".into()))?;
        return Ok(Some(MongoMutation::DeleteMany {
            collection: coll.trim().to_string(),
            filter: parse_json_to_document(body)?,
        }));
    }
    Ok(None)
}

fn split_top_level_comma(input: &str) -> Option<(&str, &str)> {
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escaped = false;
    for (i, ch) in input.char_indices() {
        if in_str {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '{' | '[' => depth += 1,
            '}' | ']' => depth -= 1,
            ',' if depth == 0 => return Some((&input[..i], &input[i + 1..])),
            _ => {}
        }
    }
    None
}

fn parse_json_to_document(raw: &str) -> DbResult<Document> {
    let val: serde_json::Value = serde_json::from_str(raw.trim())
        .map_err(|e| DbError::QueryError(format!("Invalid JSON command/filter: {e}")))?;
    let bson_val = bson::to_bson(&val)
        .map_err(|e| DbError::QueryError(format!("BSON conversion failed: {e}")))?;
    match bson_val {
        Bson::Document(d) => Ok(d),
        _ => Err(DbError::QueryError(
            "MongoDB command/filter must be a JSON object".into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_mongodb_uri_from_connection_config() {
        let cfg = ConnectionConfig::mongodb(
            "Local Mongo",
            "mongo.internal",
            27017,
            "app_db",
            Some("admin".into()),
            Some("s3cr3t".into()),
        );
        assert_eq!(
            build_mongodb_uri(&cfg).unwrap(),
            "mongodb://admin:s3cr3t@mongo.internal:27017/app_db"
        );

        let mut tls_cfg = cfg;
        tls_cfg.ssl_mode = SslMode::Require;
        assert_eq!(
            build_mongodb_uri(&tls_cfg).unwrap(),
            "mongodb://admin:s3cr3t@mongo.internal:27017/app_db?tls=true"
        );
    }

    #[test]
    fn parses_sql_preview_and_mongo_shell_commands() {
        assert_eq!(
            parse_select_collection_from_sql("SELECT * FROM \"app_db\".\"users\" LIMIT 100;"),
            Some((Some("app_db".into()), "users".into()))
        );
        let (coll, filter) =
            parse_mongo_find_command(r#"db.orders.find({"status": "paid"})"#)
                .unwrap()
                .unwrap();
        assert_eq!(coll, "orders");
        assert_eq!(filter, doc! { "status": "paid" });

        let ins = parse_mongo_mutation_command(r#"db.users.insertOne({"name": "Ana"})"#)
            .unwrap()
            .unwrap();
        assert_eq!(
            ins,
            MongoMutation::InsertOne {
                collection: "users".into(),
                doc: doc! { "name": "Ana" }
            }
        );

        let upd = parse_mongo_mutation_command(
            r#"db.users.updateOne({"name": "Ana"}, {"$set": {"active": true}})"#,
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            upd,
            MongoMutation::UpdateOne {
                collection: "users".into(),
                filter: doc! { "name": "Ana" },
                update: doc! { "$set": { "active": true } }
            }
        );
    }

    #[test]
    fn converts_bson_documents_to_result_set() {
        let docs = vec![
            doc! { "_id": bson::oid::ObjectId::new(), "name": "Alice", "age": 30 },
            doc! { "_id": bson::oid::ObjectId::new(), "name": "Bob", "active": true },
        ];
        let rs = documents_to_result_set(docs, false, 4);
        assert_eq!(rs.columns[0].name, "_id");
        assert_eq!(rs.rows.len(), 2);
        assert_eq!(rs.stats.rows_affected, 2);
    }
}
