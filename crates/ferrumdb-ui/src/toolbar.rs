use crate::app::{BottomViewMode, FerrumDbApp, SqlOpenMode};
use gpui_kit::assets::IconName;
use gpui_kit::base::Disableable as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _, DropdownButton};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::*;

/// Adds the 4 DBeaver-style SQL editor open items to a popup menu.
pub fn add_sql_open_menu_items(
    menu: PopupMenu,
    app: Entity<FerrumDbApp>,
    locale: ferrumdb_core::UiLocale,
) -> PopupMenu {
    let e1 = app.clone();
    let e2 = app.clone();
    let e3 = app.clone();
    let e4 = app;
    menu.item(
        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.sql.open_script"))
            .icon(IconName::FileText)
            .on_click(move |_, window, cx| {
                e1.update(cx, |app, cx| app.open_sql_script(window, cx));
            }),
    )
    .item(
        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.sql.recent_script"))
            .icon(IconName::Clock)
            .on_click(move |_, window, cx| {
                e2.update(cx, |app, cx| app.open_recent_sql_script(window, cx));
            }),
    )
    .item(
        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.sql.new_script"))
            .icon(IconName::Plus)
            .on_click(move |_, window, cx| {
                e3.update(cx, |app, cx| app.new_sql_script(window, cx));
            }),
    )
    .item(
        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.sql.open_console"))
            .icon(IconName::Terminal)
            .on_click(move |_, window, cx| {
                e4.update(cx, |app, cx| app.open_sql_console(window, cx));
            }),
    )
}

