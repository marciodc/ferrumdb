use ferrumdb_core::DriverKind;
use gpui_kit::gpui::{
    AnyElement, AssetSource, IntoElement, ParentElement, Result as GpuiResult, Rgba, SharedString,
    Styled, div, px, rgb, svg,
};
use std::borrow::Cow;

const PG_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M17.2 4.2c-1.8-.9-3.9-.6-5.2.5-1.3-1.1-3.4-1.4-5.2-.5C4.5 5.4 3.5 8 4 10.6c.4 2.1 1.6 4.1 3.1 5.3.4.3.9.2 1.1-.2.2-.4.1-.9-.3-1.2-1-.9-1.9-2.4-2.2-4.1-.4-1.9.3-3.7 1.8-4.5 1.1-.6 2.5-.4 3.4.4.4.4 1 .4 1.4 0 .9-.8 2.3-1 3.4-.4 1.5.8 2.2 2.6 1.8 4.5-.3 1.7-1.2 3.2-2.2 4.1-.4.3-.5.8-.3 1.2.2.4.7.5 1.1.2 1.5-1.2 2.7-3.2 3.1-5.3.5-2.6-.5-5.2-2.8-6.4zM12 10.5c-1.1 0-2 .9-2 2v4.8c0 1.4 1.1 2.5 2.5 2.5h1.2c1 0 1.8-.8 1.8-1.8 0-.6-.4-1-1-1s-1 .4-1 1h-.8c-.4 0-.7-.3-.7-.7v-4.8c0-.3-.2-.5-.5-.5s-.5.2-.5.5V16c0 .6-.4 1-1 1s-1-.4-1-1v-3.5c0-1.1.9-2 2-2z"/></svg>"#;

const MYSQL_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M20.5 15.2c-1.3-2.9-4.1-5-7.4-5.4-.8-1.7-2.2-3.2-4-4.1-.6-.3-1.2.2-1 .8.3 1 .4 2 .2 3-2.3.7-4.2 2.2-5.3 4.3-.3.6.2 1.3.9 1.1 1.5-.4 3.1-.3 4.5.3-.5.9-.6 2-.3 3 .2.6 1 .7 1.4.2 1-1.3 2.4-2.1 4-2.3 1.9-.2 3.8.5 5.1 1.8.6.6 1.6.1 1.5-.7-.1-.7-.2-1.4.4-2zm-4.1-2.5c-.5 0-.9-.4-.9-.9s.4-.9.9-.9.9.4.9.9-.4.9-.9.9z"/></svg>"#;

const MARIADB_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M18.8 6.4c-1.6-1.5-4.1-1.9-6.2-1.1-1.9.7-3.4 2.2-4.2 4.1-.7 1.6-2 2.8-3.6 3.5-.7.3-.9 1.2-.3 1.7 1.2 1 2.7 1.6 4.4 1.6 1.2 0 2.4-.3 3.4-.9l2.4 2.7c.4.4 1.1.3 1.3-.2l.9-2.5c1.5-.9 2.6-2.4 2.9-4.2.3-1.8-.3-3.5-1-4.7zm-3.1 4.2c-.5 0-.9-.4-.9-.9s.4-.9.9-.9.9.4.9.9-.4.9-.9.9z"/></svg>"#;

const ORACLE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M8 6.5h8a5.5 5.5 0 0 1 0 11H8a5.5 5.5 0 0 1 0-11zm0 2.8a2.7 2.7 0 0 0 0 5.4h8a2.7 2.7 0 0 0 0-5.4H8z"/></svg>"#;

const REDIS_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M12 3 3 7.2 12 11.4 21 7.2 12 3zm0 10.2L4.8 9.8 3 10.7 12 14.9l9-4.2-1.8-.9-7.2 3.4zm0 3.7-7.2-3.4-1.8.9 9 4.2 9-4.2-1.8-.9-7.2 3.4z"/></svg>"#;

const MONGODB_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M12.3 2.3c-.2-.4-.4-.4-.6 0C9.1 6.7 7 9.8 7 13.7c0 3.2 2 5.9 4.4 6.8l.1 1.5h1l.1-1.5C15 19.6 17 16.9 17 13.7c0-3.9-2.1-7-4.7-11.4zm-.3 15.6V9.2c0-.4.3-.7.6-.7s.4.3.4.7v8.7c0 .3-.2.5-.5.5s-.5-.2-.5-.5z"/></svg>"#;

const SQLITE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M19.5 3.5c-3.7.3-7.6 2.5-10.1 6.1-1.7 2.4-2.7 5.2-2.9 8.1l-2.3 2.3c-.4.4-.4 1 0 1.4.2.2.5.3.7.3s.5-.1.7-.3l2.3-2.3c1.8-.2 3.6-.8 5.2-1.8.5-.3.6-.9.3-1.4-.3-.5-.9-.6-1.4-.3-.9.6-1.9 1-3 1.2.4-2.1 1.2-4.2 2.5-6.1 1.9-2.7 4.7-4.5 7.6-5.1-.4 2.1-1.4 4.1-3 5.7-.4.4-.4 1 0 1.4.4.4 1 .4 1.4 0 2.5-2.5 3.8-5.9 3.6-9.5 0-.5-.5-.8-1.1-.7z"/></svg>"#;

