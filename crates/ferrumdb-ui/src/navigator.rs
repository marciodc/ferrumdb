use crate::app::FerrumDbApp;
use ferrumdb_core::{ColumnInfo, ConnectionConfig, ConnectionId, SchemaInfo, TableInfo};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Icon, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashMap;

/// Renders the left-hand DBeaver-style Database Navigator tree.
#[allow(clippy::too_many_arguments)]
pub fn render_navigator(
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
    let table_items: Vec<_> = tables
        .iter()
        .enumerate()
        .filter(|(_, tbl)| {
            filter_lower.is_empty() || tbl.name.to_lowercase().contains(&filter_lower)
        })
        .map(|(idx, tbl)| {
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

            div()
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
                        .context_menu(move |menu, _window, _cx| {
                            let tbl_view = menu_table.clone();
                            let tbl_struct = menu_table.clone();
                            let tbl_count = menu_table.clone();
                            let tbl_sel = menu_table.clone();
                            let tbl_ins = menu_table.clone();
                            let tbl_copy = menu_table.clone();
                            let q = menu_query.clone();
                            let e1 = menu_app.clone();
                            let e2 = menu_app.clone();
                            let e3 = menu_app.clone();
                            let e4 = menu_app.clone();
                            let e5 = menu_app.clone();
                            let e6 = menu_app.clone();
                            let e7 = menu_app.clone();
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
                            .item(
                                PopupMenuItem::new("Editor SQL (Novo script)")
                                    .icon(IconName::Code)
                                    .on_click(move |_, window, cx| {
                                        e7.update(cx, |app, cx| {
                                            app.new_tab(window, cx);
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
                })
        })
        .collect();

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
                        .context_menu(move |menu, _window, _cx| {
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
                                .item(
                                    PopupMenuItem::new("Novo Editor SQL")
                                        .icon(IconName::Plus)
                                        .on_click(move |_, window, cx| {
                                            e2.update(cx, |app, cx| {
                                                app.new_tab(window, cx);
                                            });
                                        }),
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
                                    .pl_2()
                                    .text_xs()
                                    .text_color(muted)
                                    .py_0p5()
                                    .child(format!("▾ Tabelas ({tbl_count})")),
                            )
                            .child(div().pl_2().flex().flex_col().children(tbls)),
                    )
                })
        })
        .collect();

    div()
        .flex()
        .flex_col()
        .size_full()
        .bg(bg_sidebar)
        .border_r_1()
        .border_color(border_color)
        .p_2()
        .gap_1()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px_2()
                .py_1()
                .border_b_1()
                .border_color(border_color)
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .child("Conexões"),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .px_1()
                .pb_1()
                .child(div().flex_1().child(Input::new(table_filter)))
                .child(
                    Button::new("clear-table-filter")
                        .icon(IconName::X)
                        .tooltip("Limpar filtro de tabelas")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.clear_table_filter(window, cx);
                        })),
                ),
        )
        .child(
            div()
                .id("navigator-tree-scroll")
                .flex_1()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_0p5()
                .children(connection_items),
        )
}