/// Renders the DBeaver-style top desktop menu bar (`Arquivo`, `SQL Editor`, `Banco de Dados`, `Janela`).
pub fn render_menubar(cx: &mut Context<FerrumDbApp>) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let border_color = theme.border;
    let bg_bar = theme.sidebar;
    let app = cx.entity().clone();
    let locale = crate::app::current_locale(cx);

    let app_file = app.clone();
    let app_edit = app.clone();
    let app_nav = app.clone();
    let app_search = app.clone();
    let app_sql = app.clone();
    let app_db = app.clone();
    let app_help = app.clone();
    let app_win = app;

    div()
        .flex()
        .items_center()
        .gap_1()
        .px_2()
        .py_0p5()
        .border_b_1()
        .border_color(border_color)
        .bg(bg_bar)
        .child(
            Button::new("menu-arquivo-btn")
                .ghost()
                .small()
                .label(ferrumdb_core::t(locale, "menu.file"))
                .dropdown_menu(move |menu, window, cx| {
                    let a_proj = app_file.clone();
                    let a_conn = app_file.clone();
                    let a_new_sql = app_file.clone();
                    let a_open_sql = app_file.clone();
                    let a_reopen = app_file.clone();
                    let a_close = app_file.clone();
                    let a_close_all = app_file.clone();
                    let a_save = app_file.clone();
                    let a_refresh = app_file.clone();
                    let a_import = app_file.clone();
                    let a_transfer = app_file.clone();
                    let a_bkp = app_file.clone();
                    menu.item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.file.new_project"))
                            .icon(IconName::Folder)
                            .on_click(move |_, window, cx| {
                                a_proj.update(cx, |app, cx| app.open_project_modal(window, cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.file.new_conn"))
                            .icon(IconName::Database)
                            .on_click(move |_, _, cx| {
                                a_conn.update(cx, |app, cx| app.open_connection_form(cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.file.new_sql"))
                            .icon(IconName::FileText)
                            .on_click(move |_, window, cx| {
                                a_new_sql.update(cx, |app, cx| app.new_sql_script(window, cx));
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.file.open_sql"))
                            .icon(IconName::FolderOpen)
                            .on_click(move |_, window, cx| {
                                a_open_sql.update(cx, |app, cx| app.open_sql_script(window, cx));
                            }),
                    )
                    .submenu(ferrumdb_core::t(locale, "menu.file.recent_editors"), window, cx, move |sub, _, _| {
                        let r1 = a_reopen.clone();
                        sub.item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "tabs.reopen_closed"))
                                .icon(IconName::Undo2)
                                .on_click(move |_, window, cx| {
                                    r1.update(cx, |app, cx| {
                                        app.reopen_last_closed_tab(window, cx)
                                    });
                                }),
                        )
                    })
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.file.close"))
                            .icon(IconName::X)
                            .on_click(move |_, window, cx| {
                                a_close.update(cx, |app, cx| {
                                    app.close_tab(app.active_tab, window, cx)
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.file.close_all"))
                            .on_click(move |_, _, cx| {
                                a_close_all.update(cx, |app, cx| app.close_all_tabs(cx));
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.file.save"))
                            .icon(IconName::Save)
                            .on_click(move |_, window, cx| {
                                a_save.update(cx, |app, cx| app.save_sql_file(window, cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.file.refresh"))
                            .icon(IconName::RefreshCw)
                            .on_click(move |_, _, cx| {
                                a_refresh.update(cx, |app, cx| app.refresh_grid_data(cx));
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.file.import_csv"))
                            .icon(IconName::FileSpreadsheet)
                            .on_click(move |_, window, cx| {
                                a_import.update(cx, |app, cx| app.import_csv_file(window, cx));
                            }),
                    )
                    .submenu(ferrumdb_core::t(locale, "menu.file.export"), window, cx, move |sub, _, _| {
                        let ex1 = a_transfer.clone();
                        let ex2 = a_bkp.clone();
                        sub.item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "quick_search.cmd.transfer"))
                                .icon(IconName::Database)
                                .on_click(move |_, window, cx| {
                                    ex1.update(cx, |app, cx| app.open_transfer_modal(window, cx));
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "menu.file.backup_ws"))
                                .icon(IconName::Save)
                                .on_click(move |_, _, cx| {
                                    ex2.update(cx, |app, cx| {
                                        app.export_workspace_backup_json(cx)
                                    });
                                }),
                        )
                    })
                    .separator()
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.file.quit")).on_click(move |_, _, cx| {
                            cx.quit();
                        }),
                    )
                }),
        )
        .child(
            Button::new("menu-editar-btn")
                .ghost()
                .small()
                .label(ferrumdb_core::t(locale, "menu.edit"))
                .dropdown_menu(move |menu, window, cx| {
                    let e_find = app_edit.clone();
                    let e_comment = app_edit.clone();
                    let e_case = app_edit.clone();
                    let e_fmt = app_edit.clone();
                    let e_snip = app_edit.clone();
                    let e_csv = app_edit.clone();
                    let e_json = app_edit.clone();
                    let e_data = app_edit.clone();
                    let e_prefs = app_edit.clone();
                    menu.item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.edit.find_replace"))
                            .icon(IconName::Search)
                            .on_click(move |_, window, cx| {
                                e_find.update(cx, |app, cx| app.open_sql_find(false, window, cx));
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.edit.toggle_comment"))
                            .on_click(move |_, window, cx| {
                                e_comment.update(cx, |app, cx| {
                                    app.toggle_comment_active_sql(window, cx)
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.edit.toggle_case"))
                            .on_click(move |_, window, cx| {
                                e_case.update(cx, |app, cx| {
                                    app.toggle_case_active_sql(window, cx)
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.edit.format_sql"))
                            .icon(IconName::Sparkles)
                            .on_click(move |_, window, cx| {
                                e_fmt.update(cx, |app, cx| app.format_active_sql(window, cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.edit.save_snippet"))
                            .icon(IconName::Bookmark)
                            .on_click(move |_, _, cx| {
                                e_snip.update(cx, |app, cx| app.save_active_sql_as_snippet(cx));
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.edit.copy_csv"))
                            .icon(IconName::FileSpreadsheet)
                            .on_click(move |_, _, cx| {
                                e_csv.update(cx, |app, cx| app.export_current_csv(cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.edit.copy_json"))
                            .icon(IconName::Braces)
                            .on_click(move |_, _, cx| {
                                e_json.update(cx, |app, cx| app.export_current_json(cx));
                            }),
                    )
                    .submenu(ferrumdb_core::t(locale, "menu.edit.data_editor"), window, cx, move |sub, _, _| {
                        let d_edit = e_data.clone();
                        let d_add = e_data.clone();
                        let d_dup = e_data.clone();
                        let d_del = e_data.clone();
                        let d_apply = e_data.clone();
                        let d_reject = e_data.clone();
                        let d_sql = e_data.clone();
                        sub.item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "menu.edit.cell"))
                                .icon(IconName::Pencil)
                                .on_click(move |_, window, cx| {
                                    d_edit.update(cx, |app, cx| {
                                        app.start_inline_cell_edit(window, cx)
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "menu.edit.add_row"))
                                .icon(IconName::Plus)
                                .on_click(move |_, window, cx| {
                                    d_add.update(cx, |app, cx| app.add_grid_row(window, cx));
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "menu.edit.dup_row"))
                                .icon(IconName::Copy)
                                .on_click(move |_, window, cx| {
                                    d_dup.update(cx, |app, cx| {
                                        app.duplicate_selected_grid_row(window, cx)
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "menu.edit.del_row"))
                                .icon(IconName::Trash)
                                .on_click(move |_, _, cx| {
                                    d_del.update(cx, |app, cx| app.delete_selected_grid_row(cx));
                                }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "menu.edit.apply_changes"))
                                .icon(IconName::Check)
                                .on_click(move |_, window, cx| {
                                    d_apply.update(cx, |app, cx| {
                                        app.commit_grid_changes(window, cx)
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "menu.edit.reject_changes"))
                                .icon(IconName::X)
                                .on_click(move |_, _, cx| {
                                    d_reject.update(cx, |app, cx| app.discard_grid_changes(cx));
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "menu.edit.gen_changes_sql"))
                                .icon(IconName::Code)
                                .on_click(move |_, window, cx| {
                                    d_sql.update(cx, |app, cx| {
                                        app.preview_pending_grid_sql(window, cx)
                                    });
                                }),
                        )
                    })
                    .separator()
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.edit.preferences"))
                            .icon(IconName::Settings)
                            .on_click(move |_, window, cx| {
                                e_prefs.update(cx, |app, cx| app.open_preferences_modal(window, cx));
                            }),
                    )
                }),
        )
        .child(
            Button::new("menu-navegar-btn")
                .ghost()
                .small()
                .label(ferrumdb_core::t(locale, "menu.navigate"))
                .dropdown_menu(move |menu, window, cx| {
                    let n1 = app_nav.clone();
                    let n2 = app_nav.clone();
                    let n3 = app_nav.clone();
                    let n_data = app_nav.clone();
                    menu.item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.nav.go_object"))
                            .icon(IconName::Search)
                            .on_click(move |_, window, cx| {
                                n1.update(cx, |app, cx| app.open_quick_search(window, cx));
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.nav.tab_conns"))
                            .icon(IconName::Database)
                            .on_click(move |_, _, cx| {
                                n2.update(cx, |app, cx| {
                                    app.sidebar_tab = crate::app::SidebarTab::Connections;
                                    cx.notify();
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.nav.tab_projects"))
                            .icon(IconName::Folder)
                            .on_click(move |_, _, cx| {
                                n3.update(cx, |app, cx| {
                                    app.sidebar_tab = crate::app::SidebarTab::Projects;
                                    cx.notify();
                                });
                            }),
                    )
                    .separator()
                    .submenu(ferrumdb_core::t(locale, "results.tab.data"), window, cx, move |sub, _, _| {
                        let g_first = n_data.clone();
                        let g_prev = n_data.clone();
                        let g_next = n_data.clone();
                        let g_last = n_data.clone();
                        let g_page = n_data.clone();
                        let g_all = n_data.clone();
                        sub.item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "menu.nav.first_row"))
                                .icon(IconName::ChevronsLeft)
                                .on_click(move |_, _, cx| {
                                    g_first.update(cx, |app, cx| app.grid_row_first(cx));
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "menu.nav.prev_row"))
                                .icon(IconName::ChevronLeft)
                                .on_click(move |_, _, cx| {
                                    g_prev.update(cx, |app, cx| app.grid_row_step(-1, cx));
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "menu.nav.next_row"))
                                .icon(IconName::ChevronRight)
                                .on_click(move |_, _, cx| {
                                    g_next.update(cx, |app, cx| app.grid_row_step(1, cx));
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "menu.nav.last_row"))
                                .icon(IconName::ChevronsRight)
                                .on_click(move |_, _, cx| {
                                    g_last.update(cx, |app, cx| app.grid_row_last(cx));
                                }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "menu.nav.next_page"))
                                .icon(IconName::ArrowDown)
                                .on_click(move |_, _, cx| {
                                    g_page.update(cx, |app, cx| app.grid_next_page(cx));
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "menu.nav.fetch_all"))
                                .icon(IconName::Maximize2)
                                .on_click(move |_, window, cx| {
                                    g_all.update(cx, |app, cx| app.grid_fetch_all(window, cx));
                                }),
                        )
                    })
                }),
        )
        .child(
            Button::new("menu-pesquisar-btn")
                .ghost()
                .small()
                .label(ferrumdb_core::t(locale, "menu.search"))
                .dropdown_menu(move |menu, _, _| {
                    let q1 = app_search.clone();
                    let q2 = app_search.clone();
                    let q3 = app_search.clone();
                    menu.item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.search.metadata"))
                            .icon(IconName::Database)
                            .on_click(move |_, window, cx| {
                                q1.update(cx, |app, cx| app.open_quick_search(window, cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.search.text"))
                            .icon(IconName::Code)
                            .on_click(move |_, window, cx| {
                                q2.update(cx, |app, cx| {
                                    app.open_quick_search(window, cx);
                                    app.status_message = "Digite o texto para buscar nas tabelas do banco.".to_string();
                                });
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new("3 Busca Global de Dados...")
                            .icon(IconName::Search)
                            .on_click(move |_, window, cx| {
                                q3.update(cx, |app, cx| {
                                    app.open_quick_search(window, cx);
                                    app.status_message = "Busca Global: digite o valor e pressione Enter para procurar em todas as tabelas.".to_string();
                                });
                            }),
                    )
                }),
        )
        .child(
            Button::new("menu-sql-editor-btn")
                .ghost()
                .small()
                .label(ferrumdb_core::t(locale, "menu.sql_editor"))
                .dropdown_menu(move |menu, window, cx| {
                    let s1 = app_sql.clone();
                    let s2 = app_sql.clone();
                    let s3 = app_sql.clone();
                    let s4 = app_sql.clone();
                    let s5 = app_sql.clone();
                    let s6 = app_sql.clone();
                    let s_new_tab = app_sql.clone();
                    let s_from_cur = app_sql.clone();
                    let s_sep_tabs = app_sql.clone();
                    let s_cancel = app_sql.clone();
                    let s_panels = app_sql.clone();
                    let s_layout = app_sql.clone();
                    let s_ctx = app_sql.clone();
                    let sql_locale = crate::app::current_locale(cx);
                    add_sql_open_menu_items(menu, app_sql.clone(), sql_locale)
                        .separator()
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(sql_locale, "menu.sql.exec_stmt"))
                                .icon(IconName::Play)
                                .on_click(move |_, window, cx| {
                                    s1.update(cx, |app, cx| app.run_sql(window, cx));
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(sql_locale, "menu.sql.exec_new_tab"))
                                .icon(IconName::Plus)
                                .on_click(move |_, window, cx| {
                                    s_new_tab.update(cx, |app, cx| {
                                        app.run_sql_in_new_tab(window, cx);
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(sql_locale, "menu.sql.exec_script"))
                                .icon(IconName::ChevronsRight)
                                .on_click(move |_, window, cx| {
                                    s2.update(cx, |app, cx| app.run_sql_script(window, cx));
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(sql_locale, "menu.sql.exec_from_cursor"))
                                .on_click(move |_, window, cx| {
                                    s_from_cur.update(cx, |app, cx| {
                                        app.run_sql_from_cursor(window, cx);
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(sql_locale, "menu.sql.exec_separate_tabs"))
                                .on_click(move |_, window, cx| {
                                    s_sep_tabs.update(cx, |app, cx| {
                                        app.run_sql_script_separate_tabs(window, cx);
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(sql_locale, "menu.sql.cancel"))
                                .icon(IconName::X)
                                .on_click(move |_, _, cx| {
                                    s_cancel.update(cx, |app, cx| app.cancel_running_query(cx));
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(sql_locale, "menu.sql.explain"))
                                .icon(IconName::Search)
                                .on_click(move |_, _, cx| {
                                    s4.update(cx, |app, cx| app.explain_active_sql(cx));
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(sql_locale, "menu.sql.format"))
                                .icon(IconName::Sparkles)
                                .on_click(move |_, window, cx| {
                                    s3.update(cx, |app, cx| app.format_active_sql(window, cx));
                                }),
                        )
                        .separator()
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(sql_locale, "menu.sql.save_file"))
                                .icon(IconName::Save)
                                .on_click(move |_, window, cx| {
                                    s6.update(cx, |app, cx| app.save_sql_file(window, cx));
                                }),
                        )
                        .submenu(ferrumdb_core::t(sql_locale, "menu.sql.extra_panels"), window, cx, move |sub, _, cx| {
                            let sub_locale = crate::app::current_locale(cx);
                            let p1 = s_panels.clone();
                            let p2 = s_panels.clone();
                            let p3 = s_panels.clone();
                            let p4 = s_panels.clone();
                            sub.item(
                                PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.sql.show_output"))
                                    .icon(IconName::Terminal)
                                    .on_click(move |_, _, cx| {
                                        p1.update(cx, |app, cx| {
                                            app.sql_results_visible = true;
                                            app.set_bottom_view(BottomViewMode::Output, cx);
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.sql.show_exec_log"))
                                    .icon(IconName::Clock)
                                    .on_click(move |_, window, cx| {
                                        p2.update(cx, |app, cx| app.toggle_history_panel(window, cx));
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.sql.show_vars"))
                                    .icon(IconName::SlidersHorizontal)
                                    .on_click(move |_, window, cx| {
                                        p3.update(cx, |app, cx| {
                                            app.toggle_editor_side_panel(
                                                crate::app::EditorSidePanel::Variables,
                                                window,
                                                cx,
                                            );
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.sql.show_outline"))
                                    .icon(IconName::List)
                                    .on_click(move |_, window, cx| {
                                        p4.update(cx, |app, cx| {
                                            app.toggle_editor_side_panel(
                                                crate::app::EditorSidePanel::Outline,
                                                window,
                                                cx,
                                            );
                                        });
                                    }),
                            )
                        })
                        .submenu(ferrumdb_core::t(sql_locale, "menu.sql.layout"), window, cx, move |sub, _, cx| {
                            let sub_locale = crate::app::current_locale(cx);
                            let l1 = s_layout.clone();
                            sub.item(
                                PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.sql.toggle_results"))
                                    .icon(IconName::LayoutDashboard)
                                    .on_click(move |_, _, cx| {
                                        l1.update(cx, |app, cx| {
                                            app.sql_results_visible = !app.sql_results_visible;
                                            cx.notify();
                                        });
                                    }),
                            )
                        })
                        .submenu(ferrumdb_core::t(sql_locale, "menu.sql.context"), window, cx, move |sub, _, cx| {
                            let sub_locale = crate::app::current_locale(cx);
                            let c1 = s_ctx.clone();
                            sub.item(
                                PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.sql.refresh_schema"))
                                    .icon(IconName::RefreshCw)
                                    .on_click(move |_, _, cx| {
                                        c1.update(cx, |app, cx| app.refresh_schema_action(cx));
                                    }),
                            )
                        })
                        .separator()
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(sql_locale, "menu.sql.save_as_task"))
                                .icon(IconName::List)
                                .on_click(move |_, window, cx| {
                                    s5.update(cx, |app, cx| {
                                        app.open_workbench_view(
                                            ferrumdb_core::t(sql_locale, "tasks.title"),
                                            BottomViewMode::Tasks,
                                            window,
                                            cx,
                                        )
                                    });
                                }),
                        )
                }),
        )
        .child(
            Button::new("menu-banco-btn")
                .ghost()
                .small()
                .label(ferrumdb_core::t(locale, "menu.database"))
                .dropdown_menu(move |menu, window, cx| {
                    let state = app_db.read(cx);
                    let active_conn = state.active_connection().map(|c| {
                        (
                            c.id,
                            c.name.clone(),
                            c.driver.clone(),
                            state.connected_connections.contains(&c.id),
                            c.read_only,
                            c.block_ddl,
                            !c.auto_begin_transaction,
                        )
                    });
                    let active_table = state
                        .selected_structure
                        .as_ref()
                        .map(|s| s.table_name.clone());
                    let caps = active_conn
                        .as_ref()
                        .map(|(_, _, drv, _, _, _, _)| drv.capabilities())
                        .unwrap_or_else(|| ferrumdb_core::DriverKind::Sqlite.capabilities());

                    let d_new_conn = app_db.clone();
                    let d_new_url = app_db.clone();
                    let d_drivers = app_db.clone();

                    let db_locale = crate::app::current_locale(cx);
                    let mut m = menu
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(db_locale, "menu.db.new_conn"))
                                .icon(IconName::Database)
                                .on_click(move |_, _, cx| {
                                    d_new_conn.update(cx, |app, cx| app.open_connection_form(cx));
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(db_locale, "menu.db.new_conn_url"))
                                .icon(IconName::Globe)
                                .on_click(move |_, _, cx| {
                                    d_new_url.update(cx, |app, cx| app.open_connection_form(cx));
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(db_locale, "menu.db.driver_mgr"))
                                .icon(IconName::Settings)
                                .on_click(move |_, window, cx| {
                                    d_drivers.update(cx, |app, cx| {
                                        app.open_preferences_section(
                                            crate::preferences_modal::PreferencesSection::Drivers,
                                            window,
                                            cx,
                                        );
                                    });
                                }),
                        )
                        .separator();

                    if let Some((
                        conn_id,
                        conn_name,
                        driver,
                        is_connected,
                        read_only,
                        block_ddl,
                        auto_commit,
                    )) = active_conn
                    {
                        let d_conn = app_db.clone();
                        let d_reconn = app_db.clone();
                        let d_disc = app_db.clone();
                        let d_disc_all = app_db.clone();
                        let d_disc_other = app_db.clone();
                        let d_disc_proj = app_db.clone();
                        let d_commit = app_db.clone();
                        let d_rb = app_db.clone();
                        let d_tx_mode = app_db.clone();
                        let d_tx_log = app_db.clone();
                        let d_tx_pend = app_db.clone();
                        let d_ro = app_db.clone();
                        let d_dash = app_db.clone();
                        let d_tools = app_db.clone();
                        let d_tasks = app_db.clone();

                        m = m
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(db_locale, "menu.db.connect"))
                                    .icon(IconName::Play)
                                    .disabled(is_connected)
                                    .on_click(move |_, window, cx| {
                                        d_conn.update(cx, |app, cx| {
                                            app.switch_connection(conn_id, window, cx)
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(db_locale, "menu.db.reconnect"))
                                    .icon(IconName::RefreshCw)
                                    .disabled(!is_connected)
                                    .on_click(move |_, window, cx| {
                                        d_reconn.update(cx, |app, cx| {
                                            app.invalidate_reconnect_connection(
                                                conn_id, window, cx,
                                            );
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::tf(
                                    db_locale,
                                    "menu.db.disconnect",
                                    &[("name", conn_name.as_str())],
                                ))
                                .icon(IconName::X)
                                .disabled(!is_connected)
                                .on_click(move |_, _, cx| {
                                    d_disc.update(cx, |app, cx| {
                                        app.disconnect_connection(conn_id, cx);
                                    });
                                }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(db_locale, "menu.db.disconnect_all"))
                                    .disabled(!is_connected)
                                    .on_click(move |_, _, cx| {
                                        d_disc_all.update(cx, |app, cx| {
                                            app.disconnect_all_connections(cx);
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(db_locale, "menu.db.disconnect_other"))
                                    .disabled(!is_connected)
                                    .on_click(move |_, _, cx| {
                                        d_disc_other.update(cx, |app, cx| {
                                            app.disconnect_other_connections(conn_id, cx);
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(db_locale, "menu.db.disconnect_project"))
                                    .on_click(move |_, _, cx| {
                                        d_disc_proj.update(cx, |app, cx| {
                                            app.disconnect_active_project_connections(cx);
                                        });
                                    }),
                            );

                        if caps.supports_transactions {
                            m = m
                                .separator()
                                .item(
                                    PopupMenuItem::new(ferrumdb_core::t(db_locale, "menu.db.commit"))
                                        .icon(IconName::Check)
                                        .disabled(!is_connected)
                                        .on_click(move |_, _, cx| {
                                            d_commit.update(cx, |app, cx| {
                                                app.commit_transaction(cx);
                                            });
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new(ferrumdb_core::t(db_locale, "menu.db.rollback"))
                                        .icon(IconName::Undo)
                                        .disabled(!is_connected)
                                        .on_click(move |_, _, cx| {
                                            d_rb.update(cx, |app, cx| {
                                                app.rollback_transaction(cx);
                                            });
                                        }),
                                )
                                .submenu(ferrumdb_core::t(db_locale, "menu.db.tx_mode"), window, cx, move |sub, _, cx| {
                                    let sub_locale = crate::app::current_locale(cx);
                                    let tm1 = d_tx_mode.clone();
                                    let tm2 = d_tx_mode.clone();
                                    sub.item(
                                        PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.db.auto_commit"))
                                            .checked(auto_commit)
                                            .on_click(move |_, _, cx| {
                                                tm1.update(cx, |app, cx| {
                                                    let is_auto = app
                                                        .active_connection()
                                                        .is_some_and(|c| !c.auto_begin_transaction);
                                                    if !is_auto {
                                                        app.toggle_auto_commit(cx);
                                                    }
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.db.manual_commit"))
                                            .checked(!auto_commit)
                                            .on_click(move |_, _, cx| {
                                                tm2.update(cx, |app, cx| {
                                                    let is_auto = app
                                                        .active_connection()
                                                        .is_some_and(|c| !c.auto_begin_transaction);
                                                    if is_auto {
                                                        app.toggle_auto_commit(cx);
                                                    }
                                                });
                                            }),
                                    )
                                })
                                .item(
                                    PopupMenuItem::new(ferrumdb_core::t(db_locale, "menu.db.tx_log"))
                                        .icon(IconName::FileText)
                                        .on_click(move |_, window, cx| {
                                            d_tx_log.update(cx, |app, cx| {
                                                app.open_workbench_view(
                                                    ferrumdb_core::t(db_locale, "menu.db.tx_log"),
                                                    BottomViewMode::TxLog,
                                                    window,
                                                    cx,
                                                );
                                            });
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new(ferrumdb_core::t(db_locale, "menu.db.tx_pending")).on_click(
                                        move |_, window, cx| {
                                            d_tx_pend.update(cx, |app, cx| {
                                                app.open_workbench_view(
                                                    ferrumdb_core::t(db_locale, "menu.db.tx_log"),
                                                    BottomViewMode::TxLog,
                                                    window,
                                                    cx,
                                                );
                                            });
                                        },
                                    ),
                                );
                        }

                        let conn_name_tools = conn_name.clone();
                        m = m
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(db_locale, "menu.db.read_only"))
                                    .icon(IconName::Lock)
                                    .checked(read_only)
                                    .on_click(move |_, _, cx| {
                                        d_ro.update(cx, |app, cx| {
                                            app.toggle_active_read_only(cx);
                                        });
                                    }),
                            )
                            .separator()
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(db_locale, "menu.db.open_dashboard"))
                                    .icon(IconName::LayoutDashboard)
                                    .on_click(move |_, window, cx| {
                                        d_dash.update(cx, |app, cx| {
                                            app.open_workbench_view(
                                                "Dashboard",
                                                BottomViewMode::Dashboard,
                                                window,
                                                cx,
                                            );
                                        });
                                    }),
                            )
                            .submenu(ferrumdb_core::t(db_locale, "menu.db.tools"), window, cx, move |sub, _, cx| {
                                let sub_locale = crate::app::current_locale(cx);
                                let t_erd = d_tools.clone();
                                let t_cmp = d_tools.clone();
                                let t_sess = d_tools.clone();
                                let t_ddl = d_tools.clone();
                                let t_refresh = d_tools.clone();
                                let t_bkp_all = d_tools.clone();
                                let t_bkp_sch = d_tools.clone();
                                let t_restore = d_tools.clone();
                                let t_new_tbl = d_tools.clone();
                                let t_props = d_tools.clone();
                                let t_drv_props = d_tools.clone();
                                let t_ssl = d_tools.clone();
                                let t_ssh = d_tools.clone();

                                let mut sm = sub
                                    .item(
                                        PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.db.er_diagram"))
                                            .icon(IconName::GitBranch)
                                            .on_click(move |_, window, cx| {
                                                t_erd.update(cx, |app, cx| {
                                                    app.open_workbench_view(
                                                        ferrumdb_core::t(sub_locale, "menu.db.er_diagram"),
                                                        BottomViewMode::Erd,
                                                        window,
                                                        cx,
                                                    );
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.db.compare_schemas"))
                                            .icon(IconName::GitBranch)
                                            .on_click(move |_, window, cx| {
                                                t_cmp.update(cx, |app, cx| {
                                                    app.open_workbench_view(
                                                        ferrumdb_core::t(sub_locale, "menu.db.compare_schemas"),
                                                        BottomViewMode::Compare,
                                                        window,
                                                        cx,
                                                    );
                                                });
                                            }),
                                    );
                                if caps.supports_sessions_view {
                                    sm = sm.item(
                                        PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.db.sessions_tunnels"))
                                            .icon(IconName::List)
                                            .on_click(move |_, window, cx| {
                                                t_sess.update(cx, |app, cx| {
                                                    app.open_workbench_view(
                                                        ferrumdb_core::t(sub_locale, "menu.window.sessions_locks"),
                                                        BottomViewMode::Sessions,
                                                        window,
                                                        cx,
                                                    );
                                                });
                                            }),
                                    );
                                }
                                if caps.supports_ddl {
                                    sm = sm
                                        .item(
                                            PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.db.export_full_ddl"))
                                                .icon(IconName::Code)
                                                .on_click(move |_, window, cx| {
                                                    t_ddl.update(cx, |app, cx| {
                                                        app.open_full_schema_ddl(window, cx);
                                                    });
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.db.new_table"))
                                                .icon(IconName::Table)
                                                .disabled(read_only || block_ddl || !is_connected)
                                                .on_click(move |_, window, cx| {
                                                    t_new_tbl.update(cx, |app, cx| {
                                                        app.open_create_table_modal(window, cx);
                                                    });
                                                }),
                                        );
                                }
                                sm = sm
                                    .item(
                                        PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.db.refresh_schema"))
                                            .icon(IconName::RefreshCw)
                                            .disabled(!is_connected)
                                            .on_click(move |_, _, cx| {
                                                t_refresh.update(cx, |app, cx| {
                                                    app.refresh_schema_action(cx)
                                                });
                                            }),
                                    )
                                    .separator()
                                    .item(
                                        PopupMenuItem::new("Backup SQL (Schema + Dados)...")
                                            .icon(IconName::Download)
                                            .disabled(!is_connected)
                                            .on_click(move |_, window, cx| {
                                                t_bkp_all.update(cx, |app, cx| {
                                                    app.backup_database_to_sql(
                                                        ferrumdb_core::BackupScope::SchemaAndData,
                                                        window,
                                                        cx,
                                                    );
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new("Backup SQL (Somente Schema)...")
                                            .icon(IconName::FileText)
                                            .disabled(!is_connected)
                                            .on_click(move |_, window, cx| {
                                                t_bkp_sch.update(cx, |app, cx| {
                                                    app.backup_database_to_sql(
                                                        ferrumdb_core::BackupScope::SchemaOnly,
                                                        window,
                                                        cx,
                                                    );
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new("Restaurar Backup (.sql)...")
                                            .icon(IconName::Upload)
                                            .disabled(read_only || block_ddl || !is_connected)
                                            .on_click(move |_, window, cx| {
                                                t_restore.update(cx, |app, cx| {
                                                    app.restore_database_from_sql(window, cx);
                                                });
                                            }),
                                    )
                                    .separator()
                                    .item(
                                        PopupMenuItem::new(ferrumdb_core::tf(
                                            sub_locale,
                                            "menu.db.conn_props",
                                            &[("name", conn_name_tools.as_str())],
                                        ))
                                        .icon(IconName::Settings)
                                        .on_click(move |_, window, cx| {
                                            t_props.update(cx, |app, cx| {
                                                app.open_active_connection_tab(
                                                    crate::connection_dialog::ConnectionModalTab::Main,
                                                    window,
                                                    cx,
                                                );
                                            });
                                        }),
                                    )
                                    .item(
                                        PopupMenuItem::new(ferrumdb_core::tf(
                                            sub_locale,
                                            "menu.db.driver_props",
                                            &[("driver", driver.display_name())],
                                        ))
                                        .icon(IconName::Info)
                                        .on_click(move |_, window, cx| {
                                            t_drv_props.update(cx, |app, cx| {
                                                app.open_active_connection_tab(
                                                    crate::connection_dialog::ConnectionModalTab::DriverProperties,
                                                    window,
                                                    cx,
                                                );
                                            });
                                        }),
                                    );
                                if caps.supports_ssl {
                                    sm = sm.item(
                                        PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.db.net_ssl"))
                                            .icon(IconName::Lock)
                                            .on_click(move |_, window, cx| {
                                                t_ssl.update(cx, |app, cx| {
                                                    app.open_active_connection_tab(
                                                        crate::connection_dialog::ConnectionModalTab::Ssl,
                                                        window,
                                                        cx,
                                                    );
                                                });
                                            }),
                                    );
                                }
                                if caps.supports_ssh {
                                    sm = sm.item(
                                        PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.db.net_ssh"))
                                            .icon(IconName::Globe)
                                            .on_click(move |_, window, cx| {
                                                t_ssh.update(cx, |app, cx| {
                                                    app.open_active_connection_tab(
                                                        crate::connection_dialog::ConnectionModalTab::Ssh,
                                                        window,
                                                        cx,
                                                    );
                                                });
                                            }),
                                    );
                                }
                                if is_connected && !read_only {
                                    sm = sm.separator();
                                    let t_analyze = d_tools.clone();
                                    let tbl_analyze = active_table.clone();
                                    sm = sm.item(
                                        PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.db.maint_analyze"))
                                            .icon(IconName::Sparkles)
                                            .on_click(move |_, _, cx| {
                                                let tbl = tbl_analyze.clone();
                                                t_analyze.update(cx, |app, cx| {
                                                    app.run_native_maintenance(
                                                        tbl,
                                                        ferrumdb_core::MaintenanceAction::Analyze,
                                                        cx,
                                                    );
                                                });
                                            }),
                                    );
                                    if matches!(
                                        driver,
                                        ferrumdb_core::DriverKind::PostgreSql
                                            | ferrumdb_core::DriverKind::Sqlite
                                    ) {
                                        let t_vac = d_tools.clone();
                                        let tbl_vac = active_table.clone();
                                        let t_reidx = d_tools.clone();
                                        let tbl_reidx = active_table.clone();
                                        sm = sm
                                            .item(
                                                PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.db.maint_vacuum"))
                                                    .icon(IconName::Sparkles)
                                                    .on_click(move |_, _, cx| {
                                                        let tbl = tbl_vac.clone();
                                                        t_vac.update(cx, |app, cx| {
                                                            app.run_native_maintenance(
                                                                tbl,
                                                                ferrumdb_core::MaintenanceAction::Vacuum,
                                                                cx,
                                                            );
                                                        });
                                                    }),
                                            )
                                            .item(
                                                PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.db.maint_reindex"))
                                                    .icon(IconName::RefreshCw)
                                                    .on_click(move |_, _, cx| {
                                                        let tbl = tbl_reidx.clone();
                                                        t_reidx.update(cx, |app, cx| {
                                                            app.run_native_maintenance(
                                                                tbl,
                                                                ferrumdb_core::MaintenanceAction::Reindex,
                                                                cx,
                                                            );
                                                        });
                                                    }),
                                            );
                                    } else if matches!(driver, ferrumdb_core::DriverKind::MySql)
                                        && active_table.is_some()
                                    {
                                        let t_opt = d_tools.clone();
                                        let tbl_opt = active_table.clone();
                                        sm = sm.item(
                                            PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.db.maint_optimize"))
                                                .icon(IconName::Sparkles)
                                                .on_click(move |_, _, cx| {
                                                    let tbl = tbl_opt.clone();
                                                    t_opt.update(cx, |app, cx| {
                                                        app.run_native_maintenance(
                                                            tbl,
                                                            ferrumdb_core::MaintenanceAction::OptimizeTable,
                                                            cx,
                                                        );
                                                    });
                                                }),
                                        );
                                    }
                                    if matches!(
                                        driver,
                                        ferrumdb_core::DriverKind::PostgreSql
                                            | ferrumdb_core::DriverKind::MySql
                                            | ferrumdb_core::DriverKind::MariaDb
                                    ) && let Some(tbl_grants) = active_table.clone()
                                    {
                                        let t_grants = d_tools.clone();
                                        sm = sm.item(
                                            PopupMenuItem::new(ferrumdb_core::tf(
                                                sub_locale,
                                                "menu.db.grants",
                                                &[("table", tbl_grants.as_str())],
                                            ))
                                            .icon(IconName::ShieldAlert)
                                            .on_click(move |_, _, cx| {
                                                let tbl = tbl_grants.clone();
                                                t_grants.update(cx, |app, cx| {
                                                    app.inspect_table_grants(&tbl, cx);
                                                });
                                            }),
                                        );
                                    }
                                }
                                sm
                            })
                            .submenu(ferrumdb_core::t(db_locale, "tasks.title"), window, cx, move |sub, _, cx| {
                                let sub_locale = crate::app::current_locale(cx);
                                let tk1 = d_tasks.clone();
                                sub.item(
                                    PopupMenuItem::new(ferrumdb_core::t(sub_locale, "menu.db.task_mgr"))
                                        .icon(IconName::List)
                                        .on_click(move |_, window, cx| {
                                            tk1.update(cx, |app, cx| {
                                                app.open_workbench_view(
                                                    ferrumdb_core::t(sub_locale, "tasks.title"),
                                                    BottomViewMode::Tasks,
                                                    window,
                                                    cx,
                                                );
                                            });
                                        }),
                                )
                            });
                        m
                    } else {
                        m
                    }
                }),
        )
        .child(
            Button::new("menu-janela-btn")
                .ghost()
                .small()
                .label(ferrumdb_core::t(locale, "menu.window"))
                .dropdown_menu(move |menu, window, cx| {
                    let w_nav = app_win.clone();
                    let w_proj = app_win.clone();
                    let w_tasks = app_win.clone();
                    let w_views = app_win.clone();
                    let w_theme = app_win.clone();
                    menu.item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.window.db_nav"))
                            .icon(IconName::Database)
                            .on_click(move |_, _, cx| {
                                w_nav.update(cx, |app, cx| {
                                    app.sidebar_tab = crate::app::SidebarTab::Connections;
                                    cx.notify();
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.window.proj_exp"))
                            .icon(IconName::Folder)
                            .on_click(move |_, _, cx| {
                                w_proj.update(cx, |app, cx| {
                                    app.sidebar_tab = crate::app::SidebarTab::Projects;
                                    cx.notify();
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "tasks.title"))
                            .icon(IconName::List)
                            .on_click(move |_, window, cx| {
                                w_tasks.update(cx, |app, cx| {
                                    app.open_workbench_view(
                                        "Tarefas",
                                        BottomViewMode::Tasks,
                                        window,
                                        cx,
                                    )
                                });
                            }),
                    )
                    .submenu(ferrumdb_core::t(locale, "menu.window.show_view"), window, cx, move |sub, _, _| {
                        let v_hist = w_views.clone();
                        let v_snip = w_views.clone();
                        let v_search = w_views.clone();
                        let v_sess = w_views.clone();
                        let v_dash = w_views.clone();
                        sub.item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "menu.window.sql_history"))
                                .icon(IconName::Clock)
                                .on_click(move |_, window, cx| {
                                    v_hist.update(cx, |app, cx| {
                                        app.toggle_history_panel(window, cx)
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "menu.window.snippets"))
                                .icon(IconName::Bookmark)
                                .on_click(move |_, _, cx| {
                                    v_snip.update(cx, |app, cx| app.toggle_snippets_panel(cx));
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "menu.window.find_objects"))
                                .icon(IconName::Search)
                                .on_click(move |_, window, cx| {
                                    v_search.update(cx, |app, cx| app.open_quick_search(window, cx));
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "menu.window.sessions_locks"))
                                .icon(IconName::List)
                                .on_click(move |_, window, cx| {
                                    let l = crate::app::current_locale(cx);
                                    v_sess.update(cx, |app, cx| {
                                        app.open_workbench_view(
                                            ferrumdb_core::t(l, "menu.window.sessions_locks"),
                                            BottomViewMode::Sessions,
                                            window,
                                            cx,
                                        );
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new("Dashboard")
                                .icon(IconName::LayoutDashboard)
                                .on_click(move |_, window, cx| {
                                    v_dash.update(cx, |app, cx| {
                                        app.open_workbench_view(
                                            "Dashboard",
                                            BottomViewMode::Dashboard,
                                            window,
                                            cx,
                                        );
                                    });
                                }),
                        )
                    })
                    .separator()
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "quick_search.cmd.toggle_theme"))
                            .icon(IconName::SunMoon)
                            .on_click(move |_, _, cx| {
                                w_theme.update(cx, |app, cx| app.toggle_theme(cx));
                            }),
                    )
                }),
        )
        .child(
            Button::new("menu-ajuda-btn")
                .ghost()
                .small()
                .label(ferrumdb_core::t(locale, "menu.help"))
                .dropdown_menu(move |menu, _, _| {
                    let h_about = app_help.clone();
                    let h_ctx = app_help.clone();
                    let h_keys = app_help.clone();
                    let h_log = app_help.clone();
                    let h_diag = app_help.clone();
                    let h_clear = app_help.clone();
                    let h_reset = app_help.clone();
                    menu.item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.help.about"))
                            .icon(IconName::Database)
                            .on_click(move |_, _, cx| {
                                h_about.update(cx, |app, cx| {
                                    app.about_modal_open = true;
                                    cx.notify();
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.help.contextual"))
                            .icon(IconName::Info)
                            .on_click(move |_, _, cx| {
                                h_ctx.update(cx, |app, cx| app.open_contextual_help(cx));
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.help.shortcuts"))
                            .icon(IconName::Info)
                            .on_click(move |_, _, cx| {
                                h_keys.update(cx, |app, cx| {
                                    app.shortcuts_modal_open = true;
                                    cx.notify();
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.help.error_log"))
                            .icon(IconName::ShieldAlert)
                            .on_click(move |_, window, cx| {
                                h_log.update(cx, |app, cx| app.open_error_log_view(window, cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.help.diagnostics"))
                            .icon(IconName::FileText)
                            .on_click(move |_, window, cx| {
                                h_diag.update(cx, |app, cx| app.collect_diagnostic_info(window, cx));
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.help.clear_history"))
                            .icon(IconName::Trash)
                            .on_click(move |_, _, cx| {
                                h_clear.update(cx, |app, cx| app.request_clear_history(cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "menu.help.reset_settings"))
                            .icon(IconName::Undo2)
                            .on_click(move |_, _, cx| {
                                h_reset.update(cx, |app, cx| app.request_reset_user_settings(cx));
                            }),
                    )
                }),
        )
}

/// Renders the DBeaver-style top workbench toolbar.
#[allow(clippy::too_many_arguments)]
pub fn render_toolbar(
    connection_label: &str,
    schema_label: &str,
    active_conn_id: Option<ferrumdb_core::ConnectionId>,
    active_conn_connected: bool,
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
    let bg_bar = theme.sidebar;
    let is_dark = theme.mode.is_dark();
    let conn_btn_label = connection_label.to_string();
    let schema_btn_label = schema_label.to_string();
    let prod_color = if is_production {
        Some(rgb(0xdc2626))
    } else if is_read_only {
        Some(rgb(0x2563eb))
    } else {
        None
    };

    let tb_sep = || div().w(px(1.)).h(px(16.)).mx_0p5().bg(border_color);
    let app_entity = cx.entity().clone();
    let locale = crate::app::current_locale(cx);

    div()
        .flex()
        .items_center()
        .justify_between()
        .px_2()
        .py_1()
        .border_b_1()
        .border_color(if is_production {
            rgb(0xdc2626).into()
        } else {
            border_color
        })
        .bg(bg_bar)
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                // 1. Nova Conexão (pulldown)
                .child({
                    let app_nc = app_entity.clone();
                    DropdownButton::new("new-conn-dropdown-toolbar")
                        .ghost()
                        .small()
                        .button(
                            Button::new("new-conn-toolbar")
                                .ghost()
                                .small()
                                .icon(IconName::Plus)
                                .tooltip(ferrumdb_core::t(locale, "toolbar.new_conn_tooltip"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_connection_form(cx);
                                })),
                        )
                        .dropdown_menu(move |menu, _, cx| {
                            let l = crate::app::current_locale(cx);
                            let c1 = app_nc.clone();
                            let c2 = app_nc.clone();
                            let c3 = app_nc.clone();
                            menu.item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "toolbar.new_conn_item"))
                                    .icon(IconName::Database)
                                    .on_click(move |_, _, cx| {
                                        c1.update(cx, |app, cx| app.open_connection_form(cx));
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "menu.db.new_conn_url"))
                                    .icon(IconName::Globe)
                                    .on_click(move |_, _, cx| {
                                        c2.update(cx, |app, cx| app.open_connection_form(cx));
                                    }),
                            )
                            .separator()
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "menu.db.driver_mgr"))
                                    .icon(IconName::Settings)
                                    .on_click(move |_, window, cx| {
                                        c3.update(cx, |app, cx| {
                                            app.open_preferences_section(
                                                crate::preferences_modal::PreferencesSection::Drivers,
                                                window,
                                                cx,
                                            );
                                        });
                                    }),
                            )
                        })
                })
                .child(tb_sep())
                // 2. Conectar / Invalidar-Reconectar / Desconectar
                .child(
                    Button::new("toolbar-connect")
                        .ghost()
                        .small()
                        .icon(IconName::Play)
                        .disabled(active_conn_id.is_none() || active_conn_connected)
                        .tooltip(ferrumdb_core::t(locale, "toolbar.connect_tooltip"))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(id) = active_conn_id {
                                this.switch_connection(id, window, cx);
                            }
                        })),
                )
                .child(
                    Button::new("toolbar-invalidate")
                        .ghost()
                        .small()
                        .icon(IconName::RefreshCw)
                        .disabled(active_conn_id.is_none() || !active_conn_connected)
                        .tooltip(ferrumdb_core::t(locale, "toolbar.reconnect_tooltip"))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(id) = active_conn_id {
                                this.invalidate_reconnect_connection(id, window, cx);
                            }
                        })),
                )
                .child(
                    Button::new("toolbar-disconnect")
                        .ghost()
                        .small()
                        .icon(IconName::X)
                        .disabled(active_conn_id.is_none() || !active_conn_connected)
                        .tooltip(ferrumdb_core::t(locale, "toolbar.disconnect_tooltip"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(id) = active_conn_id {
                                this.disconnect_connection(id, cx);
                            }
                        })),
                )
                .child(tb_sep())
                // 3. SQL (pulldown)
                .child({
                    let app_sql = app_entity.clone();
                    let default_tooltip = match default_sql_command {
                        SqlOpenMode::OpenScript => {
                            ferrumdb_core::t(locale, "toolbar.sql_open_script_tooltip")
                        }
                        SqlOpenMode::RecentScript => {
                            if sql_editor_open {
                                ferrumdb_core::t(locale, "toolbar.sql_recent_toggle_tooltip")
                            } else {
                                ferrumdb_core::t(locale, "menu.sql.recent_script")
                            }
                        }
                        SqlOpenMode::NewScript => {
                            ferrumdb_core::t(locale, "toolbar.sql_new_script_tooltip")
                        }
                        SqlOpenMode::Console => ferrumdb_core::t(locale, "menu.sql.open_console"),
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
                            let l = crate::app::current_locale(cx);
                            let e_scripts = app_sql.clone();
                            let e_search = app_sql.clone();
                            let e_def = app_sql.clone();
                            add_sql_open_menu_items(menu, app_sql.clone(), l)
                                .separator()
                                .item(
                                    PopupMenuItem::new(ferrumdb_core::t(l, "toolbar.show_scripts"))
                                        .icon(IconName::Folder)
                                        .on_click(move |_, _, cx| {
                                            e_scripts.update(cx, |app, cx| {
                                                app.toggle_snippets_panel(cx);
                                            });
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new(ferrumdb_core::t(l, "toolbar.quick_search"))
                                        .icon(IconName::Search)
                                        .on_click(move |_, window, cx| {
                                            e_search.update(cx, |app, cx| {
                                                app.open_quick_search(window, cx);
                                            });
                                        }),
                                )
                                .separator()
                                .submenu(
                                    ferrumdb_core::t(l, "toolbar.default_command"),
                                    window,
                                    cx,
                                    move |sub, _, cx| {
                                        let sub_l = crate::app::current_locale(cx);
                                        let d1 = e_def.clone();
                                        let d2 = e_def.clone();
                                        let d3 = e_def.clone();
                                        let d4 = e_def.clone();
                                        sub.item(
                                            PopupMenuItem::new(ferrumdb_core::t(
                                                sub_l,
                                                "menu.sql.open_script",
                                            ))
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
                                            PopupMenuItem::new(ferrumdb_core::t(
                                                sub_l,
                                                "menu.sql.recent_script",
                                            ))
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
                                            PopupMenuItem::new(ferrumdb_core::t(
                                                sub_l,
                                                "menu.sql.new_script",
                                            ))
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
                                            PopupMenuItem::new(ferrumdb_core::t(
                                                sub_l,
                                                "menu.sql.open_console",
                                            ))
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
                                    },
                                )
                        })
                })
                .child(tb_sep())
                // 4. Commit / Rollback / Modo de transação (Auto / Manual)
                .child({
                    let app_cm = app_entity.clone();
                    DropdownButton::new("commit-dropdown-toolbar")
                        .ghost()
                        .small()
                        .button(
                            Button::new("toolbar-commit")
                                .ghost()
                                .small()
                                .icon(IconName::Check)
                                .label("Commit")
                                .disabled(!auto_begin_tx || !active_conn_connected)
                                .tooltip(ferrumdb_core::t(locale, "toolbar.commit_tooltip"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.commit_transaction(cx);
                                })),
                        )
                        .dropdown_menu(move |menu, _, cx| {
                            let l = crate::app::current_locale(cx);
                            let c1 = app_cm.clone();
                            let c2 = app_cm.clone();
                            menu.item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "menu.db.commit"))
                                    .icon(IconName::Check)
                                    .disabled(!auto_begin_tx || !active_conn_connected)
                                    .on_click(move |_, _, cx| {
                                        c1.update(cx, |app, cx| app.commit_transaction(cx));
                                    }),
                            )
                            .separator()
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "menu.db.tx_log"))
                                    .icon(IconName::FileText)
                                    .on_click(move |_, window, cx| {
                                        c2.update(cx, |app, cx| {
                                            app.open_workbench_view(
                                                ferrumdb_core::t(l, "menu.db.tx_log"),
                                                BottomViewMode::TxLog,
                                                window,
                                                cx,
                                            );
                                        });
                                    }),
                            )
                        })
                })
                .child({
                    let app_rb = app_entity.clone();
                    DropdownButton::new("rollback-dropdown-toolbar")
                        .ghost()
                        .small()
                        .button(
                            Button::new("toolbar-rollback")
                                .ghost()
                                .small()
                                .icon(IconName::Undo2)
                                .label("Rollback")
                                .disabled(!auto_begin_tx || !active_conn_connected)
                                .tooltip(ferrumdb_core::t(locale, "toolbar.rollback_tooltip"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.rollback_transaction(cx);
                                })),
                        )
                        .dropdown_menu(move |menu, _, cx| {
                            let l = crate::app::current_locale(cx);
                            let r1 = app_rb.clone();
                            let r2 = app_rb.clone();
                            menu.item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "menu.db.rollback"))
                                    .icon(IconName::Undo2)
                                    .disabled(!auto_begin_tx || !active_conn_connected)
                                    .on_click(move |_, _, cx| {
                                        r1.update(cx, |app, cx| app.rollback_transaction(cx));
                                    }),
                            )
                            .separator()
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "menu.db.tx_log"))
                                    .icon(IconName::FileText)
                                    .on_click(move |_, window, cx| {
                                        r2.update(cx, |app, cx| {
                                            app.open_workbench_view(
                                                ferrumdb_core::t(l, "menu.db.tx_log"),
                                                BottomViewMode::TxLog,
                                                window,
                                                cx,
                                            );
                                        });
                                    }),
                            )
                        })
                })
                .child({
                    let app_txm = app_entity.clone();
                    DropdownButton::new("txn-mode-dropdown-toolbar")
                        .ghost()
                        .small()
                        .button(
                            Button::new("toggle-auto-commit")
                                .outline()
                                .small()
                                .label(if auto_begin_tx {
                                    ferrumdb_core::t(locale, "toolbar.tx_manual_label")
                                } else {
                                    ferrumdb_core::t(locale, "toolbar.tx_auto_label")
                                })
                                .tooltip(if auto_begin_tx {
                                    ferrumdb_core::t(locale, "toolbar.tx_manual_tooltip")
                                } else {
                                    ferrumdb_core::t(locale, "toolbar.tx_auto_tooltip")
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_auto_commit(cx);
                                })),
                        )
                        .dropdown_menu(move |menu, _, cx| {
                            let l = crate::app::current_locale(cx);
                            let tm1 = app_txm.clone();
                            let tm2 = app_txm.clone();
                            menu.item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "menu.db.auto_commit"))
                                    .checked(!auto_begin_tx)
                                    .on_click(move |_, _, cx| {
                                        tm1.update(cx, |app, cx| {
                                            if app
                                                .active_connection()
                                                .is_some_and(|c| c.auto_begin_transaction)
                                            {
                                                app.toggle_auto_commit(cx);
                                            }
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "menu.db.manual_commit"))
                                    .checked(auto_begin_tx)
                                    .on_click(move |_, _, cx| {
                                        tm2.update(cx, |app, cx| {
                                            if app
                                                .active_connection()
                                                .is_some_and(|c| !c.auto_begin_transaction)
                                            {
                                                app.toggle_auto_commit(cx);
                                            }
                                        });
                                    }),
                            )
                        })
                })
                .child(tb_sep())
                // 5. Log de transações + Somente-leitura
                .child({
                    let app_txl = app_entity.clone();
                    DropdownButton::new("txn-log-dropdown-toolbar")
                        .ghost()
                        .small()
                        .button(
                            Button::new("toolbar-txn-log")
                                .ghost()
                                .small()
                                .icon(IconName::Clock)
                                .tooltip(ferrumdb_core::t(locale, "toolbar.tx_log_tooltip"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let l = crate::app::current_locale(cx);
                                    this.open_workbench_view(
                                        ferrumdb_core::t(l, "menu.db.tx_log"),
                                        BottomViewMode::TxLog,
                                        window,
                                        cx,
                                    );
                                })),
                        )
                        .dropdown_menu(move |menu, _, cx| {
                            let l = crate::app::current_locale(cx);
                            let t1 = app_txl.clone();
                            let t2 = app_txl.clone();
                            menu.item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "menu.db.tx_log"))
                                    .icon(IconName::FileText)
                                    .on_click(move |_, window, cx| {
                                        t1.update(cx, |app, cx| {
                                            app.open_workbench_view(
                                                ferrumdb_core::t(l, "menu.db.tx_log"),
                                                BottomViewMode::TxLog,
                                                window,
                                                cx,
                                            );
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "menu.sql.show_exec_log"))
                                    .icon(IconName::Clock)
                                    .on_click(move |_, window, cx| {
                                        t2.update(cx, |app, cx| {
                                            app.toggle_history_panel(window, cx);
                                        });
                                    }),
                            )
                        })
                })
                .child({
                    let btn = Button::new("toolbar-read-only")
                        .small()
                        .icon(IconName::Lock)
                        .disabled(active_conn_id.is_none())
                        .tooltip(if is_read_only {
                            ferrumdb_core::t(locale, "toolbar.read_only_on_tooltip")
                        } else {
                            ferrumdb_core::t(locale, "toolbar.read_only_off_tooltip")
                        });
                    if is_read_only {
                        btn.primary()
                    } else {
                        btn.ghost()
                    }
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toggle_active_read_only(cx);
                    }))
                })
                .child(tb_sep())
                // 6. Seletor de Conexão + Seletor de Schema
                .child({
                    let app_sel_conn = app_entity.clone();
                    let mut conn_btn = Button::new("toolbar-conn-selector-btn")
                        .ghost()
                        .small()
                        .icon(IconName::Database)
                        .label(conn_btn_label)
                        .tooltip(ferrumdb_core::t(locale, "toolbar.select_conn_tooltip"));
                    if let Some(c) = prod_color {
                        conn_btn = conn_btn.text_color(c);
                    }
                    DropdownButton::new("toolbar-conn-selector")
                        .ghost()
                        .small()
                        .button(conn_btn)
                        .dropdown_menu(move |menu, _, cx| {
                            let state = app_sel_conn.read(cx);
                            let cur_id = state.active_connection_id;
                            let conns: Vec<(ferrumdb_core::ConnectionId, String)> = state
                                .connections
                                .iter()
                                .map(|c| (c.id, c.name.clone()))
                                .collect();
                            let mut m = menu;
                            for (cid, cname) in conns {
                                let app_sw = app_sel_conn.clone();
                                m = m.item(
                                    PopupMenuItem::new(cname)
                                        .checked(cid == cur_id)
                                        .on_click(move |_, window, cx| {
                                            app_sw.update(cx, |app, cx| {
                                                app.switch_connection(cid, window, cx);
                                            });
                                        }),
                                );
                            }
                            m
                        })
                })
                .child({
                    let app_sel_schema = app_entity.clone();
                    DropdownButton::new("toolbar-schema-selector")
                        .ghost()
                        .small()
                        .button(
                            Button::new("toolbar-schema-selector-btn")
                                .ghost()
                                .small()
                                .icon(IconName::Table)
                                .label(schema_btn_label)
                                .disabled(!active_conn_connected)
                                .tooltip(ferrumdb_core::t(locale, "toolbar.select_schema_tooltip")),
                        )
                        .dropdown_menu(move |menu, _, cx| {
                            let state = app_sel_schema.read(cx);
                            let cur_schema = state.active_schema.clone();
                            let schemas: Vec<String> =
                                state.schemas.iter().map(|s| s.name.clone()).collect();
                            let mut m = menu;
                            if schemas.is_empty() {
                                m = m.item(
                                    PopupMenuItem::new(ferrumdb_core::t(locale, "toolbar.no_schema")).disabled(true),
                                );
                            } else {
                                for sname in schemas {
                                    let is_cur = cur_schema.as_deref() == Some(sname.as_str());
                                    let app_sc = app_sel_schema.clone();
                                    let target = sname.clone();
                                    m = m.item(
                                        PopupMenuItem::new(sname)
                                            .checked(is_cur)
                                            .on_click(move |_, _, cx| {
                                                let s = target.clone();
                                                app_sc.update(cx, |app, cx| {
                                                    app.select_schema(s, cx);
                                                });
                                            }),
                                    );
                                }
                            }
                            m
                        })
                })
                .child(tb_sep())
                // 7. Ferramentas: Dashboard / Tarefas / Pesquisar
                .child({
                    let app_dash = app_entity.clone();
                    DropdownButton::new("toolbar-dashboard-dropdown")
                        .ghost()
                        .small()
                        .button(
                            Button::new("toolbar-dashboard-btn")
                                .ghost()
                                .small()
                                .icon(IconName::LayoutDashboard)
                                .tooltip(ferrumdb_core::t(locale, "toolbar.dashboard_tooltip"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_workbench_view(
                                        "Dashboard",
                                        BottomViewMode::Dashboard,
                                        window,
                                        cx,
                                    );
                                })),
                        )
                        .dropdown_menu(move |menu, _, cx| {
                            let l = crate::app::current_locale(cx);
                            let d1 = app_dash.clone();
                            let d2 = app_dash.clone();
                            let d3 = app_dash.clone();
                            let d4 = app_dash.clone();
                            menu.item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "toolbar.open_dashboard"))
                                    .icon(IconName::LayoutDashboard)
                                    .on_click(move |_, window, cx| {
                                        d1.update(cx, |app, cx| {
                                            app.open_workbench_view(
                                                "Dashboard",
                                                BottomViewMode::Dashboard,
                                                window,
                                                cx,
                                            );
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "menu.db.er_diagram"))
                                    .icon(IconName::GitBranch)
                                    .on_click(move |_, window, cx| {
                                        d2.update(cx, |app, cx| {
                                            app.open_workbench_view(
                                                ferrumdb_core::t(l, "menu.db.er_diagram"),
                                                BottomViewMode::Erd,
                                                window,
                                                cx,
                                            );
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "menu.db.compare_schemas"))
                                    .icon(IconName::GitBranch)
                                    .on_click(move |_, window, cx| {
                                        d3.update(cx, |app, cx| {
                                            app.open_workbench_view(
                                                ferrumdb_core::t(l, "menu.db.compare_schemas"),
                                                BottomViewMode::Compare,
                                                window,
                                                cx,
                                            );
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "menu.window.sessions_locks"))
                                    .icon(IconName::List)
                                    .on_click(move |_, window, cx| {
                                        d4.update(cx, |app, cx| {
                                            app.open_workbench_view(
                                                ferrumdb_core::t(l, "menu.window.sessions_locks"),
                                                BottomViewMode::Sessions,
                                                window,
                                                cx,
                                            );
                                        });
                                    }),
                            )
                        })
                })
                .child({
                    let app_tasks = app_entity.clone();
                    DropdownButton::new("toolbar-tasks-dropdown")
                        .ghost()
                        .small()
                        .button(
                            Button::new("toolbar-tasks-btn")
                                .ghost()
                                .small()
                                .icon(IconName::List)
                                .tooltip(ferrumdb_core::t(locale, "toolbar.tasks_tooltip"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let l = crate::app::current_locale(cx);
                                    this.open_workbench_view(
                                        ferrumdb_core::t(l, "tasks.title"),
                                        BottomViewMode::Tasks,
                                        window,
                                        cx,
                                    );
                                })),
                        )
                        .dropdown_menu(move |menu, _, cx| {
                            let l = crate::app::current_locale(cx);
                            let tk1 = app_tasks.clone();
                            let tk2 = app_tasks.clone();
                            let tk3 = app_tasks.clone();
                            menu.item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "menu.db.task_mgr"))
                                    .icon(IconName::List)
                                    .on_click(move |_, window, cx| {
                                        tk1.update(cx, |app, cx| {
                                            app.open_workbench_view(
                                                ferrumdb_core::t(l, "tasks.title"),
                                                BottomViewMode::Tasks,
                                                window,
                                                cx,
                                            );
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "menu.sql.show_exec_log"))
                                    .icon(IconName::Clock)
                                    .on_click(move |_, window, cx| {
                                        tk2.update(cx, |app, cx| {
                                            app.toggle_history_panel(window, cx);
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "menu.help.error_log"))
                                    .icon(IconName::ShieldAlert)
                                    .on_click(move |_, window, cx| {
                                        tk3.update(cx, |app, cx| {
                                            app.open_error_log_view(window, cx);
                                        });
                                    }),
                            )
                        })
                })
                .child(tb_sep())
                .child({
                    let app_srch = app_entity.clone();
                    DropdownButton::new("toolbar-search-dropdown")
                        .ghost()
                        .small()
                        .button(
                            Button::new("toolbar-quick-search")
                                .ghost()
                                .small()
                                .icon(IconName::Search)
                                .tooltip(ferrumdb_core::t(locale, "toolbar.quick_search_tooltip"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_quick_search(window, cx);
                                })),
                        )
                        .dropdown_menu(move |menu, _, cx| {
                            let l = crate::app::current_locale(cx);
                            let s1 = app_srch.clone();
                            let s2 = app_srch.clone();
                            let s3 = app_srch.clone();
                            menu.item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "toolbar.search_meta_item"))
                                    .icon(IconName::Database)
                                    .on_click(move |_, window, cx| {
                                        s1.update(cx, |app, cx| {
                                            app.open_quick_search(window, cx);
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(l, "menu.search.text"))
                                    .icon(IconName::Code)
                                    .on_click(move |_, window, cx| {
                                        s2.update(cx, |app, cx| {
                                            app.open_quick_search(window, cx);
                                            app.status_message = ferrumdb_core::t(
                                                l,
                                                "toolbar.search_text_hint",
                                            )
                                            .to_string();
                                        });
                                    }),
                            )
                            .separator()
                            .item(
                                PopupMenuItem::new("3 Busca Global de Dados...")
                                    .icon(IconName::Search)
                                    .on_click(move |_, window, cx| {
                                        s3.update(cx, |app, cx| {
                                            app.open_quick_search(window, cx);
                                            app.status_message = "Busca Global: digite o valor e pressione Enter para procurar em todas as tabelas.".to_string();
                                        });
                                    }),
                            )
                        })
                }),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    Button::new("toggle-snippets")
                        .ghost()
                        .small()
                        .icon(IconName::Bookmark)
                        .tooltip(if snippets_open {
                            ferrumdb_core::t(locale, "toolbar.hide_snippets")
                        } else {
                            ferrumdb_core::t(locale, "toolbar.show_snippets")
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
                            ferrumdb_core::t(locale, "toolbar.open_exec_log")
                        } else {
                            ferrumdb_core::t(locale, "toolbar.open_exec_log_shortcut")
                        })
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.toggle_history_panel(window, cx);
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
                            ferrumdb_core::t(locale, "toolbar.switch_light_theme")
                        } else {
                            ferrumdb_core::t(locale, "toolbar.switch_dark_theme")
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_theme(cx);
                        })),
                ),
        )
}
