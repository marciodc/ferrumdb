use crate::app::FerrumDbApp;
use gpui_kit::assets::IconName;
use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _};
use gpui_kit::*;

pub fn format_hex_dump(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "(vazio)".to_string();
    }
    let mut out = String::new();
    for (row, chunk) in bytes.chunks(16).enumerate() {
        out.push_str(&format!("{:08x}: ", row * 16));
        for i in 0..16 {
            if let Some(b) = chunk.get(i) {
                out.push_str(&format!("{b:02x} "));
            } else {
                out.push_str("   ");
            }
        }
        out.push(' ');
        for &b in chunk {
            let ch = if (0x20..=0x7e).contains(&b) {
                b as char
            } else {
                '.'
            };
            out.push(ch);
        }
        out.push('\n');
    }
    out
}

pub fn format_json_tree(raw: &str) -> Result<String, String> {
    fn walk(val: &serde_json::Value, prefix: &str, out: &mut String) {
        match val {
            serde_json::Value::Object(map) => {
                let len = map.len();
                for (i, (k, v)) in map.iter().enumerate() {
                    let is_last = i + 1 == len;
                    let branch = if is_last { "└─ " } else { "├─ " };
                    let child_prefix = format!("{prefix}{}", if is_last { "   " } else { "│  " });
                    match v {
                        serde_json::Value::Object(m) => {
                            out.push_str(&format!("{prefix}{branch}{k}: {{{} campos}}\n", m.len()));
                            walk(v, &child_prefix, out);
                        }
                        serde_json::Value::Array(a) => {
                            out.push_str(&format!("{prefix}{branch}{k}: [{} itens]\n", a.len()));
                            walk(v, &child_prefix, out);
                        }
                        other => {
                            out.push_str(&format!("{prefix}{branch}{k}: {other}\n"));
                        }
                    }
                }
            }
            serde_json::Value::Array(arr) => {
                let len = arr.len();
                for (i, v) in arr.iter().enumerate() {
                    let is_last = i + 1 == len;
                    let branch = if is_last { "└─ " } else { "├─ " };
                    let child_prefix = format!("{prefix}{}", if is_last { "   " } else { "│  " });
                    match v {
                        serde_json::Value::Object(m) => {
                            out.push_str(&format!("{prefix}{branch}[{i}]: {{{} campos}}\n", m.len()));
                            walk(v, &child_prefix, out);
                        }
                        serde_json::Value::Array(a) => {
                            out.push_str(&format!("{prefix}{branch}[{i}]: [{} itens]\n", a.len()));
                            walk(v, &child_prefix, out);
                        }
                        other => {
                            out.push_str(&format!("{prefix}{branch}[{i}]: {other}\n"));
                        }
                    }
                }
            }
            other => out.push_str(&format!("{prefix}{other}\n")),
        }
    }
    let val: serde_json::Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let mut out = String::new();
    walk(&val, "", &mut out);
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ValueModalViewMode {
    #[default]
    Text,
    Json,
    JsonTree,
    Xml,
    Hex,
    DateTime,
}

impl ValueModalViewMode {
    pub const ALL: &'static [ValueModalViewMode] = &[
        ValueModalViewMode::Text,
        ValueModalViewMode::Json,
        ValueModalViewMode::JsonTree,
        ValueModalViewMode::Xml,
        ValueModalViewMode::Hex,
        ValueModalViewMode::DateTime,
    ];

    pub fn label(&self, locale: ferrumdb_core::UiLocale) -> &'static str {
        match self {
            ValueModalViewMode::Text => ferrumdb_core::t(locale, "vm.mode.text"),
            ValueModalViewMode::Json => "JSON",
            ValueModalViewMode::JsonTree => ferrumdb_core::t(locale, "vm.mode.json_tree"),
            ValueModalViewMode::Xml => "XML",
            ValueModalViewMode::Hex => ferrumdb_core::t(locale, "vm.mode.hex"),
            ValueModalViewMode::DateTime => ferrumdb_core::t(locale, "vm.mode.datetime"),
        }
    }
}

