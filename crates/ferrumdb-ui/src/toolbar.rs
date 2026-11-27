use crate::app::FerrumDbApp;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::Button;
use gpui_kit::*;

/// Renders the top workbench toolbar with query execution and export actions.
pub fn render_toolbar(
    connection_label: &str,
    history_open: bool,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let border_color = theme.border;
    let muted = theme.muted_foreground;
    let label = connection_label.to_string();

    div()
        .flex()
        .items_center()
        .justify_between()
        .px_3()
        .py_2()
        .border_b_1()
        .border_color(border_color)
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child("FerrumDB")
                .child(div().text_sm().text_color(muted).child(label)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Button::new("run-sql")
                        .label("Executar SQL (Ctrl+Enter)")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.run_sql(window, cx);
                        })),
                )
                .child(
                    Button::new("explain-sql")
                        .label("Explain")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.explain_active_sql(cx);
                        })),
                )
                .child(
                    Button::new("format-sql")
                        .label("Formatar SQL")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.format_active_sql(window, cx);
                        })),
                )
                .child(
                    Button::new("refresh-schema")
                        .label("Atualizar Schema")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_schema_action(cx);
                        })),
                )
                .child(
                    Button::new("export-csv")
                        .label("Copiar CSV")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.export_current_csv(cx);
                        })),
                )
                .child(
                    Button::new("save-csv")
                        .label("Salvar CSV")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.save_current_csv(cx);
                        })),
                )
                .child(
                    Button::new("export-json")
                        .label("Copiar JSON")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.export_current_json(cx);
                        })),
                )
                .child(
                    Button::new("save-json")
                        .label("Salvar JSON")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.save_current_json(cx);
                        })),
                )
                .child(
                    Button::new("export-sql")
                        .label("Copiar SQL")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.export_current_sql(cx);
                        })),
                )
                .child(
                    Button::new("import-csv")
                        .label("Importar CSV")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.import_csv_from_clipboard(window, cx);
                        })),
                )
                .child(
                    Button::new("toggle-theme")
                        .label("Tema")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_theme(cx);
                        })),
                )
                .child(
                    Button::new("toggle-history")
                        .label(if history_open {
                            "Ocultar Histórico"
                        } else {
                            "Histórico"
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_history_panel(cx);
                        })),
                ),
        )
}
