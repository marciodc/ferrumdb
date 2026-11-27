use crate::app::{BottomViewMode, FerrumDbApp};
use crate::erd_panel::ErdTableNode;
use crate::structure_panel::TableStructure;
use ferrumdb_core::DriverKind;
use ferrumdb_sql::generate_table_ddl;
use gpui_kit::*;

impl FerrumDbApp {
    pub fn select_schema(&mut self, schema: String, cx: &mut Context<Self>) {
        self.active_schema = Some(schema);
        self.expanded_columns.clear();
        self.refresh_tables();
        self.status_message = format!(
            "Schema '{}' ({} tabelas)",
            self.active_schema.as_deref().unwrap_or(""),
            self.tables.len()
        );
        cx.notify();
    }

    pub fn toggle_table_columns(&mut self, table_name: &str, cx: &mut Context<Self>) {
        if self.expanded_columns.remove(table_name).is_some() {
            cx.notify();
            return;
        }

        let schema = self.active_schema.as_deref();
        match self
            .rt
            .block_on(self.session.list_columns(schema, table_name))
        {
            Ok(cols) => {
                self.expanded_columns.insert(table_name.to_string(), cols);
            }
            Err(err) => {
                self.status_message = format!("Erro ao listar colunas de {table_name}: {err}");
            }
        }
        cx.notify();
    }

    pub fn open_table_preview(
        &mut self,
        query: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(table_name) = query.split('"').nth(1).map(ToString::to_string) {
            self.load_table_structure(&table_name);
        }
        self.load_sql_into_active_tab(query, window, cx);
        self.run_sql(window, cx);
    }

    pub fn set_bottom_view(&mut self, mode: BottomViewMode, cx: &mut Context<Self>) {
        self.bottom_view = mode;
        if mode == BottomViewMode::Erd {
            self.load_erd_diagram();
        }
        cx.notify();
    }

    pub fn inspect_table_structure(&mut self, table_name: &str, cx: &mut Context<Self>) {
        self.load_table_structure(table_name);
        self.bottom_view = BottomViewMode::Structure;
        self.status_message = format!("Estrutura de '{table_name}' carregada.");
        cx.notify();
    }

    pub fn refresh_schema_action(&mut self, cx: &mut Context<Self>) {
        self.refresh_tables();
        self.expanded_columns.clear();
        self.status_message = format!("Schema atualizado ({} tabelas)", self.tables.len());
        cx.notify();
    }

    pub(crate) fn refresh_tables(&mut self) {
        let schema = self.active_schema.as_deref();
        if let Ok(tables) = self.rt.block_on(self.session.list_tables(schema)) {
            self.tables = tables;
            self.sync_completion_catalog();
        }
    }

    pub(crate) fn sync_completion_catalog(&self) {
        let schema = self.active_schema.as_deref();
        let table_names: Vec<String> = self.tables.iter().map(|t| t.name.clone()).collect();
        let mut columns = Vec::new();
        for tbl in &table_names {
            if let Ok(cols) = self.rt.block_on(self.session.list_columns(schema, tbl)) {
                for c in cols {
                    columns.push((tbl.clone(), c.name, c.type_name));
                }
            }
        }
        if let Ok(mut shared) = self.completion_catalog.write() {
            shared.tables = table_names;
            shared.columns = columns;
        }
    }

    fn load_table_structure(&mut self, table_name: &str) {
        let driver = self
            .active_connection()
            .map(|c| c.driver.clone())
            .unwrap_or(DriverKind::Sqlite);
        let schema = self.active_schema.as_deref();
        if let Ok((columns, indexes, foreign_keys)) = self.rt.block_on(async {
            let cols = self.session.list_columns(schema, table_name).await?;
            let idxs = self.session.list_indexes(schema, table_name).await?;
            let fks = self.session.list_foreign_keys(schema, table_name).await?;
            Ok::<_, ferrumdb_core::DbError>((cols, idxs, fks))
        }) {
            let ddl = generate_table_ddl(
                &driver,
                schema,
                table_name,
                &columns,
                &indexes,
                &foreign_keys,
            );
            self.selected_structure = Some(TableStructure {
                table_name: table_name.to_string(),
                columns,
                indexes,
                foreign_keys,
                ddl,
            });
        }
    }

    pub(crate) fn load_erd_diagram(&mut self) {
        let schema = self.active_schema.as_deref();
        let table_names: Vec<String> = self.tables.iter().map(|t| t.name.clone()).collect();
        let mut nodes = Vec::with_capacity(table_names.len());
        for name in table_names {
            let cols = self
                .rt
                .block_on(self.session.list_columns(schema, &name))
                .unwrap_or_default();
            let fks = self
                .rt
                .block_on(self.session.list_foreign_keys(schema, &name))
                .unwrap_or_default();
            nodes.push(ErdTableNode {
                name,
                columns: cols,
                foreign_keys: fks,
            });
        }
        self.erd_nodes = nodes;
    }
}
