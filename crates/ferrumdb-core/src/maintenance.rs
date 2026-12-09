use crate::connection::DriverKind;
use crate::error::{DbError, DbResult};

/// Native database maintenance operations per driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaintenanceAction {
    Vacuum,
    Analyze,
    Reindex,
    OptimizeTable,
    CheckIntegrity,
}

impl MaintenanceAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Vacuum => "VACUUM",
            Self::Analyze => "ANALYZE",
            Self::Reindex => "REINDEX",
            Self::OptimizeTable => "OPTIMIZE TABLE",
            Self::CheckIntegrity => "Verificar Integridade",
        }
    }
}

pub fn supported_maintenance_actions(driver: &DriverKind) -> Vec<MaintenanceAction> {
    match driver {
        DriverKind::PostgreSql => vec![
            MaintenanceAction::Vacuum,
            MaintenanceAction::Analyze,
            MaintenanceAction::Reindex,
        ],
        DriverKind::MySql | DriverKind::MariaDb => vec![
            MaintenanceAction::OptimizeTable,
            MaintenanceAction::Analyze,
            MaintenanceAction::CheckIntegrity,
        ],
        DriverKind::Sqlite => vec![
            MaintenanceAction::Vacuum,
            MaintenanceAction::Analyze,
            MaintenanceAction::CheckIntegrity,
        ],
        DriverKind::Oracle => vec![MaintenanceAction::Analyze],
        _ => Vec::new(),
    }
}

pub fn build_maintenance_sql(
    driver: &DriverKind,
    table_ident: Option<&str>,
    action: MaintenanceAction,
) -> DbResult<String> {
    match (driver, action, table_ident) {
        (DriverKind::PostgreSql, MaintenanceAction::Vacuum, Some(t)) => {
            Ok(format!("VACUUM ANALYZE {t};"))
        }
        (DriverKind::PostgreSql, MaintenanceAction::Vacuum, None) => Ok("VACUUM;".to_string()),
        (DriverKind::PostgreSql, MaintenanceAction::Analyze, Some(t)) => Ok(format!("ANALYZE {t};")),
        (DriverKind::PostgreSql, MaintenanceAction::Analyze, None) => Ok("ANALYZE;".to_string()),
        (DriverKind::PostgreSql, MaintenanceAction::Reindex, Some(t)) => {
            Ok(format!("REINDEX TABLE {t};"))
        }
        (DriverKind::MySql | DriverKind::MariaDb, MaintenanceAction::OptimizeTable, Some(t)) => {
            Ok(format!("OPTIMIZE TABLE {t};"))
        }
        (DriverKind::MySql | DriverKind::MariaDb, MaintenanceAction::Analyze, Some(t)) => {
            Ok(format!("ANALYZE TABLE {t};"))
        }
        (DriverKind::MySql | DriverKind::MariaDb, MaintenanceAction::CheckIntegrity, Some(t)) => {
            Ok(format!("CHECK TABLE {t};"))
        }
        (DriverKind::Sqlite, MaintenanceAction::Vacuum, _) => Ok("VACUUM;".to_string()),
        (DriverKind::Sqlite, MaintenanceAction::Analyze, Some(t)) => Ok(format!("ANALYZE {t};")),
        (DriverKind::Sqlite, MaintenanceAction::Analyze, None) => Ok("ANALYZE;".to_string()),
        (DriverKind::Sqlite, MaintenanceAction::CheckIntegrity, _) => {
            Ok("PRAGMA integrity_check;".to_string())
        }
        (DriverKind::Oracle, MaintenanceAction::Analyze, Some(t)) => {
            Ok(format!("ANALYZE TABLE {t} COMPUTE STATISTICS;"))
        }
        _ => Err(DbError::InvalidConfig(format!(
            "Ação '{}' não suportada para {} com o alvo informado.",
            action.label(),
            driver.display_name()
        ))),
    }
}

pub fn build_grants_query(driver: &DriverKind, table_name: &str) -> Option<String> {
    let escaped = table_name.replace('\'', "''");
    match driver {
        DriverKind::PostgreSql => Some(format!(
            "SELECT grantee, privilege_type, is_grantable FROM information_schema.role_table_grants WHERE table_name = '{escaped}' ORDER BY grantee, privilege_type;"
        )),
        DriverKind::MySql | DriverKind::MariaDb => Some(format!(
            "SELECT GRANTEE, PRIVILEGE_TYPE, IS_GRANTABLE FROM information_schema.TABLE_PRIVILEGES WHERE TABLE_NAME = '{escaped}' ORDER BY GRANTEE, PRIVILEGE_TYPE;"
        )),
        DriverKind::Oracle => Some(format!(
            "SELECT grantee, privilege, grantable FROM all_tab_privs WHERE UPPER(table_name) = UPPER('{escaped}') ORDER BY grantee, privilege"
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_driver_specific_maintenance_and_grants_sql() {
        assert_eq!(
            build_maintenance_sql(&DriverKind::PostgreSql, Some("\"users\""), MaintenanceAction::Vacuum).unwrap(),
            "VACUUM ANALYZE \"users\";"
        );
        assert_eq!(
            build_maintenance_sql(&DriverKind::MySql, Some("`users`"), MaintenanceAction::OptimizeTable).unwrap(),
            "OPTIMIZE TABLE `users`;"
        );
        assert_eq!(
            build_maintenance_sql(&DriverKind::Sqlite, None, MaintenanceAction::CheckIntegrity).unwrap(),
            "PRAGMA integrity_check;"
        );
        assert!(build_grants_query(&DriverKind::PostgreSql, "users").is_some());
        assert!(build_grants_query(&DriverKind::Sqlite, "users").is_none());
    }
}
