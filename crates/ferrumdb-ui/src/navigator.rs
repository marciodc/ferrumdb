use crate::app::{
    BottomViewMode, ConnectionNavCache, FerrumDbApp, NavObjectKind, SidebarTab,
};
use ferrumdb_core::{
    ColumnInfo, ConnectionConfig, ConnectionId, DriverKind, ForeignKeyInfo, IndexInfo,
    ProjectBookmark, SchemaInfo, SqlSnippet, TableInfo,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::scroll::{ScrollableElement as _, ScrollbarAxis};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme as _, Icon, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::{HashMap, HashSet};

fn is_system_schema_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    matches!(
        lower.as_str(),
        "pg_catalog"
            | "information_schema"
            | "pg_toast"
            | "mysql"
            | "sys"
            | "performance_schema"
            | "sqlite_master"
    ) || lower.starts_with("pg_temp_")
        || lower.starts_with("pg_toast_temp_")
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    if !p.iter().any(|&c| c == '*' || c == '%' || c == '?') {
        let p_str: String = p.into_iter().collect();
        let t_str: String = t.into_iter().collect();
        return t_str.contains(&p_str);
    }
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_pi, mut star_ti) = (None, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && (p[pi] == '*' || p[pi] == '%') {
            star_pi = Some(pi);
            star_ti = ti;
            pi += 1;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }
    while pi < p.len() && (p[pi] == '*' || p[pi] == '%') {
        pi += 1;
    }
    pi == p.len()
}

fn matches_object_filter(name: &str, include: &[String], exclude: &[String]) -> bool {
    if !include.is_empty() && !include.iter().any(|p| wildcard_match(p, name)) {
        return false;
    }
    if exclude.iter().any(|p| wildcard_match(p, name)) {
        return false;
    }
    true
}

