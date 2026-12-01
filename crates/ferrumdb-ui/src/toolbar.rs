use crate::app::{BottomViewMode, FerrumDbApp, SqlOpenMode};
use gpui_kit::assets::IconName;
use gpui_kit::base::Disableable as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _, DropdownButton};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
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

/// Renders the DBeaver-style top desktop menu bar (`Arquivo`, `SQL Editor`, `Banco de Dados`, `Janela`).
pub fn render_menubar(cx: &mut Context<FerrumDbApp>) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let border_color = theme.border;
    let bg_bar = theme.sidebar;
    let app = cx.entity().clone();

    let app_file = app.clone();
    let app_sql = app.clone();
    let app_db = app.clone();
    let app_edit = app.clone();
    let app_nav = app.clone();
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
                .label("Arquivo")
                .dropdown_menu(move |menu, _, _| {
                    let a1 = app_file.clone();
                    let a2 = app_file.clone();
                    let a3 = app_file.clone();
                    let a4 = app_file.clone();
                    let a5 = app_file.clone();
                    let a6 = app_file.clone();
                    let a_transfer = app_file.clone();
                    let a7 = app_file.clone();
                    menu.item(
                        PopupMenuItem::new("Nova Conexão...")
                            .icon(IconName::Database)
                            .on_click(move |_, _, cx| {
                                a1.update(cx, |app, cx| app.open_connection_form(cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new("Novo Projeto...")
                            .icon(IconName::Folder)
                            .on_click(move |_, window, cx| {
                                a2.update(cx, |app, cx| app.open_project_modal(window, cx));
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new("Novo Script SQL")
                            .icon(IconName::FileText)
                            .on_click(move |_, window, cx| {
                                a6.update(cx, |app, cx| app.new_sql_script(window, cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new("Abrir Script SQL...")
                            .icon(IconName::FolderOpen)
                            .on_click(move |_, window, cx| {
                                a3.update(cx, |app, cx| app.open_sql_script(window, cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new("Salvar Script SQL (Ctrl+S)")
                            .icon(IconName::Save)
                            .on_click(move |_, window, cx| {
                                a4.update(cx, |app, cx| app.save_sql_file(window, cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new("Fechar Aba Atual (Ctrl+W)")
                            .icon(IconName::X)
                            .on_click(move |_, window, cx| {
                                a7.update(cx, |app, cx| app.close_tab(app.active_tab, window, cx));
                            }),
                    )
                    .item({
                        let a_reopen = app_file.clone();
                        PopupMenuItem::new("Reabrir Aba Fechada")
                            .icon(IconName::Undo2)
                            .on_click(move |_, window, cx| {
                                a_reopen.update(cx, |app, cx| app.reopen_last_closed_tab(window, cx));
                            })
                    })
                    .separator()
                    .item(
                        PopupMenuItem::new("Importar CSV...")
                            .icon(IconName::FileSpreadsheet)
                            .on_click(move |_, window, cx| {
                                a5.update(cx, |app, cx| app.import_csv_file(window, cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new("Transferir Dados (Banco → Banco)...")
                            .icon(IconName::Database)
                            .on_click(move |_, window, cx| {
                                a_transfer.update(cx, |app, cx| app.open_transfer_modal(window, cx));
                            }),
                    )
                    .separator()
                    .item({
                        let a_mig = app_file.clone();
                        PopupMenuItem::new("Importar Workspace DBeaver...")
                            .icon(IconName::FolderOpen)
                            .on_click(move |_, window, cx| {
                                a_mig.update(cx, |app, cx| app.open_dbeaver_migration_modal(window, cx));
                            })
                    })
                    .item({
                        let a_bkp = app_file.clone();
                        PopupMenuItem::new("Exportar Backup do Workspace (JSON)")
                            .icon(IconName::Save)
                            .on_click(move |_, _, cx| {
                                a_bkp.update(cx, |app, cx| app.export_workspace_backup_json(cx));
                            })
                    })
                }),
        )
        .child(
            Button::new("menu-editar-btn")
                .ghost()
                .small()
                .label("Editar")
                .dropdown_menu(move |menu, _, _| {
                    let e1 = app_edit.clone();
                    let e2 = app_edit.clone();
                    let e3 = app_edit.clone();
                    let e4 = app_edit.clone();
                    let e5 = app_edit.clone();
                    let e6 = app_edit.clone();
                    let e7 = app_edit.clone();
                    menu.item(
                        PopupMenuItem::new("Localizar / Substituir (Ctrl+F / Ctrl+H)")
                            .icon(IconName::Search)
                            .on_click(move |_, window, cx| {
                                e5.update(cx, |app, cx| app.open_sql_find(false, window, cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new("Comentar / Descomentar linhas (Ctrl+/)")
                            .on_click(move |_, window, cx| {
                                e6.update(cx, |app, cx| app.toggle_comment_active_sql(window, cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new("Alternar Maiúsculas/Minúsculas (Ctrl+Shift+U)")
                            .on_click(move |_, window, cx| {
                                e7.update(cx, |app, cx| app.toggle_case_active_sql(window, cx));
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new("Formatar SQL (Ctrl+Shift+F)")
                            .icon(IconName::Sparkles)
                            .on_click(move |_, window, cx| {
                                e1.update(cx, |app, cx| app.format_active_sql(window, cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new("Salvar como Snippet")
                            .icon(IconName::Bookmark)
                            .on_click(move |_, _, cx| {
                                e2.update(cx, |app, cx| app.save_active_sql_as_snippet(cx));
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new("Copiar Resultado como CSV (Ctrl+Shift+C)")
                            .icon(IconName::FileSpreadsheet)
                            .on_click(move |_, _, cx| {
                                e3.update(cx, |app, cx| app.export_current_csv(cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new("Copiar Resultado como JSON")
                            .icon(IconName::Braces)
                            .on_click(move |_, _, cx| {
                                e4.update(cx, |app, cx| app.export_current_json(cx));
                            }),
                    )
                }),
        )
        .child(
            Button::new("menu-navegar-btn")
                .ghost()
                .small()
                .label("Navegar")
                .dropdown_menu(move |menu, _, _| {
                    let n1 = app_nav.clone();
                    let n2 = app_nav.clone();
                    let n3 = app_nav.clone();
                    menu.item(
                        PopupMenuItem::new("Busca Rápida de Objetos (Ctrl+K)")
                            .icon(IconName::Search)
                            .on_click(move |_, window, cx| {
                                n1.update(cx, |app, cx| app.open_quick_search(window, cx));
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new("Aba Conexões")
                            .icon(IconName::Database)
                            .on_click(move |_, _, cx| {
                                n2.update(cx, |app, cx| {
                                    app.sidebar_tab = crate::app::SidebarTab::Connections;
                                    cx.notify();
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new("Aba Projetos")
                            .icon(IconName::Folder)
                            .on_click(move |_, _, cx| {
                                n3.update(cx, |app, cx| {
                                    app.sidebar_tab = crate::app::SidebarTab::Projects;
                                    cx.notify();
                                });
                            }),
                    )
                }),
        )
        .child(
            Button::new("menu-sql-editor-btn")
                .ghost()
                .small()
                .label("SQL Editor")
                .dropdown_menu(move |menu, _, _| {
                    let s1 = app_sql.clone();
                    let s2 = app_sql.clone();
                    let s3 = app_sql.clone();
                    add_sql_open_menu_items(menu, app_sql.clone())
                        .separator()
                        .item(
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
                            PopupMenuItem::new("Formatar SQL (Ctrl+Shift+F)")
                                .icon(IconName::Sparkles)
                                .on_click(move |_, window, cx| {
                                    s3.update(cx, |app, cx| app.format_active_sql(window, cx));
                                }),
                        )
                        .separator()
                        .item({
                            let s4 = app_sql.clone();
                            PopupMenuItem::new("Explicar Plano (EXPLAIN)")
                                .icon(IconName::Search)
                                .on_click(move |_, _, cx| {
                                    s4.update(cx, |app, cx| app.explain_active_sql(cx));
                                })
                        })
                        .item({
                            let s5 = app_sql.clone();
                            PopupMenuItem::new("Salvar SQL como Tarefa...")
                                .icon(IconName::List)
                                .on_click(move |_, window, cx| {
                                    s5.update(cx, |app, cx| {
                                        app.open_workbench_view(
                                            "Tarefas",
                                            BottomViewMode::Tasks,
                                            window,
                                            cx,
                                        )
                                    });
                                })
                        })
                }),
        )
        .child(
            Button::new("menu-banco-btn")
                .ghost()
                .small()
                .label("Banco de Dados")
                .dropdown_menu(move |menu, _, cx| {
                    let state = app_db.read(cx);
                    let active_conn = state.active_connection().map(|c| {
                        (
                            c.id,
                            c.name.clone(),
                            c.driver.clone(),
                            state.connected_connections.contains(&c.id),
                            c.read_only,
                            c.block_ddl,
                        )
                    });
                    let active_table = state
                        .selected_structure
                        .as_ref()
                        .map(|s| s.table_name.clone());
                    let caps = active_conn
                        .as_ref()
                        .map(|(_, _, drv, _, _, _)| drv.capabilities())
                        .unwrap_or_else(|| ferrumdb_core::DriverKind::Sqlite.capabilities());

                    let mut m = menu;
                    if let Some((conn_id, conn_name, driver, is_connected, read_only, block_ddl)) =
                        active_conn
                    {
                        let d_props = app_db.clone();
                        let d_drv_props = app_db.clone();
                        let d_ssl = app_db.clone();
                        let d_ssh = app_db.clone();
                        let d_disc = app_db.clone();
                        let d_disc_all = app_db.clone();
                        let d_drivers = app_db.clone();
                        let d_refresh = app_db.clone();
                        let d_new_tbl = app_db.clone();
                        let d_erd = app_db.clone();
                        let d_dash = app_db.clone();
                        let d_cmp = app_db.clone();
                        let d_sess = app_db.clone();
                        let d_ddl = app_db.clone();
                        let d_commit = app_db.clone();
                        let d_rb = app_db.clone();
                        let d_ac = app_db.clone();

                        m = m
                            .item(
                                PopupMenuItem::new(format!(
                                    "Propriedades da Conexão ({conn_name})..."
                                ))
                                .icon(IconName::Settings)
                                .on_click(move |_, window, cx| {
                                    d_props.update(cx, |app, cx| {
                                        app.open_active_connection_tab(
                                            crate::connection_dialog::ConnectionModalTab::Main,
                                            window,
                                            cx,
                                        );
                                    });
                                }),
                            )
                            .item(
                                PopupMenuItem::new(format!(
                                    "Propriedades do Driver ({})...",
                                    driver.display_name()
                                ))
                                .icon(IconName::Info)
                                .on_click(move |_, window, cx| {
                                    d_drv_props.update(cx, |app, cx| {
                                        app.open_active_connection_tab(
                                            crate::connection_dialog::ConnectionModalTab::DriverProperties,
                                            window,
                                            cx,
                                        );
                                    });
                                }),
                            );
                        if caps.supports_ssl {
                            m = m.item(
                                PopupMenuItem::new("Rede & Segurança: SSL/TLS...")
                                    .icon(IconName::Lock)
                                    .on_click(move |_, window, cx| {
                                        d_ssl.update(cx, |app, cx| {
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
                            m = m.item(
                                PopupMenuItem::new("Rede & Segurança: Túnel SSH...")
                                    .icon(IconName::Globe)
                                    .on_click(move |_, window, cx| {
                                        d_ssh.update(cx, |app, cx| {
                                            app.open_active_connection_tab(
                                                crate::connection_dialog::ConnectionModalTab::Ssh,
                                                window,
                                                cx,
                                            );
                                        });
                                    }),
                            );
                        }
                        m = m.item(
                            PopupMenuItem::new("Drivers & Capacidades...")
                                .icon(IconName::Database)
                                .on_click(move |_, window, cx| {
                                    d_drivers.update(cx, |app, cx| {
                                        app.open_preferences_section(
                                            crate::preferences_modal::PreferencesSection::Drivers,
                                            window,
                                            cx,
                                        );
                                    });
                                }),
                        );
                        if is_connected {
                            m = m
                                .item(
                                    PopupMenuItem::new(format!("Desconectar ({conn_name})"))
                                        .icon(IconName::X)
                                        .on_click(move |_, _, cx| {
                                            d_disc.update(cx, |app, cx| {
                                                app.disconnect_connection(conn_id, cx);
                                            });
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new("Desconectar Todas")
                                        .icon(IconName::X)
                                        .on_click(move |_, _, cx| {
                                            d_disc_all.update(cx, |app, cx| {
                                                app.disconnect_all_connections(cx);
                                            });
                                        }),
                                );
                        }
                        m = m.separator().item(
                            PopupMenuItem::new("Atualizar Schema")
                                .icon(IconName::RefreshCw)
                                .disabled(!is_connected)
                                .on_click(move |_, _, cx| {
                                    d_refresh.update(cx, |app, cx| app.refresh_schema_action(cx));
                                }),
                        );
                        if caps.supports_ddl {
                            m = m.item(
                                PopupMenuItem::new("Nova Tabela...")
                                    .icon(IconName::Table)
                                    .disabled(read_only || block_ddl || !is_connected)
                                    .on_click(move |_, window, cx| {
                                        d_new_tbl.update(cx, |app, cx| {
                                            app.open_create_table_modal(window, cx);
                                        });
                                    }),
                            );
                        }
                        m = m
                            .separator()
                            .item(
                                PopupMenuItem::new("Diagrama ER")
                                    .icon(IconName::GitBranch)
                                    .on_click(move |_, window, cx| {
                                        d_erd.update(cx, |app, cx| {
                                            app.open_workbench_view(
                                                "Diagrama ER",
                                                BottomViewMode::Erd,
                                                window,
                                                cx,
                                            );
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new("Dashboard")
                                    .icon(IconName::Table)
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
                            .item(
                                PopupMenuItem::new("Comparar Schemas")
                                    .icon(IconName::GitBranch)
                                    .on_click(move |_, window, cx| {
                                        d_cmp.update(cx, |app, cx| {
                                            app.open_workbench_view(
                                                "Comparar Schemas",
                                                BottomViewMode::Compare,
                                                window,
                                                cx,
                                            );
                                        });
                                    }),
                            );
                        if caps.supports_sessions_view {
                            m = m.item(
                                PopupMenuItem::new("Sessões, Locks & Túneis SSH")
                                    .icon(IconName::List)
                                    .on_click(move |_, window, cx| {
                                        d_sess.update(cx, |app, cx| {
                                            app.open_workbench_view(
                                                "Sessões & Locks",
                                                BottomViewMode::Sessions,
                                                window,
                                                cx,
                                            );
                                        });
                                    }),
                            );
                        }
                        if caps.supports_ddl {
                            m = m.separator().item(
                                PopupMenuItem::new("Exportar DDL Completo do Schema")
                                    .icon(IconName::Code)
                                    .on_click(move |_, window, cx| {
                                        d_ddl.update(cx, |app, cx| {
                                            app.open_full_schema_ddl(window, cx);
                                        });
                                    }),
                            );
                        }
                        if is_connected && !read_only {
                            m = m.separator();
                            let d_analyze = app_db.clone();
                            let tbl_analyze = active_table.clone();
                            m = m.item(
                                PopupMenuItem::new("Manutenção: ANALYZE")
                                    .icon(IconName::Sparkles)
                                    .on_click(move |_, _, cx| {
                                        let tbl = tbl_analyze.clone();
                                        d_analyze.update(cx, |app, cx| {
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
                                let d_vac = app_db.clone();
                                let tbl_vac = active_table.clone();
                                let d_reidx = app_db.clone();
                                let tbl_reidx = active_table.clone();
                                m = m
                                    .item(
                                        PopupMenuItem::new("Manutenção: VACUUM")
                                            .icon(IconName::Sparkles)
                                            .on_click(move |_, _, cx| {
                                                let tbl = tbl_vac.clone();
                                                d_vac.update(cx, |app, cx| {
                                                    app.run_native_maintenance(
                                                        tbl,
                                                        ferrumdb_core::MaintenanceAction::Vacuum,
                                                        cx,
                                                    );
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new("Manutenção: REINDEX")
                                            .icon(IconName::RefreshCw)
                                            .on_click(move |_, _, cx| {
                                                let tbl = tbl_reidx.clone();
                                                d_reidx.update(cx, |app, cx| {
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
                                let d_opt = app_db.clone();
                                let tbl_opt = active_table.clone();
                                m = m.item(
                                    PopupMenuItem::new("Manutenção: OPTIMIZE TABLE")
                                        .icon(IconName::Sparkles)
                                        .on_click(move |_, _, cx| {
                                            let tbl = tbl_opt.clone();
                                            d_opt.update(cx, |app, cx| {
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
                                let d_grants = app_db.clone();
                                m = m.item(
                                    PopupMenuItem::new(format!(
                                        "Permissões / Grants ({tbl_grants})"
                                    ))
                                    .icon(IconName::ShieldAlert)
                                    .on_click(move |_, _, cx| {
                                        let tbl = tbl_grants.clone();
                                        d_grants.update(cx, |app, cx| {
                                            app.inspect_table_grants(&tbl, cx);
                                        });
                                    }),
                                );
                            }
                        }
                        if caps.supports_transactions {
                            m = m
                                .separator()
                                .item(
                                    PopupMenuItem::new("Commit Transação")
                                        .icon(IconName::Check)
                                        .disabled(!is_connected)
                                        .on_click(move |_, _, cx| {
                                            d_commit.update(cx, |app, cx| {
                                                app.commit_transaction(cx);
                                            });
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new("Rollback Transação")
                                        .icon(IconName::Undo)
                                        .disabled(!is_connected)
                                        .on_click(move |_, _, cx| {
                                            d_rb.update(cx, |app, cx| {
                                                app.rollback_transaction(cx);
                                            });
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new("Alternar Auto-commit")
                                        .icon(IconName::RefreshCw)
                                        .disabled(!is_connected)
                                        .on_click(move |_, _, cx| {
                                            d_ac.update(cx, |app, cx| app.toggle_auto_commit(cx));
                                        }),
                                );
                        }
                        m
                    } else {
                        let d_new_conn = app_db.clone();
                        let d_drivers = app_db.clone();
                        m.item(
                            PopupMenuItem::new("Nova Conexão...")
                                .icon(IconName::Database)
                                .on_click(move |_, _, cx| {
                                    d_new_conn.update(cx, |app, cx| app.open_connection_form(cx));
                                }),
                        )
                        .item(
                            PopupMenuItem::new("Drivers & Capacidades...")
                                .icon(IconName::Info)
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
                    }
                }),
        )
        .child(
            Button::new("menu-janela-btn")
                .ghost()
                .small()
                .label("Janela")
                .dropdown_menu(move |menu, _, _| {
                    let w1 = app_win.clone();
                    let w2 = app_win.clone();
                    let w3 = app_win.clone();
                    let w4 = app_win.clone();
                    let w5 = app_win.clone();
                    menu.item(
                        PopupMenuItem::new("Histórico SQL (Ctrl+H)")
                            .icon(IconName::Clock)
                            .on_click(move |_, _, cx| {
                                w1.update(cx, |app, cx| app.toggle_history_panel(cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new("Snippets / Bookmarks (Ctrl+B)")
                            .icon(IconName::Bookmark)
                            .on_click(move |_, _, cx| {
                                w2.update(cx, |app, cx| app.toggle_snippets_panel(cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new("Buscar Objetos (Ctrl+K)")
                            .icon(IconName::Search)
                            .on_click(move |_, window, cx| {
                                w3.update(cx, |app, cx| app.open_quick_search(window, cx));
                            }),
                    )
                    .item({
                        let wt = app_win.clone();
                        PopupMenuItem::new("Tarefas / Monitor de Jobs")
                            .icon(IconName::List)
                            .on_click(move |_, window, cx| {
                                wt.update(cx, |app, cx| {
                                    app.open_workbench_view(
                                        "Tarefas",
                                        BottomViewMode::Tasks,
                                        window,
                                        cx,
                                    )
                                });
                            })
                    })
                    .separator()
                    .item({
                        let wl1 = app_win.clone();
                        PopupMenuItem::new("Layout: Padrão").on_click(move |_, _, cx| {
                            wl1.update(cx, |app, cx| {
                                app.apply_layout_preset(
                                    ferrumdb_core::WorkbenchLayoutPreset::Standard,
                                    cx,
                                )
                            });
                        })
                    })
                    .item({
                        let wl2 = app_win.clone();
                        PopupMenuItem::new("Layout: Foco SQL").on_click(move |_, _, cx| {
                            wl2.update(cx, |app, cx| {
                                app.apply_layout_preset(
                                    ferrumdb_core::WorkbenchLayoutPreset::SqlFocus,
                                    cx,
                                )
                            });
                        })
                    })
                    .item({
                        let wl3 = app_win.clone();
                        PopupMenuItem::new("Layout: Foco Dados").on_click(move |_, _, cx| {
                            wl3.update(cx, |app, cx| {
                                app.apply_layout_preset(
                                    ferrumdb_core::WorkbenchLayoutPreset::DataFocus,
                                    cx,
                                )
                            });
                        })
                    })
                    .item({
                        let wl4 = app_win.clone();
                        PopupMenuItem::new("Layout: Observabilidade").on_click(move |_, _, cx| {
                            wl4.update(cx, |app, cx| {
                                app.apply_layout_preset(
                                    ferrumdb_core::WorkbenchLayoutPreset::Observability,
                                    cx,
                                )
                            });
                        })
                    })
                    .separator()
                    .item(
                        PopupMenuItem::new("Alternar Tema Claro/Escuro")
                            .icon(IconName::SunMoon)
                            .on_click(move |_, _, cx| {
                                w4.update(cx, |app, cx| app.toggle_theme(cx));
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new("Preferências...")
                            .icon(IconName::Settings)
                            .on_click(move |_, window, cx| {
                                w5.update(cx, |app, cx| app.open_preferences_modal(window, cx));
                            }),
                    )
                }),
        )
        .child(
            Button::new("menu-ajuda-btn")
                .ghost()
                .small()
                .label("Ajuda")
                .dropdown_menu(move |menu, _, _| {
                    let h1 = app_help.clone();
                    let h2 = app_help.clone();
                    let h3 = app_help.clone();
                    let h4 = app_help.clone();
                    let h5 = app_help.clone();
                    menu.item(
                        PopupMenuItem::new("Atalhos de Teclado")
                            .icon(IconName::Info)
                            .on_click(move |_, _, cx| {
                                h1.update(cx, |app, cx| {
                                    app.status_message = "Atalhos: Ctrl+Enter (Executar) | Alt+X (Script) | Ctrl+Shift+F (Formatar) | Ctrl+K (Buscar) | Ctrl+H (Histórico) | Ctrl+B (Snippets)".to_string();
                                    cx.notify();
                                });
                            }),
                    )
                    .item(
                        PopupMenuItem::new("Coletar informações de diagnóstico")
                            .icon(IconName::FileText)
                            .on_click(move |_, window, cx| {
                                h3.update(cx, |app, cx| app.collect_diagnostic_info(window, cx));
                            }),
                    )
                    .item({
                        let he = app_help.clone();
                        PopupMenuItem::new("Log de Erros")
                            .icon(IconName::ShieldAlert)
                            .on_click(move |_, _, cx| {
                                he.update(cx, |app, cx| app.open_error_log_view(cx));
                            })
                    })
                    .item({
                        let hc = app_help.clone();
                        PopupMenuItem::new("Ajuda Contextual & Capacidades")
                            .icon(IconName::Info)
                            .on_click(move |_, _, cx| {
                                hc.update(cx, |app, cx| app.open_contextual_help(cx));
                            })
                    })
                    .separator()
                    .item(
                        PopupMenuItem::new("Limpar histórico...")
                            .icon(IconName::Trash)
                            .on_click(move |_, _, cx| {
                                h4.update(cx, |app, cx| app.clear_history(cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new("Redefinir configurações...")
                            .icon(IconName::Undo2)
                            .on_click(move |_, window, cx| {
                                h5.update(cx, |app, cx| app.reset_user_settings(window, cx));
                            }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new("Sobre o FerrumDB")
                            .icon(IconName::Database)
                            .on_click(move |_, _, cx| {
                                h2.update(cx, |app, cx| {
                                    app.status_message = "FerrumDB v0.1.0 — Cliente SQL multi-banco em Rust + GPUI".to_string();
                                    cx.notify();
                                });
                            }),
                    )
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
