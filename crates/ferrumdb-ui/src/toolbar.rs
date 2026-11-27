use crate::app::FerrumDbApp;
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::Button;
use gpui_kit::*;

/// Renders the DBeaver-style top workbench toolbar.
#[allow(clippy::too_many_arguments)]
pub fn render_toolbar(
    connection_label: &str,
    is_read_only: bool,
    is_production: bool,
    auto_begin_tx: bool,
    sql_editor_open: bool,
    history_open: bool,
    snippets_open: bool,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let border_color = theme.border;
    let muted = theme.muted_foreground;
    let bg_bar = theme.sidebar;
    let is_dark = theme.mode.is_dark();
    let label = connection_label.to_string();
    let badge_color = if is_production {
        Some(rgb(0xdc2626))
    } else if is_read_only {
        Some(rgb(0x2563eb))
    } else {
        None
    };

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
                .gap_1p5()
                .child(
                    Button::new("new-conn-toolbar")
                        .icon(IconName::Plus)
                        .tooltip("Nova Conexão")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_connection_form(cx);
                        })),
                )
                .child(
                    Button::new("refresh-schema")
                        .icon(IconName::RefreshCw)
                        .tooltip("Atualizar Schema")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_schema_action(cx);
                        })),
                )
                .child(
                    Button::new("new-sql-toolbar")
                        .icon(IconName::Code)
                        .label("SQL")
                        .tooltip(if sql_editor_open {
                            "Nova Aba SQL (Ctrl+T)"
                        } else {
                            "Mostrar Editor SQL"
                        })
                        .on_click(cx.listener(|this, _, window, cx| {
                            if !this.sql_editor_open {
                                this.toggle_sql_editor(cx);
                            } else {
                                this.new_tab(window, cx);
                            }
                        })),
                )
                .child(
                    Button::new("toolbar-commit")
                        .icon(IconName::Check)
                        .label("Commit")
                        .tooltip("Confirmar transação (COMMIT)")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.commit_transaction(cx);
                        })),
                )
                .child(
                    Button::new("toolbar-rollback")
                        .icon(IconName::Undo2)
                        .label("Rollback")
                        .tooltip("Reverter transação (ROLLBACK)")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.rollback_transaction(cx);
                        })),
                )
                .child(
                    div()
                        .text_xs()
                        .px_2()
                        .py_0p5()
                        .rounded_sm()
                        .border_1()
                        .border_color(border_color)
                        .text_color(muted)
                        .child(if auto_begin_tx { "Manual" } else { "Auto" }),
                )
                .child(match badge_color {
                    Some(color) => div()
                        .text_xs()
                        .px_2()
                        .py_0p5()
                        .rounded_sm()
                        .border_1()
                        .border_color(color)
                        .text_color(color)
                        .child(label),
                    None => div().text_xs().text_color(muted).pl_2().child(label),
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .child(
                    Button::new("toggle-snippets")
                        .icon(IconName::Bookmark)
                        .tooltip(if snippets_open {
                            "Ocultar Snippets"
                        } else {
                            "Mostrar Snippets"
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_snippets_panel(cx);
                        })),
                )
                .child(
                    Button::new("toggle-history")
                        .icon(IconName::Clock)
                        .tooltip(if history_open {
                            "Ocultar Histórico"
                        } else {
                            "Mostrar Histórico"
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_history_panel(cx);
                        })),
                )
                .child(
                    Button::new("toggle-theme")
                        .icon(if is_dark {
                            IconName::Sun
                        } else {
                            IconName::Moon
                        })
                        .tooltip(if is_dark {
                            "Alternar para Tema Claro"
                        } else {
                            "Alternar para Tema Escuro"
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_theme(cx);
                        })),
                ),
        )
}
