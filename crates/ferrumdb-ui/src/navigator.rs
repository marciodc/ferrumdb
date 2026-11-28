use crate::app::{BottomViewMode, FerrumDbApp, NavObjectKind, SidebarTab};
use ferrumdb_core::{ColumnInfo, ConnectionConfig, ConnectionId, SchemaInfo, TableInfo};
use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Icon, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::{HashMap, HashSet};

/// Renders the left-hand DBeaver-style Database Navigator tree.
#[allow(clippy::too_many_arguments)]
pub fn render_navigator(
    sidebar_tab: SidebarTab,
    nav_tables_expanded: bool,
    nav_views_expanded: bool,
    nav_objects: &HashMap<NavObjectKind, Vec<String>>,
    nav_expanded: &HashSet<NavObjectKind>,
    connections: &[ConnectionConfig],
    active_connection: ConnectionId,
    schemas: &[SchemaInfo],
    active_schema: Option<&str>,
    tables: &[TableInfo],
    table_filter: &Entity<InputState>,
    filter_text: &str,
    expanded_columns: &HashMap<String, Vec<ColumnInfo>>,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let bg_sidebar = theme.sidebar;
    let hover_bg = theme.accent;
    let active_bg = theme.accent;
    let border_color = theme.border;
    let app_entity = cx.entity().clone();

    let filter_lower = filter_text.trim().to_lowercase();
    let mut table_items = Vec::new();
    let mut view_items = Vec::new();
    for (idx, tbl) in tables
        .iter()
        .enumerate()
        .filter(|(_, tbl)| {
            filter_lower.is_empty() || tbl.name.to_lowercase().contains(&filter_lower)
        })
    {
        let is_view = tbl.is_view;
            let table_name = tbl.name.clone();
            let toggle_name = table_name.clone();
            let inspect_name = table_name.clone();
            let query_for_table = match active_schema {
                Some(s) if s != "main" => {
                    format!("SELECT * FROM \"{s}\".\"{table_name}\" LIMIT 100;")
                }
                _ => format!("SELECT * FROM \"{table_name}\" LIMIT 100;"),
            };
            let count_name = table_name.clone();
            let menu_table = table_name.clone();
            let preview_table = table_name.clone();
            let menu_query = query_for_table.clone();
            let menu_app = app_entity.clone();
            let cols = expanded_columns.get(&table_name).cloned();
            let is_expanded = cols.is_some();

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
                        .hover(move |s| s.bg(hover_bg))
                        .child(
                            div()
                                .id(("nav-toggle", idx))
                                .w_4()
                                .text_xs()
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
                                .flex_1()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .text_xs()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_table_preview(
                                        preview_table.clone(),
                                        query_for_table.clone(),
                                        window,
                                        cx,
                                    );
                                }))
                                .child(
                                    Icon::new(if tbl.is_view {
                                        IconName::Eye
                                    } else {
                                        IconName::Table
                                    })
                                    .text_color(muted),
                                )
                                .child(table_name),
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
                            menu.item(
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
                            .submenu_with_icon(
                                Some(Icon::new(IconName::Code)),
                                "Editor SQL",
                                window,
                                cx,
                                move |sub, _, _| {
                                    crate::toolbar::add_sql_open_menu_items(sub, e7.clone())
                                },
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
                            .item(
                                PopupMenuItem::new("Gerar SQL: SELECT")
                                    .icon(IconName::Play)
                                    .on_click(move |_, window, cx| {
                                        e4.update(cx, |app, cx| {
                                            app.open_table_sql_template_by_name(
                                                &tbl_sel, false, window, cx,
                                            );
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new("Gerar SQL: INSERT")
                                    .icon(IconName::Plus)
                                    .on_click(move |_, window, cx| {
                                        e5.update(cx, |app, cx| {
                                            app.open_table_sql_template_by_name(
                                                &tbl_ins, true, window, cx,
                                            );
                                        });
                                    }),
                            )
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
                            .item(
                                PopupMenuItem::new("Copiar DDL")
                                    .icon(IconName::Code)
                                    .on_click(move |_, _, cx| {
                                        e8.update(cx, |app, cx| {
                                            app.copy_table_ddl(&tbl_ddl, cx);
                                        });
                                    }),
                            )
                            .separator()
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
                        })
                        .child(
                            div()
                                .id(("nav-count", idx))
                                .px_1()
                                .rounded_sm()
                                .text_xs()
                                .text_color(muted)
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.count_table_rows(&count_name, cx);
                                }))
                                .child(Icon::new(IconName::Hash)),
                        )
                        .child(
                            div()
                                .id(("nav-struct", idx))
                                .px_1()
                                .rounded_sm()
                                .text_xs()
                                .text_color(muted)
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.inspect_table_structure(&inspect_name, cx);
                                }))
                                .child(Icon::new(IconName::Code)),
                        ),
                )
                .when_some(cols, |parent, column_list| {
                    parent.child(
                        div()
                            .flex()
                            .flex_col()
                            .pl_6()
                            .children(column_list.into_iter().map(|col| {
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .pr_2()
                                    .py_0p5()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .when(col.is_primary_key, |el| {
                                                el.child(Icon::new(IconName::KeyRound))
                                            })
                                            .child(col.name),
                                    )
                                    .child(col.type_name)
                            })),
                    )
                });
        if is_view {
            view_items.push(item);
        } else {
            table_items.push(item);
        }
    }

    let schema_items: Vec<_> = schemas
        .iter()
        .enumerate()
        .map(|(idx, sch)| {
            let name = sch.name.clone();
            let select_name = name.clone();
            let is_active = active_schema == Some(name.as_str());
            div()
                .id(("nav-schema", idx))
                .px_2()
                .py_0p5()
                .rounded_sm()
                .text_xs()
                .cursor_pointer()
                .when(is_active, |el| el.bg(active_bg))
                .hover(move |s| s.bg(hover_bg))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.select_schema(select_name.clone(), cx);
                }))
                .child(format!("▾ {name}"))
        })
        .collect();

    let mut schema_items_opt = Some(schema_items);
    let mut table_items_opt = Some(table_items);
    let mut view_items_opt = Some(view_items);

    let connection_items: Vec<_> = connections
        .iter()
        .enumerate()
        .map(|(idx, conn)| {
            let is_active = conn.id == active_connection;
            let conn_id = conn.id;
            let is_demo =
                conn.name == "FerrumDB Demo" && conn.file_path.as_deref() == Some(":memory:");
            let chevron = if is_active { "▾" } else { "▸" };
            let ro_tag = if conn.read_only { " [RO]" } else { "" };
            let prod_tag = if conn.is_production { " [PROD]" } else { "" };
            let label = format!(
                "{} ({}){prod_tag}{ro_tag}",
                conn.name,
                conn.driver.display_name()
            );
            let conn_tint = if conn.is_production {
                Some(rgb(0xdc2626))
            } else if conn.read_only {
                Some(rgb(0x2563eb))
            } else {
                None
            };
            let menu_app_conn = app_entity.clone();
            let active_schemas = if is_active {
                schema_items_opt.take()
            } else {
                None
            };
            let active_tables = if is_active {
                table_items_opt.take()
            } else {
                None
            };
            let active_views = if is_active {
                view_items_opt.take()
            } else {
                None
            };

            div()
                .flex()
                .items_center()
                .flex_col()
                .child(
                    div()
                        .id(("nav-conn", idx))
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_1()
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .text_xs()
                        .when(is_active, |el| el.font_semibold().bg(active_bg))
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .when_some(conn_tint, |el, color| el.text_color(color))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.switch_connection(conn_id, window, cx);
                        }))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .overflow_hidden()
                                .child(div().text_color(muted).child(chevron))
                                .child(
                                    Icon::new(IconName::Database)
                                        .text_color(conn_tint.unwrap_or(muted.into())),
                                )
                                .child(div().flex_1().truncate().child(label)),
                        )
                        .context_menu(move |menu, window, cx| {
                            let e1 = menu_app_conn.clone();
                            let e2 = menu_app_conn.clone();
                            let e3 = menu_app_conn.clone();
                            let e4 = menu_app_conn.clone();
                            let e5 = menu_app_conn.clone();
                            let e6 = menu_app_conn.clone();
                            let mut m = menu
                                .item(
                                    PopupMenuItem::new("Conectar / Ativar")
                                        .icon(IconName::Database)
                                        .on_click(move |_, window, cx| {
                                            e1.update(cx, |app, cx| {
                                                app.switch_connection(conn_id, window, cx);
                                            });
                                        }),
                                )
                                .submenu_with_icon(
                                    Some(Icon::new(IconName::Code)),
                                    "Editor SQL",
                                    window,
                                    cx,
                                    move |sub, _, _| {
                                        crate::toolbar::add_sql_open_menu_items(sub, e2.clone())
                                    },
                                )
                                .submenu_with_icon(
                                    Some(Icon::new(IconName::Plus)),
                                    "Criar",
                                    window,
                                    cx,
                                    {
                                        let app_create = menu_app_conn.clone();
                                        move |sub, _, _| {
                                            let c1 = app_create.clone();
                                            let c2 = app_create.clone();
                                            sub.item(
                                                PopupMenuItem::new("Nova Tabela...")
                                                    .icon(IconName::Table)
                                                    .on_click(move |_, window, cx| {
                                                        c1.update(cx, |app, cx| {
                                                            app.open_create_table_modal(window, cx);
                                                        });
                                                    }),
                                            )
                                            .item(
                                                PopupMenuItem::new("Nova Conexão...")
                                                    .icon(IconName::Database)
                                                    .on_click(move |_, _, cx| {
                                                        c2.update(cx, |app, cx| {
                                                            app.open_connection_form(cx);
                                                        });
                                                    }),
                                            )
                                        }
                                    },
                                )
                                .submenu_with_icon(
                                    Some(Icon::new(IconName::Settings)),
                                    "Ferramentas",
                                    window,
                                    cx,
                                    {
                                        let app_tools = menu_app_conn.clone();
                                        move |sub, _, _| {
                                            let t1 = app_tools.clone();
                                            let t2 = app_tools.clone();
                                            let t3 = app_tools.clone();
                                            sub.item(
                                                PopupMenuItem::new("Sessões & Locks")
                                                    .icon(IconName::List)
                                                    .on_click(move |_, _, cx| {
                                                        t1.update(cx, |app, cx| {
                                                            app.set_bottom_view(
                                                                BottomViewMode::Sessions,
                                                                cx,
                                                            );
                                                        });
                                                    }),
                                            )
                                            .item(
                                                PopupMenuItem::new("Dashboard")
                                                    .icon(IconName::Table)
                                                    .on_click(move |_, _, cx| {
                                                        t2.update(cx, |app, cx| {
                                                            app.set_bottom_view(
                                                                BottomViewMode::Dashboard,
                                                                cx,
                                                            );
                                                        });
                                                    }),
                                            )
                                            .item(
                                                PopupMenuItem::new("Comparar / Migrar")
                                                    .icon(IconName::GitBranch)
                                                    .on_click(move |_, _, cx| {
                                                        t3.update(cx, |app, cx| {
                                                            app.set_bottom_view(
                                                                BottomViewMode::Compare,
                                                                cx,
                                                            );
                                                        });
                                                    }),
                                            )
                                        }
                                    },
                                )
                                .separator()
                                .item(
                                    PopupMenuItem::new("Atualizar Schema")
                                        .icon(IconName::RefreshCw)
                                        .on_click(move |_, _, cx| {
                                            e3.update(cx, |app, cx| {
                                                app.refresh_schema_action(cx);
                                            });
                                        }),
                                );
                            if !is_demo {
                                m = m
                                    .item(
                                        PopupMenuItem::new("Editar Conexão...")
                                            .icon(IconName::Pencil)
                                            .on_click(move |_, window, cx| {
                                                e4.update(cx, |app, cx| {
                                                    app.edit_connection(conn_id, window, cx);
                                                });
                                            }),
                                    )
                                    .item(
                                        PopupMenuItem::new("Duplicar Conexão")
                                            .icon(IconName::Copy)
                                            .on_click(move |_, _, cx| {
                                                e5.update(cx, |app, cx| {
                                                    app.duplicate_connection(conn_id, cx);
                                                });
                                            }),
                                    )
                                    .separator()
                                    .item(
                                        PopupMenuItem::new("Excluir Conexão")
                                            .icon(IconName::Trash)
                                            .on_click(move |_, window, cx| {
                                                e6.update(cx, |app, cx| {
                                                    app.delete_connection(conn_id, window, cx);
                                                });
                                            }),
                                    );
                            }
                            m
                        })
                        .when(!is_demo, |el| {
                            el.child(
                                div()
                                    .id(("dup-conn", idx))
                                    .text_xs()
                                    .text_color(muted)
                                    .px_1()
                                    .rounded_sm()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.duplicate_connection(conn_id, cx);
                                    }))
                                    .child(Icon::new(IconName::Copy)),
                            )
                            .child(
                                div()
                                    .id(("edit-conn", idx))
                                    .text_xs()
                                    .text_color(muted)
                                    .px_1()
                                    .rounded_sm()
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.edit_connection(conn_id, window, cx);
                                    }))
                                    .child(Icon::new(IconName::Pencil)),
                            )
                            .child(
                                div()
                                    .id(("del-conn", idx))
                                    .text_xs()
                                    .text_color(muted)
                                    .px_1()
                                    .rounded_sm()
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.delete_connection(conn_id, window, cx);
                                    }))
                                    .child("×"),
                            )
                        }),
                )
                .when_some(active_tables, |el, tbls| {
                    let tbl_count = tbls.len();
                    let views = active_views.unwrap_or_default();
                    let view_count = views.len();
                    let sch_list = active_schemas.unwrap_or_default();
                    let has_multi_schemas = sch_list.len() > 1;
                    el.child(
                        div()
                            .w_full()
                            .pl_3()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .when(has_multi_schemas, |s| s.children(sch_list))
                            .child(
                                div()
                                    .id(("nav-folder-tables", idx))
                                    .pl_2()
                                    .text_xs()
                                    .text_color(muted)
                                    .py_0p5()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.nav_tables_expanded = !this.nav_tables_expanded;
                                        cx.notify();
                                    }))
                                    .child(format!(
                                        "{} Tabelas ({tbl_count})",
                                        if nav_tables_expanded { "▾" } else { "▸" }
                                    )),
                            )
                            .when(nav_tables_expanded, |d| {
                                d.child(div().pl_2().flex().flex_col().children(tbls))
                            })
                            .child(
                                div()
                                    .id(("nav-folder-views", idx))
                                    .pl_2()
                                    .text_xs()
                                    .text_color(muted)
                                    .py_0p5()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.nav_views_expanded = !this.nav_views_expanded;
                                        cx.notify();
                                    }))
                                    .child(format!(
                                        "{} Views ({view_count})",
                                        if nav_views_expanded { "▾" } else { "▸" }
                                    )),
                            )
                            .when(nav_views_expanded, |d| {
                                d.child(div().pl_2().flex().flex_col().children(views))
                            })
                            .children(
                                [
                                    (NavObjectKind::Indexes, "Índices"),
                                    (NavObjectKind::Functions, "Funções"),
                                    (NavObjectKind::Sequences, "Sequências"),
                                    (NavObjectKind::Triggers, "Triggers"),
                                ]
                                .into_iter()
                                .map(|(kind, label)| {
                                    let expanded = nav_expanded.contains(&kind);
                                    let items = nav_objects.get(&kind).cloned().unwrap_or_default();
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
                                                .text_xs()
                                                .text_color(muted)
                                                .py_0p5()
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.toggle_nav_object_folder(kind, cx);
                                                }))
                                                .child(format!(
                                                    "{} {label}{count_suffix}",
                                                    if expanded { "▾" } else { "▸" }
                                                )),
                                        )
                                        .when(expanded, |d| {
                                            d.child(
                                                div().pl_5().flex().flex_col().children(
                                                    items.into_iter().map(|name| {
                                                        div()
                                                            .px_2()
                                                            .py_0p5()
                                                            .text_xs()
                                                            .text_color(muted)
                                                            .truncate()
                                                            .child(name)
                                                    }),
                                                ),
                                            )
                                        })
                                }),
                            ),
                    )
                })
        })
        .collect();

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
            .text_xs()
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
        let project_folders: [(&str, IconName, &str); 5] = [
            ("proj-conn", IconName::Database, "Connections"),
            ("proj-bm", IconName::Bookmark, "Bookmarks"),
            ("proj-dash", IconName::Table, "Dashboards"),
            ("proj-diag", IconName::GitBranch, "Diagrams"),
            ("proj-scripts", IconName::FileText, "Scripts"),
        ];
        div()
            .id("projects-tree-scroll")
            .flex_1()
            .overflow_y_scroll()
            .p_1()
            .flex()
            .flex_col()
            .gap_0p5()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .px_1p5()
                    .py_1()
                    .text_xs()
                    .font_semibold()
                    .child(div().text_color(muted).child("▾"))
                    .child(Icon::new(IconName::Folder).size_3p5())
                    .child("General"),
            )
            .children(project_folders.into_iter().map(|(id, icon, label)| {
                div()
                    .id(id)
                    .pl_5()
                    .pr_2()
                    .py_1()
                    .rounded_sm()
                    .flex()
                    .items_center()
                    .gap_1p5()
                    .text_xs()
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover_bg))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        match id {
                            "proj-conn" => this.sidebar_tab = SidebarTab::Connections,
                            "proj-bm" => this.toggle_snippets_panel(cx),
                            "proj-dash" => this.set_bottom_view(BottomViewMode::Dashboard, cx),
                            "proj-diag" => this.set_bottom_view(BottomViewMode::Erd, cx),
                            "proj-scripts" => this.open_recent_sql_script(window, cx),
                            _ => {}
                        }
                        cx.notify();
                    }))
                    .child(div().text_color(muted).child("▸"))
                    .child(Icon::new(icon).size_3p5())
                    .child(label)
            }))
    };

    div()
        .flex()
        .flex_col()
        .size_full()
        .bg(bg_sidebar)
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
                            "Conexões",
                        ))
                        .child(header_tab(
                            "nav-tab-projects",
                            SidebarTab::Projects,
                            IconName::Folder,
                            "Projetos",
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
                                .tooltip("Nova Conexão")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_connection_form(cx);
                                })),
                        )
                        .child(
                            Button::new("nav-refresh-conn")
                                .ghost()
                                .small()
                                .icon(IconName::RefreshCw)
                                .tooltip("Atualizar")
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
                            .tooltip("Limpar filtro")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.clear_table_filter(window, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .id("navigator-tree-scroll")
                    .flex_1()
                    .px_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .children(connection_items),
            )
        })
        .when(sidebar_tab == SidebarTab::Projects, |el| {
            el.child(projects_tree)
        })
}
