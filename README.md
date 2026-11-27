# FerrumDB

Cliente universal de bancos de dados e CLI escrito em **Rust** com **`gpui-kit`**, inspirado na arquitetura modular do DBeaver (separação estrita entre camada de domínio/conectividade e camada de UI).

## Arquitetura do Workspace

- `crates/ferrumdb-core`: Traits fundamentais (`DataSource`, `Session`, `DriverFactory`), modelo de catálogo (`SchemaInfo`, `TableInfo`, `ColumnInfo`, `IndexInfo`, `ForeignKeyInfo`), valores tipados (`DbValue`), persistência de conexões (`ConnectionStore`), workspace (`WorkspaceStore`), histórico (`QueryHistory`), motor de Schema Diff e geração de SQL de migração (`diff_schemas`, `generate_diff_sql`), importação CSV → SQL (`csv_to_sql_script`) e exportação (`export_csv`, `export_json`, `export_sql_inserts`, `export_markdown`).
- `crates/ferrumdb-sql`: Análise e classificação de scripts SQL (`parse_script`), dialetos (`dialect_for_driver`), formatador (`format_sql`) e gerador de DDL (`generate_table_ddl`).
- `crates/ferrumdb-drivers`: Drivers nativos para **SQLite** (`rusqlite`), **PostgreSQL** (`tokio-postgres`) e **MySQL / MariaDB** (`mysql_async`), com suporte a SSL (`SslMode`).
- `crates/ferrumdb-cli`: CLI headless para automação e CI com suporte a `--sqlite`, `--postgres`, `--mysql`, `--tables`, `--schema <tabela>`, `--file <arquivo.sql>`, `--query <SQL>` e `--format csv|json|sql|md`.
- `crates/ferrumdb-ui`: Interface desktop GPU-acelerada (`gpui-kit`) com:
  - Controles nativos de janela (`TitleBar`), barra de ferramentas com ícones Lucide e alternância de tema Claro/Escuro
  - *Database Navigator* com conexões salvas (criar, editar, duplicar, remover, modo *Read-Only* `[RO]`), seletor de schemas, filtro de tabelas e árvore expansível de colunas
  - Modal de conexão com seletor de arquivo SQLite, modo SSL, proteção *Read-Only* e teste prévio (*Testar*)
  - Editor SQL multi-abas com autocomplete (palavras-chave, tabelas e colunas), formatação (`Ctrl+Shift+F`), nova aba (`Ctrl+T`), execução de seleção/script (`Ctrl+Enter`), *Explain Plan*, abrir/salvar `.sql`, importar CSV (clipboard ou arquivo `.csv`) e controles de transação (`COMMIT` / `ROLLBACK`)
  - Grid de resultados virtualizado (`DataTable`) com ordenação por coluna, filtro em memória, limite configurável, inspetor de célula/linha (JSON pretty e gerador `UPDATE` / `DELETE`) e exportação (CSV, JSON, SQL `INSERT`s e tabela Markdown)
  - Abas inferiores **Dados**, **Estrutura** (colunas, índices, FKs, DDL), **Diagrama ER (ERD)** com exportação Mermaid, **Dashboard** (KPIs e distribuição de colunas) e **Comparar** (Schema Diff com baseline e geração de SQL de migração)
  - Histórico persistente de execução com limpeza e reabertura no editor

## Executando

```bash
cargo test --offline --workspace
cargo run -p ferrumdb-ui
cargo run -p ferrumdb-cli -- --sqlite :memory: --query "SELECT 1 AS ok;" --format md
```
