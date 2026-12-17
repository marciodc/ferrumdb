<div align="center">
  <img src="assets/icons/ferrumdb.svg" alt="Logo do FerrumDB" width="84" height="84" />
  <h1>FerrumDB</h1>
  <p><strong>Cliente universal de bancos de dados e CLI headless rápido e acelerado por GPU, escrito em Rust com GPUI.</strong></p>
  <p>
    <a href="README.md">English</a> · <strong>Português (Brasil)</strong>
  </p>
  <p>
    <a href="https://github.com/marciodc/ferrumdb/releases/latest">
      <img src="https://img.shields.io/badge/Download-%C3%9Altima%20Vers%C3%A3o%20(Linux%20%7C%20macOS%20%7C%20Windows)-ea580c?style=for-the-badge&logo=github" alt="Baixar Última Versão" />
    </a>
  </p>
</div>

---

O **FerrumDB** é um gerenciador desktop de bancos de dados e CLI moderno escrito em **Rust** com **`gpui-kit`**, projetado com separação modular entre a camada de domínio/drivers e a interface acelerada por GPU.

## Bancos Suportados

- **PostgreSQL** (`tokio-postgres` com modos TLS / SSL nativos)
- **MySQL & MariaDB** (`mysql_async`)
- **Oracle** (`oracle-rs` em Rust puro TNS/TLS — sem necessidade de Oracle Instant Client)
- **MongoDB** (`mongodb` assíncrono com suporte a `mongodb+srv://` e TLS, navegador de coleções e comandos `db.*`)
- **Redis** (`redis` assíncrono com suporte a TLS, navegador de chaves e executor de comandos)
- **SQLite** (`rusqlite` embutido, arquivo e `:memory:`)

## Funcionalidades

- **Navegador de Bancos**: Gerencie conexões e projetos; explore schemas, tabelas, views, índices, funções, sequências, triggers, tipos e usuários/roles. Inclui proteção **Somente Leitura**, avisos de **Produção**, modo **Auto-BEGIN**, túneis SSH e perfis de rede SSL/TLS reutilizáveis.
- **Editor SQL Multi-Abas**: Realce de sintaxe, autocomplete de tabelas/colunas, formatação SQL (`Ctrl+Shift+F`), snippets e favoritos (`Ctrl+B`), plano de execução `EXPLAIN` (`Ctrl+Shift+E`), localizar/substituir (`Ctrl+F`), comentar/descomentar (`Ctrl+/`) e diálogo para consultas parametrizadas.
- **Grade de Dados Virtualizada**: Rolagem rápida, ordenação e fixação de colunas, filtros em memória e no servidor, edição inline com validação de chave primária/concorrência e prévia SQL, Inspetor de Valor (Texto, JSON, Hex, XML) e exportação para **CSV, JSON, SQL `INSERT`, Markdown e tabela ASCII**.
- **Estrutura, Diagrama ER & Schema Diff**: Criação e alteração de tabelas, colunas, índices, chaves estrangeiras, constraints e triggers; Diagrama ER interativo com exportação Mermaid e DDL; comparação de schemas (*Schema Diff*) ao vivo com geração de script de migração.
- **Observabilidade & Operações**: Dashboard com widgets SQL personalizados, gerenciador de Sessões & Locks (PostgreSQL/MySQL), Histórico persistente (`Ctrl+H`), Tarefas Salvas e Log de Erros.
- **Interface Multilíngue (i18n)**: Suporte completo a `pt-BR`, `en-US`, `es-ES`, `fr-FR`, `de-DE`, `zh-CN` e `ja-JP` (com detecção automática do idioma do sistema).
- **CLI Headless (`ferrumdb-cli`)**: CLI para automação e CI/CD (`--conn`, `--sqlite`, `--postgres`, `--mysql`, `--query`, `--file`, `--format csv|json|sql|md|table`, `--schema`, `--ddl`, `--erd`, `--diff`, `--import-csv`, `--validate`).

## Capturas de Tela

| Editor SQL & Navegador de Bancos | Grade de Dados & Inspetor de Valor | Diagrama ER Interativo |
| :---: | :---: | :---: |
| ![Editor SQL e Navegador](assets/screenshots/sql-editor.png) | ![Grade de Dados e Inspetor de Valor](assets/screenshots/data-grid.png) | ![Diagrama ER](assets/screenshots/erd-diagram.png) |

## Instalação

Binários e instaladores prontos estão disponíveis em [**GitHub Releases**](https://github.com/marciodc/ferrumdb/releases) ([última versão](https://github.com/marciodc/ferrumdb/releases/latest)) para:
- **Linux**: `.deb` (Debian/Ubuntu), `.rpm` (Fedora/RHEL/openSUSE), `.pkg.tar.zst` (Arch Linux) e `.tar.gz`
- **macOS**: `.dmg` e `.tar.gz` (`FerrumDB.app`)
- **Windows**: `.zip` (`ferrumdb-ui.exe` e `ferrumdb-cli.exe`)

### Compilando a partir do código-fonte

No Linux (Debian/Ubuntu), instale primeiro as dependências nativas de build:

```bash
sudo apt-get install -y pkg-config libfontconfig1-dev libxkbcommon-dev \
  libxkbcommon-x11-dev libwayland-dev libx11-dev libvulkan-dev libssl-dev
```

Depois execute os testes, a interface ou a CLI:

```bash
cargo test --workspace
cargo run -p ferrumdb-ui
cargo run -p ferrumdb-cli -- --sqlite :memory: --query "SELECT 1 AS ok;" --format md
```

Para gerar binários de produção e pacotes Linux localmente:

```bash
./scripts/build-release.sh
./scripts/package-linux.sh --skip-build --only=tar,deb,rpm,arch
```

## Arquitetura do Workspace

| Crate | Responsabilidade |
| --- | --- |
| `crates/ferrumdb-core` | Traits base (`DataSource`, `Session`), catálogo, `DbValue`, persistência (conexões, workspace, snippets, tarefas), catálogos i18n, Schema Diff, importação CSV e exportadores |
| `crates/ferrumdb-sql` | Parser SQL multi-dialeto, formatador e geradores de DDL/templates |
| `crates/ferrumdb-drivers` | Drivers nativos para PostgreSQL, MySQL/MariaDB, Oracle, MongoDB, Redis e SQLite |
| `crates/ferrumdb-cli` | CLI headless para consultas, inspeção de schema, exportação ERD, diffs e importação CSV |
| `crates/ferrumdb-ui` | Interface desktop acelerada por GPU construída com `gpui-kit` |

## Licença & Autor

- **Licença**: [GPL-3.0](Cargo.toml)
- **Desenvolvedor Principal**: Márcio Delfino Carvalho (`marciodc@gmail.com`)
