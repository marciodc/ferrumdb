use crate::app::FerrumDbApp;
use ferrumdb_core::{ColumnInfo, ForeignKeyInfo, IndexInfo};
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Icon;
use gpui_kit::component::StyledExt as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Section selected in the DBeaver-style Properties (`Propriedades`) left menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructureSection {
    Columns,
    Constraints,
    ForeignKeys,
    Indexes,
    Triggers,
    Dependencies,
    References,
    Partitions,
    Rules,
    Policies,
    Statistics,
    Permissions,
    Ddl,
}

pub fn column_type_badge(col: &ColumnInfo) -> (&'static str, Rgba) {
    if col.is_primary_key {
        return ("PK", rgb(0xca8a04));
    }
    let ty = col.type_name.to_lowercase();
    if ty.contains("bool") {
        ("[✓]", rgb(0x059669))
    } else if ty.contains("int")
        || ty.contains("num")
        || ty.contains("dec")
        || ty.contains("float")
        || ty.contains("double")
        || ty.contains("real")
        || ty.contains("serial")
    {
        ("123", rgb(0x2563eb))
    } else if ty.contains("date") || ty.contains("time") {
        ("⏱", rgb(0xd97706))
    } else if ty.contains("uuid") {
        ("ID", rgb(0x7c3aed))
    } else if ty.contains("json") {
        ("{}", rgb(0xea580c))
    } else if ty.contains("[]") || ty.contains("array") {
        ("[]", rgb(0x0891b2))
    } else if ty.contains("bytea") || ty.contains("blob") || ty.contains("binary") {
        ("01", rgb(0x64748b))
    } else {
        ("AZ", rgb(0x0284c7))
    }
}

/// Full metadata snapshot for the selected table's Structure tab.
#[derive(Debug, Clone)]
pub struct TableStructure {
    pub table_name: String,
    pub columns: Vec<ColumnInfo>,
    pub indexes: Vec<IndexInfo>,
    pub foreign_keys: Vec<ForeignKeyInfo>,
    pub triggers: Vec<(String, String)>,
    pub ddl: String,
}

/// Inline creation form state for Foreign Keys and Indexes in Properties.
pub struct StructureFormState {
    pub fk_create_open: bool,
    pub fk_col_input: Entity<InputState>,
    pub fk_ref_table_input: Entity<InputState>,
    pub fk_ref_col_input: Entity<InputState>,
    pub idx_create_open: bool,
    pub idx_unique: bool,
    pub idx_name_input: Entity<InputState>,
    pub idx_cols_input: Entity<InputState>,
}

impl StructureFormState {
    pub fn new(window: &mut Window, cx: &mut Context<FerrumDbApp>) -> Self {
        Self {
            fk_create_open: false,
            fk_col_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx)
                    .placeholder(ferrumdb_core::t(l, "struct.ph.fk_local_col"))
            }),
            fk_ref_table_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx)
                    .placeholder(ferrumdb_core::t(l, "struct.ph.fk_ref_table"))
            }),
            fk_ref_col_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx)
                    .placeholder(ferrumdb_core::t(l, "struct.ph.fk_ref_col"))
            }),
            idx_create_open: false,
            idx_unique: false,
            idx_name_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx)
                    .placeholder(ferrumdb_core::t(l, "struct.ph.idx_name"))
            }),
            idx_cols_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx)
                    .placeholder(ferrumdb_core::t(l, "struct.ph.idx_cols"))
            }),
        }
    }
}

