<div align="center">
  <img src="assets/icons/ferrumdb.svg" alt="FerrumDB Logo" width="84" height="84" />
  <h1>FerrumDB</h1>
  <p><strong>Fast, GPU-accelerated universal database client and headless CLI built in Rust with GPUI.</strong></p>
  <p>
    <strong>English</strong> · <a href="README.pt-BR.md">Português (Brasil)</a>
  </p>
  <p>
    <a href="https://github.com/marciodc/ferrumdb/releases/latest">
      <img src="https://img.shields.io/badge/Download-Latest%20Release%20(Linux%20%7C%20macOS%20%7C%20Windows)-ea580c?style=for-the-badge&logo=github" alt="Download Latest Release" />
    </a>
  </p>
</div>

---

**FerrumDB** is a modern desktop database manager and CLI written in **Rust** using **`gpui-kit`**, designed with a modular separation between domain/driver logic and the GPU-accelerated UI.

## Supported Databases

- **PostgreSQL** (`tokio-postgres` with native TLS / SSL modes)
- **MySQL & MariaDB** (`mysql_async`)
- **Oracle** (`oracle-rs` pure Rust TNS/TLS driver — no Oracle Instant Client required)
- **MongoDB** (`mongodb` async driver with `mongodb+srv://` & TLS support, collection browser & `db.*` shell commands)
- **Redis** (`redis` async Tokio + TLS support, DB browser & command runner)
- **SQLite** (`rusqlite` bundled, file & `:memory:`)

## Features

- **Database Navigator**: Manage connections and projects, browse schemas, tables, views, indexes, functions, sequences, triggers, types, and users/roles. Includes **Read-Only**, **Production** safety guards, **Auto-BEGIN** transaction mode, SSH tunnels, and reusable SSL/TLS network profiles.
- **Multi-Tab SQL Editor**: Syntax highlighting, table/column autocomplete, SQL formatter (`Ctrl+Shift+F`), snippets & bookmarks (`Ctrl+B`), `EXPLAIN` plan (`Ctrl+Shift+E`), find/replace (`Ctrl+F`), comment toggling (`Ctrl+/`), and parameterized query prompts.
- **Virtualized Data Grid**: Fast scrolling, column sorting and pinning, in-memory & server-side filtering, inline cell editing with concurrency/PK checks and SQL confirmation preview, Value Inspector (Text, JSON, Hex, XML), and export to **CSV, JSON, SQL `INSERT`, Markdown, and ASCII table**.
- **Schema, ERD & Diff**: Create/alter tables, columns, indexes, foreign keys, constraints, and triggers; interactive ER Diagram with Mermaid & DDL export; live Schema Diff across connections/schemas with migration SQL generation.
- **Observability & Operations**: Database Dashboard with custom SQL widgets, Sessions & Locks manager (PostgreSQL/MySQL), persistent Query History (`Ctrl+H`), Saved Tasks, and Error Log.
- **Multi-Language UI (i18n)**: Supports `pt-BR`, `en-US`, `es-ES`, `fr-FR`, `de-DE`, `zh-CN`, and `ja-JP` (with automatic OS locale detection).
- **Headless CLI (`ferrumdb-cli`)**: Scriptable CLI for CI/CD and automation (`--conn`, `--sqlite`, `--postgres`, `--mysql`, `--query`, `--file`, `--format csv|json|sql|md|table`, `--schema`, `--ddl`, `--erd`, `--diff`, `--import-csv`, `--validate`).

## Screenshots

| SQL Editor & Database Navigator | Virtualized Data Grid & Value Inspector | Interactive ER Diagram |
| :---: | :---: | :---: |
| ![SQL Editor and Navigator](assets/screenshots/sql-editor.png) | ![Data Grid and Value Inspector](assets/screenshots/data-grid.png) | ![ER Diagram](assets/screenshots/erd-diagram.png) |

## Installation

Prebuilt binaries and installers are available on [**GitHub Releases**](https://github.com/marciodc/ferrumdb/releases) ([latest release](https://github.com/marciodc/ferrumdb/releases/latest)) for:
- **Linux**: `.deb` (Debian/Ubuntu), `.rpm` (Fedora/RHEL/openSUSE), `.pkg.tar.zst` (Arch Linux), `.tar.gz`
- **macOS**: `.dmg` and `.tar.gz` (`FerrumDB.app`)
- **Windows**: `.zip` (`ferrumdb-ui.exe` & `ferrumdb-cli.exe`)

### Build from Source

On Linux (Debian/Ubuntu), install the native build dependencies first:

```bash
sudo apt-get install -y pkg-config libfontconfig1-dev libxkbcommon-dev \
  libxkbcommon-x11-dev libwayland-dev libx11-dev libvulkan-dev libssl-dev
```

Then build, test, or run:

```bash
cargo test --workspace
cargo run -p ferrumdb-ui
cargo run -p ferrumdb-cli -- --sqlite :memory: --query "SELECT 1 AS ok;" --format md
```

To build release binaries and Linux packages locally:

```bash
./scripts/build-release.sh
./scripts/package-linux.sh --skip-build --only=tar,deb,rpm,arch
```

## Workspace Architecture

| Crate | Responsibility |
| --- | --- |
| `crates/ferrumdb-core` | Core traits (`DataSource`, `Session`), catalog types, `DbValue`, connection/workspace/snippet/task stores, i18n catalogs, Schema Diff, CSV import & exporters |
| `crates/ferrumdb-sql` | Multi-dialect SQL script parser, formatter, and DDL/template generators |
| `crates/ferrumdb-drivers` | Native database drivers for PostgreSQL, MySQL/MariaDB, Oracle, MongoDB, Redis, and SQLite |
| `crates/ferrumdb-cli` | Headless CLI for querying, schema inspection, ERD export, diffs, and CSV imports |
| `crates/ferrumdb-ui` | GPU-accelerated desktop UI built with `gpui-kit` |

## License & Author

- **License**: [GPL-3.0](Cargo.toml)
- **Lead Developer**: Márcio Delfino Carvalho (`marciodc@gmail.com`)
