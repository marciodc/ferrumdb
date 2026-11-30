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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ValueModalViewMode {
    #[default]
    Text,
    Json,
    Hex,
}

impl ValueModalViewMode {
    pub const ALL: &'static [ValueModalViewMode] = &[
        ValueModalViewMode::Text,
        ValueModalViewMode::Json,
        ValueModalViewMode::Hex,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            ValueModalViewMode::Text => "Texto",
            ValueModalViewMode::Json => "JSON",
            ValueModalViewMode::Hex => "Hex/Binário",
        }
    }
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
                .w(px(640.))
                .h(px(460.))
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
                                            .label(m.label());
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
                .child(div().flex_1().p_2().overflow_hidden().child(Editor::new(editor)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_3()
                        .py_2()
                        .bg(sidebar_bg)
                        .border_t_1()
                        .border_color(border_color)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    Button::new("value-modal-pretty-json")
                                        .ghost()
                                        .small()
                                        .icon(IconName::Braces)
                                        .label("Formatar JSON")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.format_value_modal_json(window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("value-modal-copy")
                                        .ghost()
                                        .small()
                                        .icon(IconName::Copy)
                                        .label("Copiar")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.copy_value_modal(cx);
                                        })),
                                )
                                .child(
                                    Button::new("value-modal-save-file")
                                        .ghost()
                                        .small()
                                        .icon(IconName::Download)
                                        .label("Salvar em arquivo...")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.save_value_modal_to_file(window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("value-modal-set-null")
                                        .ghost()
                                        .small()
                                        .disabled(!can_apply)
                                        .label("Definir NULL")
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
                                        .label("Fechar")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.close_value_modal(cx);
                                        })),
                                )
                                .child(
                                    Button::new("value-modal-apply")
                                        .small()
                                        .icon(IconName::Check)
                                        .label("Aplicar no Grid")
                                        .disabled(!can_apply)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.apply_value_modal(window, cx);
                                        })),
                                ),
                        ),
                ),
        )
}
