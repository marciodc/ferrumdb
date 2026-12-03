use crate::app::FerrumDbApp;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _};
use gpui_kit::*;
use std::collections::HashMap;

/// Extracts `:param` and `${param}` placeholders outside strings, comments, and `::casts`.
pub fn extract_sql_parameters(sql: &str) -> Vec<String> {
    let mut params = Vec::new();
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    while i < len {
        let b = bytes[i];
        if b == b'-' && i + 1 < len && bytes[i + 1] == b'-' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            continue;
        }
        if b == b'\'' {
            i += 1;
            while i < len {
                if bytes[i] == b'\'' {
                    if i + 1 < len && bytes[i + 1] == b'\'' {
                        i += 2;
                    } else {
                        i += 1;
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            continue;
        }
        if b == b'"' {
            i += 1;
            while i < len {
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if b == b':' {
            if i + 1 < len && bytes[i + 1] == b':' {
                i += 2;
                continue;
            }
            if i + 1 < len && (bytes[i + 1].is_ascii_alphabetic() || bytes[i + 1] == b'_') {
                let start = i + 1;
                let mut end = start + 1;
                while end < len && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
                    end += 1;
                }
                let name = sql[start..end].to_string();
                if !params.contains(&name) {
                    params.push(name);
                }
                i = end;
                continue;
            }
        }
        if b == b'$' && i + 1 < len && bytes[i + 1] == b'{' {
            let start = i + 2;
            if let Some(rel_end) = sql[start..].find('}') {
                let name = sql[start..start + rel_end].trim().to_string();
                if !name.is_empty() && !params.contains(&name) {
                    params.push(name);
                }
                i = start + rel_end + 1;
                continue;
            }
        }
        i += 1;
    }
    params
}

/// Substitutes `:param` and `${param}` placeholders with SQL-formatted values.
pub fn substitute_sql_parameters(sql: &str, values: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(sql.len());
    let bytes = sql.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    while i < len {
        let b = bytes[i];
        if b == b'-' && i + 1 < len && bytes[i + 1] == b'-' {
            let start = i;
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            out.push_str(&sql[start..i]);
            continue;
        }
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            let start = i;
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            out.push_str(&sql[start..i]);
            continue;
        }
        if b == b'\'' {
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\'' {
                    if i + 1 < len && bytes[i + 1] == b'\'' {
                        i += 2;
                    } else {
                        i += 1;
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            out.push_str(&sql[start..i]);
            continue;
        }
        if b == b'"' {
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            out.push_str(&sql[start..i]);
            continue;
        }
        if b == b':' {
            if i + 1 < len && bytes[i + 1] == b':' {
                out.push_str("::");
                i += 2;
                continue;
            }
            if i + 1 < len && (bytes[i + 1].is_ascii_alphabetic() || bytes[i + 1] == b'_') {
                let start = i + 1;
                let mut end = start + 1;
                while end < len && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
                    end += 1;
                }
                let name = &sql[start..end];
                if let Some(raw) = values.get(name) {
                    out.push_str(&format_param_literal(raw));
                } else {
                    out.push_str(&sql[i..end]);
                }
                i = end;
                continue;
            }
        }
        if b == b'$' && i + 1 < len && bytes[i + 1] == b'{' {
            let start = i + 2;
            if let Some(rel_end) = sql[start..].find('}') {
                let name = sql[start..start + rel_end].trim();
                if let Some(raw) = values.get(name) {
                    out.push_str(&format_param_literal(raw));
                } else {
                    out.push_str(&sql[i..start + rel_end + 1]);
                }
                i = start + rel_end + 1;
                continue;
            }
        }
        let ch = sql[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn format_param_literal(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("null") {
        "NULL".to_string()
    } else if t.eq_ignore_ascii_case("true")
        || t.eq_ignore_ascii_case("false")
        || t.parse::<f64>().is_ok()
        || (t.starts_with('\'') && t.ends_with('\'') && t.len() >= 2)
    {
        t.to_string()
    } else {
        format!("'{}'", t.replace('\'', "''"))
    }
}

/// Renders the DBeaver-style SQL Bind Parameters dialog.
pub fn render_param_dialog(
    params: &[(String, Entity<InputState>)],
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let locale = cx.entity().read(cx).preferences.locale;
    let bg = theme.background;
    let sidebar_bg = theme.sidebar;
    let border_color = theme.border;

    div()
        .id("param-modal-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x00000066))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_param_modal(cx);
        }))
        .child(
            div()
                .id("param-modal-card")
                .w(px(460.))
                .max_h(px(420.))
                .bg(bg)
                .border_1()
                .border_color(border_color)
                .rounded_md()
                .shadow_lg()
                .flex()
                .flex_col()
                .overflow_hidden()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_3()
                        .py_2()
                        .bg(sidebar_bg)
                        .border_b_1()
                        .border_color(border_color)
                        .child(div().text_xs().font_semibold().child(ferrumdb_core::t(locale, "param.title")))
                        .child(
                            Button::new("close-param-modal")
                                .ghost()
                                .small()
                                .icon(IconName::X)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_param_modal(cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .id("param-inputs-scroll")
                        .flex_1()
                        .overflow_y_scroll()
                        .p_3()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .children(params.iter().map(|(name, input)| {
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .w(px(130.))
                                        .text_xs()
                                        .font_semibold()
                                        .truncate()
                                        .child(format!(":{name}")),
                                )
                                .child(div().flex_1().child(Input::new(input).small()))
                        })),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .px_3()
                        .py_2()
                        .bg(sidebar_bg)
                        .border_t_1()
                        .border_color(border_color)
                        .child(
                            Button::new("cancel-param-modal")
                                .ghost()
                                .small()
                                .label(ferrumdb_core::t(locale, "common.cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_param_modal(cx);
                                })),
                        )
                        .child(
                            Button::new("submit-param-modal")
                                .small()
                                .icon(IconName::Play)
                                .label(ferrumdb_core::t(locale, "param.execute"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.submit_param_modal(cx);
                                })),
                        ),
                ),
        )
}