/// Renders the DBeaver-style Properties (`Propriedades`) inspector with a left
/// section list (`Colunas`, `Chaves estrangeiras`, `Índices`, `Triggers`, `DDL`).
#[allow(clippy::too_many_arguments)]
pub fn render_structure_panel(
    structure: Option<&TableStructure>,
    active_section: StructureSection,
    structure_form: &StructureFormState,
    _alter_col_name: &Entity<InputState>,
    _alter_col_type: &Entity<InputState>,
    scroll_handle: &ScrollHandle,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let locale = crate::app::current_locale(cx);
    let border_color = theme.border;
    let muted = theme.muted_foreground;
    let bg_sidebar = theme.sidebar;
    let active_bg = theme.accent;
    let hover_bg = theme.accent;

    let Some(info) = structure else {
        return div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .text_sm()
            .text_color(muted)
            .child(ferrumdb_core::t(locale, "struct.empty"))
            .into_any_element();
    };

    let nav_items: Vec<_> = [
        (ferrumdb_core::t(locale, "struct.sec.columns"), IconName::Columns3, StructureSection::Columns, rgb(0x0284c7)),
        (ferrumdb_core::t(locale, "struct.sec.constraints"), IconName::Check, StructureSection::Constraints, rgb(0x0891b2)),
        (
            ferrumdb_core::t(locale, "struct.sec.fks"),
            IconName::KeyRound,
            StructureSection::ForeignKeys,
            rgb(0x7c3aed),
        ),
        (ferrumdb_core::t(locale, "struct.sec.indexes"), IconName::ListFilter, StructureSection::Indexes, rgb(0x059669)),
        ("Triggers", IconName::Zap, StructureSection::Triggers, rgb(0xea580c)),
        (ferrumdb_core::t(locale, "struct.sec.dependencies"), IconName::GitBranch, StructureSection::Dependencies, rgb(0x6366f1)),
        (ferrumdb_core::t(locale, "struct.sec.references"), IconName::GitBranch, StructureSection::References, rgb(0x8b5cf6)),
        (ferrumdb_core::t(locale, "struct.sec.partitions"), IconName::Table, StructureSection::Partitions, rgb(0x0ea5e9)),
        (ferrumdb_core::t(locale, "struct.sec.rules"), IconName::FileText, StructureSection::Rules, rgb(0x14b8a6)),
        (ferrumdb_core::t(locale, "struct.sec.policies"), IconName::Lock, StructureSection::Policies, rgb(0xec4899)),
        (ferrumdb_core::t(locale, "struct.sec.statistics"), IconName::Hash, StructureSection::Statistics, rgb(0x10b981)),
        (ferrumdb_core::t(locale, "struct.sec.permissions"), IconName::User, StructureSection::Permissions, rgb(0xf59e0b)),
        ("DDL", IconName::Code, StructureSection::Ddl, rgb(0xd97706)),
    ]
    .into_iter()
    .enumerate()
    .map(|(idx, (label, icon, sec, icon_color))| {
        let selected = active_section == sec;
        div()
            .id(("prop-sec", idx))
            .flex()
            .items_center()
            .gap_2()
            .px_2p5()
            .py_1p5()
            .text_xs()
            .cursor_pointer()
            .bg(if selected { active_bg } else { bg_sidebar })
            .when(selected, |el| el.font_semibold())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_structure_section(sec, cx);
            }))
            .child(Icon::new(icon).text_color(icon_color))
            .child(label)
    })
    .collect();

    let (item_count, content) = match active_section {
        StructureSection::Columns => {
            let header = div()
                .flex()
                .items_center()
                .gap_3()
                .px_2()
                .py_1()
                .bg(bg_sidebar)
                .border_b_1()
                .border_color(border_color)
                .text_xs()
                .font_semibold()
                .text_color(muted)
                .child(div().w_48().child(ferrumdb_core::t(locale, "struct.col.name")))
                .child(div().w_8().child("#"))
                .child(div().w_32().child(ferrumdb_core::t(locale, "struct.col.data_type")))
                .child(div().w_20().child(ferrumdb_core::t(locale, "struct.col.prec_len")))
                .child(div().w_16().child(ferrumdb_core::t(locale, "struct.col.not_null")))
                .child(div().w_10().child("PK"))
                .child(div().w_16().child(ferrumdb_core::t(locale, "struct.col.identity")))
                .child(div().w_24().child("Collation"))
                .child(div().w(px(120.)).child(ferrumdb_core::t(locale, "struct.col.default")))
                .child(div().flex_1().child(ferrumdb_core::t(locale, "struct.col.comment")));

            let app_entity = cx.entity().clone();
            let tbl_for_idx = info.table_name.clone();
            let rows: Vec<_> = info
                .columns
                .iter()
                .enumerate()
                .map(|(c_idx, col)| {
                    let not_null = if col.nullable { "[ ]" } else { "[v]" };
                    let pk = if col.is_primary_key { "PK" } else { "" };
                    let default_str = col.default_value.as_deref().unwrap_or("");
                    let comment_str = col.comment.as_deref().unwrap_or("");
                    let precision_str = extract_type_precision(&col.type_name);
                    let identity_str = if col.type_name.to_lowercase().contains("serial")
                        || default_str.to_lowercase().contains("nextval(")
                        || col.type_name.to_lowercase().contains("identity")
                    {
                        "Sim"
                    } else {
                        "—"
                    };
                    let collation_str = if col.type_name.to_lowercase().contains("char")
                        || col.type_name.to_lowercase().contains("text")
                    {
                        "default"
                    } else {
                        "—"
                    };
                    let (badge, badge_color) = column_type_badge(col);
                    let drop_name = col.name.clone();
                    let edit_col = col.clone();
                    let dbl_col = col.clone();
                    let row_app = app_entity.clone();
                    let tbl_idx_clone = tbl_for_idx.clone();
                    div()
                        .id(("prop-col-row", c_idx))
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_2()
                        .py_1()
                        .border_b_1()
                        .border_color(border_color)
                        .text_xs()
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover_bg))
                        .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                            if ev.click_count() >= 2 {
                                this.open_edit_column_modal(dbl_col.clone(), window, cx);
                            }
                        }))
                        .context_menu(move |menu, _, _| {
                            let a_add = row_app.clone();
                            let a_edit = row_app.clone();
                            let a_idx = row_app.clone();
                            let a_fk = row_app.clone();
                            let a_copy = row_app.clone();
                            let a_copy_def = row_app.clone();
                            let a_drop = row_app.clone();
                            let a_ref = row_app.clone();
                            let cname = drop_name.clone();
                            let cname_copy = drop_name.clone();
                            let cname_idx = drop_name.clone();
                            let cname_fk = drop_name.clone();
                            let tbl_idx = tbl_idx_clone.clone();
                            let col_for_edit = edit_col.clone();
                            let col_def = format!(
                                "{} {}{}",
                                edit_col.name,
                                edit_col.type_name,
                                if edit_col.nullable { "" } else { " NOT NULL" }
                            );
                            menu.item(
                                PopupMenuItem::new(ferrumdb_core::t(locale, "struct.ctx.new_column"))
                                    .icon(IconName::Plus)
                                    .on_click(move |_, window, cx| {
                                        a_add.update(cx, |app, cx| {
                                            app.open_add_column_modal(window, cx);
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::tf(
                                    locale,
                                    "struct.ctx.new_idx_for",
                                    &[("col", cname_idx.as_str())],
                                ))
                                    .icon(IconName::ListFilter)
                                    .on_click(move |_, window, cx| {
                                        let idx_n = format!("idx_{tbl_idx}_{cname_idx}");
                                        let col_n = cname_idx.clone();
                                        a_idx.update(cx, |app, cx| {
                                            app.set_structure_section(StructureSection::Indexes, cx);
                                            app.structure_form.idx_create_open = true;
                                            app.structure_form.idx_name_input.update(cx, |i, cx| {
                                                i.set_value(idx_n, window, cx);
                                            });
                                            app.structure_form.idx_cols_input.update(cx, |i, cx| {
                                                i.set_value(col_n, window, cx);
                                            });
                                            cx.notify();
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::tf(
                                    locale,
                                    "struct.ctx.new_fk_for",
                                    &[("col", cname_fk.as_str())],
                                ))
                                    .icon(IconName::KeyRound)
                                    .on_click(move |_, window, cx| {
                                        let col_n = cname_fk.clone();
                                        a_fk.update(cx, |app, cx| {
                                            app.set_structure_section(StructureSection::ForeignKeys, cx);
                                            app.structure_form.fk_create_open = true;
                                            app.structure_form.fk_col_input.update(cx, |i, cx| {
                                                i.set_value(col_n, window, cx);
                                            });
                                            cx.notify();
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::tf(
                                    locale,
                                    "struct.ctx.edit_col",
                                    &[("col", cname.as_str())],
                                ))
                                    .icon(IconName::Pencil)
                                    .on_click(move |_, window, cx| {
                                        let col = col_for_edit.clone();
                                        a_edit.update(cx, |app, cx| {
                                            app.open_edit_column_modal(col, window, cx);
                                        });
                                    }),
                            )
                            .separator()
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(
                                    locale,
                                    "struct.ctx.copy_name_shortcut",
                                ))
                                    .icon(IconName::Copy)
                                    .on_click(move |_, _, cx| {
                                        a_copy.update(cx, |app, cx| {
                                            app.copy_text_to_clipboard(
                                                cname_copy.clone(),
                                                ferrumdb_core::t(
                                                    locale,
                                                    "struct.ctx.col_name_copied",
                                                ),
                                                cx,
                                            );
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(locale, "struct.ctx.copy_def"))
                                    .icon(IconName::Code)
                                    .on_click(move |_, _, cx| {
                                        a_copy_def.update(cx, |app, cx| {
                                            app.copy_text_to_clipboard(
                                                col_def.clone(),
                                                ferrumdb_core::t(
                                                    locale,
                                                    "struct.ctx.col_def_copied",
                                                ),
                                                cx,
                                            );
                                        });
                                    }),
                            )
                            .separator()
                            .item(
                                PopupMenuItem::new(ferrumdb_core::tf(
                                    locale,
                                    "struct.ctx.drop_col",
                                    &[("col", cname.as_str())],
                                ))
                                    .icon(IconName::Trash)
                                    .on_click(move |_, _, cx| {
                                        a_drop.update(cx, |app, cx| {
                                            app.alter_table_drop_column(cname.clone(), cx);
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new("Atualizar (F5)")
                                    .icon(IconName::RefreshCw)
                                    .on_click(move |_, _, cx| {
                                        a_ref.update(cx, |app, cx| {
                                            app.refresh_active_table_structure(cx);
                                        });
                                    }),
                            )
                        })
                        .child(
                            div()
                                .w_48()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .overflow_hidden()
                                .child(
                                    div()
                                        .text_color(badge_color)
                                        .font_semibold()
                                        .child(badge),
                                )
                                .child(div().font_semibold().truncate().child(col.name.clone())),
                        )
                        .child(div().w_8().text_color(muted).child(col.ordinal_position.to_string()))
                        .child(div().w_32().truncate().child(col.type_name.clone()))
                        .child(div().w_20().text_color(muted).truncate().child(precision_str))
                        .child(div().w_16().text_color(muted).child(not_null))
                        .child(div().w_10().font_semibold().text_color(rgb(0xca8a04)).child(pk))
                        .child(div().w_16().text_color(muted).child(identity_str))
                        .child(div().w_24().text_color(muted).child(collation_str))
                        .child(div().w(px(120.)).text_color(muted).truncate().child(default_str.to_string()))
                        .child(div().flex_1().text_color(muted).truncate().child(comment_str.to_string()))
                })
                .collect();

            let empty_app = app_entity.clone();
            let body = crate::results_panel::scroll_both(
                "prop-cols-scroll",
                scroll_handle,
                div()
                    .min_h_full()
                    .flex()
                    .flex_col()
                    .child(header)
                    .children(rows)
                    .child(
                        div()
                            .id("prop-cols-empty")
                            .flex_1()
                            .min_h_12()
                            .context_menu(move |menu, _, _| {
                                let a = empty_app.clone();
                                menu.item(
                                    PopupMenuItem::new("Nova Coluna...")
                                        .icon(IconName::Plus)
                                        .on_click(move |_, window, cx| {
                                            a.update(cx, |app, cx| {
                                                app.open_add_column_modal(window, cx);
                                            });
                                        }),
                                )
                            }),
                    ),
            )
            .into_any_element();
            (info.columns.len(), body)
        }
        StructureSection::Constraints => {
            let mut items: Vec<(String, &'static str, String, Rgba)> = Vec::new();
            let pk_cols: Vec<&str> = info
                .columns
                .iter()
                .filter(|c| c.is_primary_key)
                .map(|c| c.name.as_str())
                .collect();
            if !pk_cols.is_empty() {
                items.push((
                    format!("{}_pkey", info.table_name),
                    "PRIMARY KEY",
                    pk_cols.join(", "),
                    rgb(0xca8a04),
                ));
            }
            for idx in info.indexes.iter().filter(|i| i.unique) {
                items.push((
                    idx.name.clone(),
                    "UNIQUE",
                    idx.columns.join(", "),
                    rgb(0x059669),
                ));
            }
            for fk in &info.foreign_keys {
                items.push((
                    fk.name.clone(),
                    "FOREIGN KEY",
                    format!(
                        "({}) → {}.({})",
                        fk.columns.join(", "),
                        fk.referenced_table,
                        fk.referenced_columns.join(", ")
                    ),
                    rgb(0x7c3aed),
                ));
            }
            let count = items.len();
            let app_cons = cx.entity().clone();
            let header = div()
                .flex()
                .items_center()
                .gap_3()
                .px_2()
                .py_1()
                .bg(bg_sidebar)
                .border_b_1()
                .border_color(border_color)
                .text_xs()
                .font_semibold()
                .text_color(muted)
                .child(div().w_48().child(ferrumdb_core::t(locale, "struct.hdr.name")))
                .child(div().w(px(112.)).child(ferrumdb_core::t(locale, "struct.hdr.type")))
                .child(div().flex_1().child(ferrumdb_core::t(locale, "struct.hdr.cols_expr")));
            let rows: Vec<_> = items
                .into_iter()
                .enumerate()
                .map(|(ci, (name, kind, cols, color))| {
                    let a_row = app_cons.clone();
                    let cname_copy = name.clone();
                    let cname_drop = name.clone();
                    div()
                        .id(("prop-cons-row", ci))
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_2()
                        .py_1()
                        .border_b_1()
                        .border_color(border_color)
                        .text_xs()
                        .hover(move |s| s.bg(hover_bg))
                        .context_menu(move |menu, _, _| {
                            let a1 = a_row.clone();
                            let a2 = a_row.clone();
                            let a3 = a_row.clone();
                            let n_copy = cname_copy.clone();
                            let n_drop = cname_drop.clone();
                            menu.item(
                                PopupMenuItem::new(ferrumdb_core::t(
                                    locale,
                                    "struct.ctx.new_constraint",
                                ))
                                    .icon(IconName::Plus)
                                    .on_click(move |_, window, cx| {
                                        a1.update(cx, |app, cx| {
                                            app.open_constraint_modal(window, cx);
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(locale, "struct.ctx.copy_name"))
                                    .icon(IconName::Copy)
                                    .on_click(move |_, _, cx| {
                                        a2.update(cx, |app, cx| {
                                            app.copy_text_to_clipboard(
                                                n_copy.clone(),
                                                ferrumdb_core::t(
                                                    locale,
                                                    "struct.ctx.constraint_copied",
                                                ),
                                                cx,
                                            );
                                        });
                                    }),
                            )
                            .separator()
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(
                                    locale,
                                    "struct.ctx.drop_constraint",
                                ))
                                    .icon(IconName::Trash)
                                    .on_click(move |_, _, cx| {
                                        a3.update(cx, |app, cx| {
                                            app.drop_constraint_from_structure(n_drop.clone(), cx);
                                        });
                                    }),
                            )
                        })
                        .child(div().w_48().font_semibold().truncate().child(name))
                        .child(div().w(px(112.)).font_semibold().text_color(color).child(kind))
                        .child(div().flex_1().truncate().child(cols))
                })
                .collect();
            let empty_cons = app_cons.clone();
            let body = crate::results_panel::scroll_both(
                "prop-constraints-scroll",
                scroll_handle,
                div()
                    .min_h_full()
                    .flex()
                    .flex_col()
                    .child(header)
                    .children(rows)
                    .child(
                        div()
                            .id("prop-cons-empty")
                            .flex_1()
                            .min_h_12()
                            .context_menu(move |menu, _, _| {
                                let a = empty_cons.clone();
                                menu.item(
                                    PopupMenuItem::new(ferrumdb_core::t(
                                        locale,
                                        "struct.ctx.new_constraint",
                                    ))
                                        .icon(IconName::Plus)
                                        .on_click(move |_, window, cx| {
                                            a.update(cx, |app, cx| {
                                                app.open_constraint_modal(window, cx);
                                            });
                                        }),
                                )
                            }),
                    ),
            )
            .into_any_element();
            (count, body)
        }
        StructureSection::ForeignKeys => {
            let app_fk = cx.entity().clone();
            let header = div()
                .flex()
                .items_center()
                .gap_3()
                .px_2()
                .py_1()
                .bg(bg_sidebar)
                .border_b_1()
                .border_color(border_color)
                .text_xs()
                .font_semibold()
                .text_color(muted)
                .child(div().w_48().child(ferrumdb_core::t(locale, "struct.hdr.name")))
                .child(div().flex_1().child(ferrumdb_core::t(locale, "struct.hdr.cols_ref")));
            let rows: Vec<_> = info
                .foreign_keys
                .iter()
                .enumerate()
                .map(|(i, fk)| {
                    let mapping = format!(
                        "{} → {}.({})",
                        fk.columns.join(", "),
                        fk.referenced_table,
                        fk.referenced_columns.join(", ")
                    );
                    let fk_name_copy = fk.name.clone();
                    let fk_name_drop = fk.name.clone();
                    let a_row = app_fk.clone();
                    div()
                        .id(("prop-fk-row", i))
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_2()
                        .py_1()
                        .border_b_1()
                        .border_color(border_color)
                        .text_xs()
                        .hover(move |s| s.bg(hover_bg))
                        .context_menu(move |menu, _, _| {
                            let a1 = a_row.clone();
                            let a2 = a_row.clone();
                            let a3 = a_row.clone();
                            let n_copy = fk_name_copy.clone();
                            let n_drop = fk_name_drop.clone();
                            menu.item(
                                PopupMenuItem::new(ferrumdb_core::t(locale, "struct.ctx.new_fk"))
                                    .icon(IconName::Plus)
                                    .on_click(move |_, window, cx| {
                                        a1.update(cx, |app, cx| app.open_fk_modal(window, cx));
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(locale, "struct.ctx.copy_name"))
                                    .icon(IconName::Copy)
                                    .on_click(move |_, _, cx| {
                                        a2.update(cx, |app, cx| {
                                            app.copy_text_to_clipboard(
                                                n_copy.clone(),
                                                ferrumdb_core::t(locale, "struct.ctx.fk_copied"),
                                                cx,
                                            );
                                        });
                                    }),
                            )
                            .separator()
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(locale, "struct.ctx.drop_fk"))
                                    .icon(IconName::Trash)
                                    .on_click(move |_, _, cx| {
                                        a3.update(cx, |app, cx| {
                                            app.drop_fk_from_structure(n_drop.clone(), cx);
                                        });
                                    }),
                            )
                        })
                        .child(div().w_48().font_semibold().truncate().child(fk.name.clone()))
                        .child(div().flex_1().truncate().child(mapping))
                })
                .collect();
            let empty_fk = app_fk.clone();
            let body = div()
                .flex_1()
                .flex()
                .flex_col()
                .overflow_hidden()
                .when(structure_form.fk_create_open, |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1p5()
                            .p_2()
                            .bg(bg_sidebar)
                            .border_b_1()
                            .border_color(border_color)
                            .child(div().w(px(150.)).child(Input::new(&structure_form.fk_col_input)))
                            .child(div().w(px(150.)).child(Input::new(&structure_form.fk_ref_table_input)))
                            .child(div().w(px(150.)).child(Input::new(&structure_form.fk_ref_col_input)))
                            .child(
                                Button::new("confirm-create-fk")
                                    .primary()
                                    .small()
                                    .label(ferrumdb_core::t(locale, "struct.btn.create_fk"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.create_fk_from_structure(cx);
                                    })),
                            )
                            .child(
                                Button::new("cancel-create-fk")
                                    .ghost()
                                    .small()
                                    .label(ferrumdb_core::t(locale, "common.cancel"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_fk_modal(window, cx);
                                    })),
                            ),
                    )
                })
                .child(crate::results_panel::scroll_both(
                    "prop-fks-scroll",
                    scroll_handle,
                    div()
                        .min_h_full()
                        .flex()
                        .flex_col()
                        .child(header)
                        .children(rows)
                        .child(
                            div()
                                .id("prop-fks-empty")
                                .flex_1()
                                .min_h_12()
                                .context_menu(move |menu, _, _| {
                                    let a = empty_fk.clone();
                                    menu.item(
                                        PopupMenuItem::new(ferrumdb_core::t(
                                            locale,
                                            "struct.ctx.new_fk",
                                        ))
                                            .icon(IconName::Plus)
                                            .on_click(move |_, window, cx| {
                                                a.update(cx, |app, cx| app.open_fk_modal(window, cx));
                                            }),
                                    )
                                }),
                        ),
                ))
                .into_any_element();
            (info.foreign_keys.len(), body)
        }
        StructureSection::Indexes => {
            let app_idx = cx.entity().clone();
            let header = div()
                .flex()
                .items_center()
                .gap_3()
                .px_2()
                .py_1()
                .bg(bg_sidebar)
                .border_b_1()
                .border_color(border_color)
                .text_xs()
                .font_semibold()
                .text_color(muted)
                .child(div().w_48().child("Nome"))
                .child(div().w_20().child("Tipo"))
                .child(div().flex_1().child("Colunas"));
            let rows: Vec<_> = info
                .indexes
                .iter()
                .enumerate()
                .map(|(i, idx)| {
                    let kind = if idx.unique { "UNIQUE" } else { "INDEX" };
                    let idx_name_copy = idx.name.clone();
                    let idx_name_drop = idx.name.clone();
                    let a_row = app_idx.clone();
                    div()
                        .id(("prop-idx-row", i))
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_2()
                        .py_1()
                        .border_b_1()
                        .border_color(border_color)
                        .text_xs()
                        .hover(move |s| s.bg(hover_bg))
                        .context_menu(move |menu, _, _| {
                            let a1 = a_row.clone();
                            let a2 = a_row.clone();
                            let a3 = a_row.clone();
                            let n_copy = idx_name_copy.clone();
                            let n_drop = idx_name_drop.clone();
                            menu.item(
                                PopupMenuItem::new(ferrumdb_core::t(locale, "struct.ctx.new_index"))
                                    .icon(IconName::Plus)
                                    .on_click(move |_, window, cx| {
                                        a1.update(cx, |app, cx| app.open_index_modal(window, cx));
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(locale, "struct.ctx.copy_name"))
                                    .icon(IconName::Copy)
                                    .on_click(move |_, _, cx| {
                                        a2.update(cx, |app, cx| {
                                            app.copy_text_to_clipboard(
                                                n_copy.clone(),
                                                ferrumdb_core::t(locale, "struct.ctx.idx_copied"),
                                                cx,
                                            );
                                        });
                                    }),
                            )
                            .separator()
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(locale, "struct.ctx.drop_index"))
                                    .icon(IconName::Trash)
                                    .on_click(move |_, _, cx| {
                                        a3.update(cx, |app, cx| {
                                            app.drop_index_from_structure(n_drop.clone(), cx);
                                        });
                                    }),
                            )
                        })
                        .child(div().w_48().font_semibold().truncate().child(idx.name.clone()))
                        .child(div().w_20().text_color(muted).child(kind))
                        .child(div().flex_1().truncate().child(idx.columns.join(", ")))
                })
                .collect();
            let empty_idx = app_idx.clone();
            let body = div()
                .flex_1()
                .flex()
                .flex_col()
                .overflow_hidden()
                .when(structure_form.idx_create_open, |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1p5()
                            .p_2()
                            .bg(bg_sidebar)
                            .border_b_1()
                            .border_color(border_color)
                            .child(div().w(px(180.)).child(Input::new(&structure_form.idx_name_input)))
                            .child(div().w(px(190.)).child(Input::new(&structure_form.idx_cols_input)))
                            .child(
                                Button::new("toggle-idx-unique")
                                    .ghost()
                                    .small()
                                    .label(if structure_form.idx_unique {
                                        "✓ UNIQUE"
                                    } else {
                                        "UNIQUE"
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_idx_unique(cx);
                                    })),
                            )
                            .child(
                                Button::new("confirm-create-idx")
                                    .primary()
                                    .small()
                                    .label(ferrumdb_core::t(locale, "struct.btn.create_index"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.create_index_from_structure(cx);
                                    })),
                            )
                            .child(
                                Button::new("cancel-create-idx")
                                    .ghost()
                                    .small()
                                    .label(ferrumdb_core::t(locale, "common.cancel"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_index_modal(window, cx);
                                    })),
                            ),
                    )
                })
                .child(crate::results_panel::scroll_both(
                    "prop-idxs-scroll",
                    scroll_handle,
                    div()
                        .min_h_full()
                        .flex()
                        .flex_col()
                        .child(header)
                        .children(rows)
                        .child(
                            div()
                                .id("prop-idxs-empty")
                                .flex_1()
                                .min_h_12()
                                .context_menu(move |menu, _, _| {
                                    let a = empty_idx.clone();
                                    menu.item(
                                        PopupMenuItem::new(ferrumdb_core::t(
                                            locale,
                                            "struct.ctx.new_index",
                                        ))
                                            .icon(IconName::Plus)
                                            .on_click(move |_, window, cx| {
                                                a.update(cx, |app, cx| {
                                                    app.open_index_modal(window, cx);
                                                });
                                            }),
                                    )
                                }),
                        ),
                ))
                .into_any_element();
            (info.indexes.len(), body)
        }
        StructureSection::Triggers => {
            let app_trg = cx.entity().clone();
            let header = div()
                .flex()
                .items_center()
                .gap_3()
                .px_2()
                .py_1()
                .bg(bg_sidebar)
                .border_b_1()
                .border_color(border_color)
                .text_xs()
                .font_semibold()
                .text_color(muted)
                .child(div().w_48().child(ferrumdb_core::t(locale, "struct.hdr.name")))
                .child(div().flex_1().child(ferrumdb_core::t(locale, "struct.hdr.definition")));
            let rows: Vec<_> = info
                .triggers
                .iter()
                .enumerate()
                .map(|(i, (name, def))| {
                    let def_copy = def.clone();
                    let trg_drop = name.clone();
                    let a_row = app_trg.clone();
                    div()
                        .id(("prop-trg-row", i))
                        .flex()
                        .items_center()
                        .gap_3()
                        .px_2()
                        .py_1()
                        .border_b_1()
                        .border_color(border_color)
                        .text_xs()
                        .hover(move |s| s.bg(hover_bg))
                        .context_menu(move |menu, _, _| {
                            let a1 = a_row.clone();
                            let a2 = a_row.clone();
                            let a3 = a_row.clone();
                            let d_copy = def_copy.clone();
                            let n_drop = trg_drop.clone();
                            menu.item(
                                PopupMenuItem::new(ferrumdb_core::t(
                                    locale,
                                    "struct.ctx.new_trigger",
                                ))
                                    .icon(IconName::Plus)
                                    .on_click(move |_, window, cx| {
                                        a1.update(cx, |app, cx| {
                                            app.open_trigger_modal(window, cx);
                                        });
                                    }),
                            )
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(locale, "struct.ctx.copy_def"))
                                    .icon(IconName::Copy)
                                    .on_click(move |_, _, cx| {
                                        a2.update(cx, |app, cx| {
                                            app.copy_text_to_clipboard(
                                                d_copy.clone(),
                                                ferrumdb_core::t(
                                                    locale,
                                                    "struct.ctx.trg_def_copied",
                                                ),
                                                cx,
                                            );
                                        });
                                    }),
                            )
                            .separator()
                            .item(
                                PopupMenuItem::new(ferrumdb_core::t(
                                    locale,
                                    "struct.ctx.drop_trigger",
                                ))
                                    .icon(IconName::Trash)
                                    .on_click(move |_, _, cx| {
                                        a3.update(cx, |app, cx| {
                                            app.drop_trigger_from_structure(n_drop.clone(), cx);
                                        });
                                    }),
                            )
                        })
                        .child(div().w_48().font_semibold().truncate().child(name.clone()))
                        .child(div().flex_1().text_color(muted).truncate().child(def.clone()))
                })
                .collect();
            let empty_msg = info.triggers.is_empty();
            let empty_trg = app_trg.clone();
            let body = crate::results_panel::scroll_both(
                "prop-trgs-scroll",
                scroll_handle,
                div()
                    .min_h_full()
                    .flex()
                    .flex_col()
                    .child(header)
                    .children(rows)
                    .when(empty_msg, |el| {
                        el.child(
                            div()
                                .p_4()
                                .text_xs()
                                .text_color(muted)
                                .child(ferrumdb_core::t(locale, "struct.trg.empty")),
                        )
                    })
                    .child(
                        div()
                            .id("prop-trgs-empty")
                            .flex_1()
                            .min_h_12()
                            .context_menu(move |menu, _, _| {
                                let a = empty_trg.clone();
                                menu.item(
                                    PopupMenuItem::new(ferrumdb_core::t(
                                        locale,
                                        "struct.ctx.new_trigger",
                                    ))
                                        .icon(IconName::Plus)
                                        .on_click(move |_, window, cx| {
                                            a.update(cx, |app, cx| {
                                                app.open_trigger_modal(window, cx);
                                            });
                                        }),
                                )
                            }),
                    ),
            )
            .into_any_element();
            (info.triggers.len(), body)
        }
        StructureSection::Dependencies => {
            let items: Vec<String> = info
                .foreign_keys
                .iter()
                .map(|fk| {
                    format!(
                        "{} → {} ({})",
                        fk.columns.join(", "),
                        fk.referenced_table,
                        fk.referenced_columns.join(", ")
                    )
                })
                .collect();
            render_metadata_kv_section(
                "prop-deps-scroll",
                scroll_handle,
                ferrumdb_core::t(locale, "struct.deps.title"),
                &items,
                ferrumdb_core::t(locale, "struct.deps.empty"),
                border_color,
                bg_sidebar,
                muted,
            )
        }
        StructureSection::References => {
            let items: Vec<String> = info
                .indexes
                .iter()
                .filter(|ix| ix.unique)
                .map(|ix| {
                    ferrumdb_core::tf(
                        locale,
                        "struct.refs.item",
                        &[
                            ("name", ix.name.as_str()),
                            ("cols", &ix.columns.join(", ")),
                        ],
                    )
                })
                .collect();
            render_metadata_kv_section(
                "prop-refs-scroll",
                scroll_handle,
                ferrumdb_core::t(locale, "struct.refs.title"),
                &items,
                ferrumdb_core::t(locale, "struct.refs.empty"),
                border_color,
                bg_sidebar,
                muted,
            )
        }
        StructureSection::Partitions => render_metadata_kv_section(
            "prop-parts-scroll",
            scroll_handle,
            ferrumdb_core::t(locale, "struct.parts.title"),
            &[],
            ferrumdb_core::t(locale, "struct.parts.empty"),
            border_color,
            bg_sidebar,
            muted,
        ),
        StructureSection::Rules => render_metadata_kv_section(
            "prop-rules-scroll",
            scroll_handle,
            ferrumdb_core::t(locale, "struct.rules.title"),
            &[],
            ferrumdb_core::t(locale, "struct.rules.empty"),
            border_color,
            bg_sidebar,
            muted,
        ),
        StructureSection::Policies => render_metadata_kv_section(
            "prop-policies-scroll",
            scroll_handle,
            ferrumdb_core::t(locale, "struct.policies.title"),
            &[],
            ferrumdb_core::t(locale, "struct.policies.empty"),
            border_color,
            bg_sidebar,
            muted,
        ),
        StructureSection::Statistics => {
            let items = vec![
                ferrumdb_core::tf(locale, "struct.stats.table", &[("name", info.table_name.as_str())]),
                ferrumdb_core::tf(locale, "struct.stats.columns", &[("count", &info.columns.len().to_string())]),
                ferrumdb_core::tf(locale, "struct.stats.indexes", &[("count", &info.indexes.len().to_string())]),
                ferrumdb_core::tf(locale, "struct.stats.fks", &[("count", &info.foreign_keys.len().to_string())]),
                ferrumdb_core::tf(locale, "struct.stats.triggers", &[("count", &info.triggers.len().to_string())]),
                ferrumdb_core::tf(locale, "struct.stats.ddl_size", &[("bytes", &info.ddl.len().to_string())]),
            ];
            render_metadata_kv_section(
                "prop-stats-scroll",
                scroll_handle,
                ferrumdb_core::t(locale, "struct.stats.title"),
                &items,
                "",
                border_color,
                bg_sidebar,
                muted,
            )
        }
        StructureSection::Permissions => render_metadata_kv_section(
            "prop-perms-scroll",
            scroll_handle,
            ferrumdb_core::t(locale, "struct.perms.title"),
            &[ferrumdb_core::tf(
                locale,
                "struct.perms.item",
                &[("name", info.table_name.as_str())],
            )],
            "",
            border_color,
            bg_sidebar,
            muted,
        ),
        StructureSection::Ddl => {
            let ddl_copy = info.ddl.clone();
            let tbl_sel = info.table_name.clone();
            let cols_sel = info.columns.clone();
            let tbl_ins = info.table_name.clone();
            let cols_ins = info.columns.clone();
            let body = div()
                .flex_1()
                .flex()
                .flex_col()
                .overflow_hidden()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_2()
                        .py_1()
                        .bg(bg_sidebar)
                        .border_b_1()
                        .border_color(border_color)
                        .child(div().text_xs().font_semibold().child(format!("DDL: {}", info.table_name)))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    Button::new("gen-select-sql")
                                        .icon(IconName::Play)
                                        .label("SELECT")
                                        .tooltip(ferrumdb_core::t(locale, "struct.ddl.select_tooltip"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.open_select_template_for_table(
                                                &tbl_sel, &cols_sel, window, cx,
                                            );
                                        })),
                                )
                                .child(
                                    Button::new("gen-insert-sql")
                                        .icon(IconName::Plus)
                                        .label("INSERT")
                                        .tooltip(ferrumdb_core::t(locale, "struct.ddl.insert_tooltip"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.open_insert_template_for_table(
                                                &tbl_ins, &cols_ins, window, cx,
                                            );
                                        })),
                                )
                                .child(
                                    Button::new("copy-table-ddl")
                                        .icon(IconName::Copy)
                                        .label(ferrumdb_core::t(locale, "struct.btn.copy_ddl"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.copy_text_to_clipboard(
                                                ddl_copy.clone(),
                                                ferrumdb_core::t(locale, "struct.ddl.copied"),
                                                cx,
                                            );
                                        })),
                                ),
                        ),
                )
                .child(crate::results_panel::scroll_both(
                    "prop-ddl-scroll",
                    scroll_handle,
                    div().p_3().text_xs().whitespace_nowrap().child(info.ddl.clone()),
                ))
                .into_any_element();
            (1, body)
        }
    };

    div()
        .flex()
        .flex_col()
        .size_full()
        .overflow_hidden()
        .child(
            div()
                .flex_1()
                .flex()
                .overflow_hidden()
                .child(
                    div()
                        .w(px(164.))
                        .h_full()
                        .border_r_1()
                        .border_color(border_color)
                        .bg(bg_sidebar)
                        .flex()
                        .flex_col()
                        .children(nav_items),
                )
                .child(content),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .px_2()
                .py_1()
                .border_t_1()
                .border_color(border_color)
                .bg(bg_sidebar)
                .child(
                    Button::new("refresh-properties")
                        .icon(IconName::RefreshCw)
                        .label(ferrumdb_core::t(locale, "common.refresh"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_active_table_structure(cx);
                        })),
                )
                .when(active_section == StructureSection::Columns, |el| {
                    el.child(
                        Button::new("add-column-properties")
                            .ghost()
                            .icon(IconName::Plus)
                            .label(ferrumdb_core::t(locale, "struct.btn.new_col"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_add_column_modal(window, cx);
                            })),
                    )
                })
                .when(active_section == StructureSection::Constraints, |el| {
                    el.child(
                        Button::new("add-cons-properties")
                            .ghost()
                            .icon(IconName::Plus)
                            .label(ferrumdb_core::t(locale, "struct.btn.new_cons"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_constraint_modal(window, cx);
                            })),
                    )
                })
                .when(active_section == StructureSection::ForeignKeys, |el| {
                    el.child(
                        Button::new("add-fk-properties")
                            .ghost()
                            .icon(IconName::Plus)
                            .label(ferrumdb_core::t(locale, "struct.btn.new_fk"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_fk_modal(window, cx);
                            })),
                    )
                })
                .when(active_section == StructureSection::Indexes, |el| {
                    el.child(
                        Button::new("add-idx-properties")
                            .ghost()
                            .icon(IconName::Plus)
                            .label(ferrumdb_core::t(locale, "struct.btn.new_idx"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_index_modal(window, cx);
                            })),
                    )
                })
                .when(active_section == StructureSection::Triggers, |el| {
                    el.child(
                        Button::new("add-trg-properties")
                            .ghost()
                            .icon(IconName::Plus)
                            .label(ferrumdb_core::t(locale, "struct.btn.new_trg"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_trigger_modal(window, cx);
                            })),
                    )
                })
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(format!("{item_count} itens • {}", info.table_name)),
                ),
        )
        .into_any_element()
}

