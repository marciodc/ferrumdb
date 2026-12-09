use crate::mongodb::MongoDbDriverFactory;
use crate::mysql::MysqlDriverFactory;
use crate::oracle::OracleDriverFactory;
use crate::postgres::PostgresDriverFactory;
use crate::redis::RedisDriverFactory;
use crate::sqlite::SqliteDriverFactory;
use ferrumdb_core::DriverRegistry;
use std::sync::Arc;

/// Registers all built-in drivers into the provided `DriverRegistry`.
pub fn register_builtin_drivers(registry: &mut DriverRegistry) {
    registry.register(Arc::new(SqliteDriverFactory));
    registry.register(Arc::new(PostgresDriverFactory));
    registry.register(Arc::new(MysqlDriverFactory::mysql()));
    registry.register(Arc::new(MysqlDriverFactory::mariadb()));
    registry.register(Arc::new(OracleDriverFactory));
    registry.register(Arc::new(RedisDriverFactory));
    registry.register(Arc::new(MongoDbDriverFactory));
}
