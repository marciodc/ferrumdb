use crate::app::FerrumDbApp;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::Button;
use gpui_kit::*;

/// Renders the compact top workbench toolbar (DBeaver-style global actions).
pub fn render_toolbar(
    connection_label: &str,
    history_open: bool,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let border_color = theme.border;
    let muted = theme.muted_foreground;
    let bg_bar = theme.sidebar;
    let label = connection_label.to_string();

    div()
        .flex()
        .items_center()
        .justify_between()
        .px_3()
        .py_1p5()
        .border_b_1()
        .border_color(border_color)
        .bg(bg_bar)
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Button::new("new-conn-toolbar")
                        .label("+ Conexão")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_connection_form(cx);
                        })),
                )
                .child(
                    Button::new("refresh-schema")
                        .label("Atualizar")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_schema_action(cx);
                        })),
                )
                .child(div().text_xs().text_color(muted).pl_2().child(label)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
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
                )
                .child(
                    Button::new("toggle-theme")
                        .label("Tema")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_theme(cx);
                        })),
                ),
        )
}
