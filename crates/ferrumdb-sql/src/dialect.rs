use ferrumdb_core::DriverKind;
use sqlparser::dialect::{
    ClickHouseDialect, Dialect, DuckDbDialect, GenericDialect, MsSqlDialect, MySqlDialect,
    PostgreSqlDialect, SQLiteDialect,
};

/// Returns the `sqlparser` dialect corresponding to a `DriverKind`.
pub fn dialect_for_driver(driver: &DriverKind) -> Box<dyn Dialect> {
    match driver {
        DriverKind::Sqlite => Box::new(SQLiteDialect {}),
        DriverKind::PostgreSql => Box::new(PostgreSqlDialect {}),
        DriverKind::MySql | DriverKind::MariaDb => Box::new(MySqlDialect {}),
        DriverKind::DuckDb => Box::new(DuckDbDialect {}),
        DriverKind::SqlServer => Box::new(MsSqlDialect {}),
        DriverKind::ClickHouse => Box::new(ClickHouseDialect {}),
        DriverKind::Oracle
        | DriverKind::Redis
        | DriverKind::MongoDb
        | DriverKind::Odbc
        | DriverKind::Custom(_) => {
            Box::new(GenericDialect {})
        }
    }
}

/// Returns the `EXPLAIN` prefix appropriate for the given database driver.
pub fn explain_prefix_for_driver(driver: &DriverKind) -> &'static str {
    match driver {
        DriverKind::Sqlite => "EXPLAIN QUERY PLAN",
        DriverKind::Oracle => "EXPLAIN PLAN FOR",
        _ => "EXPLAIN",
    }
}
