use crate::app::{FerrumDbApp, SqlOpenMode};
use gpui_kit::assets::IconName;
use gpui_kit::base::Disableable as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _, DropdownButton};
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::*;

/// Adds the 4 DBeaver-style SQL editor open items to a popup menu.
pub fn add_sql_open_menu_items(menu: PopupMenu, app: Entity<FerrumDbApp>) -> PopupMenu {
    let e1 = app.clone();
    let e2 = app.clone();
    let e3 = app.clone();
    let e4 = app;
    menu.item(
        PopupMenuItem::new("Abrir script SQL")
            .icon(IconName::FileText)
            .on_click(move |_, window, cx| {
                e1.update(cx, |app, cx| app.open_sql_script(window, cx));
            }),
    )
    .item(
        PopupMenuItem::new("Script SQL recente")
            .icon(IconName::Clock)
            .on_click(move |_, window, cx| {
                e2.update(cx, |app, cx| app.open_recent_sql_script(window, cx));
            }),
    )
    .item(
        PopupMenuItem::new("Novo script SQL")
            .icon(IconName::Plus)
            .on_click(move |_, window, cx| {
                e3.update(cx, |app, cx| app.new_sql_script(window, cx));
            }),
    )
    .item(
        PopupMenuItem::new("Abrir console SQL")
            .icon(IconName::Terminal)
            .on_click(move |_, window, cx| {
                e4.update(cx, |app, cx| app.open_sql_console(window, cx));
            }),
    )
}

/// Renders the DBeaver-style top workbench toolbar.
#[allow(clippy::too_many_arguments)]
pub fn render_toolbar(
    connection_label: &str,
    is_read_only: bool,
    is_production: bool,
    auto_begin_tx: bool,
    sql_editor_open: bool,
    default_sql_command: SqlOpenMode,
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
                        .ghost()
                        .small()
                        .icon(IconName::Plus)
                        .tooltip("Nova Conexão")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_connection_form(cx);
                        })),
                )
                .child(
                    Button::new("refresh-schema")
                        .ghost()
                        .small()
                        .icon(IconName::RefreshCw)
                        .tooltip("Atualizar Schema")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_schema_action(cx);
                        })),
                )
                .child({
                    let app_entity = cx.entity().clone();
                    let default_tooltip = match default_sql_command {
                        SqlOpenMode::OpenScript => "Abrir script SQL (F3)",
                        SqlOpenMode::RecentScript => {
                            if sql_editor_open {
                                "Script SQL recente (ou ocultar/alternar)"
                            } else {
                                "Script SQL recente"
                            }
                        }
                        SqlOpenMode::NewScript => "Novo script SQL (Ctrl+])",
                        SqlOpenMode::Console => "Abrir console SQL",
                    };
                    DropdownButton::new("sql-dropdown-toolbar")
                        .ghost()
                        .small()
                        .button(
                            Button::new("new-sql-toolbar")
                                .ghost()
                                .small()
                                .icon(IconName::Code)
                                .label("SQL")
                                .tooltip(default_tooltip)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.run_default_sql_command(window, cx);
                                })),
                        )
                        .dropdown_menu(move |menu, window, cx| {
                            let e_scripts = app_entity.clone();
                            let e_search = app_entity.clone();
                            let e_def = app_entity.clone();
                            add_sql_open_menu_items(menu, app_entity.clone())
                                .separator()
                                .item(
                                    PopupMenuItem::new("Exibir scripts")
                                        .icon(IconName::Folder)
                                        .on_click(move |_, _, cx| {
                                            e_scripts.update(cx, |app, cx| {
                                                app.toggle_snippets_panel(cx);
                                            });
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new("Quick Search")
                                        .icon(IconName::Search)
                                        .on_click(move |_, window, cx| {
                                            e_search.update(cx, |app, cx| {
                                                app.open_quick_search(window, cx);
                                            });
                                        }),
                                )
                                .separator()
                                .submenu("Comando padrão", window, cx, move |sub, _, _| {
                                    let d1 = e_def.clone();
                                    let d2 = e_def.clone();
                                    let d3 = e_def.clone();
                                    let d4 = e_def.clone();
                                    sub.item(
                                        PopupMenuItem::new("Abrir script SQL")
                                            .checked(
                                                default_sql_command == SqlOpenMode::OpenScript,
                                            )
                                            .on_click(move |_, _, cx| {
                                                d1.update(cx, |app, cx| {
                                                    app.set_default_sql_command(
                                                        SqlOpenMode::OpenScript,
                                                        cx,
                                                    );
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new("Script SQL recente")
                                            .checked(
                                                default_sql_command == SqlOpenMode::RecentScript,
                                            )
                                            .on_click(move |_, _, cx| {
                                                d2.update(cx, |app, cx| {
                                                    app.set_default_sql_command(
                                                        SqlOpenMode::RecentScript,
                                                        cx,
                                                    );
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new("Novo script SQL")
                                            .checked(
                                                default_sql_command == SqlOpenMode::NewScript,
                                            )
                                            .on_click(move |_, _, cx| {
                                                d3.update(cx, |app, cx| {
                                                    app.set_default_sql_command(
                                                        SqlOpenMode::NewScript,
                                                        cx,
                                                    );
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new("Abrir console SQL")
                                            .checked(default_sql_command == SqlOpenMode::Console)
                                            .on_click(move |_, _, cx| {
                                                d4.update(cx, |app, cx| {
                                                    app.set_default_sql_command(
                                                        SqlOpenMode::Console,
                                                        cx,
                                                    );
                                                });
                                            }),
                                    )
                                })
                        })
                })
                .child(
                    Button::new("toolbar-commit")
                        .ghost()
                        .small()
                        .icon(IconName::Check)
                        .label("Commit")
                        .disabled(!auto_begin_tx)
                        .tooltip("Confirmar transação (COMMIT)")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.commit_transaction(cx);
                        })),
                )
                .child(
                    Button::new("toolbar-rollback")
                        .ghost()
                        .small()
                        .icon(IconName::Undo2)
                        .label("Rollback")
                        .disabled(!auto_begin_tx)
                        .tooltip("Reverter transação (ROLLBACK)")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.rollback_transaction(cx);
                        })),
                )
                .child(
                    Button::new("toggle-auto-commit")
                        .small()
                        .label(if auto_begin_tx { "Manual" } else { "Auto" })
                        .tooltip(if auto_begin_tx {
                            "Transação manual ativa — clique para voltar ao Auto-commit"
                        } else {
                            "Auto-commit ativo — clique para alternar para transação Manual"
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_auto_commit(cx);
                        })),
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
                    Button::new("toolbar-quick-search")
                        .ghost()
                        .small()
                        .icon(IconName::Search)
                        .tooltip("Quick Search (Ctrl+K)")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_quick_search(window, cx);
                        })),
                )
                .child(
                    Button::new("toggle-snippets")
                        .ghost()
                        .small()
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
                        .ghost()
                        .small()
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
                        .ghost()
                        .small()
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
