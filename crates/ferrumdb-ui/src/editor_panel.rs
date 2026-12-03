use crate::actions_query::{byte_offset_to_line_col, sql_statement_spans};
use crate::app::{EditorSidePanel, FerrumDbApp};
use gpui_kit::assets::IconName;
use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Editor, EditorState, Input, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Icon, Placement, Sizable as _, StyledExt as _};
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
    stop_on_error: bool,
    side_panel: EditorSidePanel,
    editor_var_inputs: &[(String, Entity<InputState>)],
    sql_find_open: bool,
    sql_find_replace_open: bool,
    sql_find_input: &Entity<InputState>,
    sql_replace_input: &Entity<InputState>,
    find_matches: usize,
    find_match_index: usize,
    sql_toolbar_visibility: (bool, bool, bool, bool),
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let locale = crate::app::current_locale(cx);
    let border_color = theme.border;
    let sidebar_bg = theme.sidebar;
    let muted = theme.muted_foreground;
    let (tb_sql_out, tb_sql_log, tb_sql_vars, tb_sql_struct) = sql_toolbar_visibility;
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
                                .tooltip(ferrumdb_core::t(locale, "editor.run_sql"))
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.run_sql(window, cx);
                                })),
                        )
                        .child(
                            Button::new("run-sql-script")
                                .icon(IconName::ChevronsRight)
                                .disabled(query_running)
                                .tooltip(ferrumdb_core::t(locale, "editor.run_script"))
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.run_sql_script(window, cx);
                                })),
                        )
                        .child(
                            Button::new("run-sql-new-tab")
                                .icon(IconName::ExternalLink)
                                .disabled(query_running)
                                .tooltip(ferrumdb_core::t(locale, "editor.run_new_tab"))
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.run_sql_in_new_tab(window, cx);
                                })),
                        )
                        .child(
                            Button::new("run-sql-from-cursor")
                                .icon(IconName::FastForward)
                                .disabled(query_running)
                                .tooltip(ferrumdb_core::t(locale, "editor.run_from_cursor"))
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.run_sql_from_cursor(window, cx);
                                })),
                        )
                        .child(
                            Button::new("stop-on-error-toggle")
                                .icon(IconName::Info)
                                .tooltip(if stop_on_error {
                                    ferrumdb_core::t(locale, "editor.stop_on_error")
                                } else {
                                    ferrumdb_core::t(locale, "editor.continue_on_error")
                                })
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_stop_on_error(cx);
                                })),
                        )
                        .child(
                            Button::new("toggle-sql-outline")
                                .icon(IconName::List)
                                .tooltip(ferrumdb_core::t(locale, "editor.outline"))
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_editor_side_panel(
                                        EditorSidePanel::Outline,
                                        window,
                                        cx,
                                    );
                                })),
                        )
                        .child(
                            Button::new("toggle-sql-vars")
                                .icon(IconName::SlidersHorizontal)
                                .tooltip(ferrumdb_core::t(locale, "editor.vars"))
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_editor_side_panel(
                                        EditorSidePanel::Variables,
                                        window,
                                        cx,
                                    );
                                })),
                        )
                        .child(
                            Button::new("cancel-sql-run")
                                .icon(IconName::Square)
                                .disabled(!query_running)
                                .tooltip(ferrumdb_core::t(locale, "editor.cancel_query"))
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.cancel_running_query(cx);
                                })),
                        )
                        .child(
                            Button::new("explain-sql")
                                .icon(IconName::Zap)
                                .tooltip(ferrumdb_core::t(locale, "editor.explain"))
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.explain_active_sql(cx);
                                })),
                        )
                        .child(
                            Button::new("format-sql")
                                .icon(IconName::Sparkles)
                                .tooltip(ferrumdb_core::t(locale, "editor.format_sql"))
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.format_active_sql(window, cx);
                                })),
                        )
                        .child(
                            Button::new("clear-sql")
                                .icon(IconName::Trash)
                                .tooltip(ferrumdb_core::t(locale, "editor.clear_editor"))
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.clear_active_editor(window, cx);
                                })),
                        )
                        .child(
                            Button::new("import-csv")
                                .icon(IconName::FileUp)
                                .tooltip(ferrumdb_core::t(locale, "editor.import_csv_clip"))
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.import_csv_from_clipboard(window, cx);
                                })),
                        )
                        .child(
                            Button::new("import-csv-file")
                                .icon(IconName::FileSpreadsheet)
                                .tooltip(ferrumdb_core::t(locale, "editor.import_csv_file"))
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.import_csv_file(window, cx);
                                })),
                        )
                        .child(
                            Button::new("open-sql-file")
                                .icon(IconName::FolderOpen)
                                .tooltip(ferrumdb_core::t(locale, "editor.open_sql"))
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_sql_file(window, cx);
                                })),
                        )
                        .child(
                            Button::new("save-sql-file")
                                .icon(IconName::Save)
                                .tooltip(ferrumdb_core::t(locale, "editor.save_sql"))
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save_sql_file(window, cx);
                                })),
                        )
                        .child(
                            Button::new("save-snippet")
                                .icon(IconName::Bookmark)
                                .tooltip(ferrumdb_core::t(locale, "editor.save_snippet"))
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.save_active_sql_as_snippet(cx);
                                })),
                        )
                        .when(auto_begin_tx, |el| {
                            el.child(
                                Button::new("commit-tx")
                                    .icon(IconName::Check)
                                    .tooltip(ferrumdb_core::t(locale, "editor.commit_tx"))
                                    .tooltip_placement(Placement::Right)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.commit_transaction(cx);
                                    })),
                            )
                            .child(
                                Button::new("rollback-tx")
                                    .icon(IconName::Undo2)
                                    .tooltip(ferrumdb_core::t(locale, "editor.rollback_tx"))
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
                                                    .label(ferrumdb_core::t(locale, "editor.find_next"))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.sql_find_next(cx);
                                                    })),
                                            )
                                            .child(
                                                Button::new("sql-toggle-replace")
                                                    .ghost()
                                                    .small()
                                                    .label(if sql_find_replace_open {
                                                        ferrumdb_core::t(locale, "editor.hide_replace")
                                                    } else {
                                                        ferrumdb_core::t(locale, "editor.show_replace")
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
                                                        .label(ferrumdb_core::t(locale, "editor.replace"))
                                                        .on_click(cx.listener(|this, _, window, cx| {
                                                            this.sql_replace_one(window, cx);
                                                        })),
                                                )
                                                .child(
                                                    Button::new("sql-replace-all")
                                                        .ghost()
                                                        .small()
                                                        .label(ferrumdb_core::t(locale, "editor.replace_all"))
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
                                let e_tmpl = app_entity.clone();
                                let e_ctx = app_entity.clone();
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
                                    move |sub, _, cx| {
                                        let s1 = e_exec.clone();
                                        let s2 = e_exec.clone();
                                        let s3 = e_exec.clone();
                                        let s4 = e_exec.clone();
                                        let s5 = e_exec.clone();
                                        let s6 = e_exec.clone();
                                        let s7 = e_exec.clone();
                                        let s8 = e_exec.clone();
                                        let s9 = e_exec.clone();
                                        let s10 = e_exec.clone();
                                        let l = crate::app::current_locale(cx);
                                        sub.item(
                                            PopupMenuItem::new(ferrumdb_core::t(l, "editor.ctx.exec_stmt"))
                                                .icon(IconName::Play)
                                                .on_click(move |_, window, cx| {
                                                    s1.update(cx, |app, cx| app.run_sql(window, cx));
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new(ferrumdb_core::t(l, "editor.ctx.exec_script"))
                                                .icon(IconName::ChevronsRight)
                                                .on_click(move |_, window, cx| {
                                                    s2.update(cx, |app, cx| app.run_sql_script(window, cx));
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new(ferrumdb_core::t(l, "editor.ctx.exec_new_tab"))
                                                .icon(IconName::ExternalLink)
                                                .on_click(move |_, window, cx| {
                                                    s4.update(cx, |app, cx| app.run_sql_in_new_tab(window, cx));
                                                }),
                                        )
                                        .item({
                                            let s_sep = e_exec.clone();
                                            PopupMenuItem::new(ferrumdb_core::t(l, "editor.ctx.exec_separate_tabs"))
                                                .on_click(move |_, window, cx| {
                                                    s_sep.update(cx, |app, cx| {
                                                        app.run_sql_script_separate_tabs(window, cx);
                                                    });
                                                })
                                        })
                                        .item(
                                            PopupMenuItem::new(ferrumdb_core::t(l, "editor.ctx.exec_from_cursor"))
                                                .icon(IconName::FastForward)
                                                .on_click(move |_, window, cx| {
                                                    s5.update(cx, |app, cx| app.run_sql_from_cursor(window, cx));
                                                }),
                                        )
                                        .item({
                                            let s_cnt = e_exec.clone();
                                            PopupMenuItem::new(ferrumdb_core::t(l, "editor.ctx.count_rows"))
                                                .icon(IconName::Hash)
                                                .on_click(move |_, window, cx| {
                                                    s_cnt.update(cx, |app, cx| {
                                                        app.count_active_sql_rows(window, cx);
                                                    });
                                                })
                                        })
                                        .separator()
                                        .item(
                                            PopupMenuItem::new(ferrumdb_core::t(l, "editor.ctx.next_stmt"))
                                                .on_click(move |_, window, cx| {
                                                    s6.update(cx, |app, cx| app.jump_to_next_statement(window, cx));
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new(ferrumdb_core::t(l, "editor.ctx.prev_stmt"))
                                                .on_click(move |_, window, cx| {
                                                    s7.update(cx, |app, cx| app.jump_to_prev_statement(window, cx));
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new(if stop_on_error {
                                                ferrumdb_core::t(l, "editor.ctx.stop_on_error_on")
                                            } else {
                                                ferrumdb_core::t(l, "editor.ctx.stop_on_error")
                                            })
                                            .on_click(move |_, _, cx| {
                                                s8.update(cx, |app, cx| app.toggle_stop_on_error(cx));
                                            }),
                                        )
                                        .separator()
                                        .item(
                                            PopupMenuItem::new(ferrumdb_core::t(l, "editor.ctx.explain"))
                                                .icon(IconName::Zap)
                                                .on_click(move |_, _, cx| {
                                                    s3.update(cx, |app, cx| app.explain_active_sql(cx));
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new(ferrumdb_core::t(l, "editor.ctx.validate_sql"))
                                                .icon(IconName::Check)
                                                .on_click(move |_, _, cx| {
                                                    s9.update(cx, |app, cx| app.validate_active_sql_diagnostics(cx));
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new(ferrumdb_core::t(l, "editor.ctx.goto_def"))
                                                .icon(IconName::Table)
                                                .on_click(move |_, _, cx| {
                                                    s10.update(cx, |app, cx| app.go_to_sql_object_definition(cx));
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
                                    move |sub, _, cx| {
                                        let m1 = e_fmt.clone();
                                        let m2 = e_fmt.clone();
                                        let m3 = e_fmt.clone();
                                        sub.item(
                                            PopupMenuItem::new(ferrumdb_core::t(
                                                crate::app::current_locale(cx),
                                                "menu.edit.format_sql",
                                            ))
                                                .icon(IconName::Sparkles)
                                                .on_click(move |_, window, cx| {
                                                    m1.update(cx, |app, cx| {
                                                        app.format_active_sql(window, cx);
                                                    });
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new(ferrumdb_core::t(
                                                crate::app::current_locale(cx),
                                                "editor.ctx.toggle_comment",
                                            ))
                                                .on_click(move |_, window, cx| {
                                                    m2.update(cx, |app, cx| {
                                                        app.toggle_comment_active_sql(window, cx);
                                                    });
                                                }),
                                        )
                                        .item({
                                            let m_blk = e_fmt.clone();
                                            PopupMenuItem::new(ferrumdb_core::t(
                                                crate::app::current_locale(cx),
                                                "editor.ctx.toggle_block_comment",
                                            ))
                                                .on_click(move |_, window, cx| {
                                                    m_blk.update(cx, |app, cx| {
                                                        app.toggle_block_comment_active_sql(
                                                            window, cx,
                                                        );
                                                    });
                                                })
                                        })
                                        .item(
                                            PopupMenuItem::new(ferrumdb_core::t(
                                                crate::app::current_locale(cx),
                                                "editor.ctx.toggle_case",
                                            ))
                                                .on_click(move |_, window, cx| {
                                                    m3.update(cx, |app, cx| {
                                                        app.toggle_case_active_sql(window, cx);
                                                    });
                                                }),
                                        )
                                        .separator()
                                        .item({
                                            let m_list = e_fmt.clone();
                                            PopupMenuItem::new(ferrumdb_core::t(
                                                crate::app::current_locale(cx),
                                                "editor.ctx.delimited_list",
                                            ))
                                                .on_click(move |_, window, cx| {
                                                    m_list.update(cx, |app, cx| {
                                                        app.morph_sql_delimited_list(window, cx);
                                                    });
                                                })
                                        })
                                        .item({
                                            let m_trim = e_fmt.clone();
                                            PopupMenuItem::new(ferrumdb_core::t(
                                                crate::app::current_locale(cx),
                                                "editor.ctx.trim_ws",
                                            ))
                                                .on_click(move |_, window, cx| {
                                                    m_trim.update(cx, |app, cx| {
                                                        app.trim_sql_whitespace(window, cx);
                                                    });
                                                })
                                        })
                                        .item({
                                            let m_wrap = e_fmt.clone();
                                            PopupMenuItem::new("Alternar quebra de linha")
                                                .on_click(move |_, _, cx| {
                                                    m_wrap.update(cx, |app, cx| {
                                                        app.toggle_editor_word_wrap(cx);
                                                    });
                                                })
                                        })
                                        .item({
                                            let m_web = e_fmt.clone();
                                            PopupMenuItem::new("Pesquisar na web")
                                                .icon(IconName::Search)
                                                .on_click(move |_, _, cx| {
                                                    m_web.update(cx, |app, cx| {
                                                        app.search_sql_on_web(cx);
                                                    });
                                                })
                                        })
                                    },
                                )
                                .submenu_with_icon(
                                    Some(Icon::new(IconName::Code)),
                                    "Templates SQL",
                                    window,
                                    cx,
                                    move |sub, _, _| {
                                        let templates: [(&'static str, &'static str); 8] = [
                                            (
                                                "SELECT ... WHERE ... LIMIT",
                                                "SELECT *\nFROM tabela\nWHERE 1 = 1\nLIMIT 100;",
                                            ),
                                            (
                                                "INSERT INTO ... VALUES",
                                                "INSERT INTO tabela (col1, col2)\nVALUES ('valor1', 'valor2');",
                                            ),
                                            (
                                                "UPDATE ... SET ... WHERE",
                                                "UPDATE tabela\nSET col1 = 'valor'\nWHERE id = 1;",
                                            ),
                                            (
                                                "DELETE FROM ... WHERE",
                                                "DELETE FROM tabela\nWHERE id = 1;",
                                            ),
                                            (
                                                "CREATE TABLE ...",
                                                "CREATE TABLE nova_tabela (\n    id INTEGER PRIMARY KEY,\n    nome TEXT NOT NULL,\n    criado_em TIMESTAMP DEFAULT CURRENT_TIMESTAMP\n);",
                                            ),
                                            (
                                                "INNER JOIN",
                                                "SELECT a.*, b.*\nFROM tabela_a a\nINNER JOIN tabela_b b ON b.a_id = a.id\nLIMIT 100;",
                                            ),
                                            (
                                                "GROUP BY + HAVING",
                                                "SELECT coluna, COUNT(*) AS total\nFROM tabela\nGROUP BY coluna\nHAVING COUNT(*) > 1\nORDER BY total DESC;",
                                            ),
                                            (
                                                "CTE (WITH ... AS)",
                                                "WITH base AS (\n    SELECT *\n    FROM tabela\n)\nSELECT *\nFROM base\nLIMIT 100;",
                                            ),
                                        ];
                                        let mut m = sub;
                                        for (label, sql) in templates {
                                            let e = e_tmpl.clone();
                                            m = m.item(PopupMenuItem::new(label).on_click(
                                                move |_, window, cx| {
                                                    e.update(cx, |app, cx| {
                                                        app.insert_sql_template_into_active_tab(
                                                            sql, window, cx,
                                                        );
                                                    });
                                                },
                                            ));
                                        }
                                        m
                                    },
                                )
                                .submenu_with_icon(
                                    Some(Icon::new(IconName::Database)),
                                    ferrumdb_core::t(
                                        crate::app::current_locale(cx),
                                        "editor.ctx.context_menu",
                                    ),
                                    window,
                                    cx,
                                    move |sub, _, cx| {
                                        let l = crate::app::current_locale(cx);
                                        let (conns, active_conn_id, schemas, active_schema) = {
                                            let app = e_ctx.read(cx);
                                            (
                                                app.connections
                                                    .iter()
                                                    .map(|c| (c.id, c.name.clone()))
                                                    .collect::<Vec<_>>(),
                                                app.active_connection_id,
                                                app.schemas
                                                    .iter()
                                                    .map(|s| s.name.clone())
                                                    .collect::<Vec<_>>(),
                                                app.active_schema.clone(),
                                            )
                                        };
                                        let mut m = sub;
                                        for (cid, cname) in conns {
                                            let e = e_ctx.clone();
                                            m = m.item(
                                                PopupMenuItem::new(ferrumdb_core::tf(
                                                    l,
                                                    "editor.ctx.conn_item",
                                                    &[("name", cname.as_str())],
                                                ))
                                                    .checked(cid == active_conn_id)
                                                    .on_click(move |_, window, cx| {
                                                        e.update(cx, |app, cx| {
                                                            app.switch_connection(cid, window, cx);
                                                            app.bind_active_script_to_current_connection(cx);
                                                        });
                                                    }),
                                            );
                                        }
                                        if !schemas.is_empty() {
                                            m = m.separator();
                                            for sname in schemas {
                                                let e = e_ctx.clone();
                                                let is_cur = active_schema.as_deref() == Some(sname.as_str());
                                                let s_clone = sname.clone();
                                                m = m.item(
                                                    PopupMenuItem::new(ferrumdb_core::tf(
                                                        l,
                                                        "editor.ctx.schema_item",
                                                        &[("name", sname.as_str())],
                                                    ))
                                                        .checked(is_cur)
                                                        .on_click(move |_, _, cx| {
                                                            let target = s_clone.clone();
                                                            e.update(cx, |app, cx| {
                                                                app.select_schema(target, cx);
                                                            });
                                                        }),
                                                );
                                            }
                                        }
                                        m
                                    },
                                )
                                .submenu_with_icon(
                                    Some(Icon::new(IconName::LayoutDashboard)),
                                    ferrumdb_core::t(
                                        crate::app::current_locale(cx),
                                        "grid.panels",
                                    ),
                                    window,
                                    cx,
                                    move |sub, _, cx| {
                                        let l = crate::app::current_locale(cx);
                                        let p1 = e_pan.clone();
                                        let p2 = e_pan.clone();
                                        let p3 = e_pan.clone();
                                        let p4 = e_pan.clone();
                                        let p5 = e_pan.clone();
                                        let p6 = e_pan.clone();
                                        sub.item(
                                            PopupMenuItem::new(ferrumdb_core::t(l, "editor.ctx.find_replace"))
                                                .icon(IconName::Search)
                                                .on_click(move |_, window, cx| {
                                                    p1.update(cx, |app, cx| {
                                                        app.open_sql_find(false, window, cx);
                                                    });
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new(ferrumdb_core::t(l, "editor.ctx.sql_history"))
                                                .icon(IconName::Clock)
                                                .on_click(move |_, window, cx| {
                                                    p2.update(cx, |app, cx| app.toggle_history_panel(window, cx));
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new(ferrumdb_core::t(l, "menu.window.snippets"))
                                                .icon(IconName::Bookmark)
                                                .on_click(move |_, _, cx| {
                                                    p3.update(cx, |app, cx| app.toggle_snippets_panel(cx));
                                                }),
                                        )
                                        .separator()
                                        .item(
                                            PopupMenuItem::new(ferrumdb_core::t(l, "editor.ctx.toggle_results"))
                                                .on_click(move |_, _, cx| {
                                                    p4.update(cx, |app, cx| {
                                                        app.sql_results_visible = !app.sql_results_visible;
                                                        cx.notify();
                                                    });
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new(ferrumdb_core::t(l, "editor.ctx.toggle_outline"))
                                                .on_click(move |_, window, cx| {
                                                    p5.update(cx, |app, cx| {
                                                        app.toggle_editor_side_panel(
                                                            EditorSidePanel::Outline,
                                                            window,
                                                            cx,
                                                        );
                                                    });
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new(ferrumdb_core::t(l, "editor.ctx.toggle_vars"))
                                                .on_click(move |_, window, cx| {
                                                    p6.update(cx, |app, cx| {
                                                        app.toggle_editor_side_panel(
                                                            EditorSidePanel::Variables,
                                                            window,
                                                            cx,
                                                        );
                                                    });
                                                }),
                                        )
                                    },
                                )
                                .separator()
                                .item(
                                    PopupMenuItem::new(ferrumdb_core::t(
                                        crate::app::current_locale(cx),
                                        "editor.ctx.copy_as_src",
                                    ))
                                        .icon(IconName::Code)
                                        .on_click(move |_, _, cx| {
                                            let l = crate::app::current_locale(cx);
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
                                                    ferrumdb_core::t(l, "editor.ctx.copied_as_src"),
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
                )
                .when(side_panel != EditorSidePanel::None, |el| {
                    let editor_text = active_editor.read(cx).value().to_string();
                    let outline_items: Vec<(usize, u32, String)> =
                        if side_panel == EditorSidePanel::Outline {
                            sql_statement_spans(&editor_text)
                                .into_iter()
                                .map(|(start, _, sql)| {
                                    let (line, _) = byte_offset_to_line_col(&editor_text, start);
                                    let preview = sql
                                        .lines()
                                        .next()
                                        .unwrap_or("")
                                        .trim()
                                        .chars()
                                        .take(42)
                                        .collect::<String>();
                                    (start, line + 1, preview)
                                })
                                .collect()
                        } else {
                            Vec::new()
                        };
                    el.child(
                        div()
                            .w(px(260.))
                            .h_full()
                            .border_l_1()
                            .border_color(border_color)
                            .bg(sidebar_bg)
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px_2p5()
                                    .py_1p5()
                                    .border_b_1()
                                    .border_color(border_color)
                                    .child(div().text_xs().font_semibold().child(
                                        if side_panel == EditorSidePanel::Outline {
                                            ferrumdb_core::t(locale, "editor.outline_title")
                                        } else {
                                            ferrumdb_core::t(locale, "editor.vars_title")
                                        },
                                    ))
                                    .child(
                                        Button::new("close-editor-side")
                                            .ghost()
                                            .xsmall()
                                            .label("×")
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.toggle_editor_side_panel(side_panel, window, cx);
                                            })),
                                    ),
                            )
                            .when(side_panel == EditorSidePanel::Outline, |p| {
                                p.child(
                                    div()
                                        .id("sql-outline-scroll")
                                        .flex_1()
                                        .overflow_y_scroll()
                                        .p_1p5()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .when(outline_items.is_empty(), |l| {
                                            l.child(
                                                div()
                                                    .p_2()
                                                    .text_xs()
                                                    .text_color(muted)
                                                    .child(ferrumdb_core::t(locale, "editor.outline_empty")),
                                            )
                                        })
                                        .children(outline_items.into_iter().enumerate().map(
                                            |(idx, (offset, line_num, preview))| {
                                                div()
                                                    .id(("outline-stmt", idx))
                                                    .px_2()
                                                    .py_1()
                                                    .rounded_sm()
                                                    .cursor_pointer()
                                                    .hover(|s| s.bg(rgba(0x2563eb18)))
                                                    .flex()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .on_click(cx.listener(
                                                        move |this, _, window, cx| {
                                                            this.jump_editor_to_offset(
                                                                offset, window, cx,
                                                            );
                                                        },
                                                    ))
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(rgb(0x2563eb))
                                                            .font_semibold()
                                                            .child(format!("L{line_num}")),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .truncate()
                                                            .child(preview),
                                                    )
                                            },
                                        )),
                                )
                            })
                            .when(side_panel == EditorSidePanel::Variables, |p| {
                                p.child(
                                    div()
                                        .id("sql-vars-scroll")
                                        .flex_1()
                                        .overflow_y_scroll()
                                        .p_2()
                                        .flex()
                                        .flex_col()
                                        .gap_2()
                                        .when(editor_var_inputs.is_empty(), |l| {
                                            l.child(
                                                div().text_xs().text_color(muted).child(
                                                    ferrumdb_core::t(locale, "editor.vars_empty"),
                                                ),
                                            )
                                        })
                                        .children(editor_var_inputs.iter().map(|(name, inp)| {
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_semibold()
                                                        .child(format!(":{name}")),
                                                )
                                                .child(Input::new(inp).xsmall())
                                        })),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_1()
                                        .p_2()
                                        .border_t_1()
                                        .border_color(border_color)
                                        .child(
                                            Button::new("vars-refresh")
                                                .outline()
                                                .xsmall()
                                                .label(ferrumdb_core::t(locale, "editor.vars_detect"))
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.refresh_editor_var_inputs(window, cx);
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            Button::new("vars-clear")
                                                .outline()
                                                .xsmall()
                                                .label(ferrumdb_core::t(locale, "history.clear"))
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.clear_editor_variables(window, cx);
                                                })),
                                        )
                                        .child(
                                            Button::new("vars-apply")
                                                .primary()
                                                .xsmall()
                                                .label(ferrumdb_core::t(locale, "common.apply"))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.apply_editor_variables(cx);
                                                })),
                                        ),
                                )
                            }),
                    )
                }),
        )
        .when(tb_sql_out || tb_sql_log || tb_sql_vars || tb_sql_struct, |el| {
            el.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_2()
                    .py_0p5()
                    .border_t_1()
                    .border_color(border_color)
                    .bg(sidebar_bg)
                    .when(tb_sql_out, |bar| {
                        bar.child(
                            Button::new("sql-btm-output")
                                .ghost()
                                .xsmall()
                                .icon(IconName::Terminal)
                                .label(ferrumdb_core::t(locale, "editor.btm.output"))
                                .tooltip(ferrumdb_core::t(locale, "editor.btm.output_tip"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.sql_results_visible = true;
                                    this.set_bottom_view(crate::app::BottomViewMode::Output, cx);
                                })),
                        )
                    })
                    .when(tb_sql_log, |bar| {
                        bar.child(
                            Button::new("sql-btm-log")
                                .ghost()
                                .xsmall()
                                .icon(IconName::Clock)
                                .label(ferrumdb_core::t(locale, "editor.btm.log"))
                                .tooltip(ferrumdb_core::t(locale, "editor.btm.log_tip"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_history_panel(window, cx);
                                })),
                        )
                    })
                    .when(tb_sql_vars, |bar| {
                        bar.child(
                            Button::new("sql-btm-vars")
                                .ghost()
                                .xsmall()
                                .icon(IconName::SlidersHorizontal)
                                .label(ferrumdb_core::t(locale, "editor.btm.vars"))
                                .tooltip(ferrumdb_core::t(locale, "editor.btm.vars_tip"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_editor_side_panel(
                                        EditorSidePanel::Variables,
                                        window,
                                        cx,
                                    );
                                })),
                        )
                    })
                    .when(tb_sql_struct, |bar| {
                        bar.child(
                            Button::new("sql-btm-outline")
                                .ghost()
                                .xsmall()
                                .icon(IconName::List)
                                .label(ferrumdb_core::t(locale, "editor.btm.structure"))
                                .tooltip(ferrumdb_core::t(locale, "editor.btm.structure_tip"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_editor_side_panel(
                                        EditorSidePanel::Outline,
                                        window,
                                        cx,
                                    );
                                })),
                        )
                    }),
            )
        })
}
