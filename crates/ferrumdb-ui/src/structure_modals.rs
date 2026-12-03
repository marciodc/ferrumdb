use crate::app::FerrumDbApp;
use crate::structure_panel::{TableStructure, column_type_badge};
use ferrumdb_core::{DriverKind, TableInfo};
use gpui_kit::assets::IconName;
use gpui_kit::base::Disableable as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Editor, EditorState, Input, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StructureModalKind {
    Constraint,
    ForeignKey,
    Index,
    Trigger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstraintKind {
    UniqueKey,
    PrimaryKey,
    Check,
}

impl ConstraintKind {
    pub const ALL: &'static [ConstraintKind] = &[
        ConstraintKind::UniqueKey,
        ConstraintKind::PrimaryKey,
        ConstraintKind::Check,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ConstraintKind::UniqueKey => "UNIQUE KEY",
            ConstraintKind::PrimaryKey => "PRIMARY KEY",
            ConstraintKind::Check => "CHECK",
        }
    }
}

pub struct StructureModalState {
    pub kind: Option<StructureModalKind>,
    pub error: Option<String>,
    // Constraint
    pub cons_name_input: Entity<InputState>,
    pub cons_kind: ConstraintKind,
    pub cons_selected_cols: Vec<String>,
    pub cons_check_expr_input: Entity<InputState>,
    // Foreign Key
    pub fk_name_input: Entity<InputState>,
    pub fk_local_col: String,
    pub fk_ref_table_input: Entity<InputState>,
    pub fk_ref_col_input: Entity<InputState>,
    pub fk_on_delete: &'static str,
    pub fk_on_update: &'static str,
    // Index
    pub idx_name_input: Entity<InputState>,
    pub idx_unique: bool,
    pub idx_selected_cols: Vec<String>,
    // Trigger
    pub trg_name_input: Entity<InputState>,
    pub trg_timing: &'static str,
    pub trg_insert: bool,
    pub trg_update: bool,
    pub trg_delete: bool,
    pub trg_body_input: Entity<EditorState>,
}

impl StructureModalState {
    pub fn new(window: &mut Window, cx: &mut Context<FerrumDbApp>) -> Self {
        Self {
            kind: None,
            error: None,
            cons_name_input: cx.new(|cx| InputState::new(window, cx).placeholder("Nome da constraint")),
            cons_kind: ConstraintKind::UniqueKey,
            cons_selected_cols: Vec::new(),
            cons_check_expr_input: cx.new(|cx| InputState::new(window, cx).placeholder("Ex: ativo = true")),
            fk_name_input: cx.new(|cx| InputState::new(window, cx).placeholder("Nome da FK")),
            fk_local_col: String::new(),
            fk_ref_table_input: cx.new(|cx| InputState::new(window, cx).placeholder("Tabela referenciada")),
            fk_ref_col_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx)
                    .placeholder(ferrumdb_core::t(l, "struct_modal.ref_col_placeholder"))
            }),
            fk_on_delete: "NO ACTION",
            fk_on_update: "NO ACTION",
            idx_name_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx)
                    .placeholder(ferrumdb_core::t(l, "struct_modal.idx_name_placeholder"))
            }),
            idx_unique: false,
            idx_selected_cols: Vec::new(),
            trg_name_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx)
                    .placeholder(ferrumdb_core::t(l, "struct_modal.trg_name_placeholder"))
            }),
            trg_timing: "AFTER",
            trg_insert: true,
            trg_update: false,
            trg_delete: false,
            trg_body_input: cx.new(|cx| EditorState::new(window, cx).language("sql")),
        }
    }
}

fn quote_ident(driver: &DriverKind, ident: &str) -> String {
    match driver {
        DriverKind::MySql | DriverKind::MariaDb => format!("`{}`", ident.replace('`', "``")),
        _ => format!("\"{}\"", ident.replace('"', "\"\"")),
    }
}