const DUCKDB_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm2.2 6.2a2.7 2.7 0 0 1 2.6 2.1l2.4.5c.4.1.6.5.4.9-.3.7-1.1 1.2-2.2 1.2h-.3c-.3 2.4-2.3 4.3-4.8 4.3H9.5c-2.2 0-4-1.7-4-3.8 0-1.6 1-2.9 2.4-3.5.6-.3 1.3.1 1.4.7.2.9 1 1.6 2 1.6h.2c0-.4-.1-.8-.1-1.2 0-1.5 1.2-2.8 2.8-2.8z"/></svg>"#;

const SQLSERVER_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M4 4h7.5v7.5H4V4zm8.5 0H20v7.5h-7.5V4zM4 12.5h7.5V20H4v-7.5zm8.5 0H20V20h-7.5v-7.5z"/></svg>"#;

const CLICKHOUSE_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M3 4h2.6v16H3V4zm4.3 0h2.6v16H7.3V4zm4.3 0h2.6v16h-2.6V4zm4.3 0h2.6v16h-2.6V4zm4.3 5.5H22v5h-1.8v-5z"/></svg>"#;

const GENERIC_DB_SVG: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="currentColor"><path d="M12 3C7.6 3 4 4.6 4 6.5v11C4 19.4 7.6 21 12 21s8-1.6 8-3.5v-11C20 4.6 16.4 3 12 3zm0 2c3.5 0 6 1.1 6 1.5S15.5 8 12 8 6 6.9 6 6.5 8.5 5 12 5zm0 14c-3.5 0-6-1.1-6-1.5v-2.6c1.5.7 3.7 1.1 6 1.1s4.5-.4 6-1.1v2.6c0 .4-2.5 1.5-6 1.5zm0-5c-3.5 0-6-1.1-6-1.5V9.9c1.5.7 3.7 1.1 6 1.1s4.5-.4 6-1.1v2.6c0 .4-2.5 1.5-6 1.5z"/></svg>"#;

pub struct FerrumDbAssets;

impl AssetSource for FerrumDbAssets {
    fn load(&self, path: &str) -> GpuiResult<Option<Cow<'static, [u8]>>> {
        let embedded = match path {
            "icons/db/postgresql.svg" => Some(PG_SVG),
            "icons/db/mysql.svg" => Some(MYSQL_SVG),
            "icons/db/mariadb.svg" => Some(MARIADB_SVG),
            "icons/db/oracle.svg" => Some(ORACLE_SVG),
            "icons/db/redis.svg" => Some(REDIS_SVG),
            "icons/db/mongodb.svg" => Some(MONGODB_SVG),
            "icons/db/sqlite.svg" => Some(SQLITE_SVG),
            "icons/db/duckdb.svg" => Some(DUCKDB_SVG),
            "icons/db/sqlserver.svg" => Some(SQLSERVER_SVG),
            "icons/db/clickhouse.svg" => Some(CLICKHOUSE_SVG),
            "icons/db/generic.svg" => Some(GENERIC_DB_SVG),
            _ => None,
        };
        if let Some(bytes) = embedded {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        gpui_kit::assets::AllAssets.load(path)
    }

    fn list(&self, path: &str) -> GpuiResult<Vec<SharedString>> {
        gpui_kit::assets::AllAssets.list(path)
    }
}

pub fn driver_icon_path(driver: &DriverKind) -> &'static str {
    match driver {
        DriverKind::PostgreSql => "icons/db/postgresql.svg",
        DriverKind::MySql => "icons/db/mysql.svg",
        DriverKind::MariaDb => "icons/db/mariadb.svg",
        DriverKind::Oracle => "icons/db/oracle.svg",
        DriverKind::Redis => "icons/db/redis.svg",
        DriverKind::MongoDb => "icons/db/mongodb.svg",
        DriverKind::Sqlite => "icons/db/sqlite.svg",
        DriverKind::DuckDb => "icons/db/duckdb.svg",
        DriverKind::SqlServer => "icons/db/sqlserver.svg",
        DriverKind::ClickHouse => "icons/db/clickhouse.svg",
        DriverKind::Odbc | DriverKind::Custom(_) => "icons/db/generic.svg",
    }
}

pub fn driver_badge_color(driver: &DriverKind) -> Rgba {
    match driver {
        DriverKind::PostgreSql => rgb(0x2563eb),
        DriverKind::MySql => rgb(0x0284c7),
        DriverKind::MariaDb => rgb(0xb45309),
        DriverKind::Oracle => rgb(0xdc2626),
        DriverKind::Redis => rgb(0xb91c1c),
        DriverKind::MongoDb => rgb(0x16a34a),
        DriverKind::Sqlite => rgb(0x0ea5e9),
        DriverKind::SqlServer => rgb(0xdc2626),
        DriverKind::ClickHouse => rgb(0xca8a04),
        DriverKind::DuckDb => rgb(0xd97706),
        DriverKind::Odbc => rgb(0x475569),
        DriverKind::Custom(_) => rgb(0x64748b),
    }
}

pub fn render_driver_icon(driver: &DriverKind, size_px: f32, color: Rgba) -> AnyElement {
    svg()
        .path(driver_icon_path(driver))
        .size(px(size_px))
        .text_color(color)
        .flex_shrink_0()
        .into_any_element()
}

pub fn render_driver_badge_lg(driver: &DriverKind) -> AnyElement {
    div()
        .w(px(36.))
        .h(px(36.))
        .rounded_md()
        .bg(driver_badge_color(driver))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .child(render_driver_icon(driver, 22., rgb(0xffffff)))
        .into_any_element()
}

pub fn render_driver_badge_sm(driver: &DriverKind) -> AnyElement {
    render_driver_icon(driver, 16., driver_badge_color(driver))
}
