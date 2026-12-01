use crate::error::DbResult;
use crate::value::{DataType, DbValue, ResultSet};
use std::sync::Arc;

/// Extension point for custom value visualizers (without OSGi).
pub trait ValueViewerExtension: Send + Sync {
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    fn supports(&self, data_type: &DataType, value: &DbValue) -> bool;
    fn render_text(&self, value: &DbValue) -> String;
}

/// Extension point for custom result export formats.
pub trait ExportFormatExtension: Send + Sync {
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    fn file_extension(&self) -> &str;
    fn export(&self, rs: &ResultSet) -> DbResult<Vec<u8>>;
}

/// Extension point for custom workbench tools.
pub trait ToolExtension: Send + Sync {
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    fn description(&self) -> &str;
}

/// Product scope decision for optional P3 modules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionalModuleDecision {
    DeferredByDemand,
    Planned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptionalModuleEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub decision: OptionalModuleDecision,
}

pub const OPTIONAL_P3_MODULES: &[OptionalModuleEntry] = &[
    OptionalModuleEntry {
        id: "ai_assistant",
        name: "AI Chat / SQL Completion",
        decision: OptionalModuleDecision::DeferredByDemand,
    },
    OptionalModuleEntry {
        id: "git_projects",
        name: "Integração Git de Projetos",
        decision: OptionalModuleDecision::DeferredByDemand,
    },
    OptionalModuleEntry {
        id: "gis_viewer",
        name: "Visualizador GIS / Espacial",
        decision: OptionalModuleDecision::DeferredByDemand,
    },
    OptionalModuleEntry {
        id: "office_formats",
        name: "Exportação/Importação Office (XLSX/ODS)",
        decision: OptionalModuleDecision::DeferredByDemand,
    },
];

/// Registry of non-driver FerrumDB extensions (viewers, exporters, tools).
#[derive(Default)]
pub struct ExtensionRegistry {
    viewers: Vec<Arc<dyn ValueViewerExtension>>,
    exporters: Vec<Arc<dyn ExportFormatExtension>>,
    tools: Vec<Arc<dyn ToolExtension>>,
}

impl ExtensionRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_viewer(&mut self, ext: Arc<dyn ValueViewerExtension>) {
        self.viewers.push(ext);
    }

    pub fn register_exporter(&mut self, ext: Arc<dyn ExportFormatExtension>) {
        self.exporters.push(ext);
    }

    pub fn register_tool(&mut self, ext: Arc<dyn ToolExtension>) {
        self.tools.push(ext);
    }

    pub fn matching_viewers(&self, data_type: &DataType, value: &DbValue) -> Vec<&dyn ValueViewerExtension> {
        self.viewers
            .iter()
            .filter(|v| v.supports(data_type, value))
            .map(|v| v.as_ref())
            .collect()
    }

    pub fn exporters(&self) -> Vec<&dyn ExportFormatExtension> {
        self.exporters.iter().map(|e| e.as_ref()).collect()
    }

    pub fn tools(&self) -> Vec<&dyn ToolExtension> {
        self.tools.iter().map(|t| t.as_ref()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TsvExporter;
    impl ExportFormatExtension for TsvExporter {
        fn id(&self) -> &str {
            "tsv"
        }
        fn name(&self) -> &str {
            "TSV"
        }
        fn file_extension(&self) -> &str {
            "tsv"
        }
        fn export(&self, rs: &ResultSet) -> DbResult<Vec<u8>> {
            let mut out = String::new();
            for row in &rs.rows {
                let line: Vec<String> = row.iter().map(|v| v.display_string()).collect();
                out.push_str(&line.join("\t"));
                out.push('\n');
            }
            Ok(out.into_bytes())
        }
    }

    #[test]
    fn registers_and_invokes_export_extension() {
        let mut reg = ExtensionRegistry::new();
        reg.register_exporter(Arc::new(TsvExporter));
        assert_eq!(reg.exporters().len(), 1);
        let rs = ResultSet {
            columns: Vec::new(),
            rows: vec![vec![DbValue::Int(1), DbValue::Text("ok".into())]],
            ..Default::default()
        };
        let bytes = reg.exporters()[0].export(&rs).unwrap();
        assert_eq!(String::from_utf8(bytes).unwrap(), "1\tok\n");
    }
}