/// Renders the left-hand DBeaver-style Database Navigator tree.
#[allow(clippy::too_many_arguments)]
pub fn render_navigator(
    sidebar_tab: SidebarTab,
    nav_tables_expanded: bool,
    nav_views_expanded: bool,
    nav_objects: &HashMap<NavObjectKind, Vec<String>>,
    nav_expanded: &HashSet<NavObjectKind>,
    nav_expanded_connections: &HashSet<ConnectionId>,
    nav_tree_collapsed: &HashSet<String>,
    nav_selected_key: Option<&str>,
    nav_scroll_handle: &ScrollHandle,
    projects_scroll_handle: &ScrollHandle,
    connected_connections: &HashSet<ConnectionId>,
    connecting_connections: &HashSet<ConnectionId>,
    nav_cache: &HashMap<ConnectionId, ConnectionNavCache>,
    db_nav_cache: &HashMap<(ConnectionId, String), ConnectionNavCache>,
    closed_databases: &HashSet<(ConnectionId, String)>,
    available_databases: &HashMap<ConnectionId, Vec<String>>,
    projects: &[String],
    active_project: &str,
    projects_expanded: &HashSet<String>,
    snippets: &[SqlSnippet],
    bookmarks: &[ProjectBookmark],
    script_titles: &[(usize, String, String)],
    connections: &[ConnectionConfig],
    active_connection: ConnectionId,
    schemas: &[SchemaInfo],
    active_schema: Option<&str>,
    tables: &[TableInfo],
    table_filter: &Entity<InputState>,
    filter_text: &str,
    expanded_columns: &HashMap<String, Vec<ColumnInfo>>,
    expanded_table_meta: &HashMap<String, (Vec<IndexInfo>, Vec<ForeignKeyInfo>)>,
    nav_only_connected: bool,
    nav_link_editor: bool,
    nav_show_table_sizes: bool,
    nav_sort_alphabetical: bool,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let bg_sidebar = theme.sidebar;
    let bg_main = theme.background;
    let hover_bg = theme.accent;
    let active_bg = theme.accent;
    let border_color = theme.border;
    let app_entity = cx.entity().clone();
    let locale = crate::app::current_locale(cx);

    let active_conn_cfg = connections.iter().find(|c| c.id == active_connection);
    let hide_system_schemas = active_conn_cfg
        .is_some_and(|c| c.navigator_view == ferrumdb_core::NavigatorViewMode::Simple);
    let filter_inc: Vec<String> = active_conn_cfg
        .map(|c| c.filter_include.clone())
        .unwrap_or_default();
    let filter_exc: Vec<String> = active_conn_cfg
        .map(|c| c.filter_exclude.clone())
        .unwrap_or_default();

    let filter_lower = filter_text.trim().to_lowercase();
    let mut table_items = Vec::new();
    let mut view_items = Vec::new();
    let mut filtered_tables: Vec<(usize, &TableInfo)> = tables
        .iter()
        .enumerate()
        .filter(|(_, tbl)| {
            (filter_lower.is_empty() || tbl.name.to_lowercase().contains(&filter_lower))
                && matches_object_filter(&tbl.name, &filter_inc, &filter_exc)
        })
        .collect();
    if nav_sort_alphabetical {
        filtered_tables.sort_by(|(_, a), (_, b)| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
        });
    }
    for (idx, tbl) in filtered_tables {
        let is_view = tbl.is_view;
        let table_size_label = if nav_show_table_sizes {
            tbl.size_bytes.map(format_table_size)
        } else {
            None
        };
        let table_name = tbl.name.clone();
        let toggle_name = table_name.clone();
        let query_for_table = match active_schema {
            Some(s) if s != "main" => {
                format!("SELECT * FROM \"{s}\".\"{table_name}\" LIMIT 100;")
            }
            _ => format!("SELECT * FROM \"{table_name}\" LIMIT 100;"),
        };
        let menu_table = table_name.clone();
            let preview_table = table_name.clone();
            let menu_query = query_for_table.clone();
            let menu_app = app_entity.clone();
            let cols = expanded_columns.get(&table_name).cloned();
            let is_expanded = cols.is_some();
            let tbl_sel_key = format!("tbl:{table_name}");
            let is_tbl_selected = nav_selected_key == Some(tbl_sel_key.as_str());

            let item = div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .px_2()
                        .py_0p5()
                        .rounded_sm()
                        .when(is_tbl_selected, |el| el.bg(active_bg))
                        .hover(move |s| s.bg(hover_bg))
                        .child(
                            div()
                                .id(("nav-toggle", idx))
                                .w_4()
                                .flex_shrink_0()
                                .text_sm()
                                .text_color(muted)
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.toggle_table_columns(&toggle_name, cx);
                                }))
                                .child(if is_expanded { "▾" } else { "▸" }),
                        )
                        .child(
                            div()
                                .id(("nav-table", idx))
                                .flex_grow(1.0)
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .text_sm()
                                .whitespace_nowrap()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                                    let selection_changed = this.nav_selected_key.as_deref()
                                        != Some(tbl_sel_key.as_str());
                                    this.nav_selected_key = Some(tbl_sel_key.clone());
                                    if this.is_nav_double_click(&tbl_sel_key, event) {
                                        this.open_table_preview(
                                            preview_table.clone(),
                                            query_for_table.clone(),
                                            window,
                                            cx,
                                        );
                                    } else if selection_changed {
                                        cx.notify();
                                    }
                                }))
                                .child(
                                    Icon::new(if tbl.is_view {
                                        IconName::Eye
                                    } else {
                                        IconName::Table
                                    })
                                    .flex_shrink_0()
                                    .text_color(if tbl.is_view {
                                        rgb(0x0ea5e9)
                                    } else {
                                        rgb(0x0284c7)
                                    }),
                                )
                                .child(table_name.clone()),
                        )
                        .context_menu(move |menu, window, cx| {
                            let tbl_view = menu_table.clone();
                            let tbl_struct = menu_table.clone();
                            let tbl_count = menu_table.clone();
                            let tbl_sel = menu_table.clone();
                            let tbl_ins = menu_table.clone();
                            let tbl_copy = menu_table.clone();
                            let tbl_ddl = menu_table.clone();
                            let tbl_trunc = menu_table.clone();
                            let tbl_drop = menu_table.clone();
                            let q = menu_query.clone();
                            let e1 = menu_app.clone();
                            let e2 = menu_app.clone();
                            let e3 = menu_app.clone();
                            let e4 = menu_app.clone();
                            let e5 = menu_app.clone();
                            let e6 = menu_app.clone();
                            let e7 = menu_app.clone();
                            let e8 = menu_app.clone();
                            let e9 = menu_app.clone();
                            let e10 = menu_app.clone();
                            let is_nosql_menu = menu_app
                                .read(cx)
                                .active_connection()
                                .is_some_and(|c| c.driver.is_nosql());
                            let is_ro_menu = menu_app
                                .read(cx)
                                .active_connection()
                                .is_some_and(|c| c.read_only);
                            if is_nosql_menu {
                                let a_bm = menu_app.clone();
                                let t_bm = menu_table.clone();
                                let a_ref = menu_app.clone();
                                return menu
                                    .item(
                                        PopupMenuItem::new(format!("Ver Dados ({tbl_view})"))
                                            .icon(IconName::Table)
                                            .on_click(move |_, window, cx| {
                                                e1.update(cx, |app, cx| {
                                                    app.open_table_preview(
                                                        tbl_view.clone(),
                                                        q.clone(),
                                                        window,
                                                        cx,
                                                    );
                                                });
                                            }),
                                    )
                                    .separator()
                                    .item(
                                        PopupMenuItem::new("Copiar Nome")
                                            .icon(IconName::Copy)
                                            .on_click(move |_, _, cx| {
                                                e6.update(cx, |app, cx| {
                                                    app.copy_text_to_clipboard(
                                                        tbl_copy.clone(),
                                                        "Nome copiado",
                                                        cx,
                                                    );
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new("Adicionar aos Bookmarks")
                                            .icon(IconName::Bookmark)
                                            .on_click(move |_, _, cx| {
                                                a_bm.update(cx, |app, cx| {
                                                    app.add_table_bookmark(&t_bm, cx);
                                                });
                                            }),
                                    )
                                    .when(!is_ro_menu, |m| {
                                        m.separator().item(
                                            PopupMenuItem::new("Excluir")
                                                .icon(IconName::Trash)
                                                .on_click(move |_, _, cx| {
                                                    e10.update(cx, |app, cx| {
                                                        app.drop_table(&tbl_drop, cx);
                                                    });
                                                }),
                                        )
                                    })
                                    .separator()
                                    .item(
                                        PopupMenuItem::new("Atualizar (F5)")
                                            .icon(IconName::RefreshCw)
                                            .on_click(move |_, _, cx| {
                                                a_ref.update(cx, |app, cx| {
                                                    app.refresh_schema_action(cx);
                                                });
                                            }),
                                    );
                            }
                            menu.submenu_with_icon(
                                Some(Icon::new(IconName::Code)),
                                "Editor SQL",
                                window,
                                cx,
                                move |sub, _, cx| {
                                    crate::toolbar::add_sql_open_menu_items(
                                        sub,
                                        e7.clone(),
                                        crate::app::current_locale(cx),
                                    )
                                },
                            )
                            .item(
                                PopupMenuItem::new(format!("Ver Dados ({tbl_view})"))
                                    .icon(IconName::Table)
                                    .on_click(move |_, window, cx| {
                                        e1.update(cx, |app, cx| {
                                            app.open_table_preview(
                                                tbl_view.clone(),
                                                q.clone(),
                                                window,
                                                cx,
                                            );
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new("Ver Estrutura / DDL")
                                    .icon(IconName::Code)
                                    .on_click(move |_, _, cx| {
                                        e2.update(cx, |app, cx| {
                                            app.inspect_table_structure(&tbl_struct, cx);
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new("Contar Registros (COUNT)")
                                    .icon(IconName::Hash)
                                    .on_click(move |_, _, cx| {
                                        e3.update(cx, |app, cx| {
                                            app.count_table_rows(&tbl_count, cx);
                                        });
                                    }),
                            )
                            .separator()
                            .item({
                                let a_imp = menu_app.clone();
                                PopupMenuItem::new("Importar Dados (CSV)...")
                                    .icon(IconName::FileSpreadsheet)
                                    .on_click(move |_, window, cx| {
                                        a_imp.update(cx, |app, cx| {
                                            app.import_csv_file(window, cx);
                                        });
                                    })
                            })
                            .submenu_with_icon(
                                Some(Icon::new(IconName::Code)),
                                "Gerar SQL",
                                window,
                                cx,
                                move |sub, _, _| {
                                    let s1 = e4.clone();
                                    let s2 = e5.clone();
                                    let s3 = e8.clone();
                                    let s4 = e4.clone();
                                    let s5 = e5.clone();
                                    let s6 = e4.clone();
                                    let n1 = tbl_sel.clone();
                                    let n2 = tbl_ins.clone();
                                    let n3 = tbl_ddl.clone();
                                    let n4 = tbl_sel.clone();
                                    let n5 = tbl_ins.clone();
                                    let n6 = tbl_sel.clone();
                                    sub.item(
                                        PopupMenuItem::new("SELECT")
                                            .icon(IconName::Play)
                                            .on_click(move |_, window, cx| {
                                                s1.update(cx, |app, cx| {
                                                    app.open_table_sql_template_by_name(
                                                        &n1, false, window, cx,
                                                    );
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new("INSERT")
                                            .icon(IconName::Plus)
                                            .on_click(move |_, window, cx| {
                                                s2.update(cx, |app, cx| {
                                                    app.open_table_sql_template_by_name(
                                                        &n2, true, window, cx,
                                                    );
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new("UPDATE")
                                            .icon(IconName::Pencil)
                                            .on_click(move |_, window, cx| {
                                                s4.update(cx, |app, cx| {
                                                    app.open_update_delete_template_for_table(
                                                        &n4, false, window, cx,
                                                    );
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new("DELETE")
                                            .icon(IconName::Trash)
                                            .on_click(move |_, window, cx| {
                                                s5.update(cx, |app, cx| {
                                                    app.open_update_delete_template_for_table(
                                                        &n5, true, window, cx,
                                                    );
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new("MERGE")
                                            .icon(IconName::RefreshCw)
                                            .on_click(move |_, window, cx| {
                                                s6.update(cx, |app, cx| {
                                                    app.open_merge_template_for_table(
                                                        &n6, window, cx,
                                                    );
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new("DDL (CREATE TABLE)")
                                            .icon(IconName::Code)
                                            .on_click(move |_, _, cx| {
                                                s3.update(cx, |app, cx| {
                                                    app.copy_table_ddl(&n3, cx);
                                                });
                                            }),
                                    )
                                },
                            )
                            .separator()
                            .item(
                                PopupMenuItem::new("Copiar Nome")
                                    .icon(IconName::Copy)
                                    .on_click(move |_, _, cx| {
                                        e6.update(cx, |app, cx| {
                                            app.copy_text_to_clipboard(
                                                tbl_copy.clone(),
                                                "Nome da tabela copiado",
                                                cx,
                                            );
                                        });
                                    }),
                            )
                            .item({
                                let a_q = menu_app.clone();
                                let t_q = menu_table.clone();
                                PopupMenuItem::new("Copiar Nome Qualificado")
                                    .icon(IconName::Copy)
                                    .on_click(move |_, _, cx| {
                                        a_q.update(cx, |app, cx| {
                                            let full = match app.active_schema.as_deref() {
                                                Some(s) if !s.is_empty() && s != "main" => {
                                                    format!("{s}.{t_q}")
                                                }
                                                _ => t_q.clone(),
                                            };
                                            app.copy_text_to_clipboard(
                                                full,
                                                "Nome qualificado copiado",
                                                cx,
                                            );
                                        });
                                    })
                            })
                            .item({
                                let a_bm = menu_app.clone();
                                let t_bm = menu_table.clone();
                                PopupMenuItem::new("Adicionar aos Bookmarks")
                                    .icon(IconName::Bookmark)
                                    .on_click(move |_, _, cx| {
                                        a_bm.update(cx, |app, cx| {
                                            app.add_table_bookmark(&t_bm, cx);
                                        });
                                    })
                            })
                            .separator()
                            .submenu_with_icon(
                                Some(Icon::new(IconName::ListFilter)),
                                "Filtro",
                                window,
                                cx,
                                {
                                    let a_flt = menu_app.clone();
                                    let t_flt = menu_table.clone();
                                    move |sub, _, _| {
                                        let a1 = a_flt.clone();
                                        let a2 = a_flt.clone();
                                        let a3 = a_flt.clone();
                                        let t1 = t_flt.clone();
                                        let t2 = t_flt.clone();
                                        sub.item(
                                            PopupMenuItem::new("Ocultar esta tabela")
                                                .on_click(move |_, _, cx| {
                                                    a1.update(cx, |app, cx| {
                                                        app.add_nav_filter_exclude(&t1, cx);
                                                    });
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new("Mostrar apenas esta tabela")
                                                .on_click(move |_, _, cx| {
                                                    a2.update(cx, |app, cx| {
                                                        app.add_nav_filter_include(&t2, cx);
                                                    });
                                                }),
                                        )
                                        .separator()
                                        .item(
                                            PopupMenuItem::new("Limpar filtros de objeto")
                                                .on_click(move |_, _, cx| {
                                                    a3.update(cx, |app, cx| {
                                                        app.clear_nav_object_filters(cx);
                                                    });
                                                }),
                                        )
                                    }
                                },
                            )
                            .when(
                                !is_view
                                    && !menu_app
                                        .read(cx)
                                        .active_connection()
                                        .is_some_and(|c| c.read_only),
                                |m| {
                                    let a_ren = menu_app.clone();
                                    let t_ren = menu_table.clone();
                                    let tbl_seed = menu_table.clone();
                                    let seed_app = menu_app.clone();
                                    m.submenu_with_icon(
                                        Some(Icon::new(IconName::Sparkles)),
                                        "Gerar Dados (Seed)",
                                        window,
                                        cx,
                                        move |mut sub, _, _| {
                                            for count in [10usize, 50, 100, 500] {
                                                let sa = seed_app.clone();
                                                let st = tbl_seed.clone();
                                                sub = sub.item(
                                                    PopupMenuItem::new(format!("{count} linhas"))
                                                        .on_click(move |_, window, cx| {
                                                            sa.update(cx, |app, cx| {
                                                                app.generate_seed_sql_for_table(
                                                                    &st, count, window, cx,
                                                                );
                                                            });
                                                        }),
                                                );
                                            }
                                            sub
                                        },
                                    )
                                    .item(
                                        PopupMenuItem::new("Renomear Tabela (F2)")
                                            .icon(IconName::Pencil)
                                            .on_click(move |_, window, cx| {
                                                a_ren.update(cx, |app, cx| {
                                                    app.start_rename_table(&t_ren, window, cx);
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new("Truncar Tabela")
                                            .icon(IconName::Trash)
                                            .on_click(move |_, _, cx| {
                                                e9.update(cx, |app, cx| {
                                                    app.truncate_table(&tbl_trunc, cx);
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new("Excluir Tabela (DROP)")
                                            .icon(IconName::Trash)
                                            .on_click(move |_, _, cx| {
                                                e10.update(cx, |app, cx| {
                                                    app.drop_table(&tbl_drop, cx);
                                                });
                                            }),
                                    )
                                },
                            )
                            .when(
                                is_view
                                    && !menu_app
                                        .read(cx)
                                        .active_connection()
                                        .is_some_and(|c| c.read_only),
                                |m| {
                                    let a_dv = menu_app.clone();
                                    let v_dv = menu_table.clone();
                                    m.item(
                                        PopupMenuItem::new("Excluir View (DROP VIEW)")
                                            .icon(IconName::Trash)
                                            .on_click(move |_, _, cx| {
                                                a_dv.update(cx, |app, cx| {
                                                    app.drop_view(&v_dv, cx);
                                                });
                                            }),
                                    )
                                },
                            )
                            .when(!is_view, |m| {
                                let a_m1 = menu_app.clone();
                                let t_m1 = menu_table.clone();
                                let a_tr = menu_app.clone();
                                let t_tr = menu_table.clone();
                                let block_export = menu_app
                                    .read(cx)
                                    .active_connection()
                                    .is_some_and(|c| c.block_export);
                                m.separator()
                                    .when(!block_export, |m| {
                                        m.item(
                                            PopupMenuItem::new("Transferir Dados...")
                                                .icon(IconName::ArrowRightLeft)
                                                .on_click(move |_, window, cx| {
                                                    a_tr.update(cx, |app, cx| {
                                                        app.open_transfer_modal_for_table(
                                                            &t_tr, window, cx,
                                                        );
                                                    });
                                                }),
                                        )
                                    })
                                    .item(
                                    PopupMenuItem::new(ferrumdb_core::t(
                                        crate::app::current_locale(cx),
                                        "nav.ctx.maint_analyze",
                                    ))
                                        .icon(IconName::Sparkles)
                                        .on_click(move |_, _, cx| {
                                            a_m1.update(cx, |app, cx| {
                                                app.run_native_maintenance(
                                                    Some(t_m1.clone()),
                                                    ferrumdb_core::MaintenanceAction::Analyze,
                                                    cx,
                                                );
                                            });
                                        }),
                                )
                            })
                            .when(
                                !matches!(
                                    menu_app.read(cx).active_connection().map(|c| &c.driver),
                                    Some(DriverKind::Sqlite)
                                ),
                                |m| {
                                    let a_m2 = menu_app.clone();
                                    let t_m2 = menu_table.clone();
                                    m.item(
                                        PopupMenuItem::new(ferrumdb_core::t(
                                            crate::app::current_locale(cx),
                                            "nav.ctx.view_grants",
                                        ))
                                            .icon(IconName::ShieldAlert)
                                            .on_click(move |_, _, cx| {
                                                a_m2.update(cx, |app, cx| {
                                                    app.inspect_table_grants(&t_m2, cx);
                                                });
                                            }),
                                    )
                                },
                            )
                            .separator()
                            .item({
                                let a_ref = menu_app.clone();
                                PopupMenuItem::new("Atualizar (F5)")
                                    .icon(IconName::RefreshCw)
                                    .on_click(move |_, _, cx| {
                                        a_ref.update(cx, |app, cx| {
                                            app.refresh_schema_action(cx);
                                        });
                                    })
                            })
                        })
                        .when_some(table_size_label, |el, size_label| {
                            el.child(
                                div()
                                    .flex_shrink_0()
                                    .px_1()
                                    .border_1()
                                    .border_color(border_color)
                                    .rounded_xs()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(size_label),
                            )
                        }),
                )
                .when_some(cols, |parent, column_list| {
                    let col_count = column_list.len();
                    let pk_cols: Vec<_> = column_list
                        .iter()
                        .filter(|c| c.is_primary_key)
                        .cloned()
                        .collect();
                    let pk_count = pk_cols.len();
                    let cols_closed_key = format!("tbl-cols-closed:{table_name}");
                    let cols_open = !nav_tree_collapsed.contains(&cols_closed_key);
                    let keys_open_key = format!("tbl-keys-open:{table_name}");
                    let keys_open = nav_tree_collapsed.contains(&keys_open_key);
                    let fks_open_key = format!("tbl-fks-open:{table_name}");
                    let fks_open = nav_tree_collapsed.contains(&fks_open_key);
                    let idxs_open_key = format!("tbl-idxs-open:{table_name}");
                    let idxs_open = nav_tree_collapsed.contains(&idxs_open_key);
                    let (tbl_idxs, tbl_fks) = expanded_table_meta
                        .get(&table_name)
                        .cloned()
                        .unwrap_or_default();
                    let fk_count = tbl_fks.len();
                    let idx_count = tbl_idxs.len();
                    parent.child(
                        div()
                            .flex()
                            .flex_col()
                            .pl_5()
                            .child(
                                div()
                                    .id(("nav-tbl-cols", idx))
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .text_sm()
                                    .text_color(muted)
                                    .py_0p5()
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !this.nav_tree_collapsed.remove(&cols_closed_key) {
                                            this.nav_tree_collapsed.insert(cols_closed_key.clone());
                                        }
                                        cx.notify();
                                    }))
                                    .child(if cols_open { "▾" } else { "▸" })
                                    .child(Icon::new(IconName::Columns3).size_3p5().text_color(rgb(0x0284c7)))
                                    .child(format!("Colunas ({col_count})")),
                            )
                            .when(cols_open, |d| {
                                d.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .pl_3()
                                        .children(column_list.into_iter().enumerate().map(|(ci, col)| {
                                            let col_copy = col.name.clone();
                                            let col_app = app_entity.clone();
                                            div()
                                                .id(("nav-col-item", idx * 1000 + ci))
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap_3()
                                                .pr_2()
                                                .py_0p5()
                                                .text_sm()
                                                .whitespace_nowrap()
                                                .text_color(muted)
                                                .context_menu(move |menu, _, _| {
                                                    let a = col_app.clone();
                                                    let cname = col_copy.clone();
                                                    menu.item(
                                                        PopupMenuItem::new("Copiar Nome")
                                                            .icon(IconName::Copy)
                                                            .on_click(move |_, _, cx| {
                                                                a.update(cx, |app, cx| {
                                                                    app.copy_text_to_clipboard(
                                                                        cname.clone(),
                                                                        "Nome da coluna copiado",
                                                                        cx,
                                                                    );
                                                                });
                                                            }),
                                                    )
                                                })
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap_1()
                                                        .child(
                                                            Icon::new(if col.is_primary_key {
                                                                IconName::KeyRound
                                                            } else {
                                                                IconName::Columns3
                                                            })
                                                            .flex_shrink_0(),
                                                        )
                                                        .child(col.name),
                                                )
                                                .child(col.type_name)
                                        })),
                                )
                            })
                            .child(
                                div()
                                    .id(("nav-tbl-keys", idx))
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .text_sm()
                                    .text_color(muted)
                                    .py_0p5()
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !this.nav_tree_collapsed.remove(&keys_open_key) {
                                            this.nav_tree_collapsed.insert(keys_open_key.clone());
                                        }
                                        cx.notify();
                                    }))
                                    .child(if keys_open { "▾" } else { "▸" })
                                    .child(Icon::new(IconName::KeyRound).size_3p5().text_color(rgb(0x7c3aed)))
                                    .child(format!("Chaves ({pk_count})")),
                            )
                            .when(keys_open, |d| {
                                d.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .pl_3()
                                        .children(pk_cols.clone().into_iter().map(|pk| {
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .py_0p5()
                                                .text_sm()
                                                .whitespace_nowrap()
                                                .text_color(muted)
                                                .child(
                                                    Icon::new(IconName::KeyRound).flex_shrink_0(),
                                                )
                                                .child(format!("PRIMARY KEY ({})", pk.name))
                                        })),
                                )
                            })
                            .child(
                                div()
                                    .id(("nav-tbl-fks", idx))
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .text_sm()
                                    .text_color(muted)
                                    .py_0p5()
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !this.nav_tree_collapsed.remove(&fks_open_key) {
                                            this.nav_tree_collapsed.insert(fks_open_key.clone());
                                        }
                                        cx.notify();
                                    }))
                                    .child(if fks_open { "▾" } else { "▸" })
                                    .child(Icon::new(IconName::GitBranch).size_3p5().text_color(rgb(0x7c3aed)))
                                    .child(format!("Chaves Estrangeiras ({fk_count})")),
                            )
                            .when(fks_open, |d| {
                                d.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .pl_3()
                                        .children(tbl_fks.clone().into_iter().map(|fk| {
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .py_0p5()
                                                .text_sm()
                                                .whitespace_nowrap()
                                                .text_color(muted)
                                                .child(
                                                    Icon::new(IconName::GitBranch).flex_shrink_0(),
                                                )
                                                .child(format!(
                                                    "{} → {}({})",
                                                    fk.columns.join(", "),
                                                    fk.referenced_table,
                                                    fk.referenced_columns.join(", ")
                                                ))
                                        })),
                                )
                            })
                            .child(
                                div()
                                    .id(("nav-tbl-idxs", idx))
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .text_sm()
                                    .text_color(muted)
                                    .py_0p5()
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !this.nav_tree_collapsed.remove(&idxs_open_key) {
                                            this.nav_tree_collapsed.insert(idxs_open_key.clone());
                                        }
                                        cx.notify();
                                    }))
                                    .child(if idxs_open { "▾" } else { "▸" })
                                    .child(Icon::new(IconName::ListFilter).size_3p5().text_color(rgb(0x059669)))
                                    .child(ferrumdb_core::tf(
                                        crate::app::current_locale(cx),
                                        "nav.tree.indexes_count",
                                        &[("count", &idx_count.to_string())],
                                    )),
                            )
                            .when(idxs_open, |d| {
                                d.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .pl_3()
                                        .children(tbl_idxs.clone().into_iter().map(|ix| {
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .py_0p5()
                                                .text_sm()
                                                .whitespace_nowrap()
                                                .text_color(muted)
                                                .child(
                                                    Icon::new(IconName::ListFilter).flex_shrink_0(),
                                                )
                                                .child(format!(
                                                    "{} ({})",
                                                    ix.name,
                                                    ix.columns.join(", ")
                                                ))
                                        })),
                                )
                            })
                            .child({
                                let cons_open_key = format!("tbl-cons-open:{table_name}");
                                let cons_open = nav_tree_collapsed.contains(&cons_open_key);
                                let mut cons_items: Vec<String> = Vec::new();
                                if !pk_cols.is_empty() {
                                    let pk_names: Vec<_> =
                                        pk_cols.iter().map(|c| c.name.clone()).collect();
                                    cons_items.push(format!("PK ({})", pk_names.join(", ")));
                                }
                                for fk in &tbl_fks {
                                    cons_items.push(format!(
                                        "FK {} → {}",
                                        fk.columns.join(", "),
                                        fk.referenced_table
                                    ));
                                }
                                for ix in tbl_idxs.iter().filter(|i| i.unique) {
                                    cons_items.push(format!(
                                        "UQ {} ({})",
                                        ix.name,
                                        ix.columns.join(", ")
                                    ));
                                }
                                let cons_count = cons_items.len();
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .id(("nav-tbl-cons", idx))
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .text_sm()
                                            .text_color(muted)
                                            .py_0p5()
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if !this.nav_tree_collapsed.remove(&cons_open_key) {
                                                    this.nav_tree_collapsed
                                                        .insert(cons_open_key.clone());
                                                }
                                                cx.notify();
                                            }))
                                            .child(if cons_open { "▾" } else { "▸" })
                                            .child(Icon::new(IconName::Check).size_3p5().text_color(rgb(0x0891b2)))
                                            .child(format!("Constraints ({cons_count})")),
                                    )
                                    .when(cons_open, |d| {
                                        d.child(div().flex().flex_col().pl_3().children(
                                            cons_items.into_iter().map(|label| {
                                                div()
                                                    .py_0p5()
                                                    .text_sm()
                                                    .text_color(muted)
                                                    .whitespace_nowrap()
                                                    .child(label)
                                            }),
                                        ))
                                    })
                            })
                            .child({
                                let trig_open_key = format!("tbl-trig-open:{table_name}");
                                let trig_open = nav_tree_collapsed.contains(&trig_open_key);
                                let trig_list: Vec<String> = nav_objects
                                    .get(&NavObjectKind::Triggers)
                                    .cloned()
                                    .unwrap_or_default()
                                    .into_iter()
                                    .filter(|t| {
                                        t.to_lowercase().contains(&table_name.to_lowercase())
                                    })
                                    .collect();
                                let trig_count = trig_list.len();
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .id(("nav-tbl-trig", idx))
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .text_sm()
                                            .text_color(muted)
                                            .py_0p5()
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if !this.nav_tree_collapsed.remove(&trig_open_key) {
                                                    this.nav_tree_collapsed
                                                        .insert(trig_open_key.clone());
                                                }
                                                cx.notify();
                                            }))
                                            .child(if trig_open { "▾" } else { "▸" })
                                            .child(Icon::new(IconName::Zap).size_3p5().text_color(rgb(0xea580c)))
                                            .child(format!("Triggers ({trig_count})")),
                                    )
                                    .when(trig_open, |d| {
                                        d.child(div().flex().flex_col().pl_3().children(
                                            trig_list.into_iter().map(|t| {
                                                div()
                                                    .py_0p5()
                                                    .text_sm()
                                                    .text_color(muted)
                                                    .whitespace_nowrap()
                                                    .child(t)
                                            }),
                                        ))
                                    })
                            }),
                    )
                });
        if is_view {
            view_items.push(item.into_any_element());
        } else {
            table_items.push(item.into_any_element());
        }
    }

    let schema_items: Vec<AnyElement> = schemas
        .iter()
        .enumerate()
        .filter(|(_, sch)| !hide_system_schemas || !is_system_schema_name(&sch.name))
        .map(|(idx, sch)| {
            let name = sch.name.clone();
            let select_name = name.clone();
            let menu_schema = name.clone();
            let menu_app_sch = app_entity.clone();
            let is_active = active_schema == Some(name.as_str());
            let tab_prefix = if sidebar_tab == SidebarTab::Projects {
                "p"
            } else {
                "c"
            };
            let sch_expand_key = format!("{tab_prefix}:schema-open:{active_connection:?}:{name}");
            let is_sch_expanded = is_active && nav_tree_collapsed.contains(&sch_expand_key);
            div()
                .id(("nav-schema", idx))
                .px_2()
                .py_0p5()
                .rounded_sm()
                .text_sm()
                .cursor_pointer()
                .when(is_active, |el| el.bg(active_bg).font_bold())
                .hover(move |s| s.bg(hover_bg))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.active_schema.as_deref() == Some(select_name.as_str()) {
                        if !this.nav_tree_collapsed.remove(&sch_expand_key) {
                            this.nav_tree_collapsed.insert(sch_expand_key.clone());
                        }
                        cx.notify();
                    } else {
                        this.nav_tree_collapsed.insert(sch_expand_key.clone());
                        this.select_schema(select_name.clone(), cx);
                    }
                }))
                .context_menu(move |menu, window, cx| {
                    let e_def = menu_app_sch.clone();
                    let e_copy = menu_app_sch.clone();
                    let e_ref = menu_app_sch.clone();
                    let s_name = menu_schema.clone();
                    let s_copy = menu_schema.clone();
                    let m = menu.item(
                        PopupMenuItem::new(ferrumdb_core::t(
                            crate::app::current_locale(cx),
                            "nav.ctx.set_default",
                        ))
                            .icon(IconName::Check)
                            .on_click(move |_, _, cx| {
                                e_def.update(cx, |app, cx| {
                                    app.select_schema(s_name.clone(), cx);
                                });
                            }),
                    );
                    add_dbeaver_node_submenus(m, menu_app_sch.clone(), window, cx)
                        .separator()
                        .item(
                            PopupMenuItem::new("Copiar Nome")
                                .icon(IconName::Copy)
                                .on_click(move |_, _, cx| {
                                    e_copy.update(cx, |app, cx| {
                                        app.copy_text_to_clipboard(
                                            s_copy.clone(),
                                            "Nome do schema copiado",
                                            cx,
                                        );
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new("Atualizar (F5)")
                                .icon(IconName::RefreshCw)
                                .on_click(move |_, _, cx| {
                                    e_ref.update(cx, |app, cx| {
                                        app.refresh_schema_action(cx);
                                    });
                                }),
                        )
                })
                .flex()
                .items_center()
                .gap_1()
                .when(active_schema == Some(name.as_str()), |el| el.font_bold())
                .child(div().text_color(muted).child(if is_sch_expanded { "▾" } else { "▸" }))
                .child(Icon::new(IconName::FileText).size_3p5().text_color(rgb(0xd97706)))
                .child(name)
                .into_any_element()
        })
        .collect();

    let mut schema_items_opt = Some(schema_items);
    let mut table_items_opt = Some(table_items);
    let mut view_items_opt = Some(view_items);

    let mut build_conn_node =
        |idx: usize, conn: &ConnectionConfig, in_projects: bool, group_dbs: &[String]| -> Div {
            let is_active = conn.id == active_connection;
            let is_connected = connected_connections.contains(&conn.id);
            let is_connecting = connecting_connections.contains(&conn.id);
            let conn_id = conn.id;
            let is_expanded = is_connected
                && if in_projects {
                    projects_expanded.contains(&format!("proj-conn:{conn_id:?}"))
                } else {
                    nav_expanded_connections.contains(&conn.id)
                }
                && (is_active || nav_cache.contains_key(&conn.id));
            let conn_proj = conn.project_name().to_string();
            let is_demo =
                conn.name == "FerrumDB Demo" && conn.file_path.as_deref() == Some(":memory:");
            let chevron = if is_expanded { "▾" } else { "▸" };
            let ro_tag = if conn.read_only { " [RO]" } else { "" };
            let prod_tag = if conn.is_production { " [PROD]" } else { "" };
            let conn_title = format!("{}{prod_tag}{ro_tag}", conn.name);
            let conn_subtitle = conn
                .host
                .as_ref()
                .map(|h| match conn.port {
                    Some(p) => format!("{h}:{p}"),
                    None => h.clone(),
                })
                .or_else(|| conn.file_path.clone())
                .unwrap_or_default();
            let conn_tint = if conn.is_production
                || conn.connection_type == ferrumdb_core::ConnectionType::Prod
            {
                Some(rgb(0xdc2626))
            } else if conn.connection_type == ferrumdb_core::ConnectionType::Test {
                Some(rgb(0x16a34a))
            } else if conn.read_only {
                Some(rgb(0x2563eb))
            } else {
                None
            };
            let conn_row_tint = if conn.is_production
                || conn.connection_type == ferrumdb_core::ConnectionType::Prod
            {
                Some(rgba(0xdc262614))
            } else if conn.connection_type == ferrumdb_core::ConnectionType::Test {
                Some(rgba(0x16a34a14))
            } else {
                None
            };
            let menu_app_conn = app_entity.clone();
            let other_projects: Vec<String> = projects
                .iter()
                .filter(|p| p.as_str() != conn_proj.as_str())
                .cloned()
                .collect();
            let (active_schemas, active_tables, active_views, active_objs) = if is_expanded {
                if is_active {
                    (
                        schema_items_opt.take(),
                        table_items_opt.take(),
                        view_items_opt.take(),
                        nav_objects.clone(),
                    )
                } else if let Some(cached) = nav_cache.get(&conn.id) {
                    let cached_tables: Vec<_> = cached
                        .tables
                        .iter()
                        .enumerate()
                        .filter(|(_, t)| {
                            !t.is_view
                                && (filter_lower.is_empty()
                                    || t.name.to_lowercase().contains(&filter_lower))
                                && matches_object_filter(&t.name, &conn.filter_include, &conn.filter_exclude)
                        })
                        .map(|(ti, tbl)| {
                            let tname = tbl.name.clone();
                            let query_for_table = match cached.active_schema.as_deref() {
                                Some(s) if s != "main" => {
                                    format!("SELECT * FROM \"{s}\".\"{tname}\" LIMIT 100;")
                                }
                                _ => format!("SELECT * FROM \"{tname}\" LIMIT 100;"),
                            };
                            div()
                                .id(("cached-tbl", idx * 10000 + ti))
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .text_sm()
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover_bg))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.switch_connection(conn_id, window, cx);
                                    this.open_table_preview(
                                        tname.clone(),
                                        query_for_table.clone(),
                                        window,
                                        cx,
                                    );
                                }))
                                .child(Icon::new(IconName::Table).text_color(muted))
                                .child(tbl.name.clone())
                                .into_any_element()
                        })
                        .collect();
                    let cached_views: Vec<_> = cached
                        .tables
                        .iter()
                        .enumerate()
                        .filter(|(_, t)| {
                            t.is_view
                                && (filter_lower.is_empty()
                                    || t.name.to_lowercase().contains(&filter_lower))
                                && matches_object_filter(&t.name, &conn.filter_include, &conn.filter_exclude)
                        })
                        .map(|(vi, tbl)| {
                            let tname = tbl.name.clone();
                            let query_for_table = match cached.active_schema.as_deref() {
                                Some(s) if s != "main" => {
                                    format!("SELECT * FROM \"{s}\".\"{tname}\" LIMIT 100;")
                                }
                                _ => format!("SELECT * FROM \"{tname}\" LIMIT 100;"),
                            };
                            div()
                                .id(("cached-view", idx * 10000 + vi))
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .text_sm()
                                .cursor_pointer()
                                .hover(move |s| s.bg(hover_bg))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.switch_connection(conn_id, window, cx);
                                    this.open_table_preview(
                                        tname.clone(),
                                        query_for_table.clone(),
                                        window,
                                        cx,
                                    );
                                }))
                                .child(Icon::new(IconName::Eye).text_color(muted))
                                .child(tbl.name.clone())
                                .into_any_element()
                        })
                        .collect();
                    let cached_hide_sys =
                        conn.navigator_view == ferrumdb_core::NavigatorViewMode::Simple;
                    let cached_schemas: Vec<_> = cached
                        .schemas
                        .iter()
                        .enumerate()
                        .filter(|(_, sch)| !cached_hide_sys || !is_system_schema_name(&sch.name))
                        .map(|(si, sch)| {
                            let is_act = cached.active_schema.as_deref() == Some(sch.name.as_str());
                            div()
                                .id(("cached-sch", idx * 10000 + si))
                                .px_2()
                                .py_0p5()
                                .rounded_sm()
                                .text_sm()
                                .flex()
                                .items_center()
                                .gap_1()
                                .when(is_act, |el| {
                                    el.font_bold()
                                        .bg(active_bg)
                                        .border_l_2()
                                        .border_color(theme.primary)
                                        .text_color(theme.primary)
                                })
                                .child(div().text_color(muted).child(if is_act && nav_tree_collapsed.contains(&format!("c:schema-open:{conn_id:?}:{}", sch.name)) { "▾" } else { "▸" }))
                                .child(Icon::new(IconName::FileText).size_3p5().text_color(muted))
                                .child(div().when(is_act, |el| el.font_bold()).child(sch.name.clone()))
                                .into_any_element()
                        })
                        .collect();
                    (
                        Some(cached_schemas),
                        Some(cached_tables),
                        Some(cached_views),
                        cached.nav_objects.clone(),
                    )
                } else {
                    (None, None, None, HashMap::new())
                }
            } else {
                (None, None, None, HashMap::new())
            };
            let db_node_label = match conn.driver {
                DriverKind::PostgreSql
                | DriverKind::MySql
                | DriverKind::MariaDb
                | DriverKind::Oracle
                | DriverKind::Redis
                | DriverKind::MongoDb => conn
                    .database
                    .clone()
                    .filter(|d| !d.trim().is_empty())
                    .or_else(|| Some("default".to_string())),
                _ => None,
            };

            let conn_sel_key = format!("conn:{conn_id:?}");
            let is_conn_selected = is_active || nav_selected_key == Some(conn_sel_key.as_str());
            let chev_conn_proj = conn_proj.clone();
            div()
                .flex()
                .items_center()
                .flex_col()
                .when(in_projects, |d| d.pl_5())
                .child(
                    div()
                        .id((if in_projects { "proj-conn-node" } else { "nav-conn" }, idx))
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_1()
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .text_sm()
                        .when(is_conn_selected, |el| el.bg(active_bg))
                        .when(!is_conn_selected, |el| {
                            el.when_some(conn_row_tint, |el, bg_c| el.bg(bg_c))
                        })
                        .when(is_active, |el| el.font_bold())
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .when_some(conn_tint, |el, color| el.text_color(color))
                        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                            let is_dbl = this.is_nav_double_click(&conn_sel_key, event);
                            this.nav_selected_key = Some(conn_sel_key.clone());
                            if is_dbl {
                                if in_projects {
                                    this.set_active_project_only(conn_proj.clone(), cx);
                                    this.toggle_project_connection_expand(conn_id, window, cx);
                                } else {
                                    this.toggle_connection_expand(conn_id, window, cx);
                                }
                            } else {
                                cx.notify();
                            }
                        }))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .overflow_hidden()
                                .child(
                                    div()
                                        .id(("nav-conn-chev", idx))
                                        .text_color(muted)
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            cx.stop_propagation();
                                            if in_projects {
                                                this.set_active_project_only(
                                                    chev_conn_proj.clone(),
                                                    cx,
                                                );
                                                this.toggle_project_connection_expand(
                                                    conn_id, window, cx,
                                                );
                                            } else {
                                                this.toggle_connection_expand(conn_id, window, cx);
                                            }
                                        }))
                                        .child(chevron),
                                )
                                .when(!is_connecting && is_connected, |el| {
                                    el.child(div().text_sm().text_color(rgb(0x22c55e)).child("●"))
                                })
                                .child(if is_connecting {
                                    Spinner::new()
                                        .xsmall()
                                        .color(rgb(0xf59e0b).into())
                                        .into_any_element()
                                } else {
                                    crate::db_icons::render_driver_badge_sm(&conn.driver)
                                })
                                .child(
                                    div()
                                        .flex_1()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .overflow_hidden()
                                        .child(
                                            div()
                                                .truncate()
                                                .when(is_active, |el| {
                                                    el.font_bold().text_color(theme.primary)
                                                })
                                                .child(conn_title),
                                        )
                                        .when(!conn_subtitle.is_empty(), |el| {
                                            el.child(
                                                div()
                                                    .text_color(muted)
                                                    .truncate()
                                                    .child(conn_subtitle),
                                            )
                                        }),
                                ),
                        )
                        .context_menu(move |menu, window, cx| {
                            let e1 = menu_app_conn.clone();
                            let e3 = menu_app_conn.clone();
                            let e4 = menu_app_conn.clone();
                            let e5 = menu_app_conn.clone();
                            let e6 = menu_app_conn.clone();
                            let e7 = menu_app_conn.clone();
                            let e8 = menu_app_conn.clone();
                            let e9 = menu_app_conn.clone();
                            let e10 = menu_app_conn.clone();
                            let m = menu.item(
                                PopupMenuItem::new(ferrumdb_core::t(
                                    crate::app::current_locale(cx),
                                    "nav.ctx.set_default_shortcut",
                                ))
                                    .icon(IconName::Check)
                                    .on_click(move |_, window, cx| {
                                        e7.update(cx, |app, cx| {
                                            app.set_default_connection(conn_id, window, cx);
                                        });
                                    }),
                            );
                            let conn_l = crate::app::current_locale(cx);
                            let m = if is_connected {
                                m.item(
                                    PopupMenuItem::new(ferrumdb_core::t(conn_l, "nav.ctx.disconnect"))
                                        .icon(IconName::X)
                                        .on_click(move |_, _, cx| {
                                            e1.update(cx, |app, cx| {
                                                app.disconnect_connection(conn_id, cx);
                                            });
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new(ferrumdb_core::t(conn_l, "nav.ctx.reconnect"))
                                        .icon(IconName::RefreshCw)
                                        .on_click(move |_, window, cx| {
                                            e8.update(cx, |app, cx| {
                                                app.invalidate_reconnect_connection(
                                                    conn_id, window, cx,
                                                );
                                            });
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new(ferrumdb_core::t(
                                        conn_l,
                                        "menu.db.disconnect_other",
                                    ))
                                        .on_click(move |_, _, cx| {
                                            e9.update(cx, |app, cx| {
                                                app.disconnect_other_connections(conn_id, cx);
                                            });
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new(ferrumdb_core::t(
                                        conn_l,
                                        "menu.db.disconnect_all",
                                    ))
                                        .on_click(move |_, _, cx| {
                                            e10.update(cx, |app, cx| {
                                                app.disconnect_all_connections(cx);
                                            });
                                        }),
                                )
                            } else {
                                m.item(
                                    PopupMenuItem::new(ferrumdb_core::t(conn_l, "menu.db.connect"))
                                        .icon(IconName::Database)
                                        .on_click(move |_, window, cx| {
                                            e1.update(cx, |app, cx| {
                                                app.switch_connection(conn_id, window, cx);
                                            });
                                        }),
                                )
                            };
                            let mut m = add_dbeaver_node_submenus(m, menu_app_conn.clone(), window, cx);
                            if !is_demo {
                                m = m
                                    .separator()
                                    .item(
                                        PopupMenuItem::new(ferrumdb_core::t(
                                            conn_l,
                                            "nav.ctx.edit_conn",
                                        ))
                                            .icon(IconName::Pencil)
                                            .on_click(move |_, window, cx| {
                                                e4.update(cx, |app, cx| {
                                                    app.edit_connection(conn_id, window, cx);
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new(ferrumdb_core::t(
                                            conn_l,
                                            "nav.ctx.dup_conn",
                                        ))
                                            .icon(IconName::Copy)
                                            .on_click(move |_, _, cx| {
                                                e5.update(cx, |app, cx| {
                                                    app.duplicate_connection(conn_id, cx);
                                                });
                                            }),
                                    );
                                if !other_projects.is_empty() {
                                    let a_move = menu_app_conn.clone();
                                    let projs_for_sub = other_projects.clone();
                                    m = m.submenu_with_icon(
                                        Some(Icon::new(IconName::Folder)),
                                        ferrumdb_core::t(conn_l, "nav.ctx.move_to_project"),
                                        window,
                                        cx,
                                        move |mut sub, _, _| {
                                            for dst in &projs_for_sub {
                                                let a = a_move.clone();
                                                let dst_name = dst.clone();
                                                sub = sub.item(
                                                    PopupMenuItem::new(dst.clone())
                                                        .icon(IconName::Folder)
                                                        .on_click(move |_, _, cx| {
                                                            a.update(cx, |app, cx| {
                                                                app.move_connection_to_project(
                                                                    conn_id,
                                                                    dst_name.clone(),
                                                                    cx,
                                                                );
                                                            });
                                                        }),
                                                );
                                            }
                                            sub
                                        },
                                    );
                                }
                                m = m
                                    .separator()
                                    .item(
                                        PopupMenuItem::new(ferrumdb_core::t(
                                            conn_l,
                                            "nav.ctx.delete_conn",
                                        ))
                                            .icon(IconName::Trash)
                                            .on_click(move |_, window, cx| {
                                                e6.update(cx, |app, cx| {
                                                    app.delete_connection(conn_id, window, cx);
                                                });
                                            }),
                                    );
                            }
                            m.separator().item(
                                PopupMenuItem::new(ferrumdb_core::t(conn_l, "grid.refresh"))
                                    .icon(IconName::RefreshCw)
                                    .on_click(move |_, _, cx| {
                                        e3.update(cx, |app, cx| {
                                            app.refresh_schema_action(cx);
                                        });
                                    }),
                            )
                        }),
                )
                .when_some(active_tables, |el, tbls| {
                    let tbl_count = tbls.len();
                    let views = active_views.unwrap_or_default();
                    let view_count = views.len();
                    let sch_list = active_schemas.unwrap_or_default();
                    let is_nosql = conn.driver.is_nosql();
                    let has_db_node = db_node_label.is_some();
                    let show_schemas =
                        !is_nosql && !sch_list.is_empty() && (has_db_node || sch_list.len() > 1);

                    let tab_prefix = if in_projects { "p" } else { "c" };
                    let dbs_key = format!("{tab_prefix}:dbs-open:{conn_id:?}");
                    let dbs_expanded = nav_tree_collapsed.contains(&dbs_key);
                    let schemas_key = format!("{tab_prefix}:schemas-open:{conn_id:?}");
                    let schemas_expanded = nav_tree_collapsed.contains(&schemas_key);
                    let admin_key = format!("{tab_prefix}:admin-open:{conn_id:?}");
                    let admin_expanded = nav_tree_collapsed.contains(&admin_key);
                    let sys_key = format!("{tab_prefix}:sys-open:{conn_id:?}");
                    let sys_expanded = nav_tree_collapsed.contains(&sys_key);
                    let active_sch_key = active_schema
                        .map(|s| format!("{tab_prefix}:schema-open:{active_connection:?}:{s}"))
                        .unwrap_or_default();
                    let active_sch_expanded =
                        !show_schemas || nav_tree_collapsed.contains(&active_sch_key);

                    let objects_tree = div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .when(show_schemas, |d| d.pl_4())
                        .when(active_sch_expanded, |tree| {
                            tree.child(
                            div()
                                .id(("nav-folder-tables", idx))
                                .pl_2()
                                .text_sm()
                                .py_0p5()
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.nav_tables_expanded = !this.nav_tables_expanded;
                                    cx.notify();
                                }))
                                .context_menu({
                                    let tbl_menu_app = app_entity.clone();
                                    move |menu, _, _| {
                                        let a1 = tbl_menu_app.clone();
                                        let a2 = tbl_menu_app.clone();
                                        let a3 = tbl_menu_app.clone();
                                        menu.item(
                                            PopupMenuItem::new("Criar Nova Tabela...")
                                                .icon(IconName::Plus)
                                                .on_click(move |_, window, cx| {
                                                    a1.update(cx, |app, cx| {
                                                        app.open_create_table_modal(window, cx);
                                                    });
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new("Importar Dados (CSV)...")
                                                .icon(IconName::Upload)
                                                .on_click(move |_, window, cx| {
                                                    a3.update(cx, |app, cx| {
                                                        app.import_csv_file(window, cx);
                                                    });
                                                }),
                                        )
                                        .separator()
                                        .item(
                                            PopupMenuItem::new("Atualizar")
                                                .icon(IconName::RefreshCw)
                                                .on_click(move |_, _, cx| {
                                                    a2.update(cx, |app, cx| {
                                                        app.refresh_schema_action(cx);
                                                    });
                                                }),
                                        )
                                    }
                                })
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(if nav_tables_expanded { "▾" } else { "▸" })
                                .child(Icon::new(IconName::Table).size_3p5().text_color(rgb(0xd97706)))
                                .child(ferrumdb_core::tf(locale, "nav.folder.tables", &[("count", &tbl_count.to_string())])),
                        )
                        .when(nav_tables_expanded, |d| {
                            d.child(div().pl_2().flex().flex_col().children(tbls))
                        })
                        .when(!is_nosql, |tree| {
                            tree.child(
                                div()
                                    .id(("nav-folder-views", idx))
                                    .pl_2()
                                    .text_sm()
                                    .py_0p5()
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.nav_views_expanded = !this.nav_views_expanded;
                                        cx.notify();
                                    }))
                                    .child(if nav_views_expanded { "▾" } else { "▸" })
                                    .child(Icon::new(IconName::Eye).size_3p5().text_color(rgb(0xd97706)))
                                    .child(ferrumdb_core::tf(locale, "nav.folder.views", &[("count", &view_count.to_string())])),
                            )
                            .when(nav_views_expanded, |d| {
                                d.child(div().pl_2().flex().flex_col().children(views))
                            })
                        })
                        .children(
                            [
                                (NavObjectKind::Indexes, ferrumdb_core::t(locale, "nav.folder.indexes"), IconName::KeyRound, rgb(0x059669)),
                                (NavObjectKind::Functions, ferrumdb_core::t(locale, "nav.folder.functions"), IconName::Code, rgb(0x2563eb)),
                                (NavObjectKind::Sequences, ferrumdb_core::t(locale, "nav.folder.sequences"), IconName::Hash, rgb(0x7c3aed)),
                                (NavObjectKind::Triggers, ferrumdb_core::t(locale, "nav.folder.triggers"), IconName::Zap, rgb(0xea580c)),
                                (NavObjectKind::Types, ferrumdb_core::t(locale, "nav.folder.types"), IconName::Braces, rgb(0x0891b2)),
                                (NavObjectKind::Roles, ferrumdb_core::t(locale, "nav.folder.roles"), IconName::Shield, rgb(0xd97706)),
                            ]
                            .into_iter()
                            .filter(|(kind, _, _, _)| {
                                if is_nosql {
                                    return false;
                                }
                                match kind {
                                    NavObjectKind::Indexes | NavObjectKind::Triggers => true,
                                    NavObjectKind::Functions | NavObjectKind::Roles => {
                                        !matches!(conn.driver, DriverKind::Sqlite)
                                    }
                                    NavObjectKind::Sequences => {
                                        matches!(
                                            conn.driver,
                                            DriverKind::PostgreSql | DriverKind::MariaDb
                                        )
                                    }
                                    NavObjectKind::Types => {
                                        matches!(conn.driver, DriverKind::PostgreSql)
                                    }
                                }
                            })
                            .map(|(kind, label, icon, icon_color)| {
                                let expanded = nav_expanded.contains(&kind);
                                let items = active_objs.get(&kind).cloned().unwrap_or_default();
                                let count_suffix = if expanded {
                                    format!(" ({})", items.len())
                                } else {
                                    String::new()
                                };
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .id((label, idx))
                                            .pl_2()
                                            .text_sm()
                                            .py_0p5()
                                            .cursor_pointer()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.toggle_nav_object_folder(kind, cx);
                                            }))
                                            .child(if expanded { "▾" } else { "▸" })
                                            .child(Icon::new(icon).size_3p5().text_color(icon_color))
                                            .child(format!("{label}{count_suffix}")),
                                    )
                                    .when(expanded, |d| {
                                        d.child(
                                            div().pl_5().flex().flex_col().children(
                                                items.into_iter().enumerate().map(|(oi, name)| {
                                                    let obj_name = name.clone();
                                                    let obj_copy = name.clone();
                                                    let obj_app = app_entity.clone();
                                                    div()
                                                        .id(("nav-obj-item", idx * 1000 + oi))
                                                        .px_2()
                                                        .py_0p5()
                                                        .rounded_sm()
                                                        .text_sm()
                                                        .text_color(muted)
                                                        .cursor_pointer()
                                                        .truncate()
                                                        .hover(move |s| s.bg(hover_bg))
                                                        .on_click(cx.listener(
                                                            move |this, ev: &ClickEvent, window, cx| {
                                                                let obj_key = format!("obj:{kind:?}:{obj_name}");
                                                                if this.is_nav_double_click(&obj_key, ev) {
                                                                    this.inspect_nav_object(
                                                                        kind,
                                                                        obj_name.clone(),
                                                                        window,
                                                                        cx,
                                                                    );
                                                                }
                                                            },
                                                        ))
                                                        .context_menu(move |menu, _, cx| {
                                                            let a1 = obj_app.clone();
                                                            let a2 = obj_app.clone();
                                                            let n1 = obj_copy.clone();
                                                            let n2 = obj_copy.clone();
                                                            menu.item(
                                                                PopupMenuItem::new(
                                                                    ferrumdb_core::t(
                                                                        crate::app::current_locale(cx),
                                                                        "nav.ctx.inspect_def",
                                                                    ),
                                                                )
                                                                .icon(IconName::Code)
                                                                .on_click(move |_, window, cx| {
                                                                    a1.update(cx, |app, cx| {
                                                                        app.inspect_nav_object(
                                                                            kind,
                                                                            n1.clone(),
                                                                            window,
                                                                            cx,
                                                                        );
                                                                    });
                                                                }),
                                                            )
                                                            .item(
                                                                PopupMenuItem::new("Copiar Nome")
                                                                    .icon(IconName::Copy)
                                                                    .on_click(move |_, _, cx| {
                                                                        a2.update(cx, |app, cx| {
                                                                            app.copy_text_to_clipboard(
                                                                                n2.clone(),
                                                                                "Nome copiado",
                                                                                cx,
                                                                            );
                                                                        });
                                                                    }),
                                                            )
                                                        })
                                                        .child(name)
                                                }),
                                            ),
                                        )
                                    })
                            }),
                        )
                        });

                    let mut objects_tree_opt = Some(objects_tree);
                    let schema_and_objects = div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .when(has_db_node, |d| d.pl_4())
                        .when(show_schemas, |s| {
                            let sk = schemas_key.clone();
                            s.child(
                                div()
                                    .id(("nav-schemas-hdr", idx))
                                    .pl_1()
                                    .text_sm()
                                    .py_0p5()
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !this.nav_tree_collapsed.remove(&sk) {
                                            this.nav_tree_collapsed.insert(sk.clone());
                                        }
                                        cx.notify();
                                    }))
                                    .child(if schemas_expanded { "▾" } else { "▸" })
                                    .child(Icon::new(IconName::Folder).size_3p5().text_color(rgb(0xd97706)))
                                    .child(ferrumdb_core::t(locale, "nav.folder.schemas")),
                            )
                            .when(schemas_expanded, |el| {
                                el.child(div().pl_3().flex().flex_col().children(sch_list))
                                    .children(objects_tree_opt.take())
                            })
                        })
                        .when(!show_schemas, |el| el.children(objects_tree_opt.take()))
                        .when(has_db_node && !is_nosql, |s| {
                            let ak = admin_key.clone();
                            s.child(
                                div()
                                    .id(("nav-admin-hdr", idx))
                                    .pl_1()
                                    .text_sm()
                                    .py_0p5()
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !this.nav_tree_collapsed.remove(&ak) {
                                            this.nav_tree_collapsed.insert(ak.clone());
                                        }
                                        cx.notify();
                                    }))
                                    .child(if admin_expanded { "▾" } else { "▸" })
                                    .child(Icon::new(IconName::Settings).size_3p5().text_color(rgb(0x64748b)))
                                    .child(ferrumdb_core::t(locale, "nav.folder.admin")),
                            )
                            .when(admin_expanded, |el| {
                                el.child(
                                    div()
                                        .pl_4()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .id(("nav-admin-sessions", idx))
                                                .px_2()
                                                .py_0p5()
                                                .rounded_sm()
                                                .text_sm()
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .hover(move |st| st.bg(hover_bg))
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    let title = ferrumdb_core::t(this.preferences.locale, "nav.folder.sessions");
                                                    this.open_workbench_view(
                                                        title,
                                                        BottomViewMode::Sessions,
                                                        window,
                                                        cx,
                                                    );
                                                }))
                                                .child(Icon::new(IconName::ListFilter).size_3p5().text_color(rgb(0x059669)))
                                                .child(ferrumdb_core::t(locale, "nav.folder.sessions")),
                                        )
                                        .child(
                                            div()
                                                .id(("nav-admin-dash", idx))
                                                .px_2()
                                                .py_0p5()
                                                .rounded_sm()
                                                .text_sm()
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .hover(move |st| st.bg(hover_bg))
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.open_workbench_view(
                                                        "Dashboard",
                                                        BottomViewMode::Dashboard,
                                                        window,
                                                        cx,
                                                    );
                                                }))
                                                .child(Icon::new(IconName::Table).size_3p5().text_color(rgb(0x0284c7)))
                                                .child("Dashboard"),
                                        )
                                        .child(
                                            div()
                                                .id(("nav-admin-erd", idx))
                                                .px_2()
                                                .py_0p5()
                                                .rounded_sm()
                                                .text_sm()
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .hover(move |st| st.bg(hover_bg))
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.open_workbench_view(
                                                        "Diagrama ER",
                                                        BottomViewMode::Erd,
                                                        window,
                                                        cx,
                                                    );
                                                }))
                                                .child(Icon::new(IconName::GitBranch).size_3p5().text_color(rgb(0x7c3aed)))
                                                .child(ferrumdb_core::t(locale, "nav.folder.erd")),
                                        ),
                                )
                            })
                        })
                        .when(has_db_node && !is_nosql, |s| {
                            let syk = sys_key.clone();
                            let is_pg = conn.driver == DriverKind::PostgreSql;
                            let version_sql = "SELECT version();".to_string();
                            let vars_sql = if is_pg {
                                "SELECT name, setting, unit, short_desc FROM pg_settings ORDER BY name;".to_string()
                            } else {
                                "SHOW VARIABLES;".to_string()
                            };
                            let catalogs_sql =
                                "SELECT schema_name FROM information_schema.schemata ORDER BY schema_name;"
                                    .to_string();
                            s.child(
                                div()
                                    .id(("nav-sys-hdr", idx))
                                    .pl_1()
                                    .text_sm()
                                    .py_0p5()
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !this.nav_tree_collapsed.remove(&syk) {
                                            this.nav_tree_collapsed.insert(syk.clone());
                                        }
                                        cx.notify();
                                    }))
                                    .child(if sys_expanded { "▾" } else { "▸" })
                                    .child(Icon::new(IconName::Info).size_3p5().text_color(rgb(0x0284c7)))
                                    .child(ferrumdb_core::t(locale, "nav.folder.sys_info")),
                            )
                            .when(sys_expanded, |el| {
                                el.child(
                                    div()
                                        .pl_4()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .id(("nav-sys-version", idx))
                                                .px_2()
                                                .py_0p5()
                                                .rounded_sm()
                                                .text_sm()
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .hover(move |st| st.bg(hover_bg))
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    let l = crate::app::current_locale(cx);
                                                    this.open_table_preview(
                                                        ferrumdb_core::t(l, "nav.sys.server_version").to_string(),
                                                        version_sql.clone(),
                                                        window,
                                                        cx,
                                                    );
                                                }))
                                                .child(Icon::new(IconName::Info).size_3p5().text_color(rgb(0x0284c7)))
                                                .child(ferrumdb_core::t(locale, "nav.sys.server_version")),
                                        )
                                        .child(
                                            div()
                                                .id(("nav-sys-schemas", idx))
                                                .px_2()
                                                .py_0p5()
                                                .rounded_sm()
                                                .text_sm()
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .hover(move |st| st.bg(hover_bg))
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    let l = crate::app::current_locale(cx);
                                                    this.open_table_preview(
                                                        ferrumdb_core::t(l, "nav.sys.system_schemas").to_string(),
                                                        catalogs_sql.clone(),
                                                        window,
                                                        cx,
                                                    );
                                                }))
                                                .child(Icon::new(IconName::Folder).size_3p5().text_color(rgb(0xd97706)))
                                                .child(ferrumdb_core::t(locale, "nav.sys.schemas_info")),
                                        )
                                        .child(
                                            div()
                                                .id(("nav-sys-vars", idx))
                                                .px_2()
                                                .py_0p5()
                                                .rounded_sm()
                                                .text_sm()
                                                .cursor_pointer()
                                                .flex()
                                                .items_center()
                                                .gap_1p5()
                                                .hover(move |st| st.bg(hover_bg))
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    let l = crate::app::current_locale(cx);
                                                    this.open_table_preview(
                                                        ferrumdb_core::t(l, "nav.sys.server_vars").to_string(),
                                                        vars_sql.clone(),
                                                        window,
                                                        cx,
                                                    );
                                                }))
                                                .child(Icon::new(IconName::Settings).size_3p5().text_color(rgb(0x64748b)))
                                                .child(ferrumdb_core::t(locale, "nav.sys.server_vars")),
                                        ),
                                )
                            })
                        });

                    let mut schema_and_objects_opt = Some(schema_and_objects);
                    el.child(
                        div()
                            .w_full()
                            .pl_3()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .when_some(db_node_label, |d, db_name| {
                                let dbs_k = dbs_key.clone();
                                d.child(
                                    div()
                                        .id(("nav-dbs-hdr", idx))
                                        .pl_1()
                                        .text_sm()
                                        .py_0p5()
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if !this.nav_tree_collapsed.remove(&dbs_k) {
                                                this.nav_tree_collapsed.insert(dbs_k.clone());
                                            }
                                            cx.notify();
                                        }))
                                        .child(if dbs_expanded { "▾" } else { "▸" })
                                        .child(Icon::new(IconName::Folder).size_3p5().text_color(rgb(0xd97706)))
                                        .child(ferrumdb_core::t(locale, "nav.folder.databases")),
                                )
                                .when(dbs_expanded, |d2| {
                                    let mut ordered_dbs: Vec<String> = if conn.show_all_databases {
                                        available_databases
                                            .get(&conn_id)
                                            .cloned()
                                            .unwrap_or_else(|| vec![db_name.clone()])
                                    } else {
                                        vec![db_name.clone()]
                                    };
                                    if !ordered_dbs.iter().any(|n| n == &db_name) {
                                        ordered_dbs.push(db_name.clone());
                                    }
                                    for gdb in group_dbs {
                                        if !ordered_dbs.iter().any(|n| n == gdb) {
                                            ordered_dbs.push(gdb.clone());
                                        }
                                    }
                                    ordered_dbs.sort();
                                    ordered_dbs.dedup();

                                    d2.children(ordered_dbs.into_iter().enumerate().map(|(di, dname)| {
                                        let is_active_db = dname == db_name
                                            && !closed_databases
                                                .contains(&(conn_id, dname.clone()));
                                        let this_db_key = format!("{tab_prefix}:db-open:{conn_id:?}:{dname}");
                                        let this_db_expanded = nav_tree_collapsed.contains(&this_db_key);
                                        let cached_db = if !is_active_db {
                                            db_nav_cache.get(&(conn_id, dname.clone()))
                                        } else {
                                            None
                                        };
                                        let has_cached = cached_db.is_some();
                                        let toggle_k = this_db_key.clone();
                                        let switch_n = dname.clone();
                                        let close_n = dname.clone();
                                        let db_copy_name = dname.clone();
                                        let db_adv_name = dname.clone();
                                        let db_menu_app = app_entity.clone();

                                        let db_row = div()
                                            .id(("nav-db-item", idx * 1000 + di))
                                            .pl_3()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .text_sm()
                                            .when(is_active_db, |el| el.font_bold().text_color(theme.primary))
                                            .when(!is_active_db && has_cached, |el| el.font_medium().text_color(theme.foreground))
                                            .when(!is_active_db && !has_cached, |el| el.text_color(muted))
                                            .py_0p5()
                                            .rounded_sm()
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(hover_bg))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if is_active_db || has_cached {
                                                    if !this.nav_tree_collapsed.remove(&toggle_k) {
                                                        this.nav_tree_collapsed.insert(toggle_k.clone());
                                                    }
                                                    cx.notify();
                                                } else {
                                                    this.switch_connection_database(
                                                        conn_id,
                                                        switch_n.clone(),
                                                        cx,
                                                    );
                                                }
                                            }))
                                            .context_menu(move |menu, window, cx| {
                                                let a_def = db_menu_app.clone();
                                                let a_copy = db_menu_app.clone();
                                                let a_adv = db_menu_app.clone();
                                                let a_ref = db_menu_app.clone();
                                                let a_disc = db_menu_app.clone();
                                                let cn_menu = close_n.clone();
                                                let copy_n = db_copy_name.clone();
                                                let adv_n = db_adv_name.clone();
                                                let db_l = crate::app::current_locale(cx);
                                                let m = menu.item(
                                                    PopupMenuItem::new(ferrumdb_core::t(
                                                        db_l,
                                                        "nav.ctx.set_default_shortcut",
                                                    ))
                                                        .icon(IconName::Check)
                                                        .on_click(move |_, window, cx| {
                                                            a_def.update(cx, |app, cx| {
                                                                app.set_default_connection(
                                                                    conn_id, window, cx,
                                                                );
                                                            });
                                                        }),
                                                );
                                                add_dbeaver_node_submenus(
                                                    m,
                                                    db_menu_app.clone(),
                                                    window,
                                                    cx,
                                                )
                                                .separator()
                                                .item(
                                                    PopupMenuItem::new(ferrumdb_core::t(
                                                        db_l,
                                                        "struct.ctx.copy_name",
                                                    ))
                                                        .icon(IconName::Copy)
                                                        .on_click(move |_, _, cx| {
                                                            a_copy.update(cx, |app, cx| {
                                                                app.copy_text_to_clipboard(
                                                                    copy_n.clone(),
                                                                    ferrumdb_core::t(
                                                                        db_l,
                                                                        "nav.ctx.db_name_copied",
                                                                    ),
                                                                    cx,
                                                                );
                                                            });
                                                        }),
                                                )
                                                .item(
                                                    PopupMenuItem::new(ferrumdb_core::t(
                                                        db_l,
                                                        "nav.ctx.copy_adv_info",
                                                    ))
                                                        .icon(IconName::Info)
                                                        .on_click(move |_, _, cx| {
                                                            a_adv.update(cx, |app, cx| {
                                                                let info = match app.active_connection() {
                                                                    Some(c) => format!(
                                                                        "{} ({}) — {}:{}/{}",
                                                                        c.name,
                                                                        c.driver.display_name(),
                                                                        c.host.as_deref().unwrap_or("local"),
                                                                        c.port.unwrap_or(0),
                                                                        adv_n
                                                                    ),
                                                                    None => adv_n.clone(),
                                                                };
                                                                app.copy_text_to_clipboard(
                                                                    info,
                                                                    ferrumdb_core::t(
                                                                        db_l,
                                                                        "nav.ctx.conn_info_copied",
                                                                    ),
                                                                    cx,
                                                                );
                                                            });
                                                        }),
                                                )
                                                .item(
                                                    PopupMenuItem::new(ferrumdb_core::t(
                                                        db_l,
                                                        "grid.refresh",
                                                    ))
                                                        .icon(IconName::RefreshCw)
                                                        .on_click(move |_, _, cx| {
                                                            a_ref.update(cx, |app, cx| {
                                                                app.refresh_schema_action(cx);
                                                            });
                                                        }),
                                                )
                                                .separator()
                                                .item(
                                                    PopupMenuItem::new(ferrumdb_core::t(
                                                        db_l,
                                                        "nav.ctx.disconnect",
                                                    ))
                                                        .icon(IconName::X)
                                                        .on_click(move |_, _, cx| {
                                                            let cn = cn_menu.clone();
                                                            a_disc.update(cx, |app, cx| {
                                                                app.close_database_connection(
                                                                    conn_id,
                                                                    cn,
                                                                    cx,
                                                                );
                                                            });
                                                        }),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .text_color(muted)
                                                    .child(if this_db_expanded { "▾" } else { "▸" }),
                                            )
                                            .child(
                                                Icon::new(IconName::Database)
                                                    .size_3p5()
                                                    .text_color(if is_active_db || has_cached {
                                                        Hsla::from(rgb(0x2563eb))
                                                    } else {
                                                        muted
                                                    }),
                                            )
                                            .child(dname.clone());

                                        let mut db_container = div().flex().flex_col().gap_0p5().child(db_row);
                                        if this_db_expanded {
                                            if is_active_db {
                                                if let Some(tree) = schema_and_objects_opt.take() {
                                                    db_container = db_container.child(tree);
                                                }
                                            } else if let Some(cached) = cached_db {
                                                let db_for_switch = dname.clone();
                                                let cached_tbls: Vec<_> = cached
                                                    .tables
                                                    .iter()
                                                    .enumerate()
                                                    .filter(|(_, t)| {
                                                        !t.is_view
                                                            && (filter_lower.is_empty()
                                                                || t.name
                                                                    .to_lowercase()
                                                                    .contains(&filter_lower))
                                                            && matches_object_filter(
                                                                &t.name,
                                                                &conn.filter_include,
                                                                &conn.filter_exclude,
                                                            )
                                                    })
                                                    .map(|(ti, tbl)| {
                                                        let tname = tbl.name.clone();
                                                        let sw_db = db_for_switch.clone();
                                                        let query_for_table = match cached
                                                            .active_schema
                                                            .as_deref()
                                                        {
                                                            Some(s) if s != "main" => format!(
                                                                "SELECT * FROM \"{s}\".\"{tname}\" LIMIT 100;"
                                                            ),
                                                            _ => format!(
                                                                "SELECT * FROM \"{tname}\" LIMIT 100;"
                                                            ),
                                                        };
                                                        div()
                                                            .id((
                                                                "cached-db-tbl",
                                                                idx * 100000 + di * 1000 + ti,
                                                            ))
                                                            .px_2()
                                                            .py_0p5()
                                                            .rounded_sm()
                                                            .flex()
                                                            .items_center()
                                                            .gap_1p5()
                                                            .text_sm()
                                                            .cursor_pointer()
                                                            .hover(move |s| s.bg(hover_bg))
                                                            .on_click(cx.listener(
                                                                move |this, _, window, cx| {
                                                                    this.switch_connection_database(
                                                                        conn_id,
                                                                        sw_db.clone(),
                                                                        cx,
                                                                    );
                                                                    this.open_table_preview(
                                                                        tname.clone(),
                                                                        query_for_table.clone(),
                                                                        window,
                                                                        cx,
                                                                    );
                                                                },
                                                            ))
                                                            .child(
                                                                Icon::new(IconName::Table)
                                                                    .size_3p5()
                                                                    .text_color(rgb(0xd97706)),
                                                            )
                                                            .child(tbl.name.clone())
                                                    })
                                                    .collect();
                                                let tbl_count = cached_tbls.len();
                                                let tables_block = div()
                                                    .pl_3()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_0p5()
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .flex()
                                                            .items_center()
                                                            .gap_1()
                                                            .child("▾")
                                                            .child(
                                                                Icon::new(IconName::Table)
                                                                    .size_3p5()
                                                                    .text_color(rgb(0xd97706)),
                                                            )
                                                            .child(ferrumdb_core::tf(
                                                                locale,
                                                                "nav.folder.tables",
                                                                &[(
                                                                    "count",
                                                                    &tbl_count.to_string(),
                                                                )],
                                                            )),
                                                    )
                                                    .child(
                                                        div()
                                                            .pl_2()
                                                            .flex()
                                                            .flex_col()
                                                            .children(cached_tbls),
                                                    );

                                                let cached_hide_sys = conn.navigator_view
                                                    == ferrumdb_core::NavigatorViewMode::Simple;
                                                let cached_schemas_list: Vec<_> = if !conn
                                                    .driver
                                                    .is_nosql()
                                                {
                                                    cached
                                                        .schemas
                                                        .iter()
                                                        .filter(|s| {
                                                            !cached_hide_sys
                                                                || !is_system_schema_name(&s.name)
                                                        })
                                                        .cloned()
                                                        .collect()
                                                } else {
                                                    Vec::new()
                                                };

                                                if cached_schemas_list.is_empty() {
                                                    db_container = db_container.child(
                                                        div().pl_5().child(tables_block),
                                                    );
                                                } else {
                                                    let mut tbls_opt = Some(tables_block);
                                                    db_container = db_container.child(
                                                        div()
                                                            .pl_5()
                                                            .flex()
                                                            .flex_col()
                                                            .gap_0p5()
                                                            .child(
                                                                div()
                                                                    .text_sm()
                                                                    .flex()
                                                                    .items_center()
                                                                    .gap_1()
                                                                    .child("▾")
                                                                    .child(
                                                                        Icon::new(IconName::Folder)
                                                                            .size_3p5()
                                                                            .text_color(rgb(
                                                                                0xd97706,
                                                                            )),
                                                                    )
                                                                    .child(ferrumdb_core::t(
                                                                        locale,
                                                                        "nav.folder.schemas",
                                                                    )),
                                                            )
                                                            .children(
                                                                cached_schemas_list
                                                                    .into_iter()
                                                                    .map(|sch| {
                                                                        let is_act_sch = cached
                                                                            .active_schema
                                                                            .as_deref()
                                                                            == Some(
                                                                                sch.name.as_str(),
                                                                            );
                                                                        div()
                                                                            .pl_3()
                                                                            .flex()
                                                                            .flex_col()
                                                                            .gap_0p5()
                                                                            .child(
                                                                                div()
                                                                                    .text_sm()
                                                                                    .flex()
                                                                                    .items_center()
                                                                                    .gap_1()
                                                                                    .when(
                                                                                        is_act_sch,
                                                                                        |el| {
                                                                                            el.font_bold()
                                                                                                .text_color(theme.primary)
                                                                                        },
                                                                                    )
                                                                                    .child(if is_act_sch { "▾" } else { "▸" })
                                                                                    .child(
                                                                                        Icon::new(IconName::FileText)
                                                                                            .size_3p5()
                                                                                            .text_color(muted),
                                                                                    )
                                                                                    .child(sch.name),
                                                                            )
                                                                            .when(
                                                                                is_act_sch,
                                                                                |d| {
                                                                                    d.children(
                                                                                        tbls_opt
                                                                                            .take(),
                                                                                    )
                                                                                },
                                                                            )
                                                                    }),
                                                            ),
                                                    );
                                                }
                                            }
                                        }
                                        db_container
                                    }))
                                })
                            })
                            .when(!has_db_node, |d| d.children(schema_and_objects_opt.take())),
                    )
                })
        };

    let mut connection_items = Vec::new();
    if sidebar_tab == SidebarTab::Connections {
        let filtered_conns: Vec<&ConnectionConfig> = connections
            .iter()
            .filter(|c| {
                c.project_name() == active_project
                    && (!nav_only_connected || connected_connections.contains(&c.id))
            })
            .collect();
        for (idx, group) in group_connections_by_server(
            &filtered_conns,
            Some(active_connection),
            connected_connections,
        )
        .into_iter()
        .enumerate()
        {
            connection_items.push(build_conn_node(
                idx,
                group.representative,
                false,
                &group.databases,
            ));
        }
    }

    let header_tab = |id: &'static str,
                      tab: SidebarTab,
                      icon: IconName,
                      label: &'static str| {
        let active = sidebar_tab == tab;
        div()
            .id(id)
            .flex()
            .items_center()
            .gap_1()
            .px_2p5()
            .py_1()
            .text_sm()
            .cursor_pointer()
            .border_b_2()
            .border_color(if active {
                theme.ring
            } else {
                gpui_kit::transparent_black()
            })
            .bg(if active { theme.background } else { bg_sidebar })
            .when(active, |el| el.font_semibold())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.sidebar_tab = tab;
                cx.notify();
            }))
            .child(Icon::new(icon).size_3p5())
            .child(label)
    };

    let projects_tree = {
        let project_nodes: Vec<_> = projects
            .iter()
            .enumerate()
            .map(|(p_idx, proj)| {
                let proj_name = proj.clone();
                let is_active_proj = proj == active_project;
                let proj_key = format!("proj:{proj}");
                let conn_key = format!("proj:{proj}:conn");
                let bm_key = format!("proj:{proj}:bm");
                let dash_key = format!("proj:{proj}:dash");
                let diag_key = format!("proj:{proj}:diag");
                let scripts_key = format!("proj:{proj}:scripts");

                let proj_expanded = projects_expanded.contains(&proj_key);
                let conn_expanded = projects_expanded.contains(&conn_key);
                let bm_expanded = projects_expanded.contains(&bm_key);
                let dash_expanded = projects_expanded.contains(&dash_key);
                let diag_expanded = projects_expanded.contains(&diag_key);
                let scripts_expanded = projects_expanded.contains(&scripts_key);

                let folder_row = |id: (&'static str, usize),
                                  key: String,
                                  icon: IconName,
                                  label: &'static str,
                                  expanded: bool| {
                    div()
                        .id(id)
                        .pl_5()
                        .pr_2()
                        .py_1()
                        .rounded_sm()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .text_sm()
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.projects_expanded.remove(&key) {
                                this.projects_expanded.insert(key.clone());
                            }
                            cx.notify();
                        }))
                        .child(div().text_color(muted).child(if expanded { "▾" } else { "▸" }))
                        .child(Icon::new(icon).size_3p5().text_color(match label {
                            "Connections" => rgb(0x2563eb),
                            "Bookmarks" => rgb(0xd97706),
                            "Dashboards" => rgb(0x0284c7),
                            "Diagrams" => rgb(0x7c3aed),
                            "Scripts" => rgb(0x059669),
                            _ => rgb(0xd97706),
                        }))
                        .child(label)
                };

            let mut proj_conn_items = Vec::new();
            if sidebar_tab == SidebarTab::Projects && conn_expanded {
                let proj_conns: Vec<&ConnectionConfig> = connections
                    .iter()
                    .filter(|c| c.project_name() == proj)
                    .collect();
                for (i, group) in group_connections_by_server(
                    &proj_conns,
                    Some(active_connection),
                    connected_connections,
                )
                .into_iter()
                .enumerate()
                {
                    proj_conn_items.push(build_conn_node(
                        p_idx * 1000 + i,
                        group.representative,
                        true,
                        &group.databases,
                    ));
                }
            }

                let toggle_key = proj_key.clone();
                let ctx_proj_activate = proj_name.clone();
                let ctx_proj_new_conn = proj_name.clone();
                let ctx_proj_delete = proj_name.clone();
                let ctx_proj_rename = proj_name.clone();
                let ctx_app = app_entity.clone();
                let is_general = proj == "General";

                let conn_ctx_proj = proj_name.clone();
                let conn_ctx_app = app_entity.clone();

                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .id(("proj-root", p_idx))
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .px_1p5()
                            .py_1()
                            .rounded_sm()
                            .text_sm()
                            .when(is_active_proj, |el| el.font_bold())
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover_bg))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.projects_expanded.remove(&toggle_key) {
                                    this.projects_expanded.insert(toggle_key.clone());
                                }
                                cx.notify();
                            }))
                            .context_menu(move |menu, _, cx| {
                                let a_act = ctx_app.clone();
                                let a_conn = ctx_app.clone();
                                let a_new = ctx_app.clone();
                                let a_del = ctx_app.clone();
                                let p_act = ctx_proj_activate.clone();
                                let p_conn = ctx_proj_new_conn.clone();
                                let p_del = ctx_proj_delete.clone();
                                let mut m = menu;
                                if !is_active_proj {
                                    m = m.item(
                                        PopupMenuItem::new("Definir como Projeto Ativo")
                                            .icon(IconName::Check)
                                            .on_click(move |_, window, cx| {
                                                a_act.update(cx, |app, cx| {
                                                    app.set_active_project(
                                                        p_act.clone(),
                                                        window,
                                                        cx,
                                                    );
                                                });
                                            }),
                                    );
                                }
                                let pl = crate::app::current_locale(cx);
                                m = m
                                    .item(
                                        PopupMenuItem::new(ferrumdb_core::t(pl, "nav.ctx.new_conn"))
                                            .icon(IconName::Database)
                                            .on_click(move |_, _, cx| {
                                                a_conn.update(cx, |app, cx| {
                                                    app.open_connection_form_in_project(
                                                        p_conn.clone(),
                                                        cx,
                                                    );
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new(ferrumdb_core::t(
                                            pl,
                                            "menu.file.new_project",
                                        ))
                                            .icon(IconName::Plus)
                                            .on_click(move |_, window, cx| {
                                                a_new.update(cx, |app, cx| {
                                                    app.open_project_modal(window, cx);
                                                });
                                            }),
                                    );
                                if !is_general {
                                    let a_ren = ctx_app.clone();
                                    let p_ren = ctx_proj_rename.clone();
                                    m = m
                                        .separator()
                                        .item(
                                            PopupMenuItem::new(ferrumdb_core::t(
                                                pl,
                                                "nav.ctx.rename_project",
                                            ))
                                                .icon(IconName::Pencil)
                                                .on_click(move |_, window, cx| {
                                                    a_ren.update(cx, |app, cx| {
                                                        app.open_rename_project_modal(
                                                            p_ren.clone(),
                                                            window,
                                                            cx,
                                                        );
                                                    });
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new(ferrumdb_core::t(
                                                pl,
                                                "nav.ctx.delete_project",
                                            ))
                                                .icon(IconName::Trash)
                                                .on_click(move |_, _, cx| {
                                                    a_del.update(cx, |app, cx| {
                                                        app.delete_project(&p_del, cx);
                                                    });
                                                }),
                                        );
                                }
                                m
                            })
                            .child(
                                div()
                                    .text_color(muted)
                                    .child(if proj_expanded { "▾" } else { "▸" }),
                            )
                            .child(Icon::new(IconName::Folder).size_3p5().text_color(rgb(0xd97706)))
                            .child(proj_name.clone()),
                    )
                    .when(proj_expanded, |tree| {
                        tree.child(
                            folder_row(
                                ("proj-conn", p_idx),
                                conn_key,
                                IconName::Database,
                                "Connections",
                                conn_expanded,
                            )
                            .context_menu(move |menu, _, cx| {
                                let a = conn_ctx_app.clone();
                                let p = conn_ctx_proj.clone();
                                menu.item(
                                    PopupMenuItem::new(ferrumdb_core::t(
                                        crate::app::current_locale(cx),
                                        "nav.ctx.new_conn",
                                    ))
                                        .icon(IconName::Plus)
                                        .on_click(move |_, _, cx| {
                                            a.update(cx, |app, cx| {
                                                app.open_connection_form_in_project(p.clone(), cx);
                                            });
                                        }),
                                )
                            }),
                        )
                        .when(conn_expanded, |el| el.children(proj_conn_items))
                        .child(
                            folder_row(
                                ("proj-bm", p_idx),
                                bm_key,
                                IconName::Bookmark,
                                "Bookmarks",
                                bm_expanded,
                            )
                            .context_menu({
                                let a_bm = app_entity.clone();
                                let p_bm = proj_name.clone();
                                move |menu, _, _| {
                                    let a1 = a_bm.clone();
                                    let p1 = p_bm.clone();
                                    menu.item(
                                        PopupMenuItem::new("Adicionar SQL atual aos Bookmarks")
                                            .icon(IconName::Bookmark)
                                            .on_click(move |_, _, cx| {
                                                a1.update(cx, |app, cx| {
                                                    app.add_sql_bookmark(p1.clone(), cx);
                                                });
                                            }),
                                    )
                                }
                            }),
                        )
                        .when(bm_expanded, |el| {
                            let proj_bms: Vec<_> = bookmarks
                                .iter()
                                .filter(|bm| bm.project == *proj)
                                .cloned()
                                .collect();
                            el.children(proj_bms.into_iter().enumerate().map(|(bi, bm)| {
                                let bm_id = bm.id;
                                let bm_title = bm.title.clone();
                                let a_bm = app_entity.clone();
                                div()
                                    .id(("proj-bm-saved", p_idx * 1000 + bi))
                                    .pl_9()
                                    .pr_2()
                                    .py_0p5()
                                    .rounded_sm()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .text_sm()
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover_bg))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_bookmark(bm_id, window, cx);
                                    }))
                                    .context_menu(move |menu, _, _| {
                                        let a1 = a_bm.clone();
                                        let a2 = a_bm.clone();
                                        let a3 = a_bm.clone();
                                        menu.item(
                                            PopupMenuItem::new("Abrir Bookmark")
                                                .icon(IconName::ExternalLink)
                                                .on_click(move |_, window, cx| {
                                                    a1.update(cx, |app, cx| {
                                                        app.open_bookmark(bm_id, window, cx);
                                                    });
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new("Renomear Bookmark")
                                                .icon(IconName::Pencil)
                                                .on_click(move |_, window, cx| {
                                                    a2.update(cx, |app, cx| {
                                                        app.start_rename_bookmark(bm_id, window, cx);
                                                    });
                                                }),
                                        )
                                        .separator()
                                        .item(
                                            PopupMenuItem::new("Excluir Bookmark")
                                                .icon(IconName::Trash)
                                                .on_click(move |_, _, cx| {
                                                    a3.update(cx, |app, cx| {
                                                        app.delete_bookmark(bm_id, cx);
                                                    });
                                                }),
                                        )
                                    })
                                    .child(Icon::new(IconName::Bookmark).size_3p5().text_color(rgb(0xd97706)))
                                    .child(bm_title)
                            }))
                            .children(
                                snippets
                                    .iter()
                                    .enumerate()
                                    .filter(|(_, sn)| sn.project_name() == proj)
                                    .map(|(i, sn)| {
                                let sql = sn.sql.clone();
                                let title = sn.title.clone();
                                div()
                                    .id(("proj-bm-item", p_idx * 1000 + i))
                                    .pl_9()
                                    .pr_2()
                                    .py_0p5()
                                    .rounded_sm()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .text_sm()
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover_bg))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.new_tab(window, cx);
                                        this.load_sql_into_active_tab(sql.clone(), window, cx);
                                    }))
                                    .child(Icon::new(IconName::Bookmark).size_3p5())
                                    .child(title)
                            }))
                        })
                        .child(folder_row(
                            ("proj-dash", p_idx),
                            dash_key,
                            IconName::Table,
                            "Dashboards",
                            dash_expanded,
                        ))
                        .when(dash_expanded, |el| {
                            let proj_conns: Vec<_> = connections
                                .iter()
                                .filter(|c| c.project_name() == proj)
                                .cloned()
                                .collect();
                            if proj_conns.is_empty() {
                                el.child(
                                    div()
                                        .pl_9()
                                        .pr_2()
                                        .py_0p5()
                                        .text_sm()
                                        .text_color(muted)
                                        .child(ferrumdb_core::t(locale, "nav.empty_project_conns")),
                                )
                            } else {
                                el.children(proj_conns.into_iter().enumerate().map(|(di, c)| {
                                    let cid = c.id;
                                    let cname = c.name.clone();
                                    let p_target = proj_name.clone();
                                    div()
                                        .id(("proj-dash-conn", p_idx * 1000 + di))
                                        .pl_9()
                                        .pr_2()
                                        .py_0p5()
                                        .rounded_sm()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .text_sm()
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(hover_bg))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.set_active_project_only(p_target.clone(), cx);
                                            if this.active_connection_id != cid {
                                                this.switch_connection(cid, window, cx);
                                            }
                                            this.open_workbench_view(
                                                &format!("Dashboard ({cname})"),
                                                BottomViewMode::Dashboard,
                                                window,
                                                cx,
                                            );
                                        }))
                                        .child(Icon::new(IconName::Table).size_3p5())
                                        .child(format!("Dashboard ({})", c.name))
                                }))
                            }
                        })
                        .child(folder_row(
                            ("proj-diag", p_idx),
                            diag_key,
                            IconName::GitBranch,
                            "Diagrams",
                            diag_expanded,
                        ))
                        .when(diag_expanded, |el| {
                            let proj_conns: Vec<_> = connections
                                .iter()
                                .filter(|c| c.project_name() == proj)
                                .cloned()
                                .collect();
                            if proj_conns.is_empty() {
                                el.child(
                                    div()
                                        .pl_9()
                                        .pr_2()
                                        .py_0p5()
                                        .text_sm()
                                        .text_color(muted)
                                        .child(ferrumdb_core::t(locale, "nav.empty_project_conns")),
                                )
                            } else {
                                el.children(proj_conns.into_iter().enumerate().map(|(di, c)| {
                                    let cid = c.id;
                                    let cname = c.name.clone();
                                    let p_target = proj_name.clone();
                                    div()
                                        .id(("proj-diag-conn", p_idx * 1000 + di))
                                        .pl_9()
                                        .pr_2()
                                        .py_0p5()
                                        .rounded_sm()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .text_sm()
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(hover_bg))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.set_active_project_only(p_target.clone(), cx);
                                            if this.active_connection_id != cid {
                                                this.switch_connection(cid, window, cx);
                                            }
                                            this.open_workbench_view(
                                                &format!("Diagrama ER ({cname})"),
                                                BottomViewMode::Erd,
                                                window,
                                                cx,
                                            );
                                        }))
                                        .child(Icon::new(IconName::GitBranch).size_3p5())
                                        .child(format!("Diagrama ER ({})", c.name))
                                }))
                            }
                        })
                        .child(
                            folder_row(
                                ("proj-scripts", p_idx),
                                scripts_key,
                                IconName::FileText,
                                "Scripts",
                                scripts_expanded,
                            )
                            .context_menu({
                                let app_s = app_entity.clone();
                                move |menu, _, _| {
                                    let s1 = app_s.clone();
                                    let s2 = app_s.clone();
                                    menu.item(
                                        PopupMenuItem::new("Novo Script SQL")
                                            .icon(IconName::Plus)
                                            .on_click(move |_, window, cx| {
                                                s1.update(cx, |app, cx| {
                                                    app.new_sql_script(window, cx);
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new("Abrir Script SQL...")
                                            .icon(IconName::FolderOpen)
                                            .on_click(move |_, window, cx| {
                                                s2.update(cx, |app, cx| {
                                                    app.open_sql_script(window, cx);
                                                });
                                            }),
                                    )
                                }
                            }),
                        )
                        .when(scripts_expanded, |el| {
                            el.children(
                                script_titles
                                    .iter()
                                    .filter(|(_, _, p)| p == proj)
                                    .map(|(tab_idx, title, _)| {
                                let tname = title.clone();
                                let tidx = *tab_idx;
                                let s_app = app_entity.clone();
                                div()
                                    .id(("proj-script-item", p_idx * 1000 + tidx))
                                    .pl_9()
                                    .pr_2()
                                    .py_0p5()
                                    .rounded_sm()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .text_sm()
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover_bg))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.select_tab(tidx, window, cx);
                                    }))
                                    .context_menu(move |menu, _, _| {
                                        let a1 = s_app.clone();
                                        let a2 = s_app.clone();
                                        let a3 = s_app.clone();
                                        menu.item(
                                            PopupMenuItem::new("Abrir Script")
                                                .icon(IconName::FileText)
                                                .on_click(move |_, window, cx| {
                                                    a1.update(cx, |app, cx| {
                                                        app.select_tab(tidx, window, cx);
                                                    });
                                                }),
                                        )
                                        .item(
                                            PopupMenuItem::new("Duplicar Script")
                                                .icon(IconName::Copy)
                                                .on_click(move |_, window, cx| {
                                                    a2.update(cx, |app, cx| {
                                                        app.select_tab(tidx, window, cx);
                                                        app.duplicate_active_tab(window, cx);
                                                    });
                                                }),
                                        )
                                        .separator()
                                        .item(
                                            PopupMenuItem::new("Excluir Script")
                                                .icon(IconName::Trash)
                                                .on_click(move |_, window, cx| {
                                                    a3.update(cx, |app, cx| {
                                                        app.close_tab(tidx, window, cx);
                                                    });
                                                }),
                                        )
                                    })
                                    .child(Icon::new(IconName::FileText).size_3p5())
                                    .child(tname)
                            }))
                        })
                    })
            })
            .collect();

        let tree_ctx_app = app_entity.clone();
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .px_2()
                    .py_0p5()
                    .border_b_1()
                    .border_color(border_color)
                    .child(
                        Button::new("proj-new-project-btn")
                            .ghost()
                            .small()
                            .icon(IconName::Plus)
                            .tooltip("Novo Projeto")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_project_modal(window, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .relative()
                    .overflow_hidden()
                    .child(
                        div()
                            .id("projects-tree-scroll")
                            .size_full()
                            .flex()
                            .flex_col()
                            .items_start()
                            .track_scroll(projects_scroll_handle)
                            .overflow_scroll()
                            .child(
                                div()
                                    .flex_none()
                                    .min_size_full()
                                    .p_1()
                                    .whitespace_nowrap()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .children(project_nodes)
                                    .child(
                                        div()
                                            .id("projects-tree-empty-space")
                                            .flex_1()
                                            .min_h_12()
                                            .context_menu(move |menu, _, _| {
                                                let a = tree_ctx_app.clone();
                                                menu.item(
                                                    PopupMenuItem::new("Novo Projeto...")
                                                        .icon(IconName::Plus)
                                                        .on_click(move |_, window, cx| {
                                                            a.update(cx, |app, cx| {
                                                                app.open_project_modal(window, cx);
                                                            });
                                                        }),
                                                )
                                            }),
                                    ),
                            ),
                    )
                    .scrollbar(projects_scroll_handle, ScrollbarAxis::Both),
            )
    };

    div()
        .flex()
        .flex_col()
        .size_full()
        .overflow_hidden()
        .bg(bg_main)
        .border_r_1()
        .border_color(border_color)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(border_color)
                .bg(bg_sidebar)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .child(header_tab(
                            "nav-tab-connections",
                            SidebarTab::Connections,
                            IconName::Database,
                            ferrumdb_core::t(locale, "nav.tab.connections"),
                        ))
                        .child(header_tab(
                            "nav-tab-projects",
                            SidebarTab::Projects,
                            IconName::Folder,
                            ferrumdb_core::t(locale, "nav.tab.projects"),
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_0p5()
                        .pr_1()
                        .child(
                            Button::new("nav-new-conn")
                                .ghost()
                                .small()
                                .icon(IconName::Plus)
                                .tooltip(ferrumdb_core::t(locale, "nav.tooltip.new_conn"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_connection_form(cx);
                                })),
                        )
                        .child(
                            Button::new("nav-only-connected")
                                .ghost()
                                .small()
                                .icon(IconName::Database)
                                .tooltip(if nav_only_connected {
                                    ferrumdb_core::t(locale, "nav.tooltip.only_connected_on")
                                } else {
                                    ferrumdb_core::t(locale, "nav.tooltip.only_connected_off")
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_nav_only_connected(cx);
                                })),
                        )
                        .child(
                            Button::new("nav-link-editor")
                                .ghost()
                                .small()
                                .icon(IconName::GitBranch)
                                .tooltip(if nav_link_editor {
                                    ferrumdb_core::t(locale, "nav.tooltip.link_editor_on")
                                } else {
                                    ferrumdb_core::t(locale, "nav.tooltip.link_editor_off")
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_nav_link_editor(cx);
                                })),
                        )
                        .child(
                            Button::new("nav-collapse-all")
                                .ghost()
                                .small()
                                .icon(IconName::ChevronsLeft)
                                .tooltip(ferrumdb_core::t(locale, "nav.tooltip.collapse_all"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.collapse_all_navigator(cx);
                                })),
                        )
                        .child(
                            Button::new("nav-refresh-conn")
                                .ghost()
                                .small()
                                .icon(IconName::RefreshCw)
                                .tooltip(ferrumdb_core::t(locale, "nav.tooltip.refresh"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.refresh_schema_action(cx);
                                })),
                        ),
                ),
        )
        .when(sidebar_tab == SidebarTab::Connections, |el| {
            el.child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_1p5()
                    .py_1()
                    .child(div().flex_1().child(Input::new(table_filter).small()))
                    .child(
                        Button::new("clear-table-filter")
                            .ghost()
                            .small()
                            .icon(IconName::X)
                            .tooltip(ferrumdb_core::t(locale, "nav.tooltip.clear_filter"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.clear_table_filter(window, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .relative()
                    .overflow_hidden()
                    .child(
                        div()
                            .id("navigator-tree-scroll")
                            .size_full()
                            .flex()
                            .flex_col()
                            .items_start()
                            .track_scroll(nav_scroll_handle)
                            .overflow_scroll()
                            .child(
                                div()
                                    .flex_none()
                                    .min_size_full()
                                    .px_1()
                                    .whitespace_nowrap()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .children(connection_items),
                            ),
                    )
                    .scrollbar(nav_scroll_handle, ScrollbarAxis::Both),
            )
        })
        .when(sidebar_tab == SidebarTab::Projects, |el| {
            el.child(projects_tree)
        })
}

fn add_dbeaver_node_submenus(
    menu: PopupMenu,
    app: Entity<FerrumDbApp>,
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    if app
        .read(cx)
        .active_connection()
        .is_some_and(|c| c.driver.is_nosql())
    {
        return menu;
    }
    let e_sql = app.clone();
    let e_create = app.clone();
    let e_erd = app.clone();
    let e_filter = app.clone();
    let e_cmp = app.clone();
    let e_tools = app;

    let l = crate::app::current_locale(cx);
    menu.submenu_with_icon(
        Some(Icon::new(IconName::Code)),
        ferrumdb_core::t(l, "menu.sql_editor"),
        window,
        cx,
        move |sub, _, cx| {
            crate::toolbar::add_sql_open_menu_items(
                sub,
                e_sql.clone(),
                crate::app::current_locale(cx),
            )
        },
    )
    .submenu_with_icon(
        Some(Icon::new(IconName::Plus)),
        ferrumdb_core::t(l, "nav.ctx.create_menu"),
        window,
        cx,
        move |sub, _, cx| {
            let sl = crate::app::current_locale(cx);
            let c1 = e_create.clone();
            let c2 = e_create.clone();
            let c3 = e_create.clone();
            sub.item(
                PopupMenuItem::new(ferrumdb_core::t(sl, "menu.db.new_table"))
                    .icon(IconName::Table)
                    .on_click(move |_, window, cx| {
                        c1.update(cx, |app, cx| app.open_create_table_modal(window, cx));
                    }),
            )
            .item(
                PopupMenuItem::new(ferrumdb_core::t(sl, "nav.ctx.new_conn"))
                    .icon(IconName::Database)
                    .on_click(move |_, _, cx| {
                        c2.update(cx, |app, cx| app.open_connection_form(cx));
                    }),
            )
            .item(
                PopupMenuItem::new(ferrumdb_core::t(sl, "menu.file.new_sql"))
                    .icon(IconName::FileText)
                    .on_click(move |_, window, cx| {
                        c3.update(cx, |app, cx| app.new_sql_script(window, cx));
                    }),
            )
        },
    )
    .item(
        PopupMenuItem::new(ferrumdb_core::t(l, "nav.ctx.view_db_erd"))
            .icon(IconName::GitBranch)
            .on_click(move |_, window, cx| {
                e_erd.update(cx, |app, cx| {
                    app.open_workbench_view(
                        ferrumdb_core::t(l, "menu.db.er_diagram"),
                        BottomViewMode::Erd,
                        window,
                        cx,
                    );
                });
            }),
    )
    .submenu_with_icon(
        Some(Icon::new(IconName::ListFilter)),
        ferrumdb_core::t(l, "nav.ctx.filter_menu"),
        window,
        cx,
        move |sub, _, cx| {
            let sl = crate::app::current_locale(cx);
            let f1 = e_filter.clone();
            let f2 = e_filter.clone();
            sub.item(
                PopupMenuItem::new(ferrumdb_core::t(sl, "nav.ctx.filter_objects"))
                    .icon(IconName::Search)
                    .on_click(move |_, window, cx| {
                        f1.update(cx, |app, cx| app.open_quick_search(window, cx));
                    }),
            )
            .item(
                PopupMenuItem::new(ferrumdb_core::t(sl, "nav.ctx.clear_table_filter"))
                    .icon(IconName::X)
                    .on_click(move |_, window, cx| {
                        f2.update(cx, |app, cx| {
                            app.table_filter.update(cx, |input, cx| {
                                input.set_value(String::new(), window, cx);
                            });
                            app.status_message =
                                ferrumdb_core::t(sl, "nav.ctx.filter_cleared").to_string();
                            cx.notify();
                        });
                    }),
            )
        },
    )
    .submenu_with_icon(
        Some(Icon::new(IconName::GitBranch)),
        ferrumdb_core::t(l, "nav.ctx.compare_migrate"),
        window,
        cx,
        move |sub, _, cx| {
            let sl = crate::app::current_locale(cx);
            let m1 = e_cmp.clone();
            let m2 = e_cmp.clone();
            let m3 = e_cmp.clone();
            sub.item(
                PopupMenuItem::new(ferrumdb_core::t(sl, "nav.ctx.capture_baseline"))
                    .icon(IconName::Camera)
                    .on_click(move |_, _, cx| {
                        m1.update(cx, |app, cx| app.capture_compare_baseline(cx));
                    }),
            )
            .item(
                PopupMenuItem::new(ferrumdb_core::t(sl, "menu.db.compare_schemas"))
                    .icon(IconName::GitBranch)
                    .on_click(move |_, window, cx| {
                        m2.update(cx, |app, cx| {
                            app.open_workbench_view(
                                ferrumdb_core::t(sl, "menu.db.compare_schemas"),
                                BottomViewMode::Compare,
                                window,
                                cx,
                            );
                        });
                    }),
            )
            .item(
                PopupMenuItem::new(ferrumdb_core::t(sl, "nav.ctx.gen_migration_sql"))
                    .icon(IconName::Code)
                    .on_click(move |_, window, cx| {
                        m3.update(cx, |app, cx| app.open_compare_diff_sql(window, cx));
                    }),
            )
        },
    )
    .submenu_with_icon(
        Some(Icon::new(IconName::Settings)),
        ferrumdb_core::t(l, "menu.db.tools"),
        window,
        cx,
        move |sub, _, cx| {
            let sl = crate::app::current_locale(cx);
            let supports_sessions = e_tools
                .read(cx)
                .active_connection()
                .map(|c| c.driver.capabilities().supports_sessions_view)
                .unwrap_or(true);
            let t1 = e_tools.clone();
            let t2 = e_tools.clone();
            let t3 = e_tools.clone();
            let t4 = e_tools.clone();
            sub.when(supports_sessions, |m| {
                m.item(
                    PopupMenuItem::new(ferrumdb_core::t(sl, "menu.window.sessions_locks"))
                        .icon(IconName::List)
                        .on_click(move |_, window, cx| {
                            t1.update(cx, |app, cx| {
                                app.open_workbench_view(
                                    ferrumdb_core::t(sl, "menu.window.sessions_locks"),
                                    BottomViewMode::Sessions,
                                    window,
                                    cx,
                                );
                            });
                        }),
                )
            })
            .item(
                PopupMenuItem::new("Dashboard")
                    .icon(IconName::Table)
                    .on_click(move |_, window, cx| {
                        t2.update(cx, |app, cx| {
                            app.open_workbench_view(
                                "Dashboard",
                                BottomViewMode::Dashboard,
                                window,
                                cx,
                            );
                        });
                    }),
            )
            .separator()
            .item(
                PopupMenuItem::new(ferrumdb_core::t(sl, "menu.db.export_full_ddl"))
                    .icon(IconName::Code)
                    .on_click(move |_, window, cx| {
                        t3.update(cx, |app, cx| app.open_full_schema_ddl(window, cx));
                    }),
            )
            .item(
                PopupMenuItem::new(ferrumdb_core::t(sl, "menu.file.import_csv"))
                    .icon(IconName::FileSpreadsheet)
                    .on_click(move |_, window, cx| {
                        t4.update(cx, |app, cx| app.import_csv_file(window, cx));
                    }),
            )
        },
    )
}

pub fn format_table_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * 1024;
    const GB: u64 = 1024 * 1024 * 1024;
    if bytes < KB {
        format!("{bytes}B")
    } else if bytes < MB {
        format!("{}K", bytes / KB)
    } else if bytes < GB {
        let mb = bytes as f64 / MB as f64;
        if (mb - mb.round()).abs() < 0.05 {
            format!("{}M", mb.round() as u64)
        } else {
            format!("{mb:.1}M")
        }
    } else {
        let gb = bytes as f64 / GB as f64;
        if (gb - gb.round()).abs() < 0.05 {
            format!("{}G", gb.round() as u64)
        } else {
            format!("{gb:.1}G")
        }
    }
}

pub fn render_bookmark_rename_modal(
    name_input: &Entity<InputState>,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let bg = theme.background;
    let border_color = theme.border;
    div()
        .id("bm-rename-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x00000066))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_bookmark_rename(cx);
        }))
        .child(
            div()
                .id("bm-rename-card")
                .w(px(360.))
                .bg(bg)
                .border_1()
                .border_color(border_color)
                .rounded_md()
                .shadow_lg()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(div().text_sm().font_semibold().child("Renomear Bookmark"))
                .child(Input::new(name_input).small())
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("bm-rename-cancel")
                                .outline()
                                .small()
                                .label("Cancelar")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_bookmark_rename(cx);
                                })),
                        )
                        .child(
                            Button::new("bm-rename-save")
                                .primary()
                                .small()
                                .label("Salvar")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.submit_bookmark_rename(cx);
                                })),
                        ),
                ),
        )
}

