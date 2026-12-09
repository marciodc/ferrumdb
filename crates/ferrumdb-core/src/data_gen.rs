use crate::{ColumnInfo, DriverKind};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnGeneratorKind {
    UuidV4,
    FullName,
    Email,
    Phone,
    City,
    Company,
    IntegerRange,
    FloatRange,
    Boolean,
    TimestampNow,
    TextSample,
    Skip,
}

/// Infers a realistic fake-data generator from a column's name, type, and default.
pub fn infer_generator_for_column(col: &ColumnInfo) -> ColumnGeneratorKind {
    let lower_name = col.name.to_ascii_lowercase();
    let lower_type = col.type_name.to_ascii_lowercase();
    let default_lower = col
        .default_value
        .as_deref()
        .unwrap_or("")
        .to_ascii_lowercase();

    if col.is_primary_key
        && (default_lower.contains("nextval")
            || default_lower.contains("autoincrement")
            || default_lower.contains("identity"))
    {
        return ColumnGeneratorKind::Skip;
    }

    if lower_type.contains("uuid") || (col.is_primary_key && lower_name == "id" && !lower_type.contains("int")) {
        return ColumnGeneratorKind::UuidV4;
    }
    if lower_type.contains("bool") {
        return ColumnGeneratorKind::Boolean;
    }
    if lower_type.contains("timestamp") || lower_type.contains("datetime") || lower_type == "date" {
        return ColumnGeneratorKind::TimestampNow;
    }
    if lower_name.contains("email") || lower_name.contains("e_mail") {
        return ColumnGeneratorKind::Email;
    }
    if lower_name.contains("fone") || lower_name.contains("phone") || lower_name.contains("cel") {
        return ColumnGeneratorKind::Phone;
    }
    if lower_name.contains("cidade") || lower_name.contains("city") {
        return ColumnGeneratorKind::City;
    }
    if lower_name.contains("empresa") || lower_name.contains("company") || lower_name.contains("razao") {
        return ColumnGeneratorKind::Company;
    }
    if lower_name == "nome"
        || lower_name == "name"
        || lower_name.contains("nome_")
        || lower_name.contains("full_name")
    {
        return ColumnGeneratorKind::FullName;
    }
    if lower_type.contains("int") || lower_type.contains("serial") {
        return ColumnGeneratorKind::IntegerRange;
    }
    if lower_type.contains("num")
        || lower_type.contains("dec")
        || lower_type.contains("float")
        || lower_type.contains("double")
        || lower_type.contains("real")
    {
        return ColumnGeneratorKind::FloatRange;
    }
    ColumnGeneratorKind::TextSample
}

const NAMES: &[&str] = &[
    "Ana Silva",
    "Bruno Costa",
    "Carla Mendes",
    "Daniel Oliveira",
    "Eduarda Souza",
    "Felipe Santos",
    "Gabriela Lima",
    "Henrique Rocha",
    "Isabela Alves",
    "João Pereira",
];

const CITIES: &[&str] = &[
    "São Paulo",
    "Rio de Janeiro",
    "Belo Horizonte",
    "Curitiba",
    "Porto Alegre",
    "Florianópolis",
    "Brasília",
    "Recife",
];

const COMPANIES: &[&str] = &[
    "Ferrum Tech Ltda",
    "Horizonte Sistemas",
    "Atlas Logística",
    "Vértice Dados",
    "Nova Era Engenharia",
    "Alvorada Comércio",
];

fn quote_ident(driver: &DriverKind, name: &str) -> String {
    match driver {
        DriverKind::MySql | DriverKind::MariaDb => format!("`{}`", name.replace('`', "``")),
        _ => format!("\"{}\"", name.replace('"', "\"\"")),
    }
}

