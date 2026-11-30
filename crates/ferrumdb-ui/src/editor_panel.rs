use crate::app::FerrumDbApp;
use gpui_kit::assets::IconName;
use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Editor, EditorState, Input, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Icon, Placement, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Renders the SQL Editor pane with a DBeaver-style vertical icon action strip
/// on the left side of the editor.
#[allow(clippy::too_many_arguments)]
pub fn render_editor_panel(
    active_editor: &Entity<EditorState>,
    auto_begin_tx: bool,
    is_read_only: bool,
    is_production: bool,
    conn_type: ferrumdb_core::ConnectionType,
    query_running: bool,
    sql_find_open: bool,
    sql_find_replace_open: bool,
    sql_find_input: &Entity<InputState>,
    sql_replace_input: &Entity<InputState>,
    find_matches: usize,
    find_match_index: usize,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let border_color = theme.border;
    let sidebar_bg = theme.sidebar;
    let muted = theme.muted_foreground;
    let editor_entity = active_editor.clone();
    let env_strip = if is_production || conn_type == ferrumdb_core::ConnectionType::Prod {
        Some(rgb(0xdc2626))
    } else if conn_type == ferrumdb_core::ConnectionType::Test {
        Some(rgb(0x16a34a))
    } else if is_read_only {
        Some(rgb(0x2563eb))
    } else {
        None
    };

    div()
        .flex()
        .flex_col()
        .size_full()
        .when_some(env_strip, |el, color| el.child(div().h(px(2.)).w_full().bg(color)))
        .child(
            div()
                .flex()
                .flex_1()
                .h_full()
                .overflow_hidden()
                .child(
                    // DBeaver-style vertical SQL Editor icon strip
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .p_1p5()
                        .border_r_1()
                        .border_color(border_color)
                        .bg(sidebar_bg)
                        .child(
                            Button::new("run-sql")
                                .icon(IconName::Play)
                                .tooltip("Executar instrução SQL (Ctrl+Enter)")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.run_sql(window, cx);
                                })),
                        )
                        .child(
                            Button::new("run-sql-script")
                                .icon(IconName::ChevronsRight)
                                .disabled(query_running)
                                .tooltip("Executar script SQL completo (Alt+X)")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.run_sql_script(window, cx);
                                })),
                        )
                        .child(
                            Button::new("cancel-sql-run")
                                .icon(IconName::Square)
                                .disabled(!query_running)
                                .tooltip("Cancelar consulta em execução")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.cancel_running_query(cx);
                                })),
                        )
                        .child(
                            Button::new("explain-sql")
                                .icon(IconName::Zap)
                                .tooltip("Explain Plan")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.explain_active_sql(cx);
                                })),
                        )
                        .child(
                            Button::new("format-sql")
                                .icon(IconName::Sparkles)
                                .tooltip("Formatar SQL (Ctrl+Shift+F)")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.format_active_sql(window, cx);
                                })),
                        )
                        .child(
                            Button::new("clear-sql")
                                .icon(IconName::Trash)
                                .tooltip("Limpar editor atual")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.clear_active_editor(window, cx);
                                })),
                        )
                        .child(
                            Button::new("import-csv")
                                .icon(IconName::FileUp)
                                .tooltip("Importar CSV da área de transferência")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.import_csv_from_clipboard(window, cx);
                                })),
                        )
                        .child(
                            Button::new("import-csv-file")
                                .icon(IconName::FileSpreadsheet)
                                .tooltip("Importar arquivo .csv para SQL")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.import_csv_file(window, cx);
                                })),
                        )
                        .child(
                            Button::new("open-sql-file")
                                .icon(IconName::FolderOpen)
                                .tooltip("Abrir script .sql")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_sql_file(window, cx);
                                })),
                        )
                        .child(
                            Button::new("save-sql-file")
                                .icon(IconName::Save)
                                .tooltip("Salvar script .sql")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save_sql_file(window, cx);
                                })),
                        )
                        .child(
                            Button::new("save-snippet")
                                .icon(IconName::Bookmark)
                                .tooltip("Salvar SQL como Snippet")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.save_active_sql_as_snippet(cx);
                                })),
                        )
                        .when(auto_begin_tx, |el| {
                            el.child(
                                Button::new("commit-tx")
                                    .icon(IconName::Check)
                                    .tooltip("Commit transação (COMMIT)")
                                    .tooltip_placement(Placement::Right)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.commit_transaction(cx);
                                    })),
                            )
                            .child(
                                Button::new("rollback-tx")
                                    .icon(IconName::Undo2)
                                    .tooltip("Rollback transação (ROLLBACK)")
                                    .tooltip_placement(Placement::Right)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.rollback_transaction(cx);
                                    })),
                            )
                        }),
                )
                .child(
                    div()
                        .id("sql-editor-surface")
                        .flex()
                        .flex_col()
                        .flex_1()
                        .h_full()
                        .overflow_hidden()
                        .when(sql_find_open, |el| {
                            let match_label = if find_matches == 0 {
                                "0/0".to_string()
                            } else {
                                format!("{}/{}", (find_match_index % find_matches) + 1, find_matches)
                            };
                            el.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .px_2()
                                    .py_1p5()
                                    .border_b_1()
                                    .border_color(border_color)
                                    .bg(sidebar_bg)
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child(div().w(px(220.)).child(Input::new(sql_find_input)))
                                            .child(div().text_xs().text_color(muted).child(match_label))
                                            .child(
                                                Button::new("sql-find-next")
                                                    .ghost()
                                                    .small()
                                                    .label("Próximo")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.sql_find_next(cx);
                                                    })),
                                            )
                                            .child(
                                                Button::new("sql-toggle-replace")
                                                    .ghost()
                                                    .small()
                                                    .label(if sql_find_replace_open {
                                                        "Ocultar Substituir"
                                                    } else {
                                                        "Substituir…"
                                                    })
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.open_sql_find(!this.sql_find_replace_open, window, cx);
                                                    })),
                                            )
                                            .child(
                                                Button::new("sql-find-close")
                                                    .ghost()
                                                    .small()
                                                    .label("✕")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.close_sql_find(cx);
                                                    })),
                                            ),
                                    )
                                    .when(sql_find_replace_open, |bar| {
                                        bar.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .child(div().w(px(220.)).child(Input::new(sql_replace_input)))
                                                .child(
                                                    Button::new("sql-replace-one")
                                                        .ghost()
                                                        .small()
                                                        .label("Substituir")
                                                        .on_click(cx.listener(|this, _, window, cx| {
                                                            this.sql_replace_one(window, cx);
                                                        })),
                                                )
                                                .child(
                                                    Button::new("sql-replace-all")
                                                        .ghost()
                                                        .small()
                                                        .label("Substituir Tudo")
                                                        .on_click(cx.listener(|this, _, window, cx| {
                                                            this.sql_replace_all(window, cx);
                                                        })),
                                                ),
                                        )
                                    }),
                            )
                        })
                        .child(div().flex_1().overflow_hidden().p_2().child(Editor::new(&editor_entity).h(relative(1.))))
                        .context_menu({
                            let app_entity = cx.entity().clone();
                            move |menu, window, cx| {
                                let e_exec = app_entity.clone();
                                let e_file = app_entity.clone();
                                let e_fmt = app_entity.clone();
                                let e_pan = app_entity.clone();
                                let e_src = app_entity.clone();
                                let e_copy = app_entity.clone();
                                let e_snip = app_entity.clone();
                                let e_clr = app_entity.clone();
                                menu.submenu_with_icon(
                                    Some(Icon::new(IconName::Play)),
                                    "Executar",
                                    window,
                                    cx,
                                    move |sub, _, _| {
                                        let s1 = e_exec.clone();
                                        let s2 = e_exec.clone();
                                        let s3 = e_exec.clone();
                                        sub.item(
                                            PopupMenuItem::new("Executar instrução (Ctrl+Enter)")
                                                .icon(IconName::Play)
                                                .on_click(move |_, window, cx| {
                                                    s1.update(cx, |app, cx| app.run_sql(window, cx));
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new("Executar script completo (Alt+X)")
                                                .icon(IconName::ChevronsRight)
                                                .on_click(move |_, window, cx| {
                                                    s2.update(cx, |app, cx| app.run_sql_script(window, cx));
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new("Explain Plan (Ctrl+Shift+E)")
                                                .icon(IconName::Zap)
                                                .on_click(move |_, _, cx| {
                                                    s3.update(cx, |app, cx| app.explain_active_sql(cx));
                                                }),
                                        )
                                    },
                                )
                                .submenu_with_icon(
                                    Some(Icon::new(IconName::FolderOpen)),
                                    "Arquivo",
                                    window,
                                    cx,
                                    move |sub, _, _| {
                                        let f1 = e_file.clone();
                                        let f2 = e_file.clone();
                                        let f3 = e_file.clone();
                                        let f4 = e_file.clone();
                                        let f5 = e_file.clone();
                                        sub.item(
                                            PopupMenuItem::new("Novo Script SQL")
                                                .icon(IconName::FileText)
                                                .on_click(move |_, window, cx| {
                                                    f1.update(cx, |app, cx| app.new_sql_script(window, cx));
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new("Abrir Script SQL...")
                                                .icon(IconName::FolderOpen)
                                                .on_click(move |_, window, cx| {
                                                    f2.update(cx, |app, cx| app.open_sql_script(window, cx));
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new("Salvar Script (Ctrl+S)")
                                                .icon(IconName::Save)
                                                .on_click(move |_, window, cx| {
                                                    f3.update(cx, |app, cx| app.save_sql_file(window, cx));
                                                }),
                                        )
                                        .separator()
                                        .item(
                                            PopupMenuItem::new("Nova Aba (Ctrl+T)")
                                                .icon(IconName::Plus)
                                                .on_click(move |_, window, cx| {
                                                    f4.update(cx, |app, cx| app.new_tab(window, cx));
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new("Duplicar Aba (Ctrl+D)")
                                                .icon(IconName::Copy)
                                                .on_click(move |_, window, cx| {
                                                    f5.update(cx, |app, cx| {
                                                        app.duplicate_active_tab(window, cx);
                                                    });
                                                }),
                                        )
                                    },
                                )
                                .submenu_with_icon(
                                    Some(Icon::new(IconName::Sparkles)),
                                    "Formatar",
                                    window,
                                    cx,
                                    move |sub, _, _| {
                                        let m1 = e_fmt.clone();
                                        let m2 = e_fmt.clone();
                                        let m3 = e_fmt.clone();
                                        sub.item(
                                            PopupMenuItem::new("Formatar SQL (Ctrl+Shift+F)")
                                                .icon(IconName::Sparkles)
                                                .on_click(move |_, window, cx| {
                                                    m1.update(cx, |app, cx| {
                                                        app.format_active_sql(window, cx);
                                                    });
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new("Comentar / Descomentar (Ctrl+/)")
                                                .on_click(move |_, window, cx| {
                                                    m2.update(cx, |app, cx| {
                                                        app.toggle_comment_active_sql(window, cx);
                                                    });
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new("Alternar Maiúsculas/Minúsculas (Ctrl+Shift+U)")
                                                .on_click(move |_, window, cx| {
                                                    m3.update(cx, |app, cx| {
                                                        app.toggle_case_active_sql(window, cx);
                                                    });
                                                }),
                                        )
                                    },
                                )
                                .submenu_with_icon(
                                    Some(Icon::new(IconName::LayoutDashboard)),
                                    "Painéis",
                                    window,
                                    cx,
                                    move |sub, _, _| {
                                        let p1 = e_pan.clone();
                                        let p2 = e_pan.clone();
                                        let p3 = e_pan.clone();
                                        sub.item(
                                            PopupMenuItem::new("Localizar / Substituir (Ctrl+F)")
                                                .icon(IconName::Search)
                                                .on_click(move |_, window, cx| {
                                                    p1.update(cx, |app, cx| {
                                                        app.open_sql_find(false, window, cx);
                                                    });
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new("Histórico SQL (Ctrl+Shift+H)")
                                                .icon(IconName::Clock)
                                                .on_click(move |_, _, cx| {
                                                    p2.update(cx, |app, cx| app.toggle_history_panel(cx));
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new("Snippets / Bookmarks (Ctrl+B)")
                                                .icon(IconName::Bookmark)
                                                .on_click(move |_, _, cx| {
                                                    p3.update(cx, |app, cx| app.toggle_snippets_panel(cx));
                                                }),
                                        )
                                    },
                                )
                                .separator()
                                .item(
                                    PopupMenuItem::new("Copiar SQL como código fonte (Shift+Ctrl+C)")
                                        .icon(IconName::Code)
                                        .on_click(move |_, _, cx| {
                                            e_src.update(cx, |app, cx| {
                                                let sql = app
                                                    .tabs
                                                    .get(app.active_tab)
                                                    .and_then(|t| t.editor.as_ref())
                                                    .map(|ed| ed.read(cx).value().to_string())
                                                    .unwrap_or_default();
                                                let escaped = format!("{sql:?}");
                                                app.copy_text_to_clipboard(
                                                    escaped,
                                                    "SQL copiado como string de código fonte",
                                                    cx,
                                                );
                                            });
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new("Copiar consulta atual")
                                        .icon(IconName::Copy)
                                        .on_click(move |_, _, cx| {
                                            e_copy.update(cx, |app, cx| {
                                                let sql = app
                                                    .tabs
                                                    .get(app.active_tab)
                                                    .and_then(|t| t.editor.as_ref())
                                                    .map(|ed| ed.read(cx).value().to_string())
                                                    .unwrap_or_default();
                                                app.copy_text_to_clipboard(
                                                    sql,
                                                    "Consulta SQL copiada",
                                                    cx,
                                                );
                                            });
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new("Salvar como Snippet")
                                        .icon(IconName::Bookmark)
                                        .on_click(move |_, _, cx| {
                                            e_snip.update(cx, |app, cx| {
                                                app.save_active_sql_as_snippet(cx);
                                            });
                                        }),
                                )
                                .separator()
                                .item(
                                    PopupMenuItem::new("Limpar Editor")
                                        .icon(IconName::Trash)
                                        .on_click(move |_, window, cx| {
                                            e_clr.update(cx, |app, cx| {
                                                app.clear_active_editor(window, cx);
                                            });
                                        }),
                                )
                            }
                        }),
                ),
        )
}