pub fn render_table_rename_modal(
    name_input: &Entity<InputState>,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let bg = theme.background;
    let border_color = theme.border;
    div()
        .id("tbl-rename-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x00000066))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_rename_table(cx);
        }))
        .child(
            div()
                .id("tbl-rename-card")
                .w(px(360.))
                .bg(bg)
                .border_1()
                .border_color(border_color)
                .rounded_md()
                .shadow_lg()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(div().text_sm().font_semibold().child("Renomear Tabela"))
                .child(Input::new(name_input).small())
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("tbl-rename-cancel")
                                .outline()
                                .small()
                                .label("Cancelar")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_rename_table(cx);
                                })),
                        )
                        .child(
                            Button::new("tbl-rename-save")
                                .primary()
                                .small()
                                .label("Renomear")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.submit_rename_table(cx);
                                })),
                        ),
                ),
        )
}

type ServerGroupKey = (
    DriverKind,
    String,
    u16,
    String,
    Option<(String, u16)>,
);

struct GroupedConnection<'a> {
    representative: &'a ConnectionConfig,
    databases: Vec<String>,
}

fn normalized_connection_host(host: &str) -> String {
    let trimmed = host.trim().to_ascii_lowercase();
    if trimmed == "127.0.0.1" || trimmed == "::1" || trimmed == "localhost" {
        "localhost".to_string()
    } else {
        trimmed
    }
}