pub fn format_xml_pretty(raw: &str) -> String {
    let trimmed = raw.trim();
    if !trimmed.starts_with('<') {
        return raw.to_string();
    }
    let mut out = String::new();
    let mut indent = 0usize;
    let mut i = 0;
    let bytes = trimmed.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let end = trimmed[i..].find('>').map(|e| i + e).unwrap_or(trimmed.len() - 1);
            let tag = &trimmed[i..=end];
            let is_closing = tag.starts_with("</");
            let is_self_closing = tag.ends_with("/>") || tag.starts_with("<?") || tag.starts_with("<!");
            if is_closing {
                indent = indent.saturating_sub(1);
            }
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(&"  ".repeat(indent));
            out.push_str(tag);
            out.push('\n');
            if !is_closing && !is_self_closing {
                indent += 1;
            }
            i = end + 1;
        } else {
            let next_tag = trimmed[i..].find('<').map(|p| i + p).unwrap_or(trimmed.len());
            let text = trimmed[i..next_tag].trim();
            if !text.is_empty() {
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push('\n');
                }
                out.push_str(&"  ".repeat(indent));
                out.push_str(text);
                out.push('\n');
            }
            i = next_tag;
        }
    }
    out.trim_end().to_string()
}

/// Renders a DBeaver-style modal viewer/editor for JSON, long text, or hex cell values.
pub fn render_value_modal(
    title: &str,
    editor: &Entity<EditorState>,
    view_mode: ValueModalViewMode,
    can_apply: bool,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let locale = cx.entity().read(cx).preferences.locale;
    let bg = theme.background;
    let sidebar_bg = theme.sidebar;
    let border_color = theme.border;
    let title_owned = title.to_string();

    div()
        .id("value-modal-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x00000066))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_value_modal(cx);
        }))
        .child(
            div()
                .id("value-modal-card")
                .w(px(820.))
                .h(px(520.))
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
                        .child(div().text_xs().font_semibold().child(title_owned))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .children(ValueModalViewMode::ALL.iter().enumerate().map(
                                    |(i, mode)| {
                                        let m = *mode;
                                        let active = view_mode == m;
                                        let btn = Button::new(("vm-mode", i))
                                            .xsmall()
                                            .label(m.label(locale));
                                        if active { btn.primary() } else { btn.outline() }.on_click(
                                            cx.listener(move |this, _, window, cx| {
                                                this.set_value_modal_view_mode(m, window, cx);
                                            }),
                                        )
                                    },
                                )),
                        )
                        .child(
                            Button::new("close-value-modal")
                                .ghost()
                                .small()
                                .icon(IconName::X)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_value_modal(cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .p_2()
                        .overflow_hidden()
                        .child(Editor::new(editor).h(relative(1.))),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px_3()
                        .py_2()
                        .bg(sidebar_bg)
                        .border_t_1()
                        .border_color(border_color)
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_1p5()
                                .child(
                                    Button::new("value-modal-pretty-json")
                                        .ghost()
                                        .small()
                                        .icon(IconName::Braces)
                                        .label(ferrumdb_core::t(locale, "vm.pretty_json"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.format_value_modal_json(window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("value-modal-copy")
                                        .ghost()
                                        .small()
                                        .icon(IconName::Copy)
                                        .label(ferrumdb_core::t(locale, "vm.copy"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.copy_value_modal(cx);
                                        })),
                                )
                                .child(
                                    Button::new("value-modal-load-file")
                                        .ghost()
                                        .small()
                                        .icon(IconName::Upload)
                                        .disabled(!can_apply)
                                        .label(ferrumdb_core::t(locale, "vm.load_file"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.load_value_modal_from_file(window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("value-modal-save-file")
                                        .ghost()
                                        .small()
                                        .icon(IconName::Download)
                                        .label(ferrumdb_core::t(locale, "vm.save_file"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.save_value_modal_to_file(window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("value-modal-set-null")
                                        .ghost()
                                        .small()
                                        .disabled(!can_apply)
                                        .label(ferrumdb_core::t(locale, "vm.set_null"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.set_value_modal_null(window, cx);
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    Button::new("value-modal-cancel")
                                        .ghost()
                                        .small()
                                        .label(ferrumdb_core::t(locale, "common.close"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.close_value_modal(cx);
                                        })),
                                )
                                .child(
                                    Button::new("value-modal-apply")
                                        .small()
                                        .icon(IconName::Check)
                                        .label(ferrumdb_core::t(locale, "vm.apply"))
                                        .disabled(!can_apply)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.apply_value_modal(window, cx);
                                        })),
                                ),
                        ),
                ),
        )
}
