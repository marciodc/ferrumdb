use crate::app::FerrumDbApp;
use gpui_kit::assets::IconName;
use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _};
use gpui_kit::*;

/// Renders a DBeaver-style modal viewer/editor for JSON, long text, or hex cell values.
pub fn render_value_modal(
    title: &str,
    editor: &Entity<EditorState>,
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
