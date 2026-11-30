use crate::app::FerrumDbApp;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Renders the DBeaver-style Add/Edit Column (`ALTER TABLE`) dialog.
pub fn render_alter_column_modal(
    is_edit: bool,
    table_name: &str,
    name_input: &Entity<InputState>,
    type_input: &Entity<InputState>,
    default_input: &Entity<InputState>,
    nullable: bool,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let bg = theme.background;
    let sidebar_bg = theme.sidebar;
    let border_color = theme.border;
    let title = if is_edit {
        format!("Alterar Coluna — {table_name}")
    } else {
        format!("Nova Coluna — {table_name}")
    };
    let submit_label = if is_edit {
        "Aplicar Alterações"
    } else {
        "Adicionar Coluna"
    };

    div()
        .id("alter-col-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x00000066))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_alter_column_modal(cx);
        }))
        .child(
            div()
                .id("alter-col-card")
                .w(px(460.))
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
                        .child(div().text_xs().font_semibold().child(title))
                        .child(
                            Button::new("close-alter-col")
                                .ghost()
                                .small()
                                .icon(IconName::X)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_alter_column_modal(cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .p_3()
                        .flex()
                        .flex_col()
                        .gap_2p5()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().w(px(110.)).text_xs().font_semibold().child("Nome:"))
                                .child(div().flex_1().child(Input::new(name_input).small())),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().w(px(110.)).text_xs().font_semibold().child("Tipo de dados:"))
                                .child(div().flex_1().child(Input::new(type_input).small())),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().w(px(110.)).text_xs().font_semibold().child("Valor padrão:"))
                                .child(div().flex_1().child(Input::new(default_input).small())),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().w(px(110.)).text_xs().font_semibold().child("Não nulo:"))
                                .child(
                                    Button::new("alter-col-nullable-toggle")
                                        .small()
                                        .when(!nullable, |b| b.primary())
                                        .when(nullable, |b| b.ghost())
                                        .label(if nullable { "Opcional (NULL)" } else { "NOT NULL" })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.alter_col_nullable = !this.alter_col_nullable;
                                            cx.notify();
                                        })),
                                ),
                        ),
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
                            Button::new("cancel-alter-col")
                                .ghost()
                                .small()
                                .label("Cancelar")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_alter_column_modal(cx);
                                })),
                        )
                        .child(
                            Button::new("submit-alter-col")
                                .primary()
                                .small()
                                .icon(IconName::Check)
                                .label(submit_label)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.submit_alter_column_modal(cx);
                                })),
                        ),
                ),
        )
}
