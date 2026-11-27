use ferrumdb_core::{ConnectionConfig, DriverRegistry, ResultSet, Session, TableInfo};
use ferrumdb_drivers::register_builtin_drivers;
use std::sync::Arc;
use tokio::runtime::Runtime;

pub const INITIAL_SQL: &str = "SELECT u.id, u.name, u.email, COUNT(o.id) AS total_orders\n\
FROM users u\n\
LEFT JOIN orders o ON o.user_id = u.id\n\
GROUP BY u.id, u.name, u.email\n\
ORDER BY u.id;";

pub struct DemoSession {
    pub session: Arc<dyn Session>,
    pub tables: Vec<TableInfo>,
    pub initial_result: ResultSet,
    pub status_message: String,
}

/// Initializes an in-memory SQLite session seeded with sample tables so the
/// workbench is immediately interactive on first launch.
pub fn setup_demo_session(rt: &Runtime) -> DemoSession {
    let mut registry = DriverRegistry::new();
    register_builtin_drivers(&mut registry);

    rt.block_on(async {
        let ds = registry
            .connect(ConnectionConfig::sqlite_in_memory("FerrumDB Demo"))
            .await
            .expect("connect sqlite demo");
        let session = ds.open_session().await.expect("open session");

        let _ = session
            .execute(
                "CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT NOT NULL, email TEXT)",
            )
            .await;
        let _ = session
            .execute(
                "CREATE TABLE orders (id INTEGER PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES users(id), amount REAL NOT NULL)",
            )
            .await;
        let _ = session
            .execute("CREATE INDEX idx_orders_user_id ON orders(user_id)")
            .await;
        let _ = session
            .execute(
                "INSERT INTO users (id, name, email) VALUES (1, 'Ada Lovelace', 'ada@ferrumdb.dev'), (2, 'Grace Hopper', 'grace@ferrumdb.dev'), (3, 'Linus Torvalds', NULL)",
            )
            .await;
        let _ = session
            .execute(
                "INSERT INTO orders (id, user_id, amount) VALUES (10, 1, 149.90), (11, 1, 89.50), (12, 2, 299.00)",
            )
            .await;

        let tables = session.list_tables(None).await.unwrap_or_default();
        let initial_result = session
            .query(INITIAL_SQL, Some(500))
            .await
            .unwrap_or_else(|_| ResultSet::default());
        let status_message = format!(
            "Conectado (SQLite :memory:) • {} linhas em {} ms",
            initial_result.row_count(),
            initial_result.stats.elapsed_ms
        );

        DemoSession {
            session,
            tables,
            initial_result,
            status_message,
        }
    })
}
