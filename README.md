# FerrumDB

Cliente universal de bancos de dados escrito em **Rust** com **`gpui-kit`**, inspirado na arquitetura modular do DBeaver (separação estrita entre camada de modelo/conectividade e camada de UI).

## Arquitetura do Workspace

- `crates/ferrumdb-core`: Traits fundamentais (`DataSource`, `Session`, `DriverFactory`), modelo de catálogo (`SchemaInfo`, `TableInfo`, `ColumnInfo`), valores tipados (`DbValue`), erros e configurações de conexão. Sem dependência de UI.
- `crates/ferrumdb-sql`: Análise, divisão de scripts SQL, classificação de comandos e suporte a dialetos via `sqlparser`.
- `crates/ferrumdb-drivers`: Implementações de drivers de banco de dados (iniciando com SQLite embutido; extensível para PostgreSQL, MySQL, DuckDB, MSSQL, ClickHouse e ODBC).
- `crates/ferrumdb-ui`: Interface desktop GPU-acelerada construída com `gpui-kit`.

## Executando

```bash
cargo test --workspace
cargo run -p ferrumdb-ui
```
