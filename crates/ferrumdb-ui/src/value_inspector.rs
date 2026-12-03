#![allow(dead_code)]

use crate::app::FerrumDbApp;
use crate::structure_panel::TableStructure;
use ferrumdb_core::{DbValue, ResultSet, export_json};
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Renders a compact inspector strip for the currently selected cell in `DataTable`.
pub fn render_value_inspector(
    result: &ResultSet,
    selected_cell: Option<(usize, usize)>,
    active_table: Option<&str>,
    selected_structure: Option<&TableStructure>,
    cx: &mut Context<FerrumDbApp>,
) -> Option<impl IntoElement + use<>> {
    let (row_ix, col_ix) = selected_cell?;
    let col = result.columns.get(col_ix)?;
    let row = result.rows.get(row_ix)?;
    let val = row.get(col_ix)?;

    let theme = cx.theme();
    let border_color = theme.border;
    let muted = theme.muted_foreground;
    let bg_card = theme.sidebar;

    let display = format_cell_preview(val);
    let copy_text = display.clone();
    let filter_text = val.display_string();
    let col_name_asc = col.name.clone();
    let col_name_desc = col.name.clone();
    let col_name_filter = col.name.clone();
    let cell_sql_literal = format_where_literal(val);
    let fk_sql_literal = cell_sql_literal.clone();
    let fk_target = if val.is_null() {
        None
    } else {
        selected_structure.and_then(|st| {
            st.foreign_keys.iter().find_map(|fk| {
                fk.columns
                    .iter()
                    .position(|c| c.eq_ignore_ascii_case(&col.name))
                    .and_then(|idx| {
                        fk.referenced_columns
                            .get(idx)
                            .or_else(|| fk.referenced_columns.first())
                            .map(|to_col| (fk.referenced_table.clone(), to_col.clone()))
                    })
            })
        })
    };
    let has_active_table = active_table.is_some();
    let locale = cx.entity().read(cx).preferences.locale;
    let calc_summary = compute_column_calc(result, col_ix);
    let header = format!("L{}, {} ({}):", row_ix + 1, col.name, col.native_type);

    let single_row_rs = ResultSet {
        columns: result.columns.clone(),
        rows: vec![row.clone()],
        stats: result.stats.clone(),
        truncated: false,
    };
    let row_json = export_json(&single_row_rs).unwrap_or_default();

    let table_ident = active_table.unwrap_or("table_name").replace('"', "\"\"");
    let key_col = result.columns.first().map(|c| c.name.as_str()).unwrap_or("id");
    let key_val = row.first().map(format_where_literal).unwrap_or_else(|| "NULL".to_string());
    let update_template = format!(
        "UPDATE \"{}\" SET \"{}\" = {} WHERE \"{}\" = {};",
        table_ident,
        col.name,
        format_where_literal(val),
        key_col,
        key_val
    );
    let delete_template = format!(
        "DELETE FROM \"{}\" WHERE \"{}\" = {};",
        table_ident, key_col, key_val
    );
    let select_where_template = format!(
        "SELECT * FROM \"{}\" WHERE \"{}\" = {};",
        table_ident,
        col.name.replace('"', "\"\""),
        format_where_literal(val)
    );

    Some(
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .px_3()
            .py_1p5()
            .border_t_1()
            .border_color(border_color)
            .bg(bg_card)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_1()
                    .overflow_hidden()
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(muted)
                            .child(header),
                    )
                    .child(div().text_xs().truncate().child(display))
                    .child(div().text_xs().text_color(muted).child(calc_summary)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        Button::new("sort-col-asc")
                            .ghost()
                            .small()
                            .icon(IconName::ArrowUp)
                            .tooltip(ferrumdb_core::t(locale, "inspector.sort_asc"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.set_grid_order_by(col_name_asc.clone(), true, cx);
                            })),
                    )
                    .child(
                        Button::new("sort-col-desc")
                            .ghost()
                            .small()
                            .icon(IconName::ArrowDown)
                            .tooltip(ferrumdb_core::t(locale, "inspector.sort_desc"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.set_grid_order_by(col_name_desc.clone(), false, cx);
                            })),
                    )
                    .child(
                        Button::new("filter-by-cell-sql")
                            .ghost()
                            .small()
                            .icon(IconName::Search)
                            .tooltip(ferrumdb_core::t(locale, "inspector.filter_cell"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if has_active_table {
                                    this.filter_grid_by_cell_sql(
                                        col_name_filter.clone(),
                                        cell_sql_literal.clone(),
                                        window,
                                        cx,
                                    );
                                } else {
                                    this.set_result_filter(filter_text.clone(), window, cx);
                                }
                            })),
                    )
                    .when_some(fk_target, |el, (to_table, to_column)| {
                        let fk_lit = fk_sql_literal.clone();
                        let tip = ferrumdb_core::tf(locale, "inspector.fk_nav", &[("table", &to_table), ("column", &to_column)]);
                        el.child(
                            Button::new("fk-navigate")
                                .ghost()
                                .small()
                                .icon(IconName::ArrowRight)
                                .label(format!("→ {to_table}"))
                                .tooltip(tip)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.navigate_to_foreign_key(
                                        to_table.clone(),
                                        to_column.clone(),
                                        fk_lit.clone(),
                                        window,
                                        cx,
                                    );
                                })),
                        )
                    })
                    .child(
                        Button::new("gen-select-where")
                            .icon(IconName::Play)
                            .tooltip(ferrumdb_core::t(locale, "inspector.gen_select"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.load_sql_into_active_tab(
                                    select_where_template.clone(),
                                    window,
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new("open-value-modal")
                            .ghost()
                            .small()
                            .icon(IconName::Maximize2)
                            .tooltip(ferrumdb_core::t(locale, "inspector.open_modal"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_selected_value_modal(window, cx);
                            })),
                    )
                    .child(
                        Button::new("copy-cell-value")
                            .icon(IconName::Copy)
                            .tooltip(ferrumdb_core::t(locale, "inspector.copy_value"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.copy_text_to_clipboard(
                                    copy_text.clone(),
                                    ferrumdb_core::t(locale, "inspector.copied_value"),
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new("copy-row-json")
                            .icon(IconName::Braces)
                            .tooltip(ferrumdb_core::t(locale, "inspector.copy_row_json"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.copy_text_to_clipboard(
                                    row_json.clone(),
                                    ferrumdb_core::t(locale, "inspector.copied_row_json"),
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new("gen-update-sql")
                            .icon(IconName::Pencil)
                            .tooltip(ferrumdb_core::t(locale, "inspector.gen_update"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.load_sql_into_active_tab(
                                    update_template.clone(),
                                    window,
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new("gen-delete-sql")
                            .icon(IconName::Code)
                            .tooltip(ferrumdb_core::t(locale, "inspector.gen_delete"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.load_sql_into_active_tab(
                                    delete_template.clone(),
                                    window,
                                    cx,
                                );
                            })),
                    ),
            ),
    )
}

fn format_cell_preview(val: &DbValue) -> String {
    match val {
        DbValue::Json(v) => serde_json::to_string_pretty(v).unwrap_or_else(|_| v.to_string()),
        DbValue::Text(s) => {
            let trimmed = s.trim();
            if (trimmed.starts_with('{') || trimmed.starts_with('['))
                && let Ok(parsed) = serde_json::from_str::<serde_json::Value>(trimmed)
                && let Ok(pretty) = serde_json::to_string_pretty(&parsed)
            {
                return pretty;
            }
            s.clone()
        }
        other => other.display_string(),
    }
}

fn format_where_literal(val: &DbValue) -> String {
    match val {
        DbValue::Null => "NULL".to_string(),
        DbValue::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
        DbValue::Int(i) => i.to_string(),
        DbValue::Float(f) => f.to_string(),
        DbValue::Decimal(d) => {
            if d.parse::<f64>().is_ok() {
                d.clone()
            } else {
                format!("'{}'", d.replace('\'', "''"))
            }
        }
        DbValue::Text(s)
        | DbValue::Date(s)
        | DbValue::Time(s)
        | DbValue::Timestamp(s)
        | DbValue::Uuid(s)
        | DbValue::Raw { value: s, .. } => format!("'{}'", s.replace('\'', "''")),
        DbValue::Bytes(b) => format!("'<{} bytes>'", b.len()),
        DbValue::Json(v) => format!("'{}'", v.to_string().replace('\'', "''")),
        DbValue::Array(items) => {
            let parts: Vec<String> = items.iter().map(format_where_literal).collect();
            format!("ARRAY[{}]", parts.join(", "))
        }
    }
}

fn compute_column_calc(result: &ResultSet, col_ix: usize) -> String {
    let mut nulls = 0usize;
    let mut num_count = 0usize;
    let mut sum = 0.0f64;
    for row in &result.rows {
        match row.get(col_ix) {
            None | Some(DbValue::Null) => nulls += 1,
            Some(DbValue::Int(i)) => {
                num_count += 1;
                sum += *i as f64;
            }
            Some(DbValue::Float(f)) => {
                num_count += 1;
                sum += *f;
            }
            Some(DbValue::Decimal(d)) => {
                if let Ok(f) = d.parse::<f64>() {
                    num_count += 1;
                    sum += f;
                }
            }
            Some(_) => {}
        }
    }
    if num_count > 0 {
        format!("[nulos: {nulls}, soma: {sum:.2}]")
    } else {
        format!("[nulos: {nulls}]")
    }
}