fn extract_type_precision(type_name: &str) -> String {
    if let (Some(start), Some(end)) = (type_name.find('('), type_name.rfind(')'))
        && end > start + 1
    {
        return type_name[start + 1..end].trim().to_string();
    }
    "—".to_string()
}

#[allow(clippy::too_many_arguments)]
fn render_metadata_kv_section(
    scroll_id: &'static str,
    scroll_handle: &ScrollHandle,
    title: &str,
    items: &[String],
    empty_msg: &str,
    border_color: Hsla,
    bg_sidebar: Hsla,
    muted: Hsla,
) -> (usize, AnyElement) {
    let count = items.len();
    let header = div()
        .px_3()
        .py_1p5()
        .bg(bg_sidebar)
        .border_b_1()
        .border_color(border_color)
        .text_xs()
        .font_semibold()
        .child(title.to_string());
    let body = crate::results_panel::scroll_both(
        scroll_id,
        scroll_handle,
        div()
            .flex()
            .flex_col()
            .child(header)
            .when(items.is_empty(), |el| {
                el.child(div().p_3().text_xs().text_color(muted).child(empty_msg.to_string()))
            })
            .children(items.iter().map(|line| {
                div()
                    .px_3()
                    .py_1p5()
                    .border_b_1()
                    .border_color(border_color)
                    .text_xs()
                    .child(line.clone())
            })),
    )
    .into_any_element();
    (count, body)
}