fn gen_sql_literal(kind: ColumnGeneratorKind, rng: &mut StdRng, row_idx: usize) -> String {
    match kind {
        ColumnGeneratorKind::UuidV4 => {
            let bytes: [u8; 16] = rng.r#gen();
            let id = Uuid::from_bytes(bytes);
            format!("'{id}'")
        }
        ColumnGeneratorKind::FullName => {
            let name = NAMES[rng.gen_range(0..NAMES.len())];
            format!("'{name}'")
        }
        ColumnGeneratorKind::Email => {
            let n = rng.gen_range(100..9999);
            format!("'usuario{row_idx}_{n}@exemplo.com'")
        }
        ColumnGeneratorKind::Phone => {
            let ddd = rng.gen_range(11..99);
            let p1 = rng.gen_range(90000..99999);
            let p2 = rng.gen_range(1000..9999);
            format!("'({ddd}) {p1}-{p2}'")
        }
        ColumnGeneratorKind::City => {
            let city = CITIES[rng.gen_range(0..CITIES.len())];
            format!("'{city}'")
        }
        ColumnGeneratorKind::Company => {
            let comp = COMPANIES[rng.gen_range(0..COMPANIES.len())];
            format!("'{comp}'")
        }
        ColumnGeneratorKind::IntegerRange => format!("{}", rng.gen_range(1..10000)),
        ColumnGeneratorKind::FloatRange => {
            let val: f64 = rng.gen_range(10.0..5000.0);
            format!("{val:.2}")
        }
        ColumnGeneratorKind::Boolean => {
            if rng.gen_bool(0.7) {
                "TRUE".to_string()
            } else {
                "FALSE".to_string()
            }
        }
        ColumnGeneratorKind::TimestampNow => "'2026-12-09 10:00:00'".to_string(),
        ColumnGeneratorKind::TextSample => format!("'Registro de teste #{row_idx}'"),
        ColumnGeneratorKind::Skip => "DEFAULT".to_string(),
    }
}

/// Generates batched `INSERT INTO` SQL statements with realistic fake data.
pub fn generate_seed_inserts(
    driver: &DriverKind,
    qualified_table: &str,
    columns: &[ColumnInfo],
    row_count: usize,
    seed: u64,
) -> Vec<String> {
    let active_cols: Vec<(&ColumnInfo, ColumnGeneratorKind)> = columns
        .iter()
        .map(|c| (c, infer_generator_for_column(c)))
        .filter(|(_, k)| *k != ColumnGeneratorKind::Skip)
        .collect();

    if active_cols.is_empty() || row_count == 0 {
        return Vec::new();
    }

    let col_list = active_cols
        .iter()
        .map(|(c, _)| quote_ident(driver, &c.name))
        .collect::<Vec<_>>()
        .join(", ");

    let mut rng = StdRng::seed_from_u64(seed);
    let total = row_count.min(5000);
    let mut statements = Vec::new();

    if matches!(driver, DriverKind::Oracle) {
        for r in 1..=total {
            let vals = active_cols
                .iter()
                .map(|(_, k)| gen_sql_literal(*k, &mut rng, r))
                .collect::<Vec<_>>()
                .join(", ");
            statements.push(format!(
                "INSERT INTO {qualified_table} ({col_list}) VALUES ({vals});"
            ));
        }
        return statements;
    }

    for chunk_start in (1..=total).step_by(50) {
        let chunk_end = (chunk_start + 49).min(total);
        let mut tuples = Vec::with_capacity(chunk_end - chunk_start + 1);
        for r in chunk_start..=chunk_end {
            let vals = active_cols
                .iter()
                .map(|(_, k)| gen_sql_literal(*k, &mut rng, r))
                .collect::<Vec<_>>()
                .join(", ");
            tuples.push(format!("({vals})"));
        }
        statements.push(format!(
            "INSERT INTO {qualified_table} ({col_list}) VALUES\n  {};",
            tuples.join(",\n  ")
        ));
    }

    statements
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_deterministic_seed_sql_respecting_types_and_skipping_serial_pk() {
        let cols = vec![
            ColumnInfo {
                name: "id".into(),
                ordinal_position: 1,
                type_name: "integer".into(),
                nullable: false,
                default_value: Some("nextval('users_id_seq')".into()),
                is_primary_key: true,
                comment: None,
            },
            ColumnInfo {
                name: "nome".into(),
                ordinal_position: 2,
                type_name: "varchar(100)".into(),
                nullable: false,
                default_value: None,
                is_primary_key: false,
                comment: None,
            },
            ColumnInfo {
                name: "email".into(),
                ordinal_position: 3,
                type_name: "varchar(120)".into(),
                nullable: false,
                default_value: None,
                is_primary_key: false,
                comment: None,
            },
            ColumnInfo {
                name: "ativo".into(),
                ordinal_position: 4,
                type_name: "boolean".into(),
                nullable: false,
                default_value: None,
                is_primary_key: false,
                comment: None,
            },
        ];

        let stmts_a = generate_seed_inserts(
            &DriverKind::PostgreSql,
            "\"public\".\"users\"",
            &cols,
            3,
            42,
        );
        let stmts_b = generate_seed_inserts(
            &DriverKind::PostgreSql,
            "\"public\".\"users\"",
            &cols,
            3,
            42,
        );
        assert_eq!(stmts_a, stmts_b);
        assert_eq!(stmts_a.len(), 1);
        assert!(!stmts_a[0].contains("\"id\""));
        assert!(stmts_a[0].contains("\"nome\", \"email\", \"ativo\""));
        assert!(stmts_a[0].contains("@exemplo.com"));
    }
}