fn connection_server_group_key(conn: &ConnectionConfig) -> Option<ServerGroupKey> {
    let host = conn
        .host
        .as_deref()
        .map(str::trim)
        .filter(|h| !h.is_empty())?;
    let port = conn
        .port
        .unwrap_or_else(|| ferrumdb_core::default_port_for_driver(&conn.driver));
    let user = conn
        .username
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .to_string();
    let ssh = conn
        .ssh_tunnel
        .as_ref()
        .map(|t| (normalized_connection_host(&t.host), t.port));
    Some((
        conn.driver.clone(),
        normalized_connection_host(host),
        port,
        user,
        ssh,
    ))
}

fn group_connections_by_server<'a>(
    conns: &[&'a ConnectionConfig],
    active_connection: Option<ConnectionId>,
    connected_connections: &HashSet<ConnectionId>,
) -> Vec<GroupedConnection<'a>> {
    let mut key_to_idx: HashMap<ServerGroupKey, usize> = HashMap::new();
    let mut groups: Vec<Vec<&'a ConnectionConfig>> = Vec::new();

    for &conn in conns {
        if let Some(key) = connection_server_group_key(conn) {
            if let Some(&idx) = key_to_idx.get(&key) {
                groups[idx].push(conn);
            } else {
                key_to_idx.insert(key, groups.len());
                groups.push(vec![conn]);
            }
        } else {
            groups.push(vec![conn]);
        }
    }

    groups
        .into_iter()
        .map(|members| {
            let representative = members
                .iter()
                .copied()
                .find(|c| Some(c.id) == active_connection)
                .or_else(|| {
                    members
                        .iter()
                        .copied()
                        .find(|c| connected_connections.contains(&c.id))
                })
                .unwrap_or(members[0]);

            let mut databases = Vec::new();
            for m in &members {
                if let Some(db) = m.database.as_deref().map(str::trim).filter(|d| !d.is_empty())
                    && !databases.iter().any(|existing| existing == db)
                {
                    databases.push(db.to_string());
                }
            }

            GroupedConnection {
                representative,
                databases,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{format_table_size, group_connections_by_server};
    use ferrumdb_core::ConnectionConfig;
    use std::collections::HashSet;

    #[test]
    fn formats_table_sizes_like_dbeaver() {
        assert_eq!(format_table_size(512), "512B");
        assert_eq!(format_table_size(8192), "8K");
        assert_eq!(format_table_size(24 * 1024), "24K");
        assert_eq!(format_table_size(2 * 1024 * 1024), "2M");
        assert_eq!(format_table_size(1536 * 1024), "1.5M");
    }

    #[test]
    fn groups_same_driver_host_port_and_user_including_loopback() {
        let c1 = ConnectionConfig::postgres("Desenvolvimento", "localhost", 5432, "db_dev", "postgres", None);
        let c2 = ConnectionConfig::postgres("Teste", "127.0.0.1", 5432, "db_test", "postgres", None);
        let c3 = ConnectionConfig::postgres("OutroUser", "localhost", 5432, "db_admin", "admin", None);
        let c4 = ConnectionConfig::postgres("OutraPorta", "localhost", 5433, "db_5433", "postgres", None);
        let c5 = ConnectionConfig::sqlite_in_memory("Local SQLite");

        let refs = vec![&c1, &c2, &c3, &c4, &c5];
        let mut connected = HashSet::new();
        connected.insert(c2.id);

        let grouped = group_connections_by_server(&refs, None, &connected);
        assert_eq!(grouped.len(), 4);
        assert_eq!(grouped[0].representative.id, c2.id);
        assert_eq!(grouped[0].databases, vec!["db_dev", "db_test"]);
        assert_eq!(grouped[1].representative.id, c3.id);
        assert_eq!(grouped[2].representative.id, c4.id);
        assert_eq!(grouped[3].representative.id, c5.id);
    }
}