fn qualified_table(driver: &DriverKind, schema: Option<&str>, table: &str) -> String {
    let q_tbl = quote_ident(driver, table);
    match schema.filter(|s| !s.is_empty()) {
        Some(sch) => format!("{}.{q_tbl}", quote_ident(driver, sch)),
        None => q_tbl,
    }
}

pub fn build_add_constraint_sql(
    driver: &DriverKind,
    schema: Option<&str>,
    table: &str,
    name: &str,
    kind: ConstraintKind,
    cols: &[String],
    check_expr: &str,
) -> String {
    let q_table = qualified_table(driver, schema, table);
    let q_name = quote_ident(driver, name);
    match kind {
        ConstraintKind::UniqueKey => {
            let q_cols: Vec<String> = cols.iter().map(|c| quote_ident(driver, c)).collect();
            format!(
                "ALTER TABLE {q_table} ADD CONSTRAINT {q_name} UNIQUE ({});",
                q_cols.join(", ")
            )
        }
        ConstraintKind::PrimaryKey => {
            let q_cols: Vec<String> = cols.iter().map(|c| quote_ident(driver, c)).collect();
            format!(
                "ALTER TABLE {q_table} ADD CONSTRAINT {q_name} PRIMARY KEY ({});",
                q_cols.join(", ")
            )
        }
        ConstraintKind::Check => {
            format!("ALTER TABLE {q_table} ADD CONSTRAINT {q_name} CHECK ({check_expr});")
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_add_fk_sql(
    driver: &DriverKind,
    schema: Option<&str>,
    table: &str,
    name: &str,
    local_col: &str,
    ref_table: &str,
    ref_col: &str,
    on_delete: &str,
    on_update: &str,
) -> String {
    let q_table = qualified_table(driver, schema, table);
    let q_ref_table = qualified_table(driver, schema, ref_table);
    let q_name = quote_ident(driver, name);
    let q_local = quote_ident(driver, local_col);
    let q_ref_col = quote_ident(driver, ref_col);
    format!(
        "ALTER TABLE {q_table} ADD CONSTRAINT {q_name} FOREIGN KEY ({q_local}) REFERENCES {q_ref_table} ({q_ref_col}) ON DELETE {on_delete} ON UPDATE {on_update};"
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_create_trigger_sql(
    driver: &DriverKind,
    schema: Option<&str>,
    table: &str,
    name: &str,
    timing: &str,
    events: &[&str],
    body: &str,
) -> String {
    let q_table = qualified_table(driver, schema, table);
    let q_name = quote_ident(driver, name);
    let events_sql = events.join(" OR ");
    match driver {
        DriverKind::PostgreSql => format!(
            "CREATE TRIGGER {q_name} {timing} {events_sql} ON {q_table} FOR EACH ROW {body};"
        ),
        _ => format!(
            "CREATE TRIGGER {q_name} {timing} {events_sql} ON {q_table} FOR EACH ROW BEGIN {body} END;"
        ),
    }
}

fn render_checkbox(checked: bool, border_color: Hsla) -> AnyElement {
    div()
        .w(px(14.))
        .h(px(14.))
        .rounded_xs()
        .border_1()
        .border_color(if checked { rgb(0x2563eb).into() } else { border_color })
        .bg(if checked { rgb(0x2563eb).into() } else { gpui::transparent_black() })
        .flex()
        .items_center()
        .justify_center()
        .when(checked, |el| {
            el.child(div().text_size(px(10.)).text_color(rgb(0xffffff)).child("✓"))
        })
        .into_any_element()
}

/// Renders the active DBeaver-style modal for adding Constraints, Foreign Keys, Indexes, or Triggers.
pub fn render_structure_modal(
    state: &StructureModalState,
    structure: Option<&TableStructure>,
    active_schema: Option<&str>,
    driver: &DriverKind,
    tables: &[TableInfo],
    cx: &mut Context<FerrumDbApp>,
) -> Option<AnyElement> {
    let kind = state.kind?;
    let theme = cx.theme();
    let locale = crate::app::current_locale(cx);
    let bg = theme.background;
    let sidebar_bg = theme.sidebar;
    let border_color = theme.border;
    let muted = theme.muted_foreground;
    let hover_bg = theme.list_hover;

    let table_name = structure
        .map(|s| s.table_name.as_str())
        .unwrap_or("tabela");
    let qualified_display = match active_schema.filter(|s| !s.is_empty()) {
        Some(sch) => format!("{sch}.\"{table_name}\""),
        None => format!("\"{table_name}\""),
    };

    let (title, subtitle) = match kind {
        StructureModalKind::Constraint => (
            "Constraint",
            ferrumdb_core::tf(locale, "smodal.sub.cons", &[("table", &qualified_display)]),
        ),
        StructureModalKind::ForeignKey => (
            ferrumdb_core::t(locale, "smodal.fk_title"),
            ferrumdb_core::tf(locale, "smodal.sub.fk", &[("table", &qualified_display)]),
        ),
        StructureModalKind::Index => (
            ferrumdb_core::t(locale, "quick_search.kind.index"),
            ferrumdb_core::tf(locale, "smodal.sub.idx", &[("table", &qualified_display)]),
        ),
        StructureModalKind::Trigger => (
            "Trigger",
            ferrumdb_core::tf(locale, "smodal.sub.trg", &[("table", &qualified_display)]),
        ),
    };

    let can_submit = match kind {
        StructureModalKind::Constraint => match state.cons_kind {
            ConstraintKind::UniqueKey | ConstraintKind::PrimaryKey => {
                !state.cons_selected_cols.is_empty()
            }
            ConstraintKind::Check => !state.cons_check_expr_input.read(cx).value().trim().is_empty(),
        },
        StructureModalKind::ForeignKey => {
            !state.fk_local_col.is_empty()
                && !state.fk_ref_table_input.read(cx).value().trim().is_empty()
                && !state.fk_ref_col_input.read(cx).value().trim().is_empty()
        }
        StructureModalKind::Index => !state.idx_selected_cols.is_empty(),
        StructureModalKind::Trigger => {
            (state.trg_insert || state.trg_update || state.trg_delete)
                && !state.trg_body_input.read(cx).value().trim().is_empty()
        }
    };

    let tbl_name = structure.map(|s| s.table_name.as_str()).unwrap_or("tabela");
    let ddl_preview = match kind {
        StructureModalKind::Constraint => {
            let name = state.cons_name_input.read(cx).value().trim().to_string();
            let check = state.cons_check_expr_input.read(cx).value().trim().to_string();
            build_add_constraint_sql(
                driver,
                active_schema,
                tbl_name,
                if name.is_empty() { "constraint_name" } else { &name },
                state.cons_kind,
                &state.cons_selected_cols,
                &check,
            )
        }
        StructureModalKind::ForeignKey => {
            let name = state.fk_name_input.read(cx).value().trim().to_string();
            let ref_t = state.fk_ref_table_input.read(cx).value().trim().to_string();
            let ref_c = state.fk_ref_col_input.read(cx).value().trim().to_string();
            build_add_fk_sql(
                driver,
                active_schema,
                tbl_name,
                if name.is_empty() { "fk_name" } else { &name },
                if state.fk_local_col.is_empty() { "col" } else { &state.fk_local_col },
                if ref_t.is_empty() { "ref_table" } else { &ref_t },
                if ref_c.is_empty() { "id" } else { &ref_c },
                state.fk_on_delete,
                state.fk_on_update,
            )
        }
        StructureModalKind::Index => {
            let name = state.idx_name_input.read(cx).value().trim().to_string();
            let col_refs: Vec<&str> = state.idx_selected_cols.iter().map(String::as_str).collect();
            crate::actions_schema::build_create_index_sql(
                driver,
                active_schema,
                tbl_name,
                if name.is_empty() { "idx_name" } else { &name },
                &col_refs,
                state.idx_unique,
            )
        }
        StructureModalKind::Trigger => {
            let name = state.trg_name_input.read(cx).value().trim().to_string();
            let body = state.trg_body_input.read(cx).value().trim().to_string();
            let mut events = Vec::new();
            if state.trg_insert {
                events.push("INSERT");
            }
            if state.trg_update {
                events.push("UPDATE");
            }
            if state.trg_delete {
                events.push("DELETE");
            }
            if events.is_empty() {
                events.push("INSERT");
            }
            build_create_trigger_sql(
                driver,
                active_schema,
                tbl_name,
                if name.is_empty() { "trg_name" } else { &name },
                state.trg_timing,
                &events,
                if body.is_empty() { "/* corpo */" } else { &body },
            )
        }
    };

    let form_body: AnyElement = match kind {
        StructureModalKind::Constraint => {
            let cols = structure.map(|s| s.columns.as_slice()).unwrap_or(&[]);
            div()
                .flex()
                .flex_col()
                .gap_2p5()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(div().w(px(80.)).text_xs().text_color(muted).child("Tabela:"))
                        .child(
                            div()
                                .flex_1()
                                .px_2()
                                .py_1()
                                .rounded_sm()
                                .border_1()
                                .border_color(border_color)
                                .bg(sidebar_bg)
                                .text_xs()
                                .child(qualified_display.clone()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(div().w(px(80.)).text_xs().text_color(muted).child("Nome:"))
                        .child(div().flex_1().child(Input::new(&state.cons_name_input).small())),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(div().w(px(80.)).text_xs().text_color(muted).child("Tipo:"))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .items_center()
                                .gap_1()
                                .children(ConstraintKind::ALL.iter().copied().map(|ck| {
                                    let active = state.cons_kind == ck;
                                    let btn = Button::new(("cons-kind", ck as usize))
                                        .small()
                                        .label(ck.label())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.structure_modal.cons_kind = ck;
                                            this.structure_modal.error = None;
                                            cx.notify();
                                        }));
                                    if active { btn.primary() } else { btn.outline() }
                                })),
                        ),
                )
                .when(state.cons_kind == ConstraintKind::Check, |el| {
                    el.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(div().w(px(80.)).text_xs().text_color(muted).child(
                                ferrumdb_core::t(crate::app::current_locale(cx), "struct_modal.expr_label"),
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .child(Input::new(&state.cons_check_expr_input).small()),
                            ),
                    )
                })
                .when(state.cons_kind != ConstraintKind::Check, |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_xs().font_semibold().child("Colunas:"))
                            .child(
                                div()
                                    .border_1()
                                    .border_color(border_color)
                                    .rounded_sm()
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .px_2()
                                            .py_1()
                                            .bg(sidebar_bg)
                                            .border_b_1()
                                            .border_color(border_color)
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(muted)
                                            .child("Coluna")
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_4()
                                                    .child("#")
                                                    .child("Tipo"),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .max_h(px(210.))
                                            .overflow_hidden()
                                            .flex()
                                            .flex_col()
                                            .children(cols.iter().enumerate().map(|(ci, col)| {
                                                let order_pos = state
                                                    .cons_selected_cols
                                                    .iter()
                                                    .position(|c| c == &col.name);
                                                let checked = order_pos.is_some();
                                                let (badge, badge_color) = column_type_badge(col);
                                                let cname = col.name.clone();
                                                div()
                                                    .id(("cons-col-row", ci))
                                                    .px_2()
                                                    .py_1()
                                                    .border_b_1()
                                                    .border_color(border_color)
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .text_xs()
                                                    .cursor_pointer()
                                                    .hover(move |s| s.bg(hover_bg))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        let list = &mut this.structure_modal.cons_selected_cols;
                                                        if let Some(p) = list.iter().position(|c| c == &cname) {
                                                            list.remove(p);
                                                        } else {
                                                            list.push(cname.clone());
                                                        }
                                                        this.structure_modal.error = None;
                                                        cx.notify();
                                                    }))
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_2()
                                                            .child(render_checkbox(checked, border_color))
                                                            .child(
                                                                div()
                                                                    .text_color(badge_color)
                                                                    .font_semibold()
                                                                    .child(badge),
                                                            )
                                                            .child(col.name.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_4()
                                                            .child(
                                                                div().w(px(18.)).text_color(muted).child(
                                                                    order_pos
                                                                        .map(|p| (p + 1).to_string())
                                                                        .unwrap_or_default(),
                                                                ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .w(px(88.))
                                                                    .text_color(muted)
                                                                    .truncate()
                                                                    .child(col.type_name.clone()),
                                                            ),
                                                    )
                                            })),
                                    ),
                            )
                            .child(
                                div().pt_1().child(
                                    Button::new("cons-select-all")
                                        .outline()
                                        .small()
                                        .label(if state.cons_selected_cols.len() == cols.len() && !cols.is_empty() {
                                            "Desmarcar Tudo"
                                        } else {
                                            "Selecionar Tudo"
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let all_cols: Vec<String> = this
                                                .selected_structure
                                                .as_ref()
                                                .map(|s| s.columns.iter().map(|c| c.name.clone()).collect())
                                                .unwrap_or_default();
                                            if this.structure_modal.cons_selected_cols.len() == all_cols.len() {
                                                this.structure_modal.cons_selected_cols.clear();
                                            } else {
                                                this.structure_modal.cons_selected_cols = all_cols;
                                            }
                                            this.structure_modal.error = None;
                                            cx.notify();
                                        })),
                                ),
                            ),
                    )
                })
                .into_any_element()
        }
        StructureModalKind::ForeignKey => {
            let cols = structure.map(|s| s.columns.as_slice()).unwrap_or(&[]);
            div()
                .flex()
                .flex_col()
                .gap_2p5()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(div().w(px(110.)).text_xs().text_color(muted).child("Tabela:"))
                        .child(
                            div()
                                .flex_1()
                                .px_2()
                                .py_1()
                                .rounded_sm()
                                .border_1()
                                .border_color(border_color)
                                .bg(sidebar_bg)
                                .text_xs()
                                .child(qualified_display.clone()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(div().w(px(110.)).text_xs().text_color(muted).child("Nome:"))
                        .child(div().flex_1().child(Input::new(&state.fk_name_input).small())),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().text_color(muted).child("Coluna local:"))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_1()
                                .children(cols.iter().enumerate().map(|(ci, col)| {
                                    let active = state.fk_local_col == col.name;
                                    let cname = col.name.clone();
                                    let btn = Button::new(("fk-local-col", ci))
                                        .small()
                                        .label(col.name.clone())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.structure_modal.fk_local_col = cname.clone();
                                            this.structure_modal.error = None;
                                            cx.notify();
                                        }));
                                    if active { btn.primary() } else { btn.outline() }
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(div().w(px(110.)).text_xs().text_color(muted).child("Tabela ref.:"))
                        .child(div().flex_1().child(Input::new(&state.fk_ref_table_input).small())),
                )
                .when(!tables.is_empty(), |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_1()
                            .max_h(px(72.))
                            .overflow_hidden()
                            .children(tables.iter().take(12).enumerate().map(|(ti, t)| {
                                let tname = t.name.clone();
                                Button::new(("fk-ref-quick", ti))
                                    .ghost()
                                    .small()
                                    .label(t.name.clone())
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.structure_modal.fk_ref_table_input.update(
                                            cx,
                                            |inp, cx| inp.set_value(tname.clone(), window, cx),
                                        );
                                        this.structure_modal.error = None;
                                        cx.notify();
                                    }))
                            })),
                    )
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(div().w(px(110.)).text_xs().text_color(muted).child("Coluna ref.:"))
                        .child(div().flex_1().child(Input::new(&state.fk_ref_col_input).small())),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(div().w(px(110.)).text_xs().text_color(muted).child("ON DELETE:"))
                        .child(div().flex().gap_1().children(
                            ["NO ACTION", "CASCADE", "SET NULL", "RESTRICT"]
                                .into_iter()
                                .enumerate()
                                .map(|(ri, rule)| {
                                    let btn = Button::new(("fk-del-rule", ri))
                                        .small()
                                        .label(rule)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.structure_modal.fk_on_delete = rule;
                                            cx.notify();
                                        }));
                                    if state.fk_on_delete == rule {
                                        btn.primary()
                                    } else {
                                        btn.outline()
                                    }
                                }),
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(div().w(px(110.)).text_xs().text_color(muted).child("ON UPDATE:"))
                        .child(div().flex().gap_1().children(
                            ["NO ACTION", "CASCADE", "SET NULL", "RESTRICT"]
                                .into_iter()
                                .enumerate()
                                .map(|(ri, rule)| {
                                    let btn = Button::new(("fk-upd-rule", ri))
                                        .small()
                                        .label(rule)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.structure_modal.fk_on_update = rule;
                                            cx.notify();
                                        }));
                                    if state.fk_on_update == rule {
                                        btn.primary()
                                    } else {
                                        btn.outline()
                                    }
                                }),
                        )),
                )
                .into_any_element()
        }
        StructureModalKind::Index => {
            let cols = structure.map(|s| s.columns.as_slice()).unwrap_or(&[]);
            div()
                .flex()
                .flex_col()
                .gap_2p5()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(div().w(px(80.)).text_xs().text_color(muted).child("Tabela:"))
                        .child(
                            div()
                                .flex_1()
                                .px_2()
                                .py_1()
                                .rounded_sm()
                                .border_1()
                                .border_color(border_color)
                                .bg(sidebar_bg)
                                .text_xs()
                                .child(qualified_display.clone()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(div().w(px(80.)).text_xs().text_color(muted).child("Nome:"))
                        .child(div().flex_1().child(Input::new(&state.idx_name_input).small())),
                )
                .child(
                    div()
                        .id("idx-unique-toggle")
                        .flex()
                        .items_center()
                        .gap_2()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.structure_modal.idx_unique = !this.structure_modal.idx_unique;
                            cx.notify();
                        }))
                        .child(render_checkbox(state.idx_unique, border_color))
                        .child(div().text_xs().child(
                            ferrumdb_core::t(crate::app::current_locale(cx), "struct_modal.idx_unique_label"),
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().font_semibold().child("Colunas:"))
                        .child(
                            div()
                                .border_1()
                                .border_color(border_color)
                                .rounded_sm()
                                .max_h(px(210.))
                                .overflow_hidden()
                                .flex()
                                .flex_col()
                                .children(cols.iter().enumerate().map(|(ci, col)| {
                                    let order_pos = state
                                        .idx_selected_cols
                                        .iter()
                                        .position(|c| c == &col.name);
                                    let checked = order_pos.is_some();
                                    let (badge, badge_color) = column_type_badge(col);
                                    let cname = col.name.clone();
                                    div()
                                        .id(("idx-col-row", ci))
                                        .px_2()
                                        .py_1()
                                        .border_b_1()
                                        .border_color(border_color)
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .text_xs()
                                        .cursor_pointer()
                                        .hover(move |s| s.bg(hover_bg))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let list = &mut this.structure_modal.idx_selected_cols;
                                            if let Some(p) = list.iter().position(|c| c == &cname) {
                                                list.remove(p);
                                            } else {
                                                list.push(cname.clone());
                                            }
                                            this.structure_modal.error = None;
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_2()
                                                .child(render_checkbox(checked, border_color))
                                                .child(
                                                    div()
                                                        .text_color(badge_color)
                                                        .font_semibold()
                                                        .child(badge),
                                                )
                                                .child(col.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .w(px(88.))
                                                .text_color(muted)
                                                .truncate()
                                                .child(col.type_name.clone()),
                                        )
                                })),
                        ),
                )
                .into_any_element()
        }
        StructureModalKind::Trigger => div()
            .flex()
            .flex_col()
            .gap_2p5()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().w(px(80.)).text_xs().text_color(muted).child("Tabela:"))
                    .child(
                        div()
                            .flex_1()
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .border_1()
                            .border_color(border_color)
                            .bg(sidebar_bg)
                            .text_xs()
                            .child(qualified_display.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().w(px(80.)).text_xs().text_color(muted).child("Nome:"))
                    .child(div().flex_1().child(Input::new(&state.trg_name_input).small())),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().w(px(80.)).text_xs().text_color(muted).child("Momento:"))
                    .child(div().flex().gap_1().children(
                        ["BEFORE", "AFTER", "INSTEAD OF"]
                            .into_iter()
                            .enumerate()
                            .map(|(ti, timing)| {
                                let btn = Button::new(("trg-timing", ti))
                                    .small()
                                    .label(timing)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.structure_modal.trg_timing = timing;
                                        cx.notify();
                                    }));
                                if state.trg_timing == timing {
                                    btn.primary()
                                } else {
                                    btn.outline()
                                }
                            }),
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().w(px(80.)).text_xs().text_color(muted).child("Eventos:"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .id("trg-ev-ins")
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.structure_modal.trg_insert =
                                            !this.structure_modal.trg_insert;
                                        cx.notify();
                                    }))
                                    .child(render_checkbox(state.trg_insert, border_color))
                                    .child(div().text_xs().child("INSERT")),
                            )
                            .child(
                                div()
                                    .id("trg-ev-upd")
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.structure_modal.trg_update =
                                            !this.structure_modal.trg_update;
                                        cx.notify();
                                    }))
                                    .child(render_checkbox(state.trg_update, border_color))
                                    .child(div().text_xs().child("UPDATE")),
                            )
                            .child(
                                div()
                                    .id("trg-ev-del")
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.structure_modal.trg_delete =
                                            !this.structure_modal.trg_delete;
                                        cx.notify();
                                    }))
                                    .child(render_checkbox(state.trg_delete, border_color))
                                    .child(div().text_xs().child("DELETE")),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().text_color(muted).child(
                        ferrumdb_core::t(crate::app::current_locale(cx), "struct_modal.trg_body_label"),
                    ))
                    .child(
                        div()
                            .w_full()
                            .h(px(160.))
                            .rounded_sm()
                            .border_1()
                            .border_color(border_color)
                            .overflow_hidden()
                            .child(Editor::new(&state.trg_body_input).h(relative(1.))),
                    ),
            )
            .into_any_element(),
    };

    let sm_locale = crate::app::current_locale(cx);
    let warning_msg = state.error.clone().or_else(|| {
        if !can_submit {
            match kind {
                StructureModalKind::Constraint => Some(if state.cons_kind == ConstraintKind::Check {
                    ferrumdb_core::t(sm_locale, "struct_modal.warn_check_expr").to_string()
                } else {
                    ferrumdb_core::t(sm_locale, "struct_modal.warn_select_col").to_string()
                }),
                StructureModalKind::Index => {
                    Some(ferrumdb_core::t(sm_locale, "struct_modal.warn_select_col").to_string())
                }
                StructureModalKind::ForeignKey => {
                    Some(ferrumdb_core::t(sm_locale, "struct_modal.warn_fk_cols").to_string())
                }
                StructureModalKind::Trigger => {
                    Some(ferrumdb_core::t(sm_locale, "struct_modal.warn_trigger").to_string())
                }
            }
        } else {
            None
        }
    });

    Some(
        div()
            .id("structure-modal-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba(0x00000066))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| {
                this.close_structure_modal(cx);
            }))
            .child(
                div()
                    .id("structure-modal-card")
                    .w(px(540.))
                    .bg(bg)
                    .border_1()
                    .border_color(border_color)
                    .rounded_lg()
                    .shadow_lg()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .px_4()
                            .py_2()
                            .bg(sidebar_bg)
                            .border_b_1()
                            .border_color(border_color)
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_sm().font_semibold().child(title))
                            .child(
                                Button::new("structure-modal-close-x")
                                    .ghost()
                                    .small()
                                    .icon(IconName::X)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.close_structure_modal(cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .px_4()
                            .pt_3()
                            .pb_2()
                            .border_b_1()
                            .border_color(border_color)
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_xs().font_semibold().child(subtitle))
                            .when_some(warning_msg, |el, msg| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(0xdc2626))
                                        .child(format!("⚠ {msg}")),
                                )
                            }),
                    )
                    .child(div().p_4().child(form_body))
                    .child(
                        div()
                            .mx_4()
                            .mb_3()
                            .p_2()
                            .rounded_sm()
                            .border_1()
                            .border_color(border_color)
                            .bg(sidebar_bg)
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_xs().font_semibold().text_color(muted).child("Preview DDL:"))
                            .child(
                                div()
                                    .text_xs()
                                    .font_family(theme.mono_font_family.clone())
                                    .child(ddl_preview),
                            ),
                    )
                    .child(
                        div()
                            .px_4()
                            .py_2p5()
                            .bg(sidebar_bg)
                            .border_t_1()
                            .border_color(border_color)
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                Button::new("structure-modal-open-editor")
                                    .outline()
                                    .small()
                                    .icon(IconName::Code)
                                    .disabled(!can_submit)
                                    .label(ferrumdb_core::t(locale, "smodal.open_editor"))
                                    .tooltip(ferrumdb_core::t(locale, "smodal.open_editor_tip"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_structure_modal_in_editor(window, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Button::new("structure-modal-cancel")
                                            .outline()
                                            .small()
                                            .label(ferrumdb_core::t(locale, "common.cancel"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.close_structure_modal(cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("structure-modal-ok")
                                            .primary()
                                            .small()
                                            .disabled(!can_submit)
                                            .label(ferrumdb_core::t(locale, "common.ok"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.submit_structure_modal(cx);
                                            })),
                                    ),
                            ),
                    ),
            )
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::{ConstraintKind, build_add_constraint_sql, build_add_fk_sql, build_create_trigger_sql};
    use ferrumdb_core::DriverKind;

    #[test]
    fn builds_constraint_fk_and_trigger_sql() {
        let uq = build_add_constraint_sql(
            &DriverKind::PostgreSql,
            Some("public"),
            "catalog",
            "catalog_unique",
            ConstraintKind::UniqueKey,
            &["slug".to_string(), "name".to_string()],
            "",
        );
        assert_eq!(
            uq,
            "ALTER TABLE \"public\".\"catalog\" ADD CONSTRAINT \"catalog_unique\" UNIQUE (\"slug\", \"name\");"
        );

        let fk = build_add_fk_sql(
            &DriverKind::PostgreSql,
            Some("public"),
            "catalog",
            "catalog_cat_fk",
            "categoryId",
            "category",
            "id",
            "CASCADE",
            "NO ACTION",
        );
        assert!(fk.contains("FOREIGN KEY (\"categoryId\") REFERENCES \"public\".\"category\" (\"id\") ON DELETE CASCADE ON UPDATE NO ACTION;"));

        let trg = build_create_trigger_sql(
            &DriverKind::PostgreSql,
            Some("public"),
            "catalog",
            "trg_catalog_audit",
            "AFTER",
            &["INSERT", "UPDATE"],
            "EXECUTE FUNCTION audit_fn()",
        );
        assert_eq!(
            trg,
            "CREATE TRIGGER \"trg_catalog_audit\" AFTER INSERT OR UPDATE ON \"public\".\"catalog\" FOR EACH ROW EXECUTE FUNCTION audit_fn();"
        );
    }
}
