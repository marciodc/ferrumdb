# FerrumDB

Cliente universal de bancos de dados e CLI escrito em **Rust** com **`gpui-kit`**, inspirado na arquitetura modular do DBeaver (separação estrita entre camada de domínio/conectividade e camada de UI).

## Arquitetura do Workspace

- `crates/ferrumdb-core`: Traits fundamentais (`DataSource`, `Session`, `DriverFactory`), modelo de catálogo (`SchemaInfo`, `TableInfo`, `ColumnInfo`, `IndexInfo`, `ForeignKeyInfo`), valores tipados (`DbValue`), persistência de conexões (`ConnectionStore`), workspace (`WorkspaceStore`), snippets (`SnippetStore`), histórico (`QueryHistory`), motor de Schema Diff e geração de SQL de migração (`diff_schemas`, `generate_diff_sql`), importação CSV → SQL (`csv_to_sql_script`) e exportação (`export_csv`, `export_json`, `export_sql_inserts`, `export_markdown`, `export_ascii_table`).
- `crates/ferrumdb-sql`: Análise e classificação de scripts SQL (`parse_script`), dialetos (`dialect_for_driver`), formatador (`format_sql`) e gerador de DDL/templates (`generate_table_ddl`, `generate_select_template`, `generate_insert_template`).
- `crates/ferrumdb-drivers`: Drivers nativos para **SQLite** (`rusqlite`), **PostgreSQL** (`tokio-postgres`) e **MySQL / MariaDB** (`mysql_async`), com suporte a SSL (`SslMode`).
- `crates/ferrumdb-cli`: CLI headless para automação e CI com suporte a `--conn <nome>`, `--connections`, `--sqlite`, `--postgres`, `--mysql`, `--tables`, `--schema <tabela>`, `--ddl`, `--erd`, `--stats`, `--diff <sqlite>`, `--diff-conn <nome>`, `--import-csv <csv>`, `--validate`/`--dry-run`, `--explain`, `--continue-on-error`, `--file <arquivo.sql>`, `--query <SQL>`, `--limit <N>`, `--output <arquivo>` e `--format csv|json|sql|md|table`.
- `crates/ferrumdb-ui`: Interface desktop GPU-acelerada (`gpui-kit`) com:
  - Controles nativos de janela (`TitleBar`), barra de ferramentas com ícones Lucide e alternância de tema Claro/Escuro
  - *Database Navigator* com conexões salvas (criar, editar, duplicar, remover, modo *Somente Leitura* `[RO]` em azul, *Produção* `[PROD]` em vermelho e *Auto-BEGIN* `[TX]`), seletor de schemas, filtro de tabelas, contagem rápida (`COUNT(*)`) e árvore expansível de colunas
  - Modal de conexão com seletor de arquivo SQLite, modo SSL, opções de *Somente Leitura*, *Produção*, *Auto-BEGIN* e teste prévio (*Testar*)
  - Editor SQL multi-abas com autocomplete (palavras-chave, tabelas e colunas), formatação (`Ctrl+Shift+F`), nova aba (`Ctrl+T`), duplicar aba (`Ctrl+D`), fechar aba (`Ctrl+W`), abrir/salvar `.sql` (`Ctrl+O`/`Ctrl+S`), execução de seleção/script (`Ctrl+Enter`), *Explain Plan*, importar CSV (clipboard ou arquivo `.csv`), Snippets salvos e controles contextuais de transação (`COMMIT` / `ROLLBACK` no modo *Auto-BEGIN*)
  - Grid de resultados virtualizado (`DataTable`) com ordenação por coluna, filtro em memória, limite configurável, inspetor de célula/linha (filtro por célula, JSON pretty e gerador `SELECT WHERE` / `UPDATE` / `DELETE`) e exportação (CSV, JSON, SQL `INSERT`s, Markdown e tabela ASCII)
  - Abas inferiores **Dados**, **Estrutura** (colunas, índices, FKs, DDL e templates `SELECT`/`INSERT`), **Diagrama ER (ERD)** com exportação Mermaid/DDL completo, **Dashboard** (KPIs e distribuição de colunas) e **Comparar** (Schema Diff com baseline ou conexão salva ao vivo e geração de SQL de migração)
  - Histórico persistente de execução e painel de Snippets SQL favoritos

## Executando

```bash
cargo test --offline --workspace
cargo run -p ferrumdb-ui
cargo run -p ferrumdb-cli -- --sqlite :memory: --query "SELECT 1 AS ok;" --format md
```
