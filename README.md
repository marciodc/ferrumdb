# FerrumDB

Cliente universal de bancos de dados escrito em **Rust** com **`gpui-kit`**, inspirado na arquitetura modular do DBeaver (separação estrita entre camada de domínio/conectividade e camada de UI).

## Arquitetura do Workspace

- `crates/ferrumdb-core`: Traits fundamentais (`DataSource`, `Session`, `DriverFactory`), modelo de catálogo (`SchemaInfo`, `TableInfo`, `ColumnInfo`, `IndexInfo`, `ForeignKeyInfo`), valores tipados (`DbValue`), persistência de conexões (`ConnectionStore`), histórico (`QueryHistory`), importação CSV → SQL (`csv_to_sql_script`) e exportação (`export_csv`, `export_json`, `export_sql_inserts`).
- `crates/ferrumdb-sql`: Análise e classificação de scripts SQL (`parse_script`), dialetos (`dialect_for_driver`), formatador (`format_sql`) e gerador de DDL (`generate_table_ddl`).
- `crates/ferrumdb-drivers`: Drivers nativos para **SQLite** (`rusqlite`), **PostgreSQL** (`tokio-postgres`) e **MySQL / MariaDB** (`mysql_async`).
- `crates/ferrumdb-ui`: Interface desktop GPU-acelerada (`gpui-kit`) com:
  - Controles nativos de janela (`TitleBar`) e alternância de tema Claro/Escuro
  - *Database Navigator* com conexões salvas, seletor de schemas, filtro de tabelas e árvore expansível de colunas
  - Modal de nova conexão com teste prévio (*Testar*)
  - Editor SQL multi-abas com autocomplete (palavras-chave, tabelas e colunas), formatação (`Ctrl+Shift+F`), nova aba (`Ctrl+T`), execução (`Ctrl+Enter`) e *Explain Plan*
  - Grid de resultados virtualizado (`DataTable`) com ordenação por coluna, filtro em memória, limite configurável e inspetor de célula/linha
  - Abas inferiores **Dados**, **Estrutura** (colunas, índices, FKs, DDL) e **Diagrama ER (ERD)**
  - Histórico de execução e importação/exportação (CSV, JSON, SQL INSERTs)

## Executando

```bash
cargo test --offline --workspace
cargo run -p ferrumdb-ui
```
